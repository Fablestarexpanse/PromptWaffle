//! Search filter and app-state.json sidebar writes.

use pw_core::model::{Snippet, Tags};
use pw_core::state::{load_startup_state, save_sidebar_state, SidebarState};
use pw_core::tree::{filter_tree, Entry};
use std::fs;

fn snippet(path: &str, text: &str, tags: Option<Tags>) -> Entry {
    let mut s: Snippet = serde_json::from_str("{}").unwrap();
    s.text = Some(text.into());
    s.tags = tags;
    Entry::Snippet {
        name: path.into(),
        path: path.into(),
        snippet: s,
    }
}

fn names(entries: &[Entry]) -> Vec<String> {
    entries
        .iter()
        .flat_map(|e| match e {
            Entry::Folder { name, children, .. } => {
                let mut v = vec![format!("{name}/")];
                v.extend(names(children).into_iter().map(|c| format!("{name}/{c}")));
                v
            }
            e => vec![e.name().to_string()],
        })
        .collect()
}

#[test]
fn search_matches_tags_or_text_any_case_and_drops_empty_folders() {
    let tree = vec![
        Entry::Folder {
            name: "A".into(),
            path: "A".into(),
            children: vec![
                snippet("a1", "a red fox", None),
                snippet("a2", "plain", Some(Tags::List(vec!["Portrait".into()]))),
            ],
        },
        Entry::Folder {
            name: "B".into(),
            path: "B".into(),
            children: vec![snippet("b1", "nothing", None)],
        },
        // String tags are not searched, as in Electron.
        snippet("c", "other", Some(Tags::Text("portrait".into()))),
    ];
    assert_eq!(names(&filter_tree(&tree, "")), names(&tree));
    assert_eq!(names(&filter_tree(&tree, "portrait")), ["A/", "A/a2"]);
    // Electron never matched a capital in the term; the Rust app does.
    assert_eq!(names(&filter_tree(&tree, "RED")), ["A/", "A/a1"]);
    assert!(filter_tree(&tree, "zzz").is_empty());
}

fn state(expanded: &[&str], term: &str, field: &str, asc: bool) -> SidebarState {
    SidebarState {
        expanded_folders: expanded.iter().map(|s| s.to_string()).collect(),
        search_term: term.into(),
        sort_field: field.into(),
        sort_ascending: asc,
    }
}

#[test]
fn sidebar_save_changes_only_its_fields() {
    let dir = tempfile::tempdir().unwrap();
    let boards = dir.path().join("boards");
    fs::create_dir_all(&boards).unwrap();
    let before = r##"{
  "version": "1.0.0",
  "boards": [
    {
      "id": "board-1",
      "name": "B",
      "cards": []
    }
  ],
  "settings": {
    "sortConfig": {
      "field": "name",
      "direction": "asc"
    },
    "boardBackgroundColor": "#123456"
  },
  "uiState": {
    "expandedFolders": [],
    "currentBoardId": "board-1",
    "searchTerm": "",
    "compiledPromptExpanded": true
  },
  "tutorial": {
    "tutorialShown": true
  }
}"##;
    fs::write(boards.join("app-state.json"), before).unwrap();
    save_sidebar_state(
        dir.path(),
        &state(&["A", "A/B"], "fox", "modifiedAt", false),
    )
    .unwrap();
    let after = fs::read_to_string(boards.join("app-state.json")).unwrap();
    let expected = before
        .replace(
            "\"expandedFolders\": [],",
            "\"expandedFolders\": [\n      \"A\",\n      \"A/B\"\n    ],",
        )
        .replace("\"searchTerm\": \"\"", "\"searchTerm\": \"fox\"")
        .replace("\"field\": \"name\"", "\"field\": \"modifiedAt\"")
        .replace("\"direction\": \"asc\"", "\"direction\": \"desc\"");
    assert_eq!(after, expected);

    let s = load_startup_state(dir.path());
    assert_eq!(s.expanded_folders, ["A", "A/B"]);
    assert_eq!(s.search_term, "fox");
    assert_eq!(s.sort_field, "modifiedAt");
    assert!(!s.sort_ascending);
}

