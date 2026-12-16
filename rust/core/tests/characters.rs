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
    // The file it could not read is reported, for the builder to show.
    let mut skipped = Vec::new();
    characters::load_reporting(dir.path(), &mut skipped);
    assert_eq!(skipped.len(), 1);
    assert!(skipped[0].starts_with("broken.json: "), "{skipped:?}");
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
    // The personality ("calm") is not something to draw.
    assert_eq!(characters::prompt(&f), "male, red hair, a, b");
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
    let rel = characters::save(dir.path(), &mut c, &f, &[None, None]).unwrap();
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
    assert_eq!(v["text"], "female, hero, x");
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
            "ears",
            "tail",
            "body",
            "filePath"
        ]
    );
    // Saved again: same file.
    let again = characters::save(dir.path(), &mut c, &form(&["Other"]), &[None, None]).unwrap();
    assert_eq!(again, rel);
    assert_eq!(characters::load(dir.path()).len(), 1);
}

#[test]
fn duplicate_names() {
    use characters::duplicate_name as d;
    assert_eq!(d("Ann", &[]), "Ann_01");
    assert_eq!(d("Ann", &["Ann_01"]), "Ann_02");
    assert_eq!(d("Ann_07", &[]), "Ann_08");
    assert_eq!(d("a_1_2", &[]), "a_1_03");
    assert_eq!(d("_5", &[]), "_5_01", "the base needs one character");
    assert_eq!(d("x_", &[]), "x__01");
    assert_eq!(d("", &["_01"]), "_02");
}

#[test]
fn images_saved_duplicated_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = characters::new_character();
    let id = c.id().to_string();
    let picked = characters::Picked {
        bytes: vec![0, 159, 255, 1],
        name: "face.PNG".into(),
    };
    characters::save(
        dir.path(),
        &mut c,
        &form(&["Ann", "f"]),
        &[None, Some(picked)],
    )
    .unwrap();
    let rel = format!("snippets/characters/images/{id}_2.PNG");
    assert_eq!(c.get("imagePath2"), rel);
    assert_eq!(c.get("imagePath1"), "");
    let keys: Vec<_> = c.data.keys().cloned().collect();
    assert_eq!(keys.last().unwrap(), "imagePath2", "after filePath");

    let copy = characters::duplicate(dir.path(), &c, &["Ann"]).unwrap();
    assert_eq!(copy.get("name"), "Ann_01");
    assert_eq!(copy.get("gender"), "f");
    assert_ne!(copy.id(), id);
    assert!(copy
        .get("filePath")
        .starts_with("snippets/characters/Ann_copy_"));
    assert_eq!(copy.data["imagePath1"], serde_json::Value::Null);
    let copied = copy.get("imagePath2").to_string();
    assert_eq!(
        copied,
        format!("snippets/characters/images/{}_2.PNG", copy.id())
    );
    assert_eq!(
        fs::read(dir.path().join(&copied)).unwrap(),
        [0, 159, 255, 1],
        "bytes, not text"
    );
    let loaded = characters::load(dir.path());
    assert_eq!(loaded.len(), 2);
    let v: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(dir.path().join(copy.get("filePath"))).unwrap())
            .unwrap();
    assert_eq!(v["name"], "Ann_01");
    assert_eq!(v["tags"], serde_json::json!(["character", "Ann_01"]));

    assert!(characters::delete_image(dir.path(), &rel));
    assert!(!characters::delete_image(dir.path(), &rel), "already gone");
    assert!(!characters::delete_image(dir.path(), "../outside.png"));
    characters::delete(dir.path(), &copy).unwrap();
    assert_eq!(characters::load(dir.path()).len(), 1);
    assert!(dir.path().join(&copied).exists(), "images stay");
}

