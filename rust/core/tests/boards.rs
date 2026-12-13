//! Board loading as Electron does it at startup, and the compiled prompt.

use pw_core::board::{Boards, Card};
use pw_core::tree::build_tree;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

fn write(root: &Path, rel: &str, v: &Value) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, serde_json::to_string_pretty(v).unwrap()).unwrap();
}

fn load(data: &Path) -> Boards {
    let mut errors = Vec::new();
    let tree = build_tree(&data.join("snippets"), &mut errors);
    Boards::load(data, &tree)
}

fn snippet(text: &str, tags: &[&str]) -> Value {
    json!({"id": text, "text": text, "tags": tags})
}

fn card(id: &str, path: &str, x: i64, y: i64) -> Value {
    json!({"id": id, "snippetPath": path, "x": x, "y": y, "width": 200, "height": 100, "color": "#123456"})
}

#[test]
fn files_replace_cards_by_name_and_new_files_are_added() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    write(d, "snippets/F/a.json", &snippet("alpha", &["t1"]));
    write(d, "snippets/F/b.json", &snippet("beta", &[]));
    write(
        d,
        "boards/app-state.json",
        &json!({"boards": [
            {"id": "board-1", "name": "One", "tags": [], "cards": [], "extra": 7},
            {"id": "board-default", "name": "Default Board", "tags": [], "cards": []}
        ], "settings": {"showCardColors": false, "boardBackgroundColor": null},
           "uiState": {"compiledPromptExpanded": true}}),
    );
    // Same name as board-1: its cards win. A backslash path migrates; a
    // "snippets/"-prefixed one never matches a key (Electron deletes it).
    write(
        d,
        "snippets/one.json",
        &json!({"id": "other-id", "name": "One", "tags": ["x"], "cards": [card("c1", "F\\a.json", 10, 10), card("c0", "snippets/F/a.json", 1, 1)]}),
    );
    write(
        d,
        "snippets/F/two.json",
        &json!({"id": "board-2", "name": "Two", "tags": [], "cards": [card("c2", "F/b.json", 1, 1), card("c3", "gone.json", 1, 1)]}),
    );

    let b = load(d);
    let ids: Vec<_> = b.boards.iter().map(|b| b["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["board-1", "board-default", "board-2"]);
    let one = b.get("board-1").unwrap();
    assert_eq!(one["extra"], 7, "fields the file lacks are kept");
    assert_eq!(one["tags"], json!(["x"]));
    assert_eq!(one["filePath"], "one.json");
    assert_eq!(
        one["cards"][0]["snippetPath"], "F/a.json",
        "migrated in memory"
    );
    assert_eq!(b.first_id(), "board-1");
    assert_eq!(b.orphans, ["snippets/F/a.json", "gone.json"]);
    let two = b.get("board-2").unwrap();
    let shown: Vec<_> = b.renderable(two).into_iter().map(|(c, _)| c.id).collect();
    assert_eq!(shown, ["c2"], "orphan kept in the board but not drawn");
    assert_eq!(two["cards"].as_array().unwrap().len(), 2);
    assert!(!b.settings.show_card_colors);
    assert!(b.settings.show_compiled_colors);
    assert_eq!(b.settings.background, None);
    assert!(b.settings.compiled_expanded);
}

#[test]
fn missing_state_gives_the_default_board_with_its_cards() {
    let dir = tempfile::tempdir().unwrap();
    let b = load(dir.path());
    assert_eq!(b.boards.len(), 1);
    assert_eq!(b.first_id(), "board-default");
    assert_eq!(b.boards[0]["cards"].as_array().unwrap().len(), 3);
    assert_eq!(b.settings.background.as_deref(), Some("#2F3136"));
}

#[test]
fn card_defaults_follow_js_falsy_rules() {
    let c =
        Card::from_value(&json!({"id": "c", "snippetPath": "p", "x": 0, "width": 0, "color": ""}));
    assert_eq!((c.x, c.y, c.width, c.height), (50.0, 50.0, 220.0, 120.0));
    assert_eq!(c.color_or_default(), "#40444b");
    assert!(!c.locked);
}

#[test]
fn compiled_prompt_orders_rows_then_columns() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    for t in ["a", "b", "c", "d"] {
        write(d, &format!("snippets/{t}.json"), &snippet(t, &[]));
    }
    write(
        d,
        "snippets/empty.json",
        &json!({"id": "e", "text": "", "tags": []}),
    );
    let mut custom = card("c4", "d.json", 0, 200);
    custom["customText"] = json!("custom");
    write(
        d,
        "boards/app-state.json",
        &json!({"boards": [{"id": "b", "name": "B", "tags": [], "cards": [
            card("c1", "b.json", 300, 120),
            card("c2", "a.json", 500, 100),
            card("c3", "c.json", 10, 125),
            custom,
            card("c5", "empty.json", 0, 0),
            card("c6", "nope.json", 0, 0)
        ]}]}),
    );
    let b = load(d);
    let texts: Vec<_> = b
        .compiled(b.get("b").unwrap())
        .into_iter()
        .map(|(t, _, _)| t)
        .collect();
    // y 100/120/125 are one row (within 30 px of each other pairwise), x order.
    assert_eq!(texts, ["c", "b", "a", "custom"]);
    // The badges follow the same order and skip cards with no text.
    assert_eq!(b.compile_order(b.get("b").unwrap()), ["c3", "c1", "c2", "c4"]);
}

