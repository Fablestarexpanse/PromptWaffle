//! Sidebar drag-and-drop moves, and the board card paths that follow them.

use pw_core::store::{to_json, Store};
use serde_json::{json, Value};
use std::fs;

fn store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path().join("data"));
    fs::create_dir_all(store.snippets_dir()).unwrap();
    (dir, store)
}

fn put(store: &Store, rel: &str, v: &Value) {
    let p = store.resolve(rel).unwrap();
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, to_json(v)).unwrap();
}

fn read(path: &std::path::Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn board(paths: &[&str]) -> Value {
    json!({
        "id": "board-1", "name": "B", "tags": [], "extra": true,
        "cards": paths.iter().map(|p| json!({"id": "c", "snippetPath": p, "x": 1})).collect::<Vec<_>>()
    })
}

/// A snippet in A, a board file referring to it and to another, the same
/// board in app-state.json and boards.json.
fn setup() -> (tempfile::TempDir, Store) {
    let (dir, s) = store();
    put(&s, "A/one.json", &json!({"text": "one"}));
    put(&s, "A/Deep/two.json", &json!({"text": "two"}));
    put(&s, "other.json", &json!({"text": "other"}));
    let b = board(&["A\\one.json", "A/Deep/two.json", "other.json"]);
    put(&s, "boards/b.json", &b);
    let boards = s.data.join("boards");
    fs::create_dir_all(&boards).unwrap();
    fs::write(
        boards.join("app-state.json"),
        to_json(&json!({"version": "1.0.0", "boards": [b], "uiState": {}})),
    )
    .unwrap();
    fs::write(boards.join("boards.json"), to_json(&json!([b]))).unwrap();
    (dir, s)
}

fn card_paths(v: &Value) -> Vec<String> {
    v["cards"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["snippetPath"].as_str().unwrap().to_string())
        .collect()
}

fn all_card_paths(s: &Store) -> [Vec<String>; 3] {
    let boards = s.data.join("boards");
    [
        card_paths(&read(&s.resolve("boards/b.json").unwrap())),
        card_paths(&read(&boards.join("app-state.json"))["boards"][0]),
        card_paths(&read(&boards.join("boards.json"))[0]),
    ]
}

#[test]
fn snippet_move_follows_into_board_cards() {
    let (_d, s) = setup();
    assert_eq!(
        s.move_snippet("A\\one.json", "B/C").unwrap().as_deref(),
        Some("B/C/one.json")
    );
    assert!(!s.resolve("A/one.json").unwrap().exists());
    assert_eq!(read(&s.resolve("B/C/one.json").unwrap())["text"], "one");
    for paths in all_card_paths(&s) {
        assert_eq!(paths, ["B/C/one.json", "A/Deep/two.json", "other.json"]);
    }
    // Everything else in the board kept, in order.
    let b = read(&s.resolve("boards/b.json").unwrap());
    assert_eq!(
        b.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["id", "name", "tags", "extra", "cards"]
    );
    assert_eq!(
        b["cards"][0],
        json!({"id": "c", "snippetPath": "B/C/one.json", "x": 1})
    );

    // To the top level, then onto itself (no-op).
    assert_eq!(
        s.move_snippet("B/C/one.json", "").unwrap().as_deref(),
        Some("one.json")
    );
    assert_eq!(s.move_snippet("one.json", "").unwrap(), None);
}

#[test]
fn snippet_move_never_overwrites() {
    let (_d, s) = setup();
    put(&s, "B/one.json", &json!({"text": "keep me"}));
    assert!(s.move_snippet("A/one.json", "B").is_err());
    assert_eq!(read(&s.resolve("B/one.json").unwrap())["text"], "keep me");
    assert!(s.resolve("A/one.json").unwrap().exists());
    assert!(s.move_snippet("A/missing.json", "B").is_err());
    assert!(s.move_snippet("A/one.json", "../outside").is_err());
}

#[test]
fn folder_move_carries_contents_and_card_paths() {
    let (_d, s) = setup();
    assert_eq!(s.move_folder("A", "X").unwrap().as_deref(), Some("X/A"));
    assert_eq!(
        read(&s.resolve("X/A/Deep/two.json").unwrap())["text"],
        "two"
    );
    for paths in all_card_paths(&s) {
        assert_eq!(paths, ["X/A/one.json", "X/A/Deep/two.json", "other.json"]);
    }
    assert_eq!(s.move_folder("X/A", "X").unwrap(), None);
    assert_eq!(
        s.move_folder("X/A/Deep", "").unwrap().as_deref(),
        Some("Deep")
    );
}

#[test]
fn folder_move_refuses_itself_its_children_and_clashes() {
    let (_d, s) = setup();
    assert!(s.move_folder("A", "A").is_err());
    assert!(s.move_folder("A", "A/Deep").is_err());
    fs::create_dir_all(s.resolve("X/A").unwrap()).unwrap();
    assert!(s.move_folder("A", "X").is_err());
    assert!(s.resolve("A/one.json").unwrap().exists());
    assert!(s.move_folder("", "X").is_err());
}

#[test]
fn board_move_leaves_cards_alone() {
    let (_d, s) = setup();
    let before = fs::read_to_string(s.data.join("boards").join("app-state.json")).unwrap();
    assert_eq!(
        s.move_board("boards/b.json", "A").unwrap().as_deref(),
        Some("A/b.json")
    );
    assert!(s.resolve("A/b.json").unwrap().is_file());
    assert_eq!(
        fs::read_to_string(s.data.join("boards").join("app-state.json")).unwrap(),
        before
    );
}
