//! Wildcard Studio (src/utils/promptkit.js): wildcard categories from
//! `wildcards/<category>/*.txt`, profiles from `profiles/*.json|*.txt`, and
//! the prompt assembled from a profile and the rolled wildcard items.

use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct Wildcard {
    /// The file name without ".txt".
    pub id: String,
    pub name: String,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Category {
    /// The folder name.
    pub id: String,
    pub name: String,
    pub wildcards: Vec<Wildcard>,
}

impl Category {
    pub fn description(&self) -> String {
        format!("Wildcards from {} folder", self.id)
    }
}

/// formatCategoryName / formatWildcardName: "hair_color" -> "Hair Color".
pub fn display_name(name: &str) -> String {
    name.split('_')
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().chain(c).collect(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// One item per line: trimmed, blank lines and `#` comments dropped, a
/// leading `-` or `*` (and the spaces after it) removed.
pub fn parse_items(text: &str) -> Vec<String> {
    text.split('\n')
        .map(js_trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            l.strip_prefix(['-', '*'])
                .map_or(l, |r| r.trim_start_matches(char::is_whitespace))
                .to_string()
        })
        .collect()
}

fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

/// The lists createDefaultWildcardStructure writes when `wildcards/` is
/// missing.
const DEFAULTS: [(&str, &[(&str, &str)]); 4] = [
    (
        "character",
        &[
            ("gender.txt", "male\nfemale\nnon-binary"),
            ("age.txt", "young\nadult\nelderly"),
            ("hair_color.txt", "blonde\nbrown\nblack\nred\ngray"),
            (
                "hair_style.txt",
                "long hair\nshort hair\ncurly hair\nstraight hair\nwavy hair",
            ),
            (
                "eye_color.txt",
                "blue eyes\nbrown eyes\ngreen eyes\ngray eyes\nhazel eyes",
            ),
        ],
    ),
    (
        "clothing",
        &[
            (
                "style.txt",
                "casual\nformal\nfantasy\nsci-fi\nmilitary\nvintage",
            ),
            ("type.txt", "dress\nsuit\nshirt\npants\nskirt\njacket"),
        ],
    ),
    (
        "scene",
        &[
            (
                "setting.txt",
                "urban\nnature\nindoor\nfantasy world\nspace\nunderwater",
            ),
            (
                "lighting.txt",
                "natural light\ndramatic light\nsoft light\ngolden hour\nnight\nartificial light",
            ),
        ],
    ),
    (
        "art_style",
        &[
            (
                "style.txt",
                "photorealistic\nanime\npainterly\ndigital art\nsketch\nwatercolor",
            ),
            (
                "quality.txt",
                "masterpiece\nbest quality\nhighly detailed\nprofessional\nbeautiful",
            ),
        ],
    ),
];

/// loadWildcardCategories: every folder under `wildcards/` in directory
/// order, each with its non-empty `.txt` lists. Electron rewrites the
/// default lists on every load (RUST_PORT_LOG.md); here they are written
/// only when `wildcards/` does not exist.
pub fn load_categories(data: &Path) -> std::io::Result<Vec<Category>> {
    let root = data.join("wildcards");
    if !root.exists() {
        for (folder, files) in DEFAULTS {
            let dir = root.join(folder);
            std::fs::create_dir_all(&dir)?;
            for (name, text) in files {
                crate::store::Store::write_file(&dir.join(name), text.as_bytes())?;
            }
        }
    }
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&root)?.flatten() {
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let id = entry.file_name().to_string_lossy().into_owned();
        let mut wildcards = Vec::new();
        for f in std::fs::read_dir(entry.path())?.flatten() {
            let file = f.file_name().to_string_lossy().into_owned();
            if !f.file_type()?.is_file() || !file.ends_with(".txt") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(f.path()) else {
                continue;
            };
            let items = parse_items(&text);
            if !items.is_empty() {
                let stem = file.replacen(".txt", "", 1);
                wildcards.push(Wildcard {
                    name: display_name(&stem),
                    id: stem,
                    items,
                });
            }
        }
        out.push(Category {
            name: display_name(&id),
            id,
            wildcards,
        });
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub description: String,
    pub positive: Vec<String>,
    pub negative: Vec<String>,
}

impl Profile {
    /// The profile select's option text.
    pub fn label(&self) -> String {
        format!("{} - {}", self.name, self.description)
    }

    fn from_json(v: &Value) -> Option<Self> {
        let o = v.as_object()?;
        let text = |k: &str| match o.get(k) {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Null) => "null".into(),
            Some(other) => other.to_string(),
            None => "undefined".into(),
        };
        let list = |k: &str| {
            o.get(k)
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default()
        };
        Some(Profile {
            id: text("id"),
            name: text("name"),
            description: text("description"),
            positive: list("positive"),
            negative: list("negative"),
        })
    }
}

/// parseTextProfile: name, description, then `positive:` / `negative:`
/// comma lists. Fewer than three non-blank lines is no profile.
pub fn parse_text_profile(text: &str, file: &str) -> Option<Profile> {
    let lines: Vec<&str> = text
        .split('\n')
        .map(js_trim)
        .filter(|l| !l.is_empty())
        .collect();
    if lines.len() < 3 {
        return None;
    }
    let list = |l: &str| -> Vec<String> {
        l.get(9..)
            .unwrap_or("")
            .split(',')
            .map(js_trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect()
    };
    let (mut positive, mut negative) = (Vec::new(), Vec::new());
    for l in &lines[2..] {
        let lower = l.to_lowercase();
        if lower.starts_with("positive:") {
            positive = list(l);
        } else if lower.starts_with("negative:") {
            negative = list(l);
        }
    }
    let id = file
        .strip_suffix(".json")
        .or_else(|| file.strip_suffix(".txt"))
        .unwrap_or(file);
    Some(Profile {
        id: id.to_string(),
        name: lines[0].to_string(),
        description: lines[1].to_string(),
        positive,
        negative,
    })
}

/// loadProfiles: `profiles/*.json` and `*.txt` in directory order. A file
/// that does not parse is skipped (Electron would stop loading the studio).
pub fn load_profiles(data: &Path) -> Vec<Profile> {
    load_profiles_reporting(data, &mut Vec::new())
}

/// `load_profiles`, with the names of the files it skipped added to
/// `skipped`, for Wildcard Studio to tell the user.
pub fn load_profiles_reporting(data: &Path, skipped: &mut Vec<String>) -> Vec<Profile> {
    let Ok(dir) = std::fs::read_dir(data.join("profiles")) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for f in dir.flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        if !f.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        if !(name.ends_with(".json") || name.ends_with(".txt")) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(f.path()) else {
            skipped.push(name);
            continue;
        };
        let profile = if name.ends_with(".json") {
            serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|v| Profile::from_json(&v))
        } else {
            parse_text_profile(&text, &name)
        };
        match profile {
            Some(p) => out.push(p),
            None => skipped.push(name),
        }
    }
    out
}

