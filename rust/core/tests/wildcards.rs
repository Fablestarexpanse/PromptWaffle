//! Wildcard Studio: lists, profiles and the assembled prompt.

use pw_core::wildcards::{
    assemble, clean_prompt, display_name, load_categories, load_profiles, parse_items,
    parse_text_profile, Profile,
};
use std::collections::HashMap;

#[test]
fn items_are_lines_without_comments_or_bullets() {
    assert_eq!(
        parse_items("  red \r\n# a comment\n\n- blue\n*   green\n-\nnot-a-bullet\n"),
        ["red", "blue", "green", "", "not-a-bullet"]
    );
    assert_eq!(display_name("hair_color"), "Hair Color");
    assert_eq!(display_name("Art Style"), "Art Style");
    assert_eq!(display_name("a__b"), "A  B");
}

#[test]
fn categories_come_from_folders() {
    let dir = tempfile::tempdir().unwrap();
    let w = dir.path().join("wildcards");
    std::fs::create_dir_all(w.join("scene")).unwrap();
    std::fs::create_dir_all(w.join("empty_one")).unwrap();
    std::fs::write(w.join("scene").join("time_of_day.txt"), "dawn\ndusk").unwrap();
    std::fs::write(w.join("scene").join("blank.txt"), "# nothing\n\n").unwrap();
    std::fs::write(w.join("scene").join("notes.md"), "ignored").unwrap();
    std::fs::write(w.join("loose.txt"), "not in a category").unwrap();
    let cats = load_categories(dir.path()).unwrap();
    let ids: Vec<_> = cats.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, ["empty_one", "scene"]);
    assert_eq!(cats[0].name, "Empty One");
    assert!(cats[0].wildcards.is_empty(), "kept with no lists");
    assert_eq!(
        cats[1].wildcards.len(),
        1,
        "empty and non-.txt files skipped"
    );
    let wc = &cats[1].wildcards[0];
    assert_eq!(
        (wc.id.as_str(), wc.name.as_str()),
        ("time_of_day", "Time Of Day")
    );
    assert_eq!(wc.items, ["dawn", "dusk"]);
    assert_eq!(cats[1].description(), "Wildcards from scene folder");
}

#[test]
fn defaults_only_when_the_folder_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    let cats = load_categories(dir.path()).unwrap();
    assert_eq!(cats.len(), 4);
    let age = dir
        .path()
        .join("wildcards")
        .join("character")
        .join("age.txt");
    assert_eq!(
        std::fs::read_to_string(&age).unwrap(),
        "young\nadult\nelderly"
    );
    // The user's edits survive the next load (Electron overwrites them).
    std::fs::write(&age, "ancient").unwrap();
    load_categories(dir.path()).unwrap();
    assert_eq!(std::fs::read_to_string(&age).unwrap(), "ancient");
}

#[test]
fn profiles_from_json_and_text() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("profiles");
    std::fs::create_dir_all(&p).unwrap();
    std::fs::write(
        p.join("a.json"),
        r#"{"id":"a","name":"Anime","description":"Cel look","positive":["anime","cel shading"],"negative":["photo"]}"#,
    )
    .unwrap();
    std::fs::write(
        p.join("b.txt"),
        "Moody\nDark scenes\nPositive: dark, rain ,\nnegative: sun",
    )
    .unwrap();
    std::fs::write(p.join("c.txt"), "Too\nshort").unwrap();
    std::fs::write(p.join("d.json"), "{ broken").unwrap();
    std::fs::write(p.join("README.md"), "docs").unwrap();
    let ps = load_profiles(dir.path());
    assert_eq!(ps.len(), 2);
    assert_eq!(ps[0].label(), "Anime - Cel look");
    assert_eq!(ps[1].id, "b");
    assert_eq!(ps[1].positive, ["dark", "rain"]);
    assert_eq!(ps[1].negative, ["sun"]);
    assert!(parse_text_profile("x\ny", "x.txt").is_none());
    // The two it skipped are named, for the studio to show; README is not a profile file.
    let mut skipped = Vec::new();
    pw_core::wildcards::load_profiles_reporting(dir.path(), &mut skipped);
    skipped.sort();
    assert_eq!(skipped, ["c.txt", "d.json"]);
}

#[test]
fn prompt_assembly_follows_sections() {
    let profile = Profile {
        id: "p".into(),
        name: "P".into(),
        description: "d".into(),
        positive: vec!["high quality".into(), "Detailed".into()],
        negative: vec!["blurry".into(), "Blurry".into()],
    };
    let sel = vec![
        ("character_age".to_string(), "adult".to_string()),
        ("scene_setting".to_string(), "urban".to_string()),
        ("art_style_quality".to_string(), "detailed".to_string()),
        ("scene_lighting".to_string(), "night".to_string()),
    ];
    let mut sections = HashMap::new();
    sections.insert("art_style_quality".to_string(), "top".to_string());
    sections.insert("scene_lighting".to_string(), "bottom".to_string());
    let a = assemble(Some(&profile), &sel, &sections);
    assert_eq!(a.top, "high quality, Detailed, detailed");
    assert_eq!(a.middle, "adult, urban");
    assert_eq!(a.bottom, "night");
    assert_eq!(a.positive, "high quality, Detailed, adult, urban, night");
    assert_eq!(a.negative, "blurry");

    let none = assemble(None, &[], &HashMap::new());
    assert_eq!(none, Default::default());
    assert_eq!(clean_prompt(" a, ,b,A , c"), "a, b, c");
}

