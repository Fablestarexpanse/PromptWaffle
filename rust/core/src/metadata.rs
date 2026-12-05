//! The image metadata panel's values (src/utils/metadata-panel.js): per
//! board, nine text fields and a lock flag.
//!
//! Electron keeps them in browser localStorage
//! (`promptWaffle_metadata_board_<id>`, `promptWaffle_metadata_locked_board_<id>`),
//! outside the data folder. The Rust app keeps them in
//! `boards/metadata.json` and, when that file does not exist yet, copies
//! them once out of Electron's `<userData>/Local Storage/leveldb` (read
//! from a temporary copy; the original is never opened).

use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

/// The fields, in Electron's order: (key, label used by Copy and Paste).
pub const FIELDS: [(&str, &str); 9] = [
    ("checkpoint", "Checkpoint"),
    ("cfg", "CFG Scale"),
    ("seed", "Seed"),
    ("steps", "Steps"),
    ("sampler", "Sampler"),
    ("scheduler", "Scheduler"),
    ("clipskip", "Clip Skip"),
    ("size", "Size"),
    ("negativePrompt", "Negative Prompt"),
];

/// One board's fields, every key present.
pub type Fields = Map<String, Value>;

pub fn empty() -> Fields {
    FIELDS
        .iter()
        .map(|(k, _)| (k.to_string(), json!("")))
        .collect()
}

pub fn get<'a>(f: &'a Fields, key: &str) -> &'a str {
    f.get(key).and_then(Value::as_str).unwrap_or("")
}