/// cleanPrompt: comma items trimmed, empties dropped, later repeats
/// (case-insensitive) dropped, joined with ", ".
pub fn clean_prompt(prompt: &str) -> String {
    let mut seen = std::collections::HashSet::new();
    prompt
        .split(',')
        .map(js_trim)
        .filter(|i| !i.is_empty() && seen.insert(i.to_lowercase()))
        .collect::<Vec<_>>()
        .join(", ")
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Assembled {
    pub top: String,
    pub middle: String,
    pub bottom: String,
    pub positive: String,
    pub negative: String,
}

/// assemblePrompts. `selections` are (wildcard key, item) in the order the
/// wildcards were first rolled; `sections` maps a key to "top", "middle"
/// or "bottom" (missing: middle).
pub fn assemble(
    profile: Option<&Profile>,
    selections: &[(String, String)],
    sections: &HashMap<String, String>,
) -> Assembled {
    let mut top = profile.map(|p| p.positive.join(", ")).unwrap_or_default();
    let (mut tops, mut middles, mut bottoms) = (Vec::new(), Vec::new(), Vec::new());
    for (key, item) in selections {
        match sections.get(key).map_or("middle", String::as_str) {
            "top" => tops.push(item.as_str()),
            "bottom" => bottoms.push(item.as_str()),
            _ => middles.push(item.as_str()),
        }
    }
    if !tops.is_empty() {
        let items = tops.join(", ");
        top = if top.is_empty() {
            items
        } else {
            format!("{top}, {items}")
        };
    }
    let middle = middles.join(", ");
    let bottom = bottoms.join(", ");
    let positive = [&top, &middle, &bottom]
        .into_iter()
        .filter(|s| !js_trim(s).is_empty())
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    let negative = profile.map(|p| p.negative.join(", ")).unwrap_or_default();
    Assembled {
        positive: clean_prompt(&positive),
        negative: clean_prompt(&negative),
        top,
        middle,
        bottom,
    }
}

/// `name.replace(/[^a-zA-Z0-9]/g, '_')` (Save Snippet's file name), or with
/// `lower` `name.toLowerCase().replace(/[^a-z0-9]/g, '_')` (Create
/// Profile's). JS replaces per UTF-16 unit, so a character outside the
/// BMP becomes two underscores.
pub fn file_safe(name: &str, lower: bool) -> String {
    let name = if lower {
        name.to_lowercase()
    } else {
        name.to_string()
    };
    name.chars()
        .flat_map(|c| {
            let keep =
                c.is_ascii_digit() || c.is_ascii_lowercase() || (!lower && c.is_ascii_uppercase());
            let (c, n) = if keep { (c, 1) } else { ('_', c.len_utf16()) };
            std::iter::repeat_n(c, n)
        })
        .collect()
}

/// Create Profile's checks, in Electron's order and words.
pub fn check_profile(name: &str, positive: &str) -> Result<(), &'static str> {
    if js_trim(name).is_empty() {
        Err("Profile name is required")
    } else if js_trim(positive).is_empty() {
        Err("Positive prompts are required")
    } else {
        Ok(())
    }
}

