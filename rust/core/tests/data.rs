//! Checks against real files: the defaults bundled in the repo, plus any data
//! folder named in PW_TEST_DATA (e.g. a copy of a user's
//! %APPDATA%\promptwaffle\data\prompt-waffle). Nothing here writes outside a
//! temp folder.

use pw_core::model::{Board, Snippet};
use pw_core::paths::{add_examples, data_dir, seed_data_dir, user_data_dir};
use pw_core::tree::{build_tree, sort_children, sort_root, Entry};
use pw_core::txt::parse_snippet_text_file;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

/// Data folders to check: the repo's bundled defaults, and PW_TEST_DATA.
fn data_roots() -> Vec<PathBuf> {
    let mut roots = vec![repo_root()];
    if let Ok(extra) = std::env::var("PW_TEST_DATA") {
        roots.push(PathBuf::from(extra));
    }
    roots
}

fn json_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            json_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "json") {
            out.push(p);
        }
    }
}

fn roundtrip<T: serde::de::DeserializeOwned + serde::Serialize>(file: &Path, v: &Value) {
    let typed: T = serde_json::from_value(v.clone())
        .unwrap_or_else(|e| panic!("{}: does not parse: {e}", file.display()));
    let back = serde_json::to_value(&typed).unwrap();
    assert_eq!(&back, v, "{}: changed on round-trip", file.display());
}

#[test]
fn every_snippet_and_board_file_round_trips() {
    let mut checked = 0;
    for root in data_roots() {
        let mut files = Vec::new();
        json_files(&root.join("snippets"), &mut files);
        json_files(&root.join("boards"), &mut files);
        for file in files {
            let name = file.file_name().unwrap().to_string_lossy().into_owned();
            let v: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap())
                .unwrap_or_else(|e| panic!("{}: not JSON: {e}", file.display()));
            match name.as_str() {
                // Not snippets or boards: app settings, ported in M1.
                "app-state.json" => continue,
                "boards.json" => {
                    for b in v.as_array().expect("boards.json is an array") {
                        roundtrip::<Board>(&file, b);
                    }
                }
                _ if Board::looks_like_board(&v) => roundtrip::<Board>(&file, &v),
                _ => roundtrip::<Snippet>(&file, &v),
            }
            checked += 1;
        }
    }
    assert!(checked > 0, "no files found");
    eprintln!("round-tripped {checked} files");
}

fn names(entries: &[Entry]) -> Vec<&str> {
    entries.iter().map(Entry::name).collect()
}

#[test]
fn bundled_tree_matches_electron_order() {
    let mut errors = Vec::new();
    let mut tree = build_tree(&repo_root().join("snippets"), &mut errors);
    assert!(errors.is_empty(), "{errors:?}");
    sort_root(&mut tree, true);
    // Folders first, by name with case ignored (Electron compared code
    // units, so every capital came first).
    assert_eq!(
        names(&tree),
        [
            "Camera",
            "characters",
            "Finishing",
            "Lighting",
            "Places",
            "Style",
            "Subjects",
            "Food photo",
            "Forest landscape",
            "Night portrait",
            "Storybook fox"
        ],
        "the starter folders, then the example boards"
    );
    let Entry::Folder { children, .. } = &mut tree[0] else {
        panic!()
    };
    sort_children(children, true);
    assert_eq!(
        names(children),
        [
            "close_up_portrait",
            "low_angle",
            "macro",
            "top_down",
            "wide_shot"
        ]
    );
}

#[test]
fn every_test_data_tree_builds_without_errors() {
    for root in data_roots() {
        let mut errors = Vec::new();
        let tree = build_tree(&root.join("snippets"), &mut errors);
        assert!(errors.is_empty(), "{}: {errors:?}", root.display());
        assert!(!tree.is_empty(), "{}: empty tree", root.display());
    }
}

#[test]
fn cut_snippets_folder_sorts_first() {
    let dir = tempfile::tempdir().unwrap();
    for f in ["A folder", "Cut Snippets", "Zed"] {
        fs::create_dir(dir.path().join(f)).unwrap();
    }
    let mut errors = Vec::new();
    let mut tree = build_tree(dir.path(), &mut errors);
    assert_eq!(names(&tree)[0], "Cut Snippets", "build puts it first");
    sort_root(&mut tree, false);
    assert_eq!(
        names(&tree),
        ["Cut Snippets", "Zed", "A folder"],
        "even sorted Z to A"
    );
}

#[test]
fn images_folder_is_not_a_sidebar_item() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("characters").join("images")).unwrap();
    let tree = build_tree(dir.path(), &mut Vec::new());
    let Entry::Folder { children, .. } = &tree[0] else {
        panic!()
    };
    assert!(children.is_empty());
}

