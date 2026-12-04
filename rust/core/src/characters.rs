//! Characters (src/utils/characterBuilder.js): one JSON file each in
//! `snippets/characters/`, a snippet whose `characterData` holds the form.

use crate::store::{now_ms, Store};
use serde_json::{json, Map, Value};
use std::io::{self, Result};
use std::path::Path;

/// The editor's fields, in getCharacterFromForm's order.
pub const FIELDS: [&str; 10] = [
    "name",
    "gender",
    "age",
    "hair",
    "eyes",
    "clothing",
    "style",
    "personality",
    "genitals",
    "tags",
];

/// The editor's values, in FIELDS order.
pub type Form = [String; 10];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Character {
    /// characterData as loaded, `filePath` set to "snippets/characters/<file>".
    pub data: Map<String, Value>,
}

impl Character {
    pub fn get(&self, key: &str) -> &str {
        text(&self.data, key)
    }

    pub fn id(&self) -> &str {
        self.get("id")
    }

    /// generateCharacterDescription: gender, age, style.
    pub fn description(&self) -> String {
        let parts: Vec<&str> = ["gender", "age", "style"]
            .iter()
            .map(|k| self.get(k))
            .filter(|v| !v.is_empty())
            .collect();
        if parts.is_empty() {
            "No details set".into()
        } else {
            parts.join(", ")
        }
    }

    /// populateEditor: the fields, "" for any not set.
    pub fn form(&self) -> Form {
        FIELDS.map(|k| self.get(k).to_string())
    }
}

fn text<'a>(map: &'a Map<String, Value>, key: &str) -> &'a str {
    map.get(key).and_then(Value::as_str).unwrap_or("")
}

/// loadCharacters: every `.json` in `snippets/characters/` (made if
/// missing), in directory order. New files hold the character under
/// `characterData`; older ones are the character itself. A file that does
/// not parse is skipped and logged.
pub fn load(data: &Path) -> Vec<Character> {
    let dir = data.join("snippets").join("characters");
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("Error creating characters directory: {e}");
    }
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".json") || !entry.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        let parsed = std::fs::read_to_string(entry.path())
            .map_err(|e| e.to_string())
            .and_then(|t| serde_json::from_str::<Value>(&t).map_err(|e| e.to_string()));
        let mut data = match parsed {
            Ok(Value::Object(mut map)) => match map.remove("characterData") {
                Some(Value::Object(c)) if map.get("type") == Some(&json!("character")) => c,
                Some(c) => {
                    map.insert("characterData".into(), c);
                    map
                }
                None => map,
            },
            Ok(_) => {
                eprintln!("Error loading character {name}: not an object");
                continue;
            }
            Err(e) => {
                eprintln!("Error loading character {name}: {e}");
                continue;
            }
        };
        data.insert(
            "filePath".into(),
            json!(format!("snippets/characters/{name}")),
        );
        out.push(Character { data });
    }
    out
}

/// Comma-split tags, trimmed, empties dropped.
fn tag_list(tags: &str) -> Vec<&str> {
    tags.split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .collect()
}

/// generateCharacterPrompt: every field but the name, then the tags.
pub fn prompt(form: &Form) -> String {
    let mut parts: Vec<&str> = form[1..9]
        .iter()
        .map(String::as_str)
        .filter(|v| !v.is_empty())
        .collect();
    parts.extend(tag_list(&form[9]));
    parts.join(", ")
}

/// createNewCharacter: a fresh id, every field empty.
pub fn new_character() -> Character {
    let at = now_ms();
    let mut data = Map::new();
    data.insert("id".into(), json!(format!("char_{at}_{}", random_suffix())));
    for k in [
        "name",
        "gender",
        "age",
        "hair",
        "eyes",
        "clothing",
        "style",
        "personality",
        "tags",
    ] {
        data.insert(k.into(), json!(""));
    }
    data.insert("created".into(), json!(at));
    data.insert("modified".into(), json!(at));
    Character { data }
}

/// Math.random().toString(36).substr(2, 9): nine base-36 digits.
fn random_suffix() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_i64(now_ms());
    let mut n = h.finish();
    (0..9)
        .map(|_| {
            let d = (n % 36) as u32;
            n /= 36;
            char::from_digit(d, 36).unwrap()
        })
        .collect()
}

/// saveCharacter's refusals: no name, or the name of another saved one.
pub fn check_save(form: &Form, id: &str, saved: &[Character]) -> std::result::Result<(), String> {
    let name = form[0].trim();
    if name.is_empty() {
        return Err("Please enter a character name before adding the character".into());
    }
    if saved
        .iter()
        .any(|c| c.get("name") == name && c.id() != id && !c.get("filePath").is_empty())
    {
        return Err(format!(
            "Character \"{name}\" already exists! Use \"Update Character\" to modify it, or choose a different name."
        ));
    }
    Ok(())
}

/// `name.replace(/[^a-zA-Z0-9\s-]/g, '').trim() || 'character'`.
fn safe_name(name: &str) -> String {
    let js_space = |c: char| c.is_whitespace() || c == '\u{feff}';
    let kept: String = name
        .chars()
        .filter(|&c| c.is_ascii_alphanumeric() || c == '-' || js_space(c))
        .collect();
    let kept = kept.trim_matches(js_space);
    if kept.is_empty() {
        "character".into()
    } else {
        kept.into()
    }
}

/// saveCharacter after its checks: the form into the character, a file
/// path for a new one, and the snippet file written. Returns the path
/// relative to `snippets/`.
pub fn save(data: &Path, character: &mut Character, form: &Form) -> Result<String> {
    let at = now_ms();
    let c = &mut character.data;
    for (k, v) in FIELDS.iter().zip(form) {
        c.insert((*k).into(), json!(v));
    }
    c.insert("modified".into(), json!(at));
    if text(c, "filePath").is_empty() {
        let file = format!("{}_{}.json", safe_name(text(c, "name")), text(c, "id"));
        c.insert(
            "filePath".into(),
            json!(format!("snippets/characters/{file}")),
        );
    }
    let rel = text(c, "filePath")
        .strip_prefix("snippets/")
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "character file outside snippets/",
            )
        })?
        .to_string();
    let mut tags = vec!["character".to_string()];
    let name = form[0].trim();
    if !name.is_empty() {
        tags.push(name.into());
    }
    tags.extend(tag_list(&form[9]).into_iter().map(String::from));
    let created = match c.get("created") {
        Some(v)
            if v.as_f64().is_some_and(|n| n != 0.0)
                || v.as_str().is_some_and(|s| !s.is_empty()) =>
        {
            v.clone()
        }
        _ => json!(at),
    };
    let snippet = json!({
        "name": if form[0].is_empty() { "Character" } else { form[0].as_str() },
        "text": prompt(form),
        "tags": tags,
        "type": "character",
        "created": created,
        "modified": at,
        "characterData": c,
    });
    let store = Store::new(data);
    Store::write_json(&store.resolve(&rel)?, &snippet)?;
    Ok(rel)
}