/// createNewProfile: `profiles/<name>.json` (lower case, other characters
/// `_`) with id `profile_<ms>`. Refuses a name another profile has, in any
/// case (Electron replaced the file, so "Portrait" wrote over the bundled
/// portrait.json); two names that give one file name ("A b", "a_b") get
/// `_2`, `_3`, and a name with no a-z or 0-9 is saved as `profile.json`.
pub fn create_profile(
    data: &Path,
    name: &str,
    description: &str,
    positive: &str,
) -> std::io::Result<Profile> {
    let (name, description) = (js_trim(name), js_trim(description));
    if load_profiles(data).iter().any(|p| p.name.to_lowercase() == name.to_lowercase()) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            format!("A profile named \"{name}\" already exists. Choose another name"),
        ));
    }
    let profile = Profile {
        id: format!("profile_{}", crate::store::now_ms()),
        name: name.to_string(),
        description: if description.is_empty() {
            "Custom profile".into()
        } else {
            description.to_string()
        },
        positive: js_trim(positive)
            .split(',')
            .map(js_trim)
            .filter(|p| !p.is_empty())
            .map(str::to_string)
            .collect(),
        negative: Vec::new(),
    };
    let json = serde_json::json!({
        "id": profile.id,
        "name": profile.name,
        "description": profile.description,
        "positive": profile.positive,
        "negative": profile.negative,
    });
    let stem = file_safe(name, true);
    let stem = if stem.trim_matches('_').is_empty() { "profile".to_string() } else { stem };
    let dir = data.join("profiles");
    let taken = |stem: &str| ["json", "txt"].iter().any(|x| dir.join(format!("{stem}.{x}")).exists());
    let mut free = stem.clone();
    let mut n = 2;
    while taken(&free) {
        free = format!("{stem}_{n}");
        n += 1;
    }
    crate::store::Store::write_json(&dir.join(format!("{free}.json")), &json)?;
    Ok(profile)
}

/// createProfileFromSnippet: (name, description, positive) for the form.
/// Name: the first three words, at most 30 UTF-16 units; description:
/// "Profile created from snippet: " and the first 100 units of the text.
pub fn profile_from_snippet(text: &str) -> (String, String, String) {
    let trimmed = js_trim(text);
    let words = trimmed
        .split(char::is_whitespace)
        .filter(|w| !w.is_empty())
        .take(3)
        .collect::<Vec<_>>()
        .join(" ");
    let more = if utf16_len(text) > 100 { "..." } else { "" };
    (
        utf16_prefix(&words, 30),
        format!(
            "Profile created from snippet: {}{more}",
            utf16_prefix(text, 100)
        ),
        trimmed.to_string(),
    )
}

fn utf16_len(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// `s.substring(0, n)`, not splitting a surrogate pair.
fn utf16_prefix(s: &str, n: usize) -> String {
    let mut used = 0;
    s.chars()
        .take_while(|c| {
            used += c.len_utf16();
            used <= n
        })
        .collect()
}
