//! Board reference images: add, remove, missing-file cleanup.

use pw_core::board::Boards;
use pw_core::images::{add_image, drop_missing, image_file, images, remove_image};
use pw_core::tree::build_tree;
use serde_json::json;
use std::fs;
use std::path::Path;

fn load(data: &Path) -> Boards {
    let mut errors = Vec::new();
    let tree = build_tree(&data.join("snippets"), &mut errors);
    Boards::load(data, &tree)
}

fn setup(images: serde_json::Value) -> (tempfile::TempDir, Boards) {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    fs::create_dir_all(d.join("boards")).unwrap();
    fs::write(
        d.join("boards/app-state.json"),
        serde_json::to_string(&json!({"boards": [
            {"id": "b1", "name": "One", "tags": [], "cards": [], "images": images}
        ]}))
        .unwrap(),
    )
    .unwrap();
    let b = load(d);
    (dir, b)
}

#[test]
fn add_copies_the_file_and_lists_it() {
    let (dir, mut b) = setup(json!([]));
    let d = dir.path();
    let src = d.join("pic.PNG");
    fs::write(&src, b"png bytes").unwrap();
    let img = add_image(&mut b, d, "b1", &src, "img-1-abc", 0).unwrap();
    assert_eq!(img["filename"], "pic.PNG");
    assert_eq!(img["path"], "snippets/boards/images/b1/img-1-abc.PNG");
    assert_eq!(img["addedAt"], "1970-01-01T00:00:00.000Z");
    let copied = d.join("snippets/boards/images/b1/img-1-abc.PNG");
    assert_eq!(fs::read(&copied).unwrap(), b"png bytes");
    assert_eq!(images(&b, "b1").len(), 1);
}

#[test]
fn add_refuses_bad_board_ids_and_copies_nothing() {
    let (dir, mut b) = setup(json!([]));
    let d = dir.path();
    let src = d.join("pic.png");
    fs::write(&src, b"x").unwrap();
    for id in ["", "../b1", "a/b", r"a\b", ".hidden"] {
        assert!(add_image(&mut b, d, id, &src, "i", 0).is_err(), "{id}");
    }
    assert!(add_image(&mut b, d, "nope", &src, "i", 0).is_err());
    assert!(!d.join("snippets/boards/images").exists());
}

#[test]
fn image_file_keeps_relative_paths_inside_data() {
    let d = Path::new("/data");
    assert_eq!(
        image_file(d, "snippets/boards/images/b/i.png"),
        Some(d.join("snippets/boards/images/b/i.png"))
    );
    assert_eq!(image_file(d, "../outside.png"), None);
    assert_eq!(image_file(d, "snippets/../../x.png"), None);
    assert_eq!(image_file(d, ""), None);
}

#[test]
fn an_absolute_image_on_a_missing_drive_is_kept() {
    let elsewhere = if cfg!(windows) { "Q:\\unplugged\\ref.png" } else { "/unplugged/ref.png" };
    let (dir, mut b) = setup(json!([
        {"id": "far", "filename": "ref.png", "path": elsewhere},
        {"id": "gone", "filename": "b.png", "path": "snippets/boards/images/b1/gone.png"}
    ]));
    assert_eq!(drop_missing(&mut b, dir.path(), "b1"), 1);
    let ids: Vec<_> = images(&b, "b1").into_iter().map(|i| i["id"].clone()).collect();
    assert_eq!(ids, [json!("far")]);
}

