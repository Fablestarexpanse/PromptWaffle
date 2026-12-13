//! Store writes: same files, keys, order and formatting as the Electron app.

use pw_core::store::{iso_time, merge_tags_edit, split_tags_create, to_json, Store};
use serde_json::{json, Value};
use std::fs;

fn store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path().join("data"));
    fs::create_dir_all(store.snippets_dir()).unwrap();
    (dir, store)
}

fn read(store: &Store, rel: &str) -> Value {
    serde_json::from_str(&fs::read_to_string(store.resolve(rel).unwrap()).unwrap()).unwrap()
}

fn keys(v: &Value) -> Vec<&str> {
    v.as_object().unwrap().keys().map(String::as_str).collect()
}

#[test]
fn iso_time_matches_js_to_iso_string() {
    // Reference values from node: new Date(t).toISOString()
    assert_eq!(iso_time(0), "1970-01-01T00:00:00.000Z");
    assert_eq!(iso_time(1766542505248), "2025-12-24T02:15:05.248Z");
    assert_eq!(iso_time(951782400000), "2000-02-29T00:00:00.000Z");
    assert_eq!(iso_time(4102444799999), "2099-12-31T23:59:59.999Z");
}

#[test]
fn json_text_matches_js_stringify_2_spaces() {
    let v = json!({"id": "snippet_1", "text": "a \"q\" ü\n", "tags": ["x", ""], "n": 1.5, "e": {}, "l": []});
    // Reference: node JSON.stringify(v, null, 2)
    let js = "{\n  \"id\": \"snippet_1\",\n  \"text\": \"a \\\"q\\\" ü\\n\",\n  \"tags\": [\n    \"x\",\n    \"\"\n  ],\n  \"n\": 1.5,\n  \"e\": {},\n  \"l\": []\n}";
    assert_eq!(to_json(&v), js);
}

