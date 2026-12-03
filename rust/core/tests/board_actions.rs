//! M2c board actions: card size and colour on add, board files, exports.

use pw_core::board::{
    create_board_file, export_file_name, export_markdown, optimal_card_size, plain_prompt, Boards,
    PALETTE,
};
use pw_core::tree::build_tree;
use serde_json::{json, Value};
use std::fs;

#[test]
fn card_size_matches_electron() {
    // From Electron's own calculateOptimalCardSize.
    for (text, size) in [
        (String::new(), (220, 140)),
        ("short".into(), (569, 140)),
        ("a".repeat(200), (800, 140)),
        ("x\n".repeat(40), (569, 600)),
        (format!("line one\n{}\nthree", "b".repeat(90)), (729, 140)),
        ("é😀".repeat(30), (729, 140)),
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
               "width": 569, "height": 140, "locked": false, "color": PALETTE[1]})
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