#[test]
fn moving_a_character_keeps_its_identity_and_distinct_images() {
    let directory = tempfile::tempdir().unwrap();
    let library = directory.path();
    let mut character = characters::new_character();
    let form = form(&["Lan"]);
    let images = [
        Some(characters::Picked { bytes: vec![1, 2], name: "avatar.png".into() }),
        Some(characters::Picked { bytes: vec![3, 4, 5], name: "reference.png".into() }),
    ];
    let path = characters::save(library, &mut character, &form, &images).unwrap();
    let mut saved = characters::load(library).remove(0);
    assert_eq!(saved.project_id(), "");
    let display = saved.display_image_path().to_owned();
    let sheet = saved.reference_sheet_path().to_owned();
    saved.set_project_id("0123456789abcdef");
    assert_eq!(characters::save(library, &mut saved, &form, &[None, None]).unwrap(), path);
    let mut moved = characters::load(library).remove(0);
    assert_eq!(moved.id(), character.id());
    assert_eq!(moved.project_id(), "0123456789abcdef");
    assert_eq!(moved.display_image_path(), display);
    assert_eq!(moved.reference_sheet_path(), sheet);
    assert_eq!(fs::read(moved.reference_sheet_file(library).unwrap()).unwrap(), [3, 4, 5]);
    moved.set_project_id("");
    characters::save(library, &mut moved, &form, &[None, None]).unwrap();
    assert_eq!(characters::load(library)[0].project_id(), "");
}

#[test]
fn attaching_a_render_replaces_only_the_chosen_character_slot() {
    let directory = tempfile::tempdir().unwrap();
    let library = directory.path();
    let mut character = characters::new_character();
    character.set_project_id("0123456789abcdef");
    let render = |bytes: Vec<u8>| characters::Picked { bytes, name: "render.png".into() };
    characters::save(library, &mut character, &form(&["Vexa"]), &[Some(render(vec![1])), None]).unwrap();
    let avatar = character.display_image_path().to_owned();
    let sheet = characters::assign_image(library, &character, characters::ImageRole::Reference(2), &render(vec![2])).unwrap();
    let updated = characters::assign_image(library, &sheet, characters::ImageRole::Display, &render(vec![3])).unwrap();
    assert_eq!(updated.id(), character.id());
    assert_eq!(updated.project_id(), character.project_id());
    assert_eq!(updated.reference_sheet_path(), sheet.reference_sheet_path());
    assert_ne!(updated.display_image_path(), avatar);
    assert_eq!(fs::read(library.join(updated.display_image_path())).unwrap(), [3]);
    assert_eq!(fs::read(updated.reference_sheet_file(library).unwrap()).unwrap(), [2]);
    assert_eq!(characters::load(library)[0].display_image_path(), updated.display_image_path());
    assert!(characters::assign_image(library, &updated, characters::ImageRole::Display, &render(vec![])).is_err());
}

#[test]
fn markdown_export() {
    let md = characters::markdown(
        &form(&["", "f", "", "", "", "", "", "", "", "a, b"]),
        "2026-12-03",
    );
    assert_eq!(
        md,
        "# Unnamed Character\n\n*Generated on 2026-12-03*\n\n## Character Prompt\n\n```\nf, a, b\n```\n\n## Character Details\n\n- **Gender:** f\n- **Tags:** a, b\n\n---\n\n*Exported from PromptWaffel Character Builder*\n"
    );
}

#[test]
fn up_to_four_named_reference_pictures() {
    let dir = tempfile::tempdir().unwrap();
    let library = dir.path();
    let mut c = characters::new_character();
    let pic = |b: u8| Some(characters::Picked { bytes: vec![b], name: "x.png".into() });
    characters::save(library, &mut c, &form(&["Ann"]), &[None, pic(1), None, pic(3), None]).unwrap();
    c.data.insert("imageName4".into(), serde_json::json!("Winter coat"));
    let refs = c.references();
    assert_eq!(refs.iter().map(|r| (r.slot, r.name.as_str())).collect::<Vec<_>>(), [(2, "Reference picture 1"), (4, "Winter coat")]);
    assert_eq!(c.reference_sheet_file(library), c.reference_file(library, 2));
    // A fifth picture goes to the last free slot; the first reference is
    // what a use that names none takes.
    let given = characters::assign_image(library, &c, characters::ImageRole::Reference(5), &characters::Picked { bytes: vec![5], name: "y.png".into() }).unwrap();
    assert_eq!(given.references().len(), 3);
    assert_eq!(given.reference_name(4), "Winter coat");
    let copy = characters::duplicate(library, &given, &["Ann"]).unwrap();
    assert_eq!(copy.references().iter().map(|r| r.slot).collect::<Vec<_>>(), [2, 4, 5]);
    assert!(copy.reference_file(library, 5).is_some());
}

