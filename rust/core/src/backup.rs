//! Backup ZIPs (electron/ipc/backup.js): export the data folder's
//! `snippets`, `boards`, `profiles`, `wildcards`, `comics`, `comfyui` and
//! `assistant` with an `export_manifest.json`, import one over the data folder (after copying
//! the current folders to `backup_before_import_<ms>`), and verify one.

use serde_json::{json, Map, Value};
use std::fs;
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;

/// The folders a backup holds: Electron's four in its order, then comics,
/// then the Generate panel's and the Assistant's settings and workflows.
pub const FOLDERS: [&str; 7] = ["snippets", "boards", "profiles", "wildcards", "comics", "comfyui", "assistant"];

/// `PromptWaffle_Backup_<yyyymmdd>.zip`, the UTC date of `ms`.
pub fn file_name(ms: i64) -> String {
    let date = crate::store::iso_time(ms)[..10].replace('-', "");
    format!("PromptWaffle_Backup_{date}.zip")
}

/// The manifest: format version, export time, app version and the folders
/// the backup holds (Electron lists all four, present or not: its filter
/// is async, so every entry passes).
pub fn manifest(data: &Path, ms: i64, app_version: &str) -> Value {
    let folders: Vec<&str> = FOLDERS
        .into_iter()
        .filter(|f| data.join(f).is_dir())
        .collect();
    json!({
        "version": "1.0",
        "exportDate": crate::store::iso_time(ms),
        "appVersion": app_version,
        "folders": folders,
    })
}

/// adm-zip's addLocalFolder walk: every folder ("name/") and file under
/// `dir`, parents before children, in directory order.
fn walk(dir: &Path, zip_dir: &str, out: &mut Vec<(String, Option<PathBuf>)>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = format!("{zip_dir}/{}", entry.file_name().to_string_lossy());
        if entry.file_type()?.is_dir() {
            // Comic renders are pictures ComfyUI made, megabytes each; a
            // backup holds what was written (pages, layouts, styles) and
            // the pictures that were brought in with Import images, which
            // nothing here can make again. The trash is what the user
            // threw away.
            if entry.file_name() == "trash" && zip_dir.ends_with("comics") {
                continue;
            }
            if entry.file_name() == "renders" && zip_dir.ends_with("comics") {
                imported_renders(dir, &name, out)?;
                continue;
            }
            out.push((format!("{name}/"), None));
            walk(&entry.path(), &name, out)?;
        } else {
            out.push((name, Some(entry.path())));
        }
    }
    Ok(())
}

/// The renders of the comic in `comics` that hold an imported picture, each
/// as its folder and files under `zip_dir` (`.../comics/renders`).
fn imported_renders(comics: &Path, zip_dir: &str, out: &mut Vec<(String, Option<PathBuf>)>) -> io::Result<()> {
    // The comic's data folder is the one that holds its `comics` folder.
    let Some(scope) = comics.parent() else { return Ok(()) };
    let mut any = false;
    for page in crate::comic::pages(scope) {
        let kept: Vec<_> = crate::comic::renders(scope, page.id())
            .into_iter()
            .filter(|render| render.output == crate::comic::Output::Imported)
            .collect();
        if kept.is_empty() {
            continue;
        }
        if !any {
            out.push((format!("{zip_dir}/"), None));
            any = true;
        }
        let page_dir = format!("{zip_dir}/{}", page.id());
        out.push((format!("{page_dir}/"), None));
        for render in kept.iter().rev() {
            let name = format!("{page_dir}/{}", render.id);
            out.push((format!("{name}/"), None));
            walk(&comics.join("renders").join(page.id()).join(&render.id), &name, out)?;
        }
    }
    Ok(())
}

/// Write the backup of `data` to `out`.
pub fn export(data: &Path, out: &Path, ms: i64, app_version: &str) -> io::Result<()> {
    let mut entries = Vec::new();
    for folder in FOLDERS {
        let dir = data.join(folder);
        if dir.is_dir() {
            walk(&dir, folder, &mut entries)?;
        }
    }
    // Written beside `out` and renamed, so a failure leaves no half-written
    // file and nothing is held in memory.
    let mut name = out.file_name().unwrap_or_default().to_owned();
    name.push(".part");
    let part = out.with_file_name(name);
    let result = (|| {
        let mut zip = zip::ZipWriter::new(fs::File::create(&part)?);
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, file) in entries {
            match file {
                None => zip
                    .add_directory(name.trim_end_matches('/'), opts)
                    .map_err(io::Error::other)?,
                Some(path) => {
                    zip.start_file(name, opts).map_err(io::Error::other)?;
                    io::copy(&mut fs::File::open(path)?, &mut zip)?;
                }
            }
        }
        zip.start_file("export_manifest.json", opts)
            .map_err(io::Error::other)?;
        zip.write_all(crate::store::to_json(&manifest(data, ms, app_version)).as_bytes())?;
        zip.finish().map_err(io::Error::other)?.sync_all()?;
        fs::rename(&part, out)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}

/// Where an entry goes under `data`, or None when it would land outside
/// the backup folders (absolute paths, "..", the manifest, anything else).
fn target(data: &Path, name: &str) -> Option<PathBuf> {
    let parts: Vec<&str> = name.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
    if !FOLDERS.contains(parts.first()?) {
        return None;
    }
    let mut out = data.to_path_buf();
    for part in parts {
        match Path::new(part).components().next() {
            Some(std::path::Component::Normal(_)) if !part.contains(':') => out.push(part),
            _ => return None,
        }
    }
    Some(out)
}

/// What an import did.
#[derive(Debug, PartialEq)]
pub struct Imported {
    /// `backup_before_import_<ms>` under the data folder.
    pub backup: PathBuf,
    pub files: usize,
    /// Entries left out (outside the backup folders).
    pub skipped: Vec<String>,
}

/// Copy the current folders to `backup_before_import_<ms>`, then write
/// every entry of `zip_file` over the data folder (files not in the backup
/// stay, as with Electron's extractAllTo).
pub fn import(data: &Path, zip_file: &Path, ms: i64) -> io::Result<Imported> {
    let mut zip = zip::ZipArchive::new(fs::File::open(zip_file)?).map_err(io::Error::other)?;
    let backup = data.join(format!("backup_before_import_{ms}"));
    fs::create_dir_all(&backup)?;
    for folder in FOLDERS {
        let dir = data.join(folder);
        if dir.is_dir() {
            crate::paths::copy_dir(&dir, &backup.join(folder))?;
        }
    }
    let (mut files, mut skipped) = (0, Vec::new());
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(io::Error::other)?;
        let name = entry.name().map_err(io::Error::other)?.to_string();
        let Some(to) = target(data, &name) else {
            if name != "export_manifest.json" {
                skipped.push(name);
            }
            continue;
        };
        if entry.is_dir() {
            fs::create_dir_all(&to)?;
            continue;
        }
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes)?;
        crate::store::Store::write_file(&to, &bytes)?;
        files += 1;
    }
    Ok(Imported {
        backup,
        files,
        skipped,
    })
}

