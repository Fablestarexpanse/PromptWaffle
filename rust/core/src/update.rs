//! Self-update over electron-updater's GitHub feed, so Electron 1.x and the
//! Rust app read the same release files: `<repo>/releases/latest` (JSON,
//! `tag_name`) names the release, `<repo>/releases/download/<tag>/latest.yml`
//! names the NSIS installer and its sha512, and the installer runs with
//! `--updated` once the app quits.

use base64::Engine;
use sha2::{Digest, Sha512};
use std::cmp::Ordering;

/// The repository releases are read from.
pub const REPO: &str = "https://github.com/Fablestarexpanse/PromptWaffle";

/// What latest.yml offers.
#[derive(Debug, Clone, PartialEq)]
pub struct Latest {
    pub version: String,
    /// The installer's file name, relative to the release's download folder.
    pub file: String,
    /// base64 sha512 of the installer.
    pub sha512: String,
    pub size: Option<u64>,
}

/// `<repo>/releases/download/<tag>/<name>`.
pub fn download_url(repo: &str, tag: &str, name: &str) -> String {
    format!(
        "{}/releases/download/{tag}/{name}",
        repo.trim_end_matches('/')
    )
}

/// `<repo>/releases/latest` (asked for as JSON).
pub fn latest_url(repo: &str) -> String {
    format!("{}/releases/latest", repo.trim_end_matches('/'))
}

fn unquote(v: &str) -> String {
    let v = v.trim();
    let quoted = v.len() >= 2
        && (v.starts_with('\'') && v.ends_with('\'') || v.starts_with('"') && v.ends_with('"'));
    if quoted {
        v[1..v.len() - 1].to_string()
    } else {
        v.to_string()
    }
}

/// Read electron-builder's latest.yml (`version`, `files: - url / sha512 /
/// size`, and the older top-level `path` / `sha512`). The first file wins,
/// as electron-updater picks it for NSIS.
pub fn parse_latest(yml: &str) -> Result<Latest, String> {
    let (mut version, mut path, mut sha, mut size) = (None, None, None, None);
    let (mut url, mut file_sha, mut file_size) = (None, None, None);
    let mut files = 0;
    for line in yml.lines() {
        let indented = line.starts_with(' ');
        let t = line.trim();
        let t = match t.strip_prefix("- ") {
            Some(rest) => {
                files += 1;
                rest
            }
            None => t,
        };
        let Some((key, value)) = t.split_once(':') else {
            continue;
        };
        let value = unquote(value);
        match (indented, key.trim()) {
            (false, "version") => version = Some(value),
            (false, "path") => path = Some(value),
            (false, "sha512") => sha = Some(value),
            (false, "size") => size = value.parse().ok(),
            (true, "url") if files == 1 => url = Some(value),
            (true, "sha512") if files == 1 => file_sha = Some(value),
            (true, "size") if files == 1 => file_size = value.parse().ok(),
            _ => {}
        }
    }
    let version = version
        .filter(|v| !v.is_empty())
        .ok_or("latest.yml has no version")?;
    let file = url
        .or(path)
        .filter(|f| !f.is_empty())
        .ok_or("latest.yml names no installer")?;
    let sha512 = file_sha
        .or(sha)
        .filter(|s| !s.is_empty())
        .ok_or("latest.yml has no sha512")?;
    // A file name only: the installer must come from the release itself.
    if file.contains(['/', '\\']) || file.contains("..") || file.contains(':') {
        return Err(format!(
            "latest.yml names an installer outside the release: {file}"
        ));
    }
    Ok(Latest {
        version,
        file,
        sha512,
        size: file_size.or(size),
    })
}

/// Semver order: numeric core, then a pre-release sorts before its release,
/// pre-release fields numerically or as text (a leading "v" is ignored).
pub fn compare(a: &str, b: &str) -> Ordering {
    fn split(v: &str) -> (Vec<u64>, Option<Vec<String>>) {
        let v = v.trim().trim_start_matches('v');
        let v = v.split('+').next().unwrap_or("");
        let (core, pre) = match v.split_once('-') {
            Some((c, p)) => (c, Some(p.split('.').map(String::from).collect())),
            None => (v, None),
        };
        let mut nums: Vec<u64> = core.split('.').map(|n| n.parse().unwrap_or(0)).collect();
        nums.resize(3, 0);
        (nums, pre)
    }
    let ((an, ap), (bn, bp)) = (split(a), split(b));
    an.cmp(&bn).then_with(|| match (ap, bp) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(x), Some(y)) => {
            for (p, q) in x.iter().zip(&y) {
                let o = match (p.parse::<u64>(), q.parse::<u64>()) {
                    (Ok(m), Ok(n)) => m.cmp(&n),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    _ => p.cmp(q),
                };
                if o != Ordering::Equal {
                    return o;
                }
            }
            x.len().cmp(&y.len())
        }
    })
}

/// The release is newer than the running app.
pub fn is_newer(latest: &str, current: &str) -> bool {
    compare(latest, current) == Ordering::Greater
}

/// base64 sha512, as latest.yml writes it.
pub fn sha512(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(Sha512::digest(bytes))
}

/// The largest installer accepted when latest.yml gives no size.
const MAX_INSTALLER: u64 = 1 << 30;

/// Save the installer read from `from` as `to`, checking it against
/// latest.yml on the way: it is written to `<to>.part` piece by piece (so
/// it is never held whole in memory), refused as soon as it grows past the
/// size latest.yml states, and renamed to `to` only when its sha512
/// matches. On any failure nothing is left at `to` or `<to>.part`.
/// `progress` is told the bytes written so far.
pub fn save_verified(
    mut from: impl std::io::Read,
    to: &std::path::Path,
    latest: &Latest,
    mut progress: impl FnMut(u64),
) -> Result<(), String> {
    let mut name = to.file_name().unwrap_or_default().to_owned();
    name.push(".part");
    let part = to.with_file_name(name);
    let result = (|| {
        use std::io::Write;
        let mut file = std::fs::File::create(&part).map_err(|e| e.to_string())?;
        let mut hash = Sha512::new();
        let limit = latest.size.unwrap_or(MAX_INSTALLER);
        let (mut written, mut buf) = (0u64, vec![0u8; 64 * 1024]);
        loop {
            let n = from.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            written += n as u64;
            if written > limit {
                return Err("the download is larger than the release says".to_string());
            }
            hash.update(&buf[..n]);
            file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
            progress(written);
        }
        if base64::engine::general_purpose::STANDARD.encode(hash.finalize()) != latest.sha512 {
            return Err("sha512 checksum mismatch".to_string());
        }
        file.sync_all().map_err(|e| e.to_string())?;
        drop(file);
        std::fs::rename(&part, to).map_err(|e| e.to_string())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    result
}

/// `tag_name` from the releases/latest JSON.
pub fn tag_name(json: &str) -> Result<String, String> {
    let v: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("bad release JSON: {e}"))?;
    v.get("tag_name")
        .and_then(|t| t.as_str())
        .filter(|t| !t.is_empty() && !t.contains(['/', '\\']) && !t.contains(".."))
        .map(String::from)
        .ok_or_else(|| "release has no tag".to_string())
}
