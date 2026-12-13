//! Writes to the data folder. Each operation mirrors what the Electron app
//! writes (same file names, same JSON keys in the same order, same 2-space
//! formatting), except where noted as a deliberate fix.
//!
//! Paths given to these functions are relative to `snippets/` and may use
//! either separator, like the paths the Electron renderer passes around.

use serde_json::{json, Map, Value};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub type Result<T> = std::result::Result<T, io::Error>;

fn invalid(msg: impl Into<String>) -> io::Error {
    io::Error::new(ErrorKind::InvalidInput, msg.into())
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// JS `new Date(ms).toISOString()`: `2025-12-24T02:15:05.248Z`.
pub fn iso_time(ms: i64) -> String {
    let (secs, millis) = (ms.div_euclid(1000), ms.rem_euclid(1000));
    let (days, sod) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{millis:03}Z",
        sod / 3600,
        sod % 3600 / 60,
        sod % 60
    )
}

/// `JSON.stringify(value, null, 2)`.
pub fn to_json(value: &Value) -> String {
    serde_json::to_string_pretty(value).expect("a Value always serialises")
}

/// JS `str.substring(0, n)` on the common case (BMP text).
fn prefix(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// Tags typed into the create dialog: split on commas and trimmed. Empty
/// entries are kept, as Electron keeps them on create. A tag typed twice,
/// in any case ("Lighting, lighting"), is kept once, as first typed.
pub fn split_tags_create(input: &str) -> Vec<String> {
    let input = input.trim();
    if input.is_empty() {
        return Vec::new();
    }
    let mut tags: Vec<String> = Vec::new();
    for t in input.split(',').map(str::trim) {
        if t.is_empty() || !tags.iter().any(|k| k.to_lowercase() == t.to_lowercase()) {
            tags.push(t.to_string());
        }
    }
    tags
}

/// Tags on save from the edit dialog: the tags field plus any `Tags: a, b`
/// line inside the text, empties dropped, first occurrence wins whatever
/// its case ("animal, Animal" is one tag, as in the create dialog).
pub fn merge_tags_edit(tags_input: &str, text: &str) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for t in tags_input.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        if !tags.iter().any(|x| x.to_lowercase() == t.to_lowercase()) {
            tags.push(t.to_string());
        }
    }
    static EMBEDDED: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"(?i)Tags?:\s*([^\n]+)").unwrap());
    if let Some(m) = EMBEDDED.captures(text) {
        for t in m[1].split(',').map(str::trim).filter(|t| !t.is_empty()) {
            if !tags.iter().any(|x| x.to_lowercase() == t.to_lowercase()) {
                tags.push(t.to_string());
            }
        }
    }
    tags
}

const DEFAULT_SNIPPETS: [(&str, &str, &[&str], &str, &str); 3] = [
    (
        "default_photorealistic",
        "(photorealistic:1.2), highly detailed, studio lighting, cinematic composition",
        &["photo", "lighting"],
        "(photorealistic:1.2), highly detailed, studio lighting",
        "High-quality photorealistic rendering with professional lighting",
    ),
    (
        "default_cyberpunk",
        "(cyberpunk engineer), glowing tattoos, neon visor, dark synthetic jacket",
        &["cyberpunk"],
        "(cyberpunk engineer), glowing tattoos, neon visor",
        "Cyberpunk character with futuristic elements and glowing features",
    ),
    (
        "default_space",
        "abandoned space station, flickering lights, zero gravity, floating debris, eerie silence",
        &["space"],
        "abandoned space station, flickering lights, zero gravity",
        "Atmospheric space environment with abandoned technology",
    ),
];

/// Data folders whose writes are refused: a backup has been restored into
/// them and the app still holds the library as it was before. Any save
/// from that old copy (a card drag, a timer, a setting) would write it over
/// the restored files.
static HELD: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

fn held_list() -> std::sync::MutexGuard<'static, Vec<PathBuf>> {
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