#[test]
fn save_writes_what_electron_writes() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    write(d, "snippets/a.json", &snippet("alpha", &[]));
    write(
        d,
        "boards/app-state.json",
        &json!({"version": "1.0.0", "timestamp": 1, "boards": [
            {"id": "b1", "name": "One", "tags": [], "cards": []}
        ], "settings": {"sortConfig": {"field": "name", "direction": "asc"}, "showCardColors": true, "mine": 1},
           "uiState": {"expandedFolders": ["X"]}, "extra": true}),
    );
    write(
        d,
        "snippets/F/one.json",
        &json!({"name": "One", "id": "b1", "tags": [], "cards": [card("c1", "a.json", 10, 10)], "createdAt": "t0"}),
    );
    let mut b = load(d);
    let c = b.card_mut("b1", "c1").unwrap();
    c.insert("x".into(), pw_core::board::js_num(42.0));
    c.insert("locked".into(), json!(true));
    b.settings.show_card_colors = false;
    b.save(d, "b1", true).unwrap();

    let read = |rel: &str| -> Value {
        serde_json::from_str(&fs::read_to_string(d.join(rel)).unwrap()).unwrap()
    };
    let list = read("boards/boards.json");
    assert_eq!(list[0]["cards"][0]["x"], json!(42));
    // Tree paths keep the OS separator, as Electron stores them.
    assert_eq!(
        list[0]["filePath"].as_str().unwrap().replace('\\', "/"),
        "F/one.json"
    );
    let raw = fs::read_to_string(d.join("boards/boards.json")).unwrap();
    assert!(raw.contains("\"x\": 42,"), "integers stay integers: {raw}");

    let st = read("boards/app-state.json");
    let keys: Vec<_> = st.as_object().unwrap().keys().cloned().collect();
    assert_eq!(
        keys,
        [
            "version",
            "timestamp",
            "boards",
            "settings",
            "uiState",
            "extra"
        ]
    );
    assert!(st["timestamp"].as_i64().unwrap() > 1);
    assert_eq!(st["settings"]["mine"], 1);
    assert_eq!(st["settings"]["showCardColors"], false);
    assert_eq!(st["settings"]["boardBackgroundColor"], "#2F3136");
    assert_eq!(st["uiState"]["expandedFolders"], json!(["X"]));
    assert_eq!(st["uiState"]["currentBoardId"], "b1");
    assert_eq!(st["uiState"]["compiledPromptExpanded"], true);

    let file = read("snippets/F/one.json");
    let keys: Vec<_> = file.as_object().unwrap().keys().cloned().collect();
    // Electron's order. createdAt/modifiedAt come from the app-state board
    // (the file only lends cards/groups/tags/images); undefined there, so
    // left out, as JSON.stringify does. No groups -> [].
    assert_eq!(keys, ["id", "name", "tags", "cards", "groups", "images"]);
    assert_eq!(file["groups"], json!([]));
    assert_eq!(file["cards"][0]["locked"], true);

    assert!(b.take_card("b1", "c1").is_some());
    assert!(b.take_card("b1", "c1").is_none());
}

