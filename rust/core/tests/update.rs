use pw_core::update::{compare, is_newer, parse_latest, sha512, tag_name};
use std::cmp::Ordering;

const YML: &str = "version: 2.1.0
files:
  - url: PromptWaffle-Setup-2.1.0.exe
    sha512: abc123==
    size: 1234
path: PromptWaffle-Setup-2.1.0.exe
sha512: abc123==
releaseDate: '2026-12-03T10:00:00.000Z'
";

#[test]
fn reads_electron_builder_latest_yml() {
    let l = parse_latest(YML).unwrap();
    assert_eq!(l.version, "2.1.0");
    assert_eq!(l.file, "PromptWaffle-Setup-2.1.0.exe");
    assert_eq!(l.sha512, "abc123==");
    assert_eq!(l.size, Some(1234));
    // Older files: top-level path and sha512 only, quoted.
    let old = parse_latest("version: '1.0.0'\npath: \"Setup.exe\"\nsha512: xyz\n").unwrap();
    assert_eq!(
        (old.file.as_str(), old.sha512.as_str(), old.size),
        ("Setup.exe", "xyz", None)
    );
}

#[test]
fn refuses_latest_yml_without_parts_or_with_paths() {
    assert!(parse_latest("files: []\n").is_err());
    assert!(parse_latest("version: 1.0.0\nsha512: x\n").is_err());
    assert!(parse_latest("version: 1.0.0\npath: a.exe\n").is_err());
    for bad in [
        "../evil.exe",
        "sub/evil.exe",
        "C:evil.exe",
        "https://x/evil.exe",
    ] {
        let y = format!("version: 1.0.0\npath: {bad}\nsha512: x\n");
        assert!(parse_latest(&y).is_err(), "{bad}");
    }
}

#[test]
fn semver_order() {
    assert!(is_newer("2.0.0", "2.0.0-alpha.0"));
    assert!(is_newer("2.0.0-alpha.1", "2.0.0-alpha.0"));
    assert!(is_newer("2.0.0-beta", "2.0.0-alpha.9"));
    assert!(is_newer("2.0.0-alpha.10", "2.0.0-alpha.9"));
    assert!(is_newer("v1.10.0", "1.9.9"));
    assert!(!is_newer("1.5.1", "2.0.0-alpha.0"));
    assert!(!is_newer("2.0.0", "2.0.0"));
    assert_eq!(compare("1.0", "1.0.0"), Ordering::Equal);
}

#[test]
fn sha512_is_base64_like_latest_yml() {
    assert_eq!(
        sha512(b""),
        "z4PhNX7vuL3xVChQ1m2AB9Yg5AULVxXcg/SpIdNs6c5H0NE8XYXysP+DGNKHfuwvY7kxvUdBeoGlODJ6+SfaPg=="
    );
}

#[test]
fn tag_from_release_json() {
    assert_eq!(tag_name(r#"{"tag_name":"2.1.0","id":1}"#).unwrap(), "2.1.0");
    assert!(tag_name("{}").is_err());
    assert!(tag_name(r#"{"tag_name":"../x"}"#).is_err());
    assert!(tag_name("<html>").is_err());
}

#[test]
fn an_installer_is_kept_only_when_it_matches_the_release() {
    use pw_core::update::{save_verified, Latest};
    let dir = tempfile::tempdir().unwrap();
    let to = dir.path().join("Setup.exe");
    let part = dir.path().join("Setup.exe.part");
    let bytes = vec![7u8; 200_000];
    let latest = |sha512: String, size| Latest { version: "2.1.0".into(), file: "Setup.exe".into(), sha512, size };
    // The right bytes are saved, and progress ends at the full size.
    let mut seen = 0;
    save_verified(&bytes[..], &to, &latest(sha512(&bytes), Some(200_000)), |n| seen = n).unwrap();
    assert_eq!(std::fs::read(&to).unwrap(), bytes);
    assert_eq!(seen, 200_000);
    assert!(!part.exists());
    std::fs::remove_file(&to).unwrap();
    // Wrong bytes: refused, and nothing is left to run.
    let error = save_verified(&bytes[..], &to, &latest(sha512(b"other"), Some(200_000)), |_| {}).unwrap_err();
    assert!(error.contains("checksum"), "{error}");
    assert!(!to.exists() && !part.exists());
    // More bytes than the release states: stopped before the end.
    let mut reads = 0;
    let error = save_verified(&bytes[..], &to, &latest(sha512(&bytes), Some(1000)), |_| reads += 1).unwrap_err();
    assert!(error.contains("larger"), "{error}");
    assert_eq!(reads, 0, "nothing past the stated size is written");
    assert!(!to.exists() && !part.exists());
}