/// Refuse every `Store::write_file` (and so every JSON save) inside `data`
/// until `release_writes`.
pub fn hold_writes(data: &Path) {
    let mut list = held_list();
    if !list.iter().any(|d| d == data) {
        list.push(data.to_path_buf());
    }
}

pub fn release_writes(data: &Path) {
    held_list().retain(|d| d != data);
}

/// Whether writes to `path` (a data folder or a file in one) are refused.
/// Never on a thread inside `while_held`.
pub fn held(path: &Path) -> bool {
    !EXEMPT.with(|e| e.get().is_some()) && held_list().iter().any(|d| path.starts_with(d))
}

thread_local! {
    /// Some(writes so far) while this thread runs `while_held`.
    static EXEMPT: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// Run `f` (the restore) on this thread with its writes let through while
/// every other thread's are refused. Returns `f`'s answer and how many
/// files it wrote, so a failure that wrote nothing can release the hold.
pub fn while_held<R>(f: impl FnOnce() -> R) -> (R, usize) {
    EXEMPT.with(|e| e.set(Some(0)));
    let r = f();
    let wrote = EXEMPT.with(|e| e.take()).unwrap_or(0);
    (r, wrote)
}

/// What `startup` changed, for the log and the user.
#[derive(Debug, Default, PartialEq)]
pub struct StartupReport {
    pub created: Vec<String>,
    pub migrated: Vec<String>,
    /// `.txt` snippets left as they are, each with the reason.
    pub skipped: Vec<String>,
}

pub struct Store {
    pub data: PathBuf,
}

impl Store {
    pub fn new(data: impl Into<PathBuf>) -> Self {
        Store { data: data.into() }
    }

    pub fn snippets_dir(&self) -> PathBuf {
        self.data.join("snippets")
    }

    /// Hold `promptwaffle.lock` in the data folder for as long as the
    /// returned file is kept: `Ok(None)` when another copy of the app holds
    /// it. Two copies on one library each saved their own boards over the
    /// other's. The system lets go of the lock when the app ends, even
    /// after a crash, so a stale file never blocks.
    pub fn lock(&self) -> Result<Option<fs::File>> {
        fs::create_dir_all(&self.data)?;
        let file = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.data.join("promptwaffle.lock"))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(file)),
            Err(fs::TryLockError::WouldBlock) => Ok(None),
            Err(fs::TryLockError::Error(e)) => Err(e),
        }
    }

    /// `snippets/<rel>`, refusing anything that would leave the folder.
    pub fn resolve(&self, rel: &str) -> Result<PathBuf> {
        let rel = rel.replace('\\', "/");
        let rel = rel.trim_matches('/');
        let mut out = self.snippets_dir();
        for part in rel.split('/').filter(|p| !p.is_empty()) {
            match Path::new(part).components().next() {
                Some(Component::Normal(_)) if !part.contains(':') => out.push(part),
                _ => return Err(invalid(format!("not allowed in a path: {part}"))),
            }
        }
        Ok(out)
    }

    pub(crate) fn write_json(path: &Path, value: &Value) -> Result<()> {
        Self::write_file(path, to_json(value).as_bytes())
    }

    /// Write `<path>.tmp`, flush it to the disk, then rename it over `path`:
    /// a crash or a power cut leaves the old file or the new one, never a
    /// half-written or empty one (without the flush the rename can reach
    /// the disk before the bytes do). Refused inside a data folder that
    /// `hold_writes` holds (a backup restored, the app not yet reloaded).
    pub fn write_file(path: &Path, bytes: &[u8]) -> Result<()> {
        if held(path) {
            return Err(io::Error::other(
                "Not saved: a backup was just restored. Reload first.",
            ));
        }
        EXEMPT.with(|e| e.set(e.get().map(|n| n + 1)));
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut name = path.file_name().unwrap_or_default().to_owned();
        name.push(".tmp");
        let tmp = path.with_file_name(name);
        let written = (|| {
            use std::io::Write;
            let mut f = fs::File::create(&tmp)?;
            f.write_all(bytes)?;
            f.sync_all()
        })();
        if let Err(e) = written {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
        // An antivirus or indexer that has the old file open makes the
        // rename fail for a moment on Windows: try again before giving up,
        // and never leave the .tmp behind.
        let mut tries = 0;
        loop {
            match fs::rename(&tmp, path) {
                Ok(()) => return Ok(()),
                Err(_) if tries < 3 => {
                    tries += 1;
                    std::thread::sleep(std::time::Duration::from_millis(50 * tries));
                }
                Err(e) => {
                    let _ = fs::remove_file(&tmp);
                    return Err(e);
                }
            }
        }
    }

    /// Copies `path` into the folder `into` as `<name> (damaged <time>).txt`,
    /// so a file the app could not read is still there after the app writes
    /// a new one. Not `.json`, so nothing reads the copy as data (the comic's
    /// "cannot be read" list, the backup check); the time (UTC) in the name,
    /// so a later damage never replaces an earlier copy.
    pub fn set_aside(path: &Path, into: &Path) -> Result<PathBuf> {
        let to = Self::damaged_path(path, into)?;
        fs::copy(path, &to)?;
        Ok(to)
    }

    /// `set_aside`, moving the file instead of copying it.
    pub fn move_aside(path: &Path, into: &Path) -> Result<PathBuf> {
        let to = Self::damaged_path(path, into)?;
        fs::rename(path, &to)?;
        Ok(to)
    }

    fn damaged_path(path: &Path, into: &Path) -> Result<PathBuf> {
        fs::create_dir_all(into)?;
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let t = iso_time(now_ms());
        let when = format!("{} {}", &t[..10], t[11..19].replace(':', "-"));
        let mut n = 1;
        loop {
            let name = match n {
                1 => format!("{stem} (damaged {when}).txt"),
                _ => format!("{stem} (damaged {when}, {n}).txt"),
            };
            if !into.join(&name).exists() {
                return Ok(into.join(name));
            }
            n += 1;
        }
    }

    pub(crate) fn read_object(path: &Path) -> Result<Map<String, Value>> {
        match serde_json::from_str(&fs::read_to_string(path)?)? {
            Value::Object(map) => Ok(map),
            _ => Err(invalid(format!("{} is not a JSON object", path.display()))),
        }
    }

    /// The writes made at start. On the first start (no
    /// `boards/Default Board.json` yet): that file, the Start Here folder and
    /// its three snippets. On every start: `.txt` snippets at the top of
    /// `snippets/` converted to JSON.
    ///
    /// Electron made Start Here and any missing default snippet on every
    /// start, so a starter snippet that was deleted, moved or in a renamed
    /// folder came back each time. They are the user's to organize.
    pub fn startup(&self) -> Result<StartupReport> {
        let mut report = StartupReport::default();
        let start_here = self.snippets_dir().join("Start Here");
        fs::create_dir_all(self.snippets_dir())?;

        let default_board = self.data.join("boards").join("Default Board.json");
        let first_run = !default_board.exists();
        if first_run {
            fs::create_dir_all(&start_here)?;
            let now = iso_time(now_ms());
            let card = |id: &str, file: &str, x: i64, y: i64, w: i64, h: i64, color: &str| {
                json!({
                    "id": id, "snippetPath": format!("snippets/Start Here/{file}"),
                    "x": x, "y": y, "width": w, "height": h, "locked": false, "color": color,
                })
            };
            let board = json!({
                "id": "board-default",
                "name": "Default Board",
                "tags": [],
                "cards": [
                    card("card-default-photorealistic", "default_photorealistic.json", 100, 100, 457, 152, "#E74C3C"),
                    card("card-default-cyberpunk", "default_cyberpunk.json", 572, 101, 352, 129, "#3498DB"),
                    card("card-default-space", "default_space.json", 936, 96, 372, 79, "#2ECC71"),
                ],
                "groups": [],
                "images": [],
                "createdAt": now,
                "modifiedAt": now,
            });
            Self::write_json(&default_board, &board)?;
            report.created.push("boards/Default Board.json".into());
        }

        // A default snippet counts as present if its file parses and has an id.
        let present = |id: &str| {
            Self::read_object(&start_here.join(format!("{id}.json"))).is_ok_and(|m| {
                m.get("id")
                    .is_some_and(|v| !v.is_null() && v != "" && v != false)
            })
        };
        let missing: Vec<_> = DEFAULT_SNIPPETS
            .iter()
            .filter(|s| first_run && !present(s.0))
            .collect();
        let base = now_ms();
        for (i, (id, text, tags, title, description)) in missing.into_iter().enumerate() {
            let at = base + i as i64;
            let snippet = json!({
                "id": id, "text": text, "tags": tags, "title": title,
                "description": description, "category": "Start Here", "version": "1.0",
                "created": at, "modified": at,
            });
            Self::write_json(&start_here.join(format!("{id}.json")), &snippet)?;
            report
                .created
                .push(format!("snippets/Start Here/{id}.json"));
        }

        for entry in fs::read_dir(self.snippets_dir())?.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !(name.ends_with(".txt") && entry.path().is_file()) {
                continue;
            }
            let json_name = name.replacen(".txt", "", 1) + ".json";
            // Never over a snippet already there (Electron replaced it and
            // deleted the .txt), and one file that cannot be read leaves
            // the rest to be converted (it stopped the whole start).
            if self.snippets_dir().join(&json_name).exists() {
                report.skipped.push(format!("{name}: {json_name} is already there"));
                continue;
            }
            let content = match fs::read_to_string(entry.path()) {
                Ok(c) => c,
                Err(e) => {
                    report.skipped.push(format!("{name}: {e}"));
                    continue;
                }
            };
            let parsed = crate::txt::parse_snippet_text_file(&content);
            let Some(text) = parsed["text"].as_str() else {
                continue;
            };
            let title = match parsed["title"].as_str() {
                Some(t) if !t.is_empty() => t.to_string(),
                _ => prefix(text, 50),
            };
            let snippet = json!({
                "id": format!("snippet_{}_{}", now_ms(), random_base36(9)),
                "text": text,
                "tags": parsed["tags"],
                "created": parsed["created"],
                "modified": now_ms(),
                "title": title,
                "description": "",
                "category": "",
                "version": "1.0",
            });
            Self::write_json(&self.snippets_dir().join(&json_name), &snippet)?;
            fs::remove_file(entry.path())?;
            report.migrated.push(name);
        }
        Ok(report)
    }

    /// New snippet `snippet_<ms>.json` in `folder` ("" for the top level).
    /// Returns its path relative to `snippets/`, '/'-joined.
    pub fn create_snippet(&self, folder: &str, text: &str, tags: &str) -> Result<String> {
        let text = text.trim();
        if text.is_empty() {
            return Err(invalid("Please enter snippet text"));
        }
        let dir = self.resolve(folder)?;
        let mut at = now_ms();
        while dir.join(format!("snippet_{at}.json")).exists() {
            at += 1;
        }
        let snippet = json!({
            "id": format!("snippet_{at}"),
            "text": text,
            "tags": split_tags_create(tags),
            "created": at,
            "modified": at,
            "title": prefix(text, 50),
            "description": "",
            "category": folder,
            "version": "1.0",
        });
        Self::write_json(&dir.join(format!("snippet_{at}.json")), &snippet)?;
        Ok(join_rel(folder, &format!("snippet_{at}.json")))
    }

    /// Wildcard Studio's Save Snippet (saveAsSnippet): `<name>_<ms>.json`
    /// in `folder` (a tree path, "" for the root), the prompt as it is,
    /// tags split on commas and trimmed (empty ones kept, as Electron does).
    /// Returns the new snippet's path relative to snippets/.
    pub fn save_studio_snippet(
        &self,
        folder: &str,
        name: &str,
        text: &str,
        tags: &str,
    ) -> Result<String> {
        let dir = self.resolve(folder)?;
        let at = now_ms();
        let file = format!("{}_{at}.json", crate::wildcards::file_safe(name, false));
        let tags = split_tags_create(tags);
        let snippet = json!({
            "id": format!("snippet_{at}"),
            "text": text,
            "tags": tags,
            "created": at,
            "modified": at,
            "title": name,
            "description": "Generated with PromptKit",
            "category": folder,
            "version": "1.0",
        });
        Self::write_json(&dir.join(&file), &snippet)?;
        Ok(join_rel(folder, &file))
    }

    /// Save from the edit dialog: new text and tags, `modified` now; every
    /// other field and the key order stay as they were.
    pub fn update_snippet(&self, rel: &str, text: &str, tags: &str) -> Result<()> {
        let text = text.trim();
        if text.is_empty() {
            return Err(invalid("Please enter snippet text"));
        }
        let path = self.resolve(rel)?;
        let mut map = Self::read_object(&path)?;
        map.insert("text".into(), json!(text));
        map.insert("tags".into(), json!(merge_tags_edit(tags, text)));
        map.insert("modified".into(), json!(now_ms()));
        Self::write_json(&path, &Value::Object(map))
    }

    /// Copy beside the original as `snippet_<ms>.json` with a new id and
    /// times. (Electron only showed "coming soon" here.)
    pub fn duplicate_snippet(&self, rel: &str) -> Result<String> {
        let path = self.resolve(rel)?;
        let mut map = Self::read_object(&path)?;
        let dir = path.parent().ok_or_else(|| invalid("no folder"))?;
        let mut at = now_ms();
        while dir.join(format!("snippet_{at}.json")).exists() {
            at += 1;
        }
        map.insert("id".into(), json!(format!("snippet_{at}")));
        map.insert("created".into(), json!(at));
        map.insert("modified".into(), json!(at));
        Self::write_json(&dir.join(format!("snippet_{at}.json")), &Value::Object(map))?;
        let rel = rel.replace('\\', "/");
        let folder = rel.rsplit_once('/').map_or("", |(f, _)| f);
        Ok(join_rel(folder, &format!("snippet_{at}.json")))
    }

    /// Delete a snippet or board file under `snippets/`. (Electron's board
    /// delete looked under `boards/` and missed the file.)
    pub fn delete_file(&self, rel: &str) -> Result<()> {
        let path = self.resolve(rel)?;
        if path == self.snippets_dir() || !path.is_file() {
            return Err(invalid(format!("no such file: {rel}")));
        }
        fs::remove_file(path)
    }

    /// Delete a folder and everything in it. (Electron called an API that
    /// did not exist, so this always failed there.)
    pub fn delete_folder(&self, rel: &str) -> Result<()> {
        let path = self.resolve(rel)?;
        if path == self.snippets_dir() || !path.is_dir() {
            return Err(invalid(format!("no such folder: {rel}")));
        }
        fs::remove_dir_all(path)
    }

    /// New folder `name` inside `parent` ("" for the top level). Refuses a
    /// name that is taken.
    pub fn create_folder(&self, parent: &str, name: &str) -> Result<String> {
        let name = name.trim();
        check_folder_name(name)?;
        let rel = join_rel(parent, name);
        let path = self.resolve(&rel)?;
        // Not Electron's silent mkdir: "Created folder" for one that was
        // already there (in any case, on Windows) made nothing.
        if path.exists() {
            return Err(invalid(format!("A folder named \"{name}\" already exists here")));
        }
        fs::create_dir_all(path)?;
        Ok(rel)
    }
}