#[test]
fn ears_and_tail_follow_the_eyes_in_the_prompt() {
    let mut f = form(&["Mia", "female", "", "", "green eyes"]);
    f[10] = "cat ears".into();
    f[11] = "long striped tail".into();
    f[5] = "hoodie".into();
    assert_eq!(characters::prompt(&f), "female, green eyes, cat ears, long striped tail, hoodie");
    // "none" and "human" say there is nothing to draw.
    f[10] = "human".into();
    f[11] = "None".into();
    f[12] = "dark brown skin, tall".into();
    assert_eq!(characters::prompt(&f), "female, dark brown skin, tall, green eyes, hoodie");
}

#[test]
fn a_character_moved_into_a_folder_is_still_read() {
    let dir = tempfile::tempdir().unwrap();
    let library = dir.path();
    let mut c = characters::new_character();
    characters::save(library, &mut c, &form(&["Ann"]), &[]).unwrap();
    let chars = library.join("snippets/characters");
    let from = library.join(c.get("filePath"));
    fs::create_dir_all(chars.join("Ann")).unwrap();
    fs::rename(&from, chars.join("Ann/ann.json")).unwrap();
    // A plain snippet beside it, and a picture folder, are not characters.
    fs::write(chars.join("Ann/note.json"), r#"{"text":"hello","tags":[]}"#).unwrap();
    fs::create_dir_all(chars.join("images/x")).unwrap();
    fs::write(chars.join("images/x/y.json"), r#"{"type":"character","characterData":{"name":"Img"}}"#).unwrap();
    let all = characters::load(library);
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!(all[0].get("name"), "Ann");
    assert_eq!(all[0].get("filePath"), "snippets/characters/Ann/ann.json");
    // Saving it again keeps it in its folder.
    let mut again = all[0].clone();
    characters::save(library, &mut again, &form(&["Ann", "f"]), &[]).unwrap();
    assert!(!from.exists());
    assert_eq!(characters::load(library)[0].get("gender"), "f");
}

#[test]
fn at_names_are_read_and_spoken_as_names() {
    let mut dex = characters::new_character();
    dex.data.insert("name".into(), serde_json::json!("Dex Okafor"));
    let mut mira = characters::new_character();
    mira.data.insert("name".into(), serde_json::json!("Mira Hale"));
    mira.data.insert("handle".into(), serde_json::json!("@Captain"));
    let people = [dex, mira];
    assert_eq!(characters::handle(&people[0]), "dex");
    assert_eq!(characters::handle(&people[1]), "captain");
    // An e-mail address is not an @ name; "@dex's" is @dex.
    assert_eq!(characters::mentions("@dex's hand, mail a@b.com, @Captain."), vec!["dex", "captain"]);
    let (known, unknown) = characters::mentioned("@dex and @nobody", &people);
    assert_eq!(known.len(), 1);
    assert_eq!(unknown, vec!["nobody"]);
    assert_eq!(characters::spoken("@dex's hand; @captain waits; @nobody", &people), "Dex Okafor's hand; Mira Hale waits; nobody");
    // Two characters cannot share one @ name.
    let mut saved = people.clone();
    saved[0].data.insert("filePath".into(), serde_json::json!("snippets/characters/dex.json"));
    let mut f = form(&["Dex Brown"]);
    assert!(characters::check_save(&f, "other", &saved).unwrap_err().contains("@dex"));
    f[13] = "dexb".into();
    assert!(characters::check_save(&f, "other", &saved).is_ok());
}
