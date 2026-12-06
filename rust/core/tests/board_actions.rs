//! M2c board actions: card size and colour on add, board files, exports.

use pw_core::board::{
    copy_board_file, create_board_file, export_file_name, export_markdown, optimal_card_size, plain_prompt, Boards,
    PALETTE,
};
use pw_core::tree::build_tree;
use serde_json::{json, Value};
use std::fs;

#[test]
fn card_size_follows_the_text() {
    // Electron's calculateOptimalCardSize, except that a new card wraps at
    // about 40 characters (it used 70 as the minimum width).
    for (text, size) in [
        (String::new(), (220, 140)),
        ("short".into(), (220, 140)),
        ("a".repeat(200), (344, 173)),
        ("x\n".repeat(40), (220, 600)),
        (format!("line one\n{}\nthree", "b".repeat(90)), (344, 173)),
        ("é😀".repeat(30), (344, 140)),
    ] {
        assert_eq!(optimal_card_size(&text), size, "{text:?}");
    }
}

#[test]
fn add_card_takes_the_first_unused_colour() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    fs::create_dir_all(d.join("snippets/F")).unwrap();
    fs::write(
        d.join("snippets/F/a.json"),
        r#"{"id":"a","text":"short","tags":[]}"#,
    )
    .unwrap();
    let mut errors = Vec::new();
    let tree = build_tree(&d.join("snippets"), &mut errors);
    let mut b = Boards::load(d, &tree);
    let id = b.first_id();
    b.boards[0]["cards"] =
        json!([{"id": "x", "color": PALETTE[0]}, {"id": "y", "color": PALETTE[2]}]);
    let card = b
        .add_card(&id, "F/a.json", 100.0, 100.0, "card-1".into())
        .unwrap();
    assert_eq!(
        card,
        json!({"id": "card-1", "snippetPath": "F/a.json", "x": 100, "y": 100,
               "width": 220, "height": 140, "locked": false, "color": PALETTE[1]})
    );
    assert!(b
        .add_card(&id, "F/none.json", 0.0, 0.0, "c".into())
        .is_none());
    // Every colour used: by card count.
    b.boards[0]["cards"] = Value::Array(PALETTE.iter().map(|c| json!({"color": c})).collect());
    let card = b.add_card(&id, "F/a.json", 0.0, 0.0, "c".into()).unwrap();
    assert_eq!(card["color"], PALETTE[0]);
}

#[test]
fn new_board_file_is_written_in_its_folder() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    fs::create_dir_all(d.join("snippets/F")).unwrap();
    let b = create_board_file(d, "F", "  My Board! ", " a, ,b ").unwrap();
    let path = b["filePath"].as_str().unwrap().replace(char::from(92), "/");
    assert!(
        path.starts_with("F/my_board__") && path.ends_with(".json"),
        "{path}"
    );
    let file: Value =
        serde_json::from_str(&fs::read_to_string(d.join("snippets").join(&path)).unwrap()).unwrap();
    let keys: Vec<_> = file.as_object().unwrap().keys().cloned().collect();
    assert_eq!(
        keys,
        [
            "id",
            "name",
            "tags",
            "cards",
            "groups",
            "images",
            "createdAt",
            "modifiedAt"
        ]
    );
    assert_eq!(file["name"], "My Board!");
    assert_eq!(file["tags"], json!(["a", "b"]));

    let err = |n: &str, t: &str| create_board_file(d, "", n, t).unwrap_err().to_string();
    assert_eq!(err(" ", ""), "Please enter a board name");
    assert_eq!(
        err(&"n".repeat(101), ""),
        "Board name is too long (max 100 characters)"
    );
    assert_eq!(err("n", &vec!["t"; 21].join(",")), "Too many tags (max 20)");
}

#[test]
fn exports_follow_electron_text() {
    assert_eq!(plain_prompt("  a \n b\tc "), "a b c");
    assert_eq!(export_file_name("My: Board?"), "My Board.md");
    assert_eq!(export_file_name("!!"), "Untitled.md");
    let md = export_markdown(
        "B",
        &["x".into(), "y".into()],
        "p1,p2",
        "2026-01-02T03:04:05.000Z",
        "1/2/2026",
    );
    assert!(md.starts_with("---\ntitle: \"B\"\ncreated: \"2026-01-02T03:04:05.000Z\"\ntags: [\"x\", \"y\"]\n---\n\n# 🎨 B\n"));
    assert!(md.contains("> **Created:** 1/2/2026\n"));
    assert!(md.contains(
        "**Tags:** #x #y\n\n\n## 📝 Compiled Prompt\n\n> [!quote] Generated Prompt\n> p1,p2\n"
    ));
    assert!(export_markdown("B", &[], "", "t", "l").contains("tags: []\n"));
    assert!(export_markdown("B", &[], "", "t", "l").contains("> *No prompt compiled*\n"));
}