impl Store {
    /// Rename folder `rel` where it is, and point board cards inside it at
    /// the new paths. Refuses an empty name, a slash, and a name another
    /// folder beside it has (a change of case alone is fine).
    pub fn rename_folder(&self, rel: &str, name: &str) -> Result<String> {
        let name = name.trim();
        check_folder_name(name)?;
        let src = norm(rel);
        let parent = src.rsplit_once('/').map_or("", |(p, _)| p);
        let new_rel = join_rel(parent, name);
        if new_rel == src {
            return Ok(src);
        }
        let from = self.resolve(&src)?;
        if from == self.snippets_dir() || !from.is_dir() {
            return Err(invalid(format!("no such folder: {src}")));
        }
        let to = self.resolve(&new_rel)?;
        if to.exists() && new_rel.to_lowercase() != src.to_lowercase() {
            return Err(invalid(format!("A folder named \"{name}\" already exists here")));
        }
        fs::rename(from, to)?;
        let prefix = format!("{src}/");
        self.rewrite_card_paths(|p| {
            p.strip_prefix(&prefix)
                .map(|rest| format!("{new_rel}/{rest}"))
        })?;
        Ok(new_rel)
    }

    /// Move a snippet file into `target` ("" = top level), as a sidebar drop
    /// does (`handleSnippetDrop`), and point board cards at its new path.
    /// `Ok(None)` when it is already there. Refuses to overwrite a file of
    /// the same name (Electron's rename replaced it silently).
    pub fn move_snippet(&self, rel: &str, target: &str) -> Result<Option<String>> {
        let Some(new_rel) = self.move_file(rel, target)? else {
            return Ok(None);
        };
        let old = norm(rel);
        self.rewrite_card_paths(|p| (p == old).then(|| new_rel.clone()))?;
        Ok(Some(new_rel))
    }