#[test]
fn startup_creates_defaults_once() {
    let (_d, s) = store();
    let report = s.startup().unwrap();
    assert_eq!(
        report.created,
        [
            "boards/Default Board.json",
            "snippets/Start Here/default_photorealistic.json",
            "snippets/Start Here/default_cyberpunk.json",
            "snippets/Start Here/default_space.json"
        ]
    );
    let board: Value = serde_json::from_str(
        &fs::read_to_string(s.data.join("boards/Default Board.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        keys(&board),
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
    assert_eq!(
        board["cards"][2]["snippetPath"],
        "snippets/Start Here/default_space.json"
    );
    let space = read(&s, "Start Here/default_space.json");
    assert_eq!(
        keys(&space),
        [
            "id",
            "text",
            "tags",
            "title",
            "description",
            "category",
            "version",
            "created",
            "modified"
        ]
    );

    // A user edit to a default snippet survives the next start.
    fs::write(
        s.resolve("Start Here/default_space.json").unwrap(),
        r#"{"id":"default_space","text":"mine"}"#,
    )
    .unwrap();
    assert_eq!(s.startup().unwrap().created, Vec::<String>::new());
    assert_eq!(read(&s, "Start Here/default_space.json")["text"], "mine");
}

#[test]
fn a_deleted_or_renamed_starter_does_not_come_back() {
    // Electron made them again on every start; here only the first start does.
    let (_d, s) = store();
    s.startup().unwrap();
    s.delete_file("Start Here/default_cyberpunk.json").unwrap();
    assert_eq!(s.startup().unwrap().created, Vec::<String>::new());
    s.rename_folder("Start Here", "Basics").unwrap();
    assert_eq!(s.startup().unwrap().created, Vec::<String>::new());
    assert!(!s.snippets_dir().join("Start Here").exists());
}

#[test]
fn startup_migrates_top_level_txt_snippets() {
    let (_d, s) = store();
    fs::write(
        s.snippets_dir().join("old.txt"),
        "title: Old\ntags: a, b\ncreated: 5\n---\nhello",
    )
    .unwrap();
    fs::create_dir_all(s.snippets_dir().join("sub")).unwrap();
    fs::write(s.snippets_dir().join("sub/deep.txt"), "left alone").unwrap();
    let report = s.startup().unwrap();
    assert_eq!(report.migrated, ["old.txt"]);
    assert!(!s.snippets_dir().join("old.txt").exists());
    assert!(
        s.snippets_dir().join("sub/deep.txt").exists(),
        "only the top level, as Electron"
    );
    let v = read(&s, "old.json");
    assert_eq!(
        keys(&v),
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
    assert_eq!(
        (
            v["text"].as_str(),
            v["created"].as_i64(),
            v["title"].as_str()
        ),
        (Some("hello"), Some(5), Some("Old"))
    );
    assert!(v["id"].as_str().unwrap().starts_with("snippet_"));
}

#[test]
fn create_snippet_writes_electron_layout() {
    let (_d, s) = store();
    s.create_folder("", "Faces").unwrap();
    let rel = s
        .create_snippet("Faces", "  big smile, freckles  ", "face, ,happy")
        .unwrap();
    assert!(rel.starts_with("Faces/snippet_") && rel.ends_with(".json"));
    let v = read(&s, &rel);
    assert_eq!(
        keys(&v),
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
    assert_eq!(v["text"], "big smile, freckles");
    assert_eq!(
        v["tags"],
        json!(["face", "", "happy"]),
        "create keeps empty tags, as Electron"
    );
    assert_eq!(v["category"], "Faces");
    assert_eq!(
        v["id"].as_str().unwrap(),
        rel.trim_start_matches("Faces/").trim_end_matches(".json")
    );
    assert!(
        s.create_snippet("", "   ", "").is_err(),
        "empty text refused"
    );
}

#[test]
fn update_snippet_keeps_other_fields_and_order() {
    let (_d, s) = store();
    let path = s.resolve("c.json").unwrap();
    fs::write(&path, r#"{"name":"Daisy","text":"old","tags":["character"],"type":"character","characterData":{"hair":"brown"},"modified":1}"#).unwrap();
    s.update_snippet(
        "c.json",
        "new text\nTags: extra, character",
        "character, Daisy",
    )
    .unwrap();
    let v = read(&s, "c.json");
    assert_eq!(
        keys(&v),
        ["name", "text", "tags", "type", "characterData", "modified"]
    );
    assert_eq!(v["tags"], json!(["character", "Daisy", "extra"]));
    assert_eq!(v["characterData"], json!({"hair": "brown"}));
    assert!(v["modified"].as_i64().unwrap() > 1);
}

#[test]
fn duplicate_makes_a_new_file_beside_the_original() {
    let (_d, s) = store();
    let a = s.create_snippet("", "one", "t").unwrap();
    let b = s.duplicate_snippet(&a).unwrap();
    assert_ne!(a, b);
    let (va, vb) = (read(&s, &a), read(&s, &b));
    assert_eq!(
        (va["text"].clone(), va["tags"].clone()),
        (vb["text"].clone(), vb["tags"].clone())
    );
    assert_ne!(va["id"], vb["id"]);
}

#[test]
fn deletes_stay_inside_snippets() {
    let (d, s) = store();
    fs::write(d.path().join("outside.json"), "{}").unwrap();
    for bad in [
        "../outside.json",
        "..\\outside.json",
        "C:/Windows/x.json",
        "a/../../outside.json",
    ] {
        assert!(s.delete_file(bad).is_err(), "{bad}");
    }
    assert!(d.path().join("outside.json").exists());
    assert!(
        s.delete_folder("").is_err(),
        "never the snippets folder itself"
    );

    let folder = s.create_folder("", "Old").unwrap();
    s.create_snippet(&folder, "x", "").unwrap();
    s.delete_folder("Old").unwrap();
    assert!(!s.snippets_dir().join("Old").exists());
}

#[test]
fn folder_names_cannot_hide_a_path() {
    let (_d, s) = store();
    assert!(s.create_folder("", "a/b").is_err());
    assert!(s.create_folder("", "  ").is_err());
    // Rename: in place, refused onto a name that is taken.
    s.create_folder("", "Was").unwrap();
    assert_eq!(s.rename_folder("Was", " Now ").unwrap(), "Now");
    assert!(s.snippets_dir().join("Now").is_dir() && !s.snippets_dir().join("Was").exists());
    s.create_folder("", "Other").unwrap();
    assert!(s.rename_folder("Now", "Other").is_err());
    assert!(s.rename_folder("Now", "a/b").is_err());
    // A name already taken is refused, not reported as created.
    s.create_folder("", "Taken").unwrap();
    assert!(s.create_folder("", "Taken").is_err());
    assert_eq!(
        s.create_folder("snippets\\characters", "x").unwrap(),
        "snippets/characters/x"
    );
}

#[test]
fn tag_parsing() {
    assert_eq!(split_tags_create(""), Vec::<String>::new());
    assert_eq!(
        split_tags_create("Lighting, lighting , warm"),
        ["Lighting", "warm"]
    );
    assert_eq!(merge_tags_edit("", "TAG: one,two\nmore"), ["one", "two"]);
    assert_eq!(merge_tags_edit("a,,b", "no tags here"), ["a", "b"]);
    assert_eq!(
        merge_tags_edit(
            "animal, Animal",
            "x
Tags: ANIMAL, fur"
        ),
        ["animal", "fur"]
    );
}

#[test]
fn a_second_copy_cannot_lock_the_same_library() {
    let d = tempfile::tempdir().unwrap();
    let data = d.path().join("data");
    let first = Store::new(&data).lock().unwrap();
    assert!(first.is_some(), "the first copy gets the lock");
    assert!(Store::new(&data).lock().unwrap().is_none(), "a second copy is refused");
    // Another library is not affected.
    assert!(Store::new(d.path().join("other")).lock().unwrap().is_some());
    drop(first);
    assert!(Store::new(&data).lock().unwrap().is_some(), "free again once the first copy ends");
}

#[test]
fn write_file_replaces_whole_and_leaves_no_temp_file() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("deep/images/a.png");
    Store::write_file(&path, b"first").unwrap();
    Store::write_file(&path, b"second").unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"second");
    assert!(!d.path().join("deep/images/a.png.tmp").exists());
}

#[test]
fn folder_names_windows_would_change_are_refused() {
    let (_d, s) = store();
    for bad in ["Lighting.", "Lighting. ", "CON", "nul", "Com1", "lpt9.notes", "a?b", "x*", "a:b", "<tag>"] {
        assert!(s.create_folder("", bad).is_err(), "{bad} was accepted");
    }
    for good in ["Lighting", "Console", "COM0", "v1.2", "Lights, warm"] {
        s.create_folder("", good).unwrap_or_else(|e| panic!("{good}: {e}"));
    }
    assert!(s.rename_folder("Lighting", "Lighting.").is_err());
    assert!(s.rename_folder("Lighting", "aux").is_err());
    assert_eq!(s.rename_folder("Lighting", "Lamps").unwrap(), "Lamps");
}

#[test]
fn startup_txt_conversion_skips_clashes_and_unreadable_files() {
    let (_d, s) = store();
    let dir = s.snippets_dir();
    fs::write(dir.join("kept.txt"), "old text").unwrap();
    fs::write(dir.join("kept.json"), r#"{"text":"newer"}"#).unwrap();
    fs::write(dir.join("broken.txt"), [0xff, 0xfe, 0x00, 0xc3]).unwrap();
    fs::write(dir.join("fine.txt"), "hello").unwrap();
    let report = s.startup().unwrap();
    assert_eq!(report.migrated, ["fine.txt"]);
    assert_eq!(report.skipped.len(), 2, "{:?}", report.skipped);
    assert_eq!(fs::read_to_string(dir.join("kept.json")).unwrap(), r#"{"text":"newer"}"#);
    assert!(dir.join("kept.txt").exists() && dir.join("broken.txt").exists());
    assert!(dir.join("fine.json").exists());
}

#[test]
fn a_held_data_folder_refuses_writes_except_the_restore_s_own() {
    let (_dir, store) = store();
    let file = store.data.join("boards").join("boards.json");
    pw_core::store::hold_writes(&store.data);
    assert!(Store::write_file(&file, b"[]").is_err(), "a save from the old library is refused");
    assert!(!file.exists());
    let (r, wrote) = pw_core::store::while_held(|| Store::write_file(&file, b"[1]"));
    r.unwrap();
    assert_eq!(wrote, 1);
    assert_eq!(fs::read_to_string(&file).unwrap(), "[1]");
    assert!(Store::write_file(&file, b"[]").is_err(), "the restore's pass ends with it");
    pw_core::store::release_writes(&store.data);
    Store::write_file(&file, b"[]").unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "[]");
    let tmp_left = fs::read_dir(file.parent().unwrap()).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().ends_with(".tmp"));
    assert!(!tmp_left);
}