#[test]
fn file_names_follow_the_js_regexes() {
    use pw_core::wildcards::file_safe;
    assert_eq!(file_safe("My Save! v2", false), "My_Save__v2");
    assert_eq!(file_safe("My Save! v2", true), "my_save__v2");
    assert_eq!(file_safe("é😀x", true), "___x", "one _ per UTF-16 unit");
}

#[test]
fn create_profile_writes_and_reloads() {
    use pw_core::wildcards::{check_profile, create_profile};
    assert_eq!(check_profile("  ", "a"), Err("Profile name is required"));
    assert_eq!(
        check_profile("n", " "),
        Err("Positive prompts are required")
    );
    let dir = tempfile::tempdir().unwrap();
    let p = create_profile(dir.path(), " Film Look! ", "", " grain, , warm ").unwrap();
    assert_eq!(p.description, "Custom profile");
    assert_eq!(p.positive, ["grain", "warm"]);
    let file = dir.path().join("profiles").join("film_look_.json");
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    assert_eq!(v["name"], "Film Look!");
    assert_eq!(v["negative"], serde_json::json!([]));
    assert!(v["id"].as_str().unwrap().starts_with("profile_"));
    assert_eq!(load_profiles(dir.path()), [p]);
}

#[test]
fn profile_form_from_snippet_text() {
    use pw_core::wildcards::profile_from_snippet;
    let (n, d, p) = profile_from_snippet("  one\ttwo   three four ");
    assert_eq!(n, "one two three");
    assert_eq!(d, "Profile created from snippet:   one\ttwo   three four ");
    assert_eq!(p, "one\ttwo   three four");
    let long = "averyveryverylongwordindeed second third ".repeat(4);
    let (n, d, _) = profile_from_snippet(&long);
    assert_eq!(n.chars().count(), 30);
    assert!(d.ends_with("..."));
    assert_eq!(d.len(), "Profile created from snippet: ".len() + 100 + 3);
}

#[test]
fn studio_snippet_file() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("snippets").join("A").join("B")).unwrap();
    let store = pw_core::store::Store::new(dir.path());
    let rel = store
        .save_studio_snippet(r"A\B", "Hi there", "calm, standing", "x, y,")
        .unwrap();
    assert!(
        rel.starts_with("A/B/Hi_there_") && rel.ends_with(".json"),
        "{rel}"
    );
    let v: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(dir.path().join("snippets").join(&rel)).unwrap(),
    )
    .unwrap();
    let keys: Vec<_> = v.as_object().unwrap().keys().cloned().collect();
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
    assert_eq!(v["tags"], serde_json::json!(["x", "y", ""]));
    assert_eq!(v["category"], r"A\B");
    assert_eq!(v["text"], "calm, standing");
}

#[test]
fn create_profile_never_writes_over_another() {
    use pw_core::wildcards::create_profile;
    let dir = tempfile::tempdir().unwrap();
    let profiles = dir.path().join("profiles");
    std::fs::create_dir_all(&profiles).unwrap();
    let bundled = r#"{"id":"portrait","name":"Portrait","description":"d","positive":["a"],"negative":[]}"#;
    std::fs::write(profiles.join("portrait.json"), bundled).unwrap();
    // The same name in another case is refused; the bundled file is untouched.
    let e = create_profile(dir.path(), "PORTRAIT", "", "x").unwrap_err();
    assert!(e.to_string().contains("already exists"), "{e}");
    assert_eq!(std::fs::read_to_string(profiles.join("portrait.json")).unwrap(), bundled);
    // A different name is fine; one that gives a taken file name gets _2.
    create_profile(dir.path(), "Portrait!", "", "x").unwrap();
    assert!(profiles.join("portrait_.json").exists());
    create_profile(dir.path(), "Film look", "", "x").unwrap();
    create_profile(dir.path(), "film_look", "", "y").unwrap();
    assert!(profiles.join("film_look.json").exists() && profiles.join("film_look_2.json").exists());
    // Names with no a-z or 0-9 do not all land in one file.
    create_profile(dir.path(), "Портрет", "", "x").unwrap();
    create_profile(dir.path(), "風景", "", "x").unwrap();
    assert!(profiles.join("profile.json").exists() && profiles.join("profile_2.json").exists());
    assert_eq!(pw_core::wildcards::load_profiles(dir.path()).len(), 6);
}