    /// Move a board file into `target` (`handleBoardDrop`). Electron finds
    /// each board's file again from the tree on load, so nothing else moves.
    pub fn move_board(&self, rel: &str, target: &str) -> Result<Option<String>> {
        self.move_file(rel, target)
    }

    fn move_file(&self, rel: &str, target: &str) -> Result<Option<String>> {
        let from = self.resolve(rel)?;
        if from == self.snippets_dir() || !from.is_file() {
            return Err(invalid(format!("no such file: {rel}")));
        }
        let name = norm(rel).rsplit('/').next().unwrap_or_default().to_string();
        let new_rel = join_rel(target, &name);
        let to = self.resolve(&new_rel)?;
        if to == from {
            return Ok(None);
        }
        if to.exists() {
            return Err(invalid(format!("{new_rel} already exists")));
        }
        fs::create_dir_all(to.parent().ok_or_else(|| invalid("no folder"))?)?;
        fs::rename(from, to)?;
        Ok(Some(new_rel))
    }

    /// Move folder `src` into `target` ("" = top level), `handleFolderDrop`,
    /// and point board cards inside it at the new paths. `Ok(None)` when it
    /// is already there. Refuses a move into itself or below itself, and
    /// onto an existing folder of the same name.
    pub fn move_folder(&self, src: &str, target: &str) -> Result<Option<String>> {
        let (src, target) = (norm(src), norm(target));
        let from = self.resolve(&src)?;
        if from == self.snippets_dir() || !from.is_dir() {
            return Err(invalid(format!("no such folder: {src}")));
        }
        if target == src || target.starts_with(&format!("{src}/")) {
            return Err(invalid(
                "Cannot move a folder into itself or its subfolders",
            ));
        }
        let name = src.rsplit('/').next().unwrap_or_default();
        let new_rel = join_rel(&target, name);
        let to = self.resolve(&new_rel)?;
        if to == from {
            return Ok(None);
        }
        if to.exists() {
            return Err(invalid(format!("{new_rel} already exists")));
        }
        fs::create_dir_all(to.parent().ok_or_else(|| invalid("no folder"))?)?;
        fs::rename(from, to)?;
        let prefix = format!("{src}/");
        self.rewrite_card_paths(|p| {
            p.strip_prefix(&prefix)
                .map(|rest| format!("{new_rel}/{rest}"))
        })?;
        Ok(Some(new_rel))
    }