#[test]
fn missing_and_pathless_images_are_dropped() {
    let (dir, mut b) = setup(json!([
        {"id": "ok", "filename": "a.png", "path": "snippets/boards/images/b1/ok.png"},
        {"id": "gone", "filename": "b.png", "path": "snippets/boards/images/b1/gone.png"},
        {"id": "legacy", "filename": "c.png", "imagePath": "x.png"}
    ]));
    let d = dir.path();
    fs::create_dir_all(d.join("snippets/boards/images/b1")).unwrap();
    fs::write(d.join("snippets/boards/images/b1/ok.png"), b"x").unwrap();
    assert_eq!(drop_missing(&mut b, d, "b1"), 2);
    let ids: Vec<_> = images(&b, "b1")
        .into_iter()
        .map(|i| i["id"].clone())
        .collect();
    assert_eq!(ids, [json!("ok")]);
    assert_eq!(drop_missing(&mut b, d, "b1"), 0);
}

#[test]
fn remove_deletes_the_file_and_the_empty_folder() {
    let (dir, mut b) = setup(json!([]));
    let d = dir.path();
    let src = d.join("pic.png");
    fs::write(&src, b"x").unwrap();
    add_image(&mut b, d, "b1", &src, "i1", 0).unwrap();
    add_image(&mut b, d, "b1", &src, "i2", 0).unwrap();
    let folder = d.join("snippets/boards/images/b1");
    assert!(remove_image(&mut b, d, "b1", "i1").is_some());
    assert!(!folder.join("i1.png").exists());
    assert!(folder.exists(), "still holds i2");
    assert!(remove_image(&mut b, d, "b1", "i2").is_some());
    assert!(!folder.exists());
    assert!(remove_image(&mut b, d, "b1", "i2").is_none());
    assert!(src.exists(), "the source file is never touched");
}

#[test]
fn remove_never_deletes_a_file_outside_the_library() {
    let outside = tempfile::tempdir().unwrap();
    let victim = outside.path().join("keep.png");
    fs::write(&victim, b"x").unwrap();
    // A 1.x-style image whose path points out of the data folder.
    let (dir, mut b) = setup(json!([{ "id": "i1", "imagePath": victim.to_str().unwrap() }]));
    assert!(remove_image(&mut b, dir.path(), "b1", "i1").is_some(), "it leaves the board");
    assert!(victim.exists(), "and the file stays");
    // One inside the library is still deleted.
    let own = dir.path().join("old.png");
    fs::write(&own, b"x").unwrap();
    fs::write(
        dir.path().join("boards/app-state.json"),
        serde_json::to_string(&json!({"boards": [
            {"id": "b1", "name": "One", "tags": [], "cards": [], "images": [{ "id": "i2", "imagePath": own.to_str().unwrap() }]}
        ]}))
        .unwrap(),
    )
    .unwrap();
    let mut b = load(dir.path());
    assert!(remove_image(&mut b, dir.path(), "b1", "i2").is_some());
    assert!(!own.exists());
}

fn touch(path: &Path, ms: u64) {
    fs::write(path, b"x").unwrap();
    let t = std::time::UNIX_EPOCH + std::time::Duration::from_millis(ms);
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(t)
        .unwrap();
}

#[test]
fn newest_image_takes_the_latest_picture_only() {
    use pw_core::images::{folder_name, newest_image};
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let folder = d.to_str().unwrap();
    assert_eq!(newest_image(folder).unwrap(), None);
    touch(&d.join("old.png"), 1_000_000);
    touch(&d.join("NEW.JPG"), 3_000_000);
    touch(&d.join("newer.txt"), 9_000_000);
    fs::create_dir(d.join("folder.png")).unwrap();
    let img = newest_image(folder).unwrap().unwrap();
    assert_eq!(img.name, "NEW.JPG");
    assert_eq!(img.mtime, 3_000_000);
    assert_eq!(img.size, 1);
    assert_eq!(img.key(), "NEW.JPG-3000000");
    assert!(img.path.ends_with("/NEW.JPG") && !img.path.contains(char::from(92)));
    assert!(newest_image(&format!("{folder}/missing")).is_err());
    assert_eq!(
        folder_name(&["C:", "gen", "out"].join(&char::from(92).to_string())),
        "out"
    );
    assert_eq!(folder_name("/home/x/renders"), "renders");
}
