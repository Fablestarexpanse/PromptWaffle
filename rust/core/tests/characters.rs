//! Characters: load both file shapes, the prompt, the saved snippet.

use pw_core::characters::{self, Character, Form};
use std::fs;

fn form(values: &[&str]) -> Form {
    let mut f: Form = Default::default();
    for (slot, v) in f.iter_mut().zip(values) {
        *slot = (*v).into();
    }
    f
}

#[test]
fn loads_new_and_old_files() {
    let dir = tempfile::tempdir().unwrap();
    let c = dir.path().join("snippets").join("characters");
    fs::create_dir_all(&c).unwrap();
    fs::write(
        c.join("a.json"),
        r#"{"name":"A","type":"character","characterData":{"id":"1","name":"A","gender":"f","filePath":"old"}}"#,
    )
    .unwrap();
    fs::write(c.join("b.json"), r#"{"id":"2","name":"B","style":"noir"}"#).unwrap();
    fs::write(c.join("broken.json"), "{").unwrap();
    fs::write(c.join("notes.txt"), "x").unwrap();
    let list = characters::load(dir.path());
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].get("filePath"), "snippets/characters/a.json");
    let keys: Vec<_> = list[0].data.keys().cloned().collect();
    assert_eq!(
        keys,
        ["id", "name", "gender", "filePath"],
        "filePath keeps its place"
    );
    assert_eq!(list[0].description(), "f");
    assert_eq!(list[1].description(), "noir");
    assert_eq!(characters::new_character().description(), "No details set");
}

#[test]
fn loading_makes_the_folder() {
    let dir = tempfile::tempdir().unwrap();
    assert!(characters::load(dir.path()).is_empty());
    assert!(dir.path().join("snippets").join("characters").is_dir());
}

#[test]
fn prompt_skips_the_name_and_splits_tags() {
    let f = form(&[
        "Zed", "male", "", "red hair", "", "", "", "calm", "", " a, ,b ",
    ]);
    assert_eq!(characters::prompt(&f), "male, red hair, calm, a, b");
    assert_eq!(characters::prompt(&form(&["Only a name"])), "");
}

#[test]
fn save_refusals() {
    let saved = Character {
        data: serde_json::from_str(
            r#"{"id":"1","name":"Ann","filePath":"snippets/characters/x.json"}"#,
        )
        .unwrap(),
    };
    assert_eq!(
        characters::check_save(&form(&["  "]), "9", std::slice::from_ref(&saved)),
        Err("Please enter a character name before adding the character".into())
    );
    assert!(
        characters::check_save(&form(&[" Ann "]), "9", std::slice::from_ref(&saved))
            .unwrap_err()
            .starts_with("Character \"Ann\" already exists!")
    );
    assert_eq!(
        characters::check_save(&form(&["Ann"]), "1", &[saved]),
        Ok(()),
        "the same character may keep its name"
    );
}

#[test]
fn save_writes_the_snippet() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = characters::new_character();
    let id = c.id().to_string();
    let f = form(&[
        " Zoë! Q-1 ",
        "female",
        "",
        "",
        "",
        "",
        "",
        "",
        "none",
        "hero, x",
    ]);
    let rel = characters::save(dir.path(), &mut c, &f).unwrap();
    assert_eq!(rel, format!("characters/Zo Q-1_{id}.json"));
    let v: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(dir.path().join("snippets").join(&rel)).unwrap())
            .unwrap();
    let keys: Vec<_> = v.as_object().unwrap().keys().cloned().collect();
    assert_eq!(
        keys,
        [
            "name",
            "text",
            "tags",
            "type",
            "created",
            "modified",
            "characterData"
        ]
    );
    assert_eq!(v["name"], " Zoë! Q-1 ");
    assert_eq!(v["text"], "female, none, hero, x");
    assert_eq!(
        v["tags"],
        serde_json::json!(["character", "Zoë! Q-1", "hero", "x"])
    );
    let keys: Vec<_> = v["characterData"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    assert_eq!(
        keys,
        [
            "id",
            "name",
            "gender",
            "age",
            "hair",
            "eyes",
            "clothing",
            "style",
            "personality",
            "tags",
            "created",
            "modified",
            "genitals",
            "filePath"
        ]
    );
    // Saved again: same file.
    let again = characters::save(dir.path(), &mut c, &form(&["Other"])).unwrap();
    assert_eq!(again, rel);
    assert_eq!(characters::load(dir.path()).len(), 1);
}