#[test]
fn merge_makes_one_snippet_and_one_card_of_a_snapped_pair() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    fs::create_dir_all(d.join("snippets/F")).unwrap();
    fs::write(d.join("snippets/F/a.json"), r#"{"id":"a","text":"red fox","tags":["animal"]}"#).unwrap();
    fs::write(d.join("snippets/F/b.json"), r#"{"id":"b","text":"in the snow","tags":["animal","winter"]}"#).unwrap();
    fs::write(d.join("snippets/F/c.json"), r#"{"id":"c","text":"at dawn","tags":[]}"#).unwrap();
    let tree = build_tree(&d.join("snippets"), &mut Vec::new());
    let mut b = Boards::load(d, &tree);
    let id = b.first_id();
    b.boards[0]["cards"] = json!([
        {"id": "l", "snippetPath": "F/a.json", "x": 10, "y": 5, "width": 300, "height": 120, "color": PALETTE[0]},
        {"id": "r", "snippetPath": "F/b.json", "x": 310, "y": 5, "width": 200, "height": 120, "linkedTo": "l", "linkLocked": true},
        {"id": "t", "snippetPath": "F/c.json", "x": 510, "y": 5, "width": 200, "height": 120, "linkedTo": "r"}
    ]);
    let rel = b.merge_cards(d, &id, "l", "r", 42).unwrap();
    assert_eq!(rel, "Merged Snippets/snippet_42.json");
    let file: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(d.join("snippets").join(&rel)).unwrap()).unwrap();
    assert_eq!(file["text"], "red fox in the snow");
    assert_eq!(file["tags"], json!(["animal", "winter"]));
    let cards = b.boards[0]["cards"].as_array().unwrap();
    assert_eq!(cards.len(), 2, "the right card is gone");
    assert_eq!(cards[0]["snippetPath"], rel);
    assert_eq!(cards[0]["width"], 500);
    assert_eq!(cards[0]["color"], PALETTE[0]);
    // What was snapped onto the right card now follows the merged one.
    assert_eq!(cards[1]["linkedTo"], "l");
    // The originals stay in the library.
    assert!(d.join("snippets/F/a.json").is_file() && d.join("snippets/F/b.json").is_file());
    assert_eq!(b.merge_cards(d, &id, "l", "gone", 43), Err("Card not found in board"));
}

#[test]
fn split_moves_the_range_to_a_new_snippet_and_card() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    fs::create_dir_all(d.join("snippets/F")).unwrap();
    fs::write(
        d.join("snippets/F/a.json"),
        r#"{"id":"a","text":"a castle on a hill","tags":"x, y","category":"F"}"#,
    )
    .unwrap();
    let mut errors = Vec::new();
    let tree = build_tree(&d.join("snippets"), &mut errors);
    let mut b = Boards::load(d, &tree);
    let id = b.first_id();
    b.boards[0]["cards"] = json!([{"id": "c", "snippetPath": "F/a.json", "x": 10, "y": 5,
        "width": 300, "height": 120, "color": PALETTE[0]}]);

    assert_eq!(
        b.split_card(d, &id, "c", (2, 2), 7, "n".into()),
        Err("Invalid text selection range")
    );
    assert_eq!(
        b.split_card(d, &id, "c", (1, 2), 7, "n".into()),
        Err("Selected text is empty")
    );
    assert_eq!(
        b.split_card(d, &id, "nope", (2, 8), 7, "n".into()),
        Err("Card not found in board")
    );

    let rel = b
        .split_card(d, &id, "c", (2, 8), 1700000000000, "n".into())
        .unwrap();
    assert_eq!(rel, "Cut Snippets/snippet_1700000000000.json");
    let file: Value =
        serde_json::from_str(&fs::read_to_string(d.join("snippets").join(&rel)).unwrap()).unwrap();
    let keys: Vec<_> = file.as_object().unwrap().keys().cloned().collect();
    assert_eq!(
        keys,
        [
            "id",
            "text",
            "tags",
            "created",
            "modified",
            "title",
            "description",
            "category",
            "version"
        ]
    );
    assert_eq!(file["text"], "castle");
    // Electron spreads a string of tags into its characters.
    assert_eq!(file["tags"].as_array().unwrap().len(), 4);
    assert_eq!(file["category"], "F");
    let cards = b.boards[0]["cards"].as_array().unwrap();
    assert_eq!(cards[0]["customText"], "a  on a hill");
    assert_eq!(
        cards[1],
        json!({"id": "n", "snippetPath": rel, "x": 30, "y": 25, "width": 300, "height": 120,
               "color": PALETTE[1], "locked": false, "customText": "castle"})
    );

    // All of the custom text: the card goes.
    b.split_card(d, &id, "c", (0, 12), 1700000000001, "m".into())
        .unwrap();
    let ids: Vec<_> = b.boards[0]["cards"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].clone())
        .collect();
    assert_eq!(ids, [json!("n"), json!("m")]);
}