/// The starter library a new user gets (the repo's bundled folders): the
/// example board opens first under its own name, and every card on every
/// example board finds its snippet.
#[test]
fn the_starter_library_opens_on_its_example_board() {
    let dir = tempfile::tempdir().unwrap();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    pw_core::paths::seed_data_dir(dir.path(), &repo).unwrap();
    // A checkout that has run the Electron app has its saved list here.
    let _ = fs::remove_file(dir.path().join("boards/app-state.json"));
    let b = load(dir.path());
    assert!(b.orphans.is_empty(), "{:?}", b.orphans);
    let names: Vec<_> = b.boards.iter().map(|b| b["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Night portrait", "Food photo", "Forest landscape", "Storybook fox"]);
    assert_eq!(b.first_id(), "board-default");
    let text = pw_core::board::compiled_text(&b.compiled(&b.boards[0]));
    assert!(
        text.starts_with("weathered lighthouse keeper, grey beard, yellow oilskin coat rain-soaked city street"),
        "{text}"
    );
}

#[test]
fn a_damaged_state_file_is_set_aside_and_saving_works_again() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    fs::create_dir_all(d.join("boards")).unwrap();
    // Cut off mid-write: both files hold the user's boards but neither parses.
    fs::write(d.join("boards/app-state.json"), "{\"boards\": [{\"id\": \"b1\", \"name\": \"Mine\"").unwrap();
    fs::write(d.join("boards/boards.json"), "[{\"id\": \"b1\", \"name\": \"Mine\"").unwrap();

    assert_eq!(pw_core::board::set_aside_damaged(d).unwrap(), ["app-state.json", "boards.json"]);
    let aside = |stem: &str| -> Vec<std::path::PathBuf> {
        fs::read_dir(d.join("boards")).unwrap().map(|e| e.unwrap().path())
            .filter(|p| p.file_name().unwrap().to_str().unwrap().starts_with(&format!("{stem} (damaged ")))
            .collect()
    };
    for stem in ["app-state", "boards"] {
        let kept = aside(stem);
        assert_eq!(kept.len(), 1, "{stem}");
        assert!(kept[0].extension().unwrap() == "txt");
        assert!(fs::read_to_string(&kept[0]).unwrap().contains("Mine"), "{stem}");
    }
    assert!(!d.join("boards/app-state.json").exists());
    load(d).save(d, "board-default", false).unwrap();
    // The new files are sound: nothing more to set aside.
    assert!(pw_core::board::set_aside_damaged(d).unwrap().is_empty());
    // Damaged again: the first copy stays, a second one is added.
    fs::write(d.join("boards/boards.json"), "[{").unwrap();
    pw_core::board::set_aside_damaged(d).unwrap();
    assert_eq!(aside("boards").len(), 2);
}

#[test]
fn a_state_file_with_a_wrong_shape_counts_as_damaged() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    write(d, "boards/app-state.json", &json!({"boards": [], "settings": "none"}));
    assert_eq!(pw_core::board::damaged_in(d), ["app-state.json"]);
    // Left in place, the file makes every save fail.
    assert!(load(d).save(d, "board-default", false).is_err());
    // A missing file is a first run, not damage.
    let fresh = tempfile::tempdir().unwrap();
    assert!(pw_core::board::set_aside_damaged(fresh.path()).unwrap().is_empty());
}

#[test]
fn deleting_a_folder_drops_its_boards_so_a_save_does_not_bring_it_back() {
    let d = tempfile::tempdir().unwrap();
    let d = d.path();
    let board = |id: &str, name: &str| json!({"id": id, "name": name, "cards": [], "groups": [], "images": [], "tags": []});
    write(d, "snippets/Work/Sub/Inside.json", &board("b-in", "Inside"));
    write(d, "snippets/Workshop/Beside.json", &board("b-beside", "Beside"));
    write(d, "snippets/Top.json", &board("b-top", "Top"));
    let mut boards = load(d);
    fs::remove_dir_all(d.join("snippets/Work")).unwrap();
    assert_eq!(boards.remove_boards_under("Work"), 1);
    assert!(boards.get("b-in").is_none());
    assert!(boards.get("b-beside").is_some() && boards.get("b-top").is_some());
    boards.save(d, "b-top", false).unwrap();
    assert!(!d.join("snippets/Work").exists(), "the save wrote the deleted folder back");
    assert!(d.join("snippets/Workshop/Beside.json").exists());
}