#[test]
fn sidebar_save_creates_missing_file_and_refuses_bad_shapes() {
    let dir = tempfile::tempdir().unwrap();
    save_sidebar_state(dir.path(), &state(&[], "", "name", true)).unwrap();
    let s = load_startup_state(dir.path());
    assert!(s.sort_ascending && s.search_term.is_empty() && s.expanded_folders.is_empty());

    let path = dir.path().join("boards").join("app-state.json");
    fs::write(&path, r#"{"uiState": "oops"}"#).unwrap();
    assert!(save_sidebar_state(dir.path(), &state(&[], "", "name", true)).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), r#"{"uiState": "oops"}"#);
}

#[test]
fn tutorial_flag_round_trips_and_keeps_other_fields() {
    let dir = tempfile::tempdir().unwrap();
    // No app-state.json: a first start, so the tour shows.
    assert!(!load_startup_state(dir.path()).tutorial_shown);
    pw_core::state::save_tutorial_shown(dir.path(), true).unwrap();
    assert!(load_startup_state(dir.path()).tutorial_shown);
    // The Comic view's tour has its own flag, and the first tour's flag stays.
    assert!(!load_startup_state(dir.path()).comic_tutorial_shown);
    pw_core::state::save_comic_tutorial_shown(dir.path()).unwrap();
    let both = load_startup_state(dir.path());
    assert!(both.comic_tutorial_shown && both.tutorial_shown);

    let path = dir.path().join("boards").join("app-state.json");
    fs::write(
        &path,
        r#"{"uiState": {"searchTerm": "x"}, "tutorial": {"tutorialShown": true, "currentTutorialStep": 3}, "extra": 1}"#,
    )
    .unwrap();
    pw_core::state::save_tutorial_shown(dir.path(), false).unwrap();
    let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(v["tutorial"], serde_json::json!({"tutorialShown": false, "currentTutorialStep": 0}));
    assert_eq!(v["uiState"]["searchTerm"], "x");
    assert_eq!(v["extra"], 1);
    assert!(!load_startup_state(dir.path()).tutorial_shown);
}

#[test]
fn settings_dialog_choices_are_kept_and_change_a_new_comics_first_page() {
    use pw_core::state::{load_app_settings, save_app_settings, AppSettings};
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    // Nothing saved: the page is the usual one.
    assert_eq!(load_app_settings(data), AppSettings { page_format: String::new() });
    let usual = pw_core::comic::first_layout(data);
    assert_eq!((usual.width, usual.height), (pw_core::comic::FORMATS[0].1, pw_core::comic::FORMATS[0].2));
    std::fs::create_dir_all(data.join("boards")).unwrap();
    std::fs::write(data.join("boards/app-state.json"), r#"{"settings":{"sortConfig":{"field":"name","direction":"desc"}},"tutorial":{"tutorialShown":true}}"#).unwrap();
    let chosen = AppSettings { page_format: "Square".into() };
    save_app_settings(data, &chosen).unwrap();
    assert_eq!(load_app_settings(data), chosen);
    // The rest of the file is as it was.
    let after = pw_core::state::load_startup_state(data);
    assert!(after.tutorial_shown);
    assert!(!after.sort_ascending);
    let square = pw_core::comic::first_layout(data);
    assert_eq!((square.width, square.height), (1024.0, 1024.0));
    assert_eq!(pw_core::comic::load_page(data).layout.width, 1024.0);
    // A name that is no format falls back to the usual page.
    save_app_settings(data, &AppSettings { page_format: "Poster".into() }).unwrap();
    assert_eq!(pw_core::comic::first_layout(data).width, usual.width);
}

#[test]
fn dragged_pane_widths_are_kept_and_junk_is_refused() {
    use pw_core::state::{load_layout, save_layout, load_app_settings, save_app_settings, AppSettings};
    use serde_json::{json, Map, Value};
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    assert!(load_layout(data).is_empty());
    save_app_settings(data, &AppSettings { page_format: "Square".into() }).unwrap();
    let mut widths = Map::new();
    widths.insert("pages".into(), json!(210));
    widths.insert("inspector".into(), json!(14));
    widths.insert("editSide".into(), json!("wide"));
    widths.insert("assistant".into(), json!(-5));
    widths.insert("other".into(), json!(300));
    save_layout(data, &widths).unwrap();
    let back = load_layout(data);
    assert_eq!(back.get("pages"), Some(&json!(210)));
    assert_eq!(back.get("inspector"), Some(&json!(14)));
    assert_eq!(back.len(), 2, "text, negative and unknown widths are dropped: {back:?}");
    // Leaving a key out puts that pane back to its usual width.
    save_layout(data, &Map::from_iter([("inspector".to_string(), Value::from(400))])).unwrap();
    assert_eq!(load_layout(data), Map::from_iter([("inspector".to_string(), Value::from(400))]));
    assert_eq!(load_app_settings(data).page_format, "Square");
}