    /// Change board card `snippetPath`s wherever Electron keeps boards:
    /// board files under snippets/, `boards` in boards/app-state.json, and
    /// boards/boards.json. `f` gets each path with '/' separators and
    /// returns the new one, or None to leave it. Files with no change are
    /// not rewritten.
    fn rewrite_card_paths(&self, f: impl Fn(&str) -> Option<String>) -> Result<()> {
        fn cards(board: &mut Value, f: &dyn Fn(&str) -> Option<String>) -> bool {
            let mut changed = false;
            if let Some(list) = board.get_mut("cards").and_then(Value::as_array_mut) {
                for card in list {
                    let new = card
                        .get("snippetPath")
                        .and_then(Value::as_str)
                        .and_then(|p| f(&norm(p)));
                    if let Some(new) = new {
                        card["snippetPath"] = json!(new);
                        changed = true;
                    }
                }
            }
            changed
        }
        fn boards(list: Option<&mut Value>, f: &dyn Fn(&str) -> Option<String>) -> bool {
            let mut changed = false;
            for b in list.and_then(Value::as_array_mut).into_iter().flatten() {
                changed |= cards(b, f);
            }
            changed
        }
        fn walk(dir: &Path, f: &dyn Fn(&str) -> Option<String>) -> Result<()> {
            for e in fs::read_dir(dir)? {
                let path = e?.path();
                if path.is_dir() {
                    walk(&path, f)?;
                } else if path.extension().is_some_and(|x| x == "json") {
                    let Ok(map) = Store::read_object(&path) else {
                        continue;
                    };
                    let mut v = Value::Object(map);
                    if crate::model::Board::looks_like_board(&v) && cards(&mut v, f) {
                        Store::write_json(&path, &v)?;
                    }
                }
            }
            Ok(())
        }
        walk(&self.snippets_dir(), &f)?;
        let state = self.data.join("boards").join("app-state.json");
        if let Ok(map) = Self::read_object(&state) {
            let mut v = Value::Object(map);
            if boards(v.get_mut("boards"), &f) {
                Self::write_json(&state, &v)?;
            }
        }
        let list = self.data.join("boards").join("boards.json");
        if let Ok(text) = fs::read_to_string(&list) {
            if let Ok(mut v) = serde_json::from_str::<Value>(&text) {
                if boards(Some(&mut v), &f) {
                    Self::write_json(&list, &v)?;
                }
            }
        }
        Ok(())
    }
}