#[test]
fn an_unreadable_board_file_is_kept_before_it_is_written_over() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let board = json!({"id": "b1", "name": "Mine", "cards": [], "groups": [], "images": [], "tags": []});
    write(d, "snippets/Work/Mine.json", &board);
    let boards = load(d);
    boards.save(d, "b1", false).unwrap();
    // Cut off mid-write: the next start skips it, the next save writes it.
    fs::write(d.join("snippets/Work/Mine.json"), "{\"id\": \"b1\", \"name\": \"Mine\", \"cards\": [{\"id\": \"lost").unwrap();
    let boards = load(d);
    boards.save(d, "b1", false).unwrap();
    let kept: Vec<_> = fs::read_dir(d.join("boards/damaged")).unwrap().map(|e| e.unwrap().path()).collect();
    assert_eq!(kept.len(), 1);
    assert!(fs::read_to_string(&kept[0]).unwrap().contains("lost"));
    assert!(kept[0].file_name().unwrap().to_str().unwrap().starts_with("Mine (damaged "));
    // The board file is sound again, and nothing was put under snippets/.
    assert!(serde_json::from_str::<Value>(&fs::read_to_string(d.join("snippets/Work/Mine.json")).unwrap()).is_ok());
    assert_eq!(fs::read_dir(d.join("snippets/Work")).unwrap().count(), 1);
    boards.save(d, "b1", false).unwrap();
    assert_eq!(fs::read_dir(d.join("boards/damaged")).unwrap().count(), 1, "a sound file is not set aside");
}

#[cfg(windows)]
#[test]
fn an_unchanged_board_file_is_not_written_and_a_stuck_damaged_one_is_kept_once() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let board = json!({"id": "b1", "name": "Mine", "cards": [], "groups": [], "images": [], "tags": []});
    write(d, "snippets/Work/Mine.json", &board);
    let boards = load(d);
    boards.save(d, "b1", false).unwrap();
    let file = d.join("snippets/Work/Mine.json");
    let read_only = |on: bool| {
        let mut p = fs::metadata(&file).unwrap().permissions();
        p.set_readonly(on);
        fs::set_permissions(&file, p).unwrap();
    };
    // A read-only file cannot be replaced: the save works only if it
    // leaves an unchanged board alone.
    read_only(true);
    boards.save(d, "b1", false).unwrap();
    read_only(false);
    // Damaged and stuck: each failed save kept a new copy.
    fs::write(&file, "{\"id\": \"b1\", \"na").unwrap();
    read_only(true);
    let boards = load(d);
    assert!(boards.save(d, "b1", false).is_err());
    assert!(boards.save(d, "b1", false).is_err());
    read_only(false);
    assert_eq!(fs::read_dir(d.join("boards/damaged")).unwrap().count(), 1);
    let tmp_left = fs::read_dir(d.join("snippets/Work")).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().ends_with(".tmp"));
    assert!(!tmp_left, "a failed rename leaves no .tmp");
}

#[test]
fn cards_whose_snippet_is_gone_are_taken_off_their_board() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    write(d, "snippets/Here.json", &snippet("here", &[]));
    let board = json!({"id": "b1", "name": "Mine", "cards": [card("c1", "Here.json", 0, 0), card("c2", "Gone.json", 0, 0)], "groups": [], "images": [], "tags": []});
    write(d, "snippets/Mine.json", &board);
    let mut boards = load(d);
    // With no state file the default board comes too, with its three
    // Start Here cards, whose snippets are not in this library.
    assert_eq!(boards.orphans.len(), 4);
    assert_eq!(boards.remove_orphans(), [("Default Board".to_string(), 3), ("Mine".to_string(), 1)]);
    assert!(boards.orphans.is_empty());
    let ids: Vec<_> = pw_core::board::cards(boards.get("b1").unwrap()).into_iter().map(|c| c.id).collect();
    assert_eq!(ids, ["c1"]);
    assert!(boards.remove_orphans().is_empty());
}