/// formatMetadataForCopy: "Label: value" for each non-empty field.
pub fn format_for_copy(f: &Fields) -> String {
    FIELDS
        .iter()
        .filter(|(k, _)| !get(f, k).is_empty())
        .map(|(k, label)| format!("{label}: {}", get(f, k)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// parseMetadataFromText: the fields found in pasted text. Labels match
/// case-insensitively; "CFG Scale"/"CFG Scal"/"CFGScale" (the regex makes
/// the e optional), "Clip Skip"/"ClipSkip", "Negative Prompt" likewise. A
/// later line wins.
pub fn parse_text(text: &str) -> Fields {
    let re = |label: &str| {
        regex::Regex::new(&format!(r"(?i)^{label}:\s*(.+)$")).expect("static pattern")
    };
    let patterns = [
        ("checkpoint", re("Checkpoint")),
        ("cfg", re(r"CFG\s*Scale?")),
        ("seed", re("Seed")),
        ("steps", re("Steps")),
        ("sampler", re("Sampler")),
        ("scheduler", re("Scheduler")),
        ("clipskip", re(r"Clip\s*Skip")),
        ("size", re("Size")),
        ("negativePrompt", re(r"Negative\s*Prompt")),
    ];
    let mut out = Map::new();
    for line in text.split('\n').map(js_trim).filter(|l| !l.is_empty()) {
        if let Some((k, c)) = patterns
            .iter()
            .find_map(|(k, p)| p.captures(line).map(|c| (k, c)))
        {
            out.insert(k.to_string(), json!(js_trim(&c[1])));
        }
    }
    out
}

/// String#trim: whitespace and line terminators, as JS counts them.
fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

/// Every board's saved panel, as stored in `boards/metadata.json`:
/// `{"boards": {"<id>": {"metadata": {...}, "locked": bool}}}`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Saved {
    pub boards: Map<String, Value>,
}

pub fn file(data: &Path) -> PathBuf {
    data.join("boards").join("metadata.json")
}

impl Saved {
    pub fn load(data: &Path) -> Self {
        let boards = std::fs::read_to_string(file(data))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.get("boards").and_then(Value::as_object).cloned())
            .unwrap_or_default();
        Saved { boards }
    }

    pub fn save(&self, data: &Path) -> std::io::Result<()> {
        crate::store::Store::write_json(&file(data), &json!({ "boards": self.boards }))
    }

    /// loadBoardMetadata: the saved fields over empty ones, or all empty.
    pub fn fields(&self, board_id: &str) -> Fields {
        let mut f = empty();
        if let Some(saved) = self
            .boards
            .get(board_id)
            .and_then(|b| b["metadata"].as_object())
        {
            for (k, v) in saved {
                f.insert(k.clone(), v.clone());
            }
        }
        f
    }

    pub fn locked(&self, board_id: &str) -> bool {
        self.boards
            .get(board_id)
            .is_some_and(|b| b["locked"] == true)
    }

    fn entry(&mut self, board_id: &str) -> &mut Map<String, Value> {
        let e = self
            .boards
            .entry(board_id.to_string())
            .or_insert_with(|| json!({}));
        if !e.is_object() {
            *e = json!({});
        }
        e.as_object_mut().expect("just made an object")
    }

    pub fn set_fields(&mut self, board_id: &str, f: &Fields) {
        self.entry(board_id)
            .insert("metadata".into(), Value::Object(f.clone()));
    }

    pub fn set_locked(&mut self, board_id: &str, locked: bool) {
        self.entry(board_id).insert("locked".into(), json!(locked));
    }
}

const BOARD_KEY: &str = "promptWaffle_metadata_board_";
const LOCK_KEY: &str = "promptWaffle_metadata_locked_board_";

/// A Chromium localStorage value or key body: a 0x01 prefix means Latin-1,
/// 0x00 UTF-16LE.
fn chromium_string(b: &[u8]) -> Option<String> {
    match b.split_first()? {
        (1, rest) => Some(rest.iter().map(|&c| c as char).collect()),
        (0, rest) if rest.len() % 2 == 0 => String::from_utf16(
            &rest
                .chunks_exact(2)
                .map(|p| u16::from_le_bytes([p[0], p[1]]))
                .collect::<Vec<_>>(),
        )
        .ok(),
        _ => None,
    }
}

/// The panel values Electron saved for its `file://` pages, read from a
/// copy of `<user_data>/Local Storage/leveldb`. Empty if there is none.
pub fn read_electron(user_data: &Path) -> std::io::Result<Saved> {
    let src = user_data.join("Local Storage").join("leveldb");
    let mut saved = Saved::default();
    if !src.is_dir() {
        return Ok(saved);
    }
    let tmp = std::env::temp_dir().join(format!("pw-leveldb-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp)?;
    for entry in std::fs::read_dir(&src)? {
        let entry = entry?;
        if entry.file_type()?.is_file() && entry.file_name() != "LOCK" {
            std::fs::copy(entry.path(), tmp.join(entry.file_name()))?;
        }
    }
    let result = read_db(&tmp, &mut saved);
    let _ = std::fs::remove_dir_all(&tmp);
    result.map(|()| saved)
}

fn read_db(dir: &Path, saved: &mut Saved) -> std::io::Result<()> {
    use rusty_leveldb::{LdbIterator, Options, DB};
    let err = |e: rusty_leveldb::Status| std::io::Error::other(e.to_string());
    let opts = Options {
        create_if_missing: false,
        ..Options::default()
    };
    let mut db = DB::open(dir, opts).map_err(err)?;
    let mut it = db.new_iter().map_err(err)?;
    // Keys: "_" + origin + "\0" + string. Only Electron's own pages.
    let prefix = b"_file://\x00";
    while let Some((key, value)) = it.next() {
        let Some(name) = key
            .strip_prefix(prefix.as_slice())
            .and_then(chromium_string)
        else {
            continue;
        };
        let Some(text) = chromium_string(&value) else {
            continue;
        };
        if let Some(id) = name.strip_prefix(BOARD_KEY) {
            if let Ok(Value::Object(m)) = serde_json::from_str(&text) {
                let mut f = empty();
                for (k, v) in m {
                    f.insert(k, v);
                }
                saved.set_fields(id, &f);
            }
        } else if let Some(id) = name.strip_prefix(LOCK_KEY) {
            saved.set_locked(id, text == "true");
        }
    }
    Ok(())
}

/// First start: no `boards/metadata.json` yet, so take Electron's values.
/// Returns how many boards came across (0 when the file already exists).
pub fn import_once(data: &Path, user_data: &Path) -> std::io::Result<usize> {
    if file(data).exists() {
        return Ok(0);
    }
    // Nothing found: write nothing (a later start may still find some).
    let saved = read_electron(user_data)?;
    if !saved.boards.is_empty() {
        saved.save(data)?;
    }
    Ok(saved.boards.len())
}

/// The `parameters` text an A1111-style PNG carries (a tEXt or uncompressed
/// iTXt chunk), or None.
pub fn png_parameters(bytes: &[u8]) -> Option<String> {
    let mut rest = bytes.strip_prefix(b"\x89PNG\r\n\x1a\n")?;
    while rest.len() >= 12 {
        let len = u32::from_be_bytes(rest[..4].try_into().ok()?) as usize;
        let kind = &rest[4..8];
        let data = rest.get(8..8 + len)?;
        let (key, body) = match kind {
            b"tEXt" | b"iTXt" => {
                let nul = data.iter().position(|b| *b == 0)?;
                (&data[..nul], &data[nul + 1..])
            }
            b"IEND" => break,
            _ => (&b""[..], &b""[..]),
        };
        if key == b"parameters" {
            return match kind {
                // Latin-1.
                b"tEXt" => Some(body.iter().map(|b| *b as char).collect()),
                _ => {
                    // compression flag, method, language\0, translated\0, text
                    if body.first() != Some(&0) {
                        return None;
                    }
                    let mut parts = body.get(2..)?.splitn(3, |b| *b == 0);
                    let (_, _, text) = (parts.next()?, parts.next()?, parts.next()?);
                    String::from_utf8(text.to_vec()).ok()
                }
            };
        }
        rest = rest.get(12 + len..)?;
    }
    None
}

/// Panel fields from an A1111 `parameters` text: its settings line
/// ("Steps: 20, Sampler: Euler a, ..., Model: x") split into one setting
/// per line, Model read as Checkpoint, then parse_text.
pub fn from_parameters(text: &str) -> Fields {
    let mut lines = Vec::new();
    for line in text.split('\n') {
        if line.trim_start().starts_with("Steps:") {
            for part in line.split(", ") {
                let part = part.trim();
                lines.push(match part.strip_prefix("Model:") {
                    Some(m) => format!("Checkpoint:{m}"),
                    None => part.replace("Schedule type:", "Scheduler:"),
                });
            }
        } else {
            lines.push(line.to_string());
        }
    }
    parse_text(&lines.join("\n"))
}