#[test]
fn the_default_board_is_never_removed() {
    let dir = tempfile::tempdir().unwrap();
    let mut errors = Vec::new();
    let tree = build_tree(&dir.path().join("snippets"), &mut errors);
    let mut b = Boards::load(dir.path(), &tree);
    assert!(b.remove_board("board-default").is_none());
    b.boards.push(serde_json::Map::from_iter([
        ("id".to_string(), json!("x")),
        ("name".to_string(), json!("X")),
    ]));
    assert!(b.remove_board("x").is_some());
    assert!(b.remove_board("x").is_none());
}

fn card_at(x: f64, y: f64, w: f64, h: f64) -> pw_core::board::Card {
    pw_core::board::Card {
        id: String::new(),
        snippet_path: String::new(),
        x,
        y,
        width: w,
        height: h,
        locked: false,
        color: None,
        custom_text: None,
        linked_to: None,
        link_locked: false,
    }
}

#[test]
fn free_spot_starts_top_left_and_avoids_cards() {
    use pw_core::board::free_spot;
    assert_eq!(free_spot(&[], 220.0, 120.0, 800.0), (20.0, 70.0));
    // A card in the first slot: the next one goes beside it, with a gap.
    let one = [card_at(20.0, 70.0, 220.0, 120.0)];
    let (x, y) = free_spot(&one, 220.0, 120.0, 800.0);
    assert_eq!(y, 70.0);
    assert!(x >= 20.0 + 220.0 + 12.0, "x {x}");
    // Board too narrow for a second card in the row: it goes underneath.
    let (x, y) = free_spot(&one, 220.0, 120.0, 400.0);
    assert_eq!(x, 20.0);
    assert!(y >= 70.0 + 120.0 + 12.0, "y {y}");
}

#[test]
fn take_and_restore_card_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let mut boards = Boards::load(dir.path(), &[]);
    boards.boards.clear();
    boards.boards.push(
        json!({"id": "b1", "cards": [{"id": "c1"}, {"id": "c2"}, {"id": "c3"}]})
            .as_object()
            .unwrap()
            .clone(),
    );
    let (i, card) = boards.take_card("b1", "c2").expect("card c2");
    assert_eq!(i, 1);
    assert_eq!(boards.boards[0]["cards"].as_array().unwrap().len(), 2);
    assert!(boards.restore_card("b1", i, card));
    let ids: Vec<&str> = boards.boards[0]["cards"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["c1", "c2", "c3"]);
    assert!(boards.take_card("b1", "nope").is_none());
}

#[test]
fn two_boards_of_one_name_each_keep_their_cards() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    fs::create_dir_all(d.join("snippets")).unwrap();
    fs::create_dir_all(d.join("boards")).unwrap();
    let full = json!({"id": "board-1", "name": "Same", "tags": [], "groups": [], "images": [],
        "cards": [{"id": "c", "snippetPath": "a.json", "x": 1, "y": 1}]});
    let empty = json!({"id": "board-2", "name": "Same", "tags": [], "groups": [], "images": [], "cards": []});
    fs::write(d.join("snippets/one.json"), full.to_string()).unwrap();
    fs::write(d.join("snippets/two.json"), empty.to_string()).unwrap();
    fs::write(
        d.join("boards/app-state.json"),
        json!({"boards": [full, empty]}).to_string(),
    )
    .unwrap();
    let mut errors = Vec::new();
    let tree = build_tree(&d.join("snippets"), &mut errors);
    let b = Boards::load(d, &tree);
    let cards = |id: &str| b.get(id).unwrap()["cards"].as_array().unwrap().len();
    // By name alone, the second file's (empty) cards replaced the first's.
    assert_eq!((cards("board-1"), cards("board-2")), (1, 0));
}

#[test]
fn a_copy_of_a_board_has_its_cards_under_a_new_name_and_id() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let source = serde_json::json!({
        "id": "board-1", "name": "Night", "tags": ["a"],
        "cards": [{"id": "c1", "snippetPath": "x.json", "x": 5, "color": "#fff"}, {"id": "c2", "linkedTo": "c1"}],
        "images": [{"id": "i1"}]
    });
    let copy = copy_board_file(d, source.as_object().unwrap(), "Night 2", "a, b").unwrap();
    assert_eq!(copy["name"], "Night 2");
    assert_ne!(copy["id"], "board-1");
    assert_eq!(copy["cards"], source["cards"]);
    assert_eq!(copy["tags"], serde_json::json!(["a", "b"]));
    // The pictures stay with the board that owns their files.
    assert_eq!(copy["images"], serde_json::json!([]));
    // The file holds the cards too.
    let file = d.join("snippets").join(copy["filePath"].as_str().unwrap());
    let saved: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    assert_eq!(saved["cards"], source["cards"]);
    assert!(copy_board_file(d, source.as_object().unwrap(), " ", "").is_err());
}