/// How many `backup_before_import_<ms>` safety copies an import keeps.
pub const SAFETY_COPIES: usize = 3;

/// Delete all but the newest `keep` `backup_before_import_<ms>` folders in
/// `data` (each import makes one; they were never removed). Returns how
/// many were deleted.
pub fn prune_safety_copies(data: &Path, keep: usize) -> io::Result<usize> {
    let mut copies: Vec<(i64, PathBuf)> = fs::read_dir(data)?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| {
            let ms = e.file_name().to_str()?.strip_prefix("backup_before_import_")?.parse().ok()?;
            Some((ms, e.path()))
        })
        .collect();
    copies.sort_by(|a, b| b.0.cmp(&a.0));
    let mut removed = 0;
    for (_, dir) in copies.into_iter().skip(keep) {
        fs::remove_dir_all(dir)?;
        removed += 1;
    }
    Ok(removed)
}

/// verify-backup's answer.
#[derive(Debug, PartialEq)]
pub struct Verified {
    pub issues: Vec<String>,
    pub warnings: Vec<String>,
    /// snippets, boards, characters, characterImages, boardImages,
    /// profiles, wildcards (in that order).
    pub summary: Map<String, Value>,
}

impl Verified {
    pub fn valid(&self) -> bool {
        self.issues.is_empty()
    }

    pub fn count(&self, key: &str) -> u64 {
        self.summary.get(key).and_then(Value::as_u64).unwrap_or(0)
    }
}

/// Check a backup: counts by kind, JSON that does not parse, the required
/// `snippets` and `boards` folders, and the manifest.
pub fn verify(zip_file: &Path) -> Verified {
    match fs::File::open(zip_file)
        .map_err(io::Error::other)
        .and_then(verify_reader)
    {
        Ok(v) => v,
        Err(e) => Verified {
            issues: vec![format!("Verification error: {e}")],
            warnings: Vec::new(),
            summary: Map::new(),
        },
    }
}

fn verify_reader(file: impl Read + Seek) -> io::Result<Verified> {
    let mut zip = zip::ZipArchive::new(file).map_err(io::Error::other)?;
    let keys = [
        "snippets",
        "boards",
        "characters",
        "characterImages",
        "boardImages",
        "profiles",
        "wildcards",
    ];
    let mut counts = [0u64; 7];
    let mut issues = Vec::new();
    let mut folders = std::collections::HashSet::new();
    let mut manifest = false;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(io::Error::other)?;
        let name = entry.name().map_err(io::Error::other)?.to_string();
        folders.insert(name.split('/').next().unwrap_or("").to_string());
        manifest |= name == "export_manifest.json";
        let json = name.ends_with(".json");
        if name.starts_with("snippets/") && json {
            counts[0] += 1;
            if name.contains("characters/") && !name.contains("images/") {
                counts[2] += 1;
            }
        }
        // Files only: Electron also counts the images/ folder entry.
        let file = !entry.is_dir();
        counts[3] += u64::from(file && name.starts_with("snippets/characters/images/"));
        counts[4] += u64::from(file && name.starts_with("snippets/boards/images/"));
        counts[1] += u64::from(name.starts_with("boards/") && json);
        counts[5] += u64::from(name.starts_with("profiles/") && json);
        counts[6] += u64::from(name.starts_with("wildcards/") && name.ends_with(".txt"));
        if json && !entry.is_dir() {
            let mut bytes = Vec::new();
            let parsed = entry.read_to_end(&mut bytes).is_ok()
                && serde_json::from_str::<Value>(&String::from_utf8_lossy(&bytes)).is_ok();
            if !parsed {
                issues.push(format!("Invalid JSON: {name}"));
            }
        }
    }
    for folder in ["snippets", "boards"] {
        if !folders.contains(folder) {
            issues.push(format!("Missing required folder: {folder}"));
        }
    }
    let warnings = if manifest {
        Vec::new()
    } else {
        vec!["No export manifest found (may be from older version)".to_string()]
    };
    let summary = keys
        .iter()
        .zip(counts)
        .map(|(k, n)| (k.to_string(), json!(n)))
        .collect();
    Ok(Verified {
        issues,
        warnings,
        summary,
    })
}