#[test]
fn a_users_own_images_folder_is_shown() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("boards").join("images")).unwrap();
    fs::create_dir_all(dir.path().join("Places").join("images")).unwrap();
    fs::create_dir_all(dir.path().join("images")).unwrap();
    fs::write(dir.path().join("Places/images/sky.json"), r#"{"text":"blue sky"}"#).unwrap();
    let tree = build_tree(dir.path(), &mut Vec::new());
    let folder = |name: &str| tree.iter().find(|e| e.name() == name).cloned().unwrap();
    let Entry::Folder { children, .. } = folder("boards") else { panic!() };
    assert!(children.is_empty(), "the app's own board pictures stay hidden");
    let Entry::Folder { children, .. } = folder("Places") else { panic!() };
    assert_eq!(children.len(), 1);
    let Entry::Folder { name, children, .. } = &children[0] else { panic!() };
    assert_eq!((name.as_str(), children.len()), ("images", 1));
    assert!(tree.iter().any(|e| e.name() == "images"), "a top-level images folder is shown");
}

#[test]
fn seeding_copies_defaults_once_and_never_overwrites() {
    let dir = tempfile::tempdir().unwrap();
    let data = data_dir(&user_data_dir(Some(dir.path())).unwrap());
    let seeded = seed_data_dir(&data, &repo_root()).unwrap();
    assert_eq!(seeded, ["snippets", "boards", "profiles", "wildcards"]);
    assert!(data.join("snippets/Places/harbour_town.json").is_file());
    assert!(data.join("snippets/characters").is_dir());

    let mine = data.join("snippets/Places/harbour_town.json");
    fs::write(&mine, r#"{"text":"edited by the user"}"#).unwrap();
    let seeded = seed_data_dir(&data, &repo_root()).unwrap();
    assert!(seeded.is_empty());
    assert_eq!(
        fs::read_to_string(&mine).unwrap(),
        r#"{"text":"edited by the user"}"#
    );
}

#[test]
fn text_snippet_header_and_body() {
    let v = parse_snippet_text_file("title: Hi\ntags: a, b ,,c\ncreated: 42\n---\nbody --- text\n");
    assert_eq!(v["text"], "body --- text");
    assert_eq!(v["tags"], serde_json::json!(["a", "b", "c"]));
    assert_eq!(v["created"], 42);
    assert_eq!(v["title"], "Hi");
    let plain = parse_snippet_text_file("  just text  ");
    assert_eq!(plain["text"], "just text");
    assert_eq!(plain["tags"], serde_json::json!([]));
}

#[test]
fn snippets_sort_by_their_text_not_their_file_name() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    // The file made first holds the text that sorts last.
    std::fs::write(
        d.join("snippet_1.json"),
        r#"{"text":"zebra stripes","tags":[]}"#,
    )
    .unwrap();
    std::fs::write(
        d.join("snippet_2.json"),
        r#"{"text":"Apple orchard","tags":[]}"#,
    )
    .unwrap();
    let mut errors = Vec::new();
    let mut tree = build_tree(d, &mut errors);
    sort_root(&mut tree, true);
    let names: Vec<&str> = tree.iter().map(Entry::name).collect();
    assert_eq!(names, ["snippet_2", "snippet_1"]);
    sort_root(&mut tree, false);
    let names: Vec<&str> = tree.iter().map(Entry::name).collect();
    assert_eq!(names, ["snippet_1", "snippet_2"]);
}

#[test]
fn examples_are_added_to_a_library_without_touching_what_is_there() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    // A library with its own snippet at a path the examples also use, and a
    // board that holds the first example board's id and name.
    let mine = data.join("snippets/Places/desert_canyon.json");
    fs::create_dir_all(mine.parent().unwrap()).unwrap();
    let bundled_same = repo_root().join("snippets/Places");
    let same = fs::read_dir(&bundled_same).unwrap().next().unwrap().unwrap().file_name();
    let kept = data.join("snippets/Places").join(&same);
    fs::write(&kept, "mine").unwrap();
    let (files, boards) = add_examples(
        &data,
        &repo_root(),
        &["board-default".to_string()],
        &["night portrait".to_string()],
        7,
    )
    .unwrap();
    assert_eq!(boards, 4);
    assert!(files > 40);
    assert_eq!(fs::read_to_string(&kept).unwrap(), "mine");
    let night: Value = serde_json::from_str(&fs::read_to_string(data.join("snippets/night_portrait.json")).unwrap()).unwrap();
    assert_eq!(night["name"], "Night portrait (example)");
    assert_ne!(night["id"], "board-default");
    assert_eq!(night["cards"].as_array().unwrap().len(), 6);
    let fox: Value = serde_json::from_str(&fs::read_to_string(data.join("snippets/storybook_fox.json")).unwrap()).unwrap();
    assert_eq!(fox["name"], "Storybook fox");
    assert!(data.join("snippets/characters/images").read_dir().unwrap().count() == 4);
    assert!(data.join("wildcards").is_dir());
    // The first-run marker folder is not part of it.
    assert!(!data.join("boards").exists());
    // Again: nothing left to add.
    assert_eq!(add_examples(&data, &repo_root(), &[], &[], 8).unwrap(), (0, 0));
}

#[test]
fn the_app_s_picture_folders_stay_hidden_in_any_case() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("Characters").join("Images")).unwrap();
    let tree = build_tree(dir.path(), &mut Vec::new());
    let Entry::Folder { children, .. } = &tree[0] else { panic!() };
    assert!(children.is_empty());
}