/// What a folder may be called. Windows drops a trailing dot or space
/// ("Lighting." is stored as "Lighting") and keeps names such as CON or
/// NUL for devices, so the folder on disk would not be the one the cards
/// point at; those are refused with the other characters Windows refuses.
fn check_folder_name(name: &str) -> Result<()> {
    if name.is_empty() {
        return Err(invalid("Please enter a folder name"));
    }
    if name.contains(['/', '\\']) {
        return Err(invalid("A folder name cannot contain / or \\"));
    }
    if let Some(c) = name.chars().find(|c| matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') || c.is_control()) {
        return Err(invalid(format!("A folder name cannot contain {c}")));
    }
    if name.ends_with(['.', ' ']) {
        return Err(invalid("A folder name cannot end with a dot or a space"));
    }
    let stem = name.split('.').next().unwrap_or("").trim_end().to_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit()
            && stem.as_bytes()[3] != b'0');
    if reserved {
        return Err(invalid(format!("\"{name}\" is a name Windows keeps for itself. Choose another name")));
    }
    Ok(())
}

/// A path with '/' separators and no leading or trailing '/'.
fn norm(p: &str) -> String {
    p.replace('\\', "/").trim_matches('/').to_string()
}

fn join_rel(folder: &str, name: &str) -> String {
    let folder = folder.replace('\\', "/");
    let folder = folder.trim_matches('/');
    if folder.is_empty() {
        name.to_string()
    } else {
        format!("{folder}/{name}")
    }
}

/// `Math.random().toString(36).substr(2, n)`: n random base-36 characters.
fn random_base36(n: usize) -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_i64(now_ms());
    let mut x = h.finish();
    (0..n)
        .map(|_| {
            let c = std::char::from_digit((x % 36) as u32, 36).unwrap();
            x /= 36;
            c
        })
        .collect()
}
