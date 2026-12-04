//! Image metadata panel: copy/paste text, the saved file, and the one-time
//! import from Electron's localStorage.

use pw_core::metadata::{empty, format_for_copy, import_once, parse_text, read_electron, Saved};
use serde_json::json;

#[test]
fn copy_lists_filled_fields_in_order() {
    let mut f = empty();
    f.insert("seed".into(), json!("42"));
    f.insert("checkpoint".into(), json!("sdxl"));
    f.insert("negativePrompt".into(), json!("blurry"));
    assert_eq!(
        format_for_copy(&f),
        "Checkpoint: sdxl\nSeed: 42\nNegative Prompt: blurry"
    );
    assert_eq!(format_for_copy(&empty()), "");
}

#[test]
fn paste_reads_labels_like_electron() {
    let p = parse_text(
        "  checkpoint:  realisticVision \r\nCFG Scal: 7\nCFGScale: 6.5\nclipskip: 2\nNegative  Prompt: a: b\nSteps:\nnoise\nSize: 512x768",
    );
    assert_eq!(p["checkpoint"], "realisticVision");
    assert_eq!(p["cfg"], "6.5", "a later line wins");
    assert_eq!(p["clipskip"], "2");
    assert_eq!(p["negativePrompt"], "a: b");
    assert_eq!(p["size"], "512x768");
    assert!(!p.contains_key("steps"), "an empty value is no match");
    assert!(parse_text("hello\nworld").is_empty());
}

#[test]
fn saved_file_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("boards")).unwrap();
    let mut s = Saved::default();
    let mut f = empty();
    f.insert("seed".into(), json!("7"));
    s.set_fields("b1", &f);
    s.set_locked("b1", true);
    s.save(dir.path()).unwrap();
    let back = Saved::load(dir.path());
    assert_eq!(back, s);
    assert_eq!(back.fields("b1")["seed"], "7");
    assert!(back.locked("b1"));
    assert_eq!(back.fields("other"), empty());
    assert!(!back.locked("other"));
}

/// A localStorage database as Chromium writes it for file:// pages.
fn electron_profile(dir: &std::path::Path, entries: &[(&str, Vec<u8>)]) {
    let db_dir = dir.join("Local Storage").join("leveldb");
    let mut db = rusty_leveldb::DB::open(&db_dir, rusty_leveldb::Options::default()).unwrap();
    for (k, v) in entries {
        let mut key = b"_file://\x00\x01".to_vec();
        key.extend_from_slice(k.as_bytes());
        db.put(&key, v).unwrap();
    }
    db.flush().unwrap();
}

fn latin1(s: &str) -> Vec<u8> {
    let mut v = vec![1];
    v.extend(s.chars().map(|c| c as u8));
    v
}

fn utf16(s: &str) -> Vec<u8> {
    let mut v = vec![0];
    for u in s.encode_utf16() {
        v.extend_from_slice(&u.to_le_bytes());
    }
    v
}

#[test]
fn import_takes_electron_values_once() {
    let user = tempfile::tempdir().unwrap();
    let data = user.path().join("data").join("prompt-waffle");
    std::fs::create_dir_all(data.join("boards")).unwrap();
    electron_profile(
        user.path(),
        &[
            (
                "promptWaffle_metadata_board_b1",
                latin1(r#"{"seed":"123","sampler":"Euler a"}"#),
            ),
            ("promptWaffle_metadata_locked_board_b1", latin1("true")),
            (
                "promptWaffle_metadata_board_b2",
                utf16(r#"{"checkpoint":"modèle ✓"}"#),
            ),
            ("promptWaffle_metadata", latin1(r#"{"seed":"global"}"#)),
            ("currentBoardId", latin1("b1")),
        ],
    );
    let read = read_electron(user.path()).unwrap();
    assert_eq!(read.boards.len(), 2);
    assert_eq!(read.fields("b1")["seed"], "123");
    assert_eq!(
        read.fields("b1")["checkpoint"],
        "",
        "missing keys filled in"
    );
    assert!(read.locked("b1"));
    assert_eq!(read.fields("b2")["checkpoint"], "modèle ✓");
    assert!(!read.locked("b2"));

    assert_eq!(import_once(&data, user.path()).unwrap(), 2);
    assert_eq!(Saved::load(&data), read);
    // Never again once the file exists.
    assert_eq!(import_once(&data, user.path()).unwrap(), 0);
}

#[test]
fn no_electron_profile_imports_nothing() {
    let user = tempfile::tempdir().unwrap();
    let data = user.path().join("data");
    std::fs::create_dir_all(data.join("boards")).unwrap();
    assert_eq!(import_once(&data, user.path()).unwrap(), 0);
    assert!(!pw_core::metadata::file(&data).exists(), "nothing written");
}

/// Reads a real Electron profile (from a temporary copy) when
/// PW_ELECTRON_USER_DATA names one: `cargo test -- --ignored real_profile`.
#[test]
#[ignore]
fn real_profile_reads() {
    let Ok(dir) = std::env::var("PW_ELECTRON_USER_DATA") else {
        return;
    };
    let s = read_electron(std::path::Path::new(&dir)).unwrap();
    for (id, b) in &s.boards {
        let filled = b["metadata"]
            .as_object()
            .map_or(0, |m| m.values().filter(|v| v != &&json!("")).count());
        println!("{id}: {filled} filled, locked {}", b["locked"]);
    }
    assert!(!s.boards.is_empty());
}
