//! `boards/app-state.json`: what the UI reads at startup, and the sidebar
//! fields it writes back. Boards are read by `board.rs`.

use crate::store::Store;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct StartupState {
    /// Folder paths ('/'-joined, as in `data-path`) left open last time.
    pub expanded_folders: Vec<String>,
    /// `settings.sortConfig`: field as picked in the Sort menu ("name",
    /// "modifiedAt", "createdAt"); only the direction changes the order,
    /// as in Electron, which sorts by name whatever the field.
    pub sort_field: String,
    pub sort_ascending: bool,
    /// `uiState.searchTerm`, the sidebar search left in the box last time.
    pub search_term: String,
    /// `tutorial.tutorialShown`: the first-run tour has been shown.
    pub tutorial_shown: bool,
    /// `tutorial.comicTutorialShown`: the Comic view's tour has been shown.
    pub comic_tutorial_shown: bool,
}

/// The sidebar part of app-state.json the Rust app writes.
#[derive(Debug, Clone, PartialEq)]
pub struct SidebarState {
    pub expanded_folders: Vec<String>,
    pub search_term: String,
    pub sort_field: String,
    pub sort_ascending: bool,
}

pub(crate) fn app_state_path(data: &Path) -> PathBuf {
    data.join("boards").join("app-state.json")
}

/// Write the sidebar fields into app-state.json, changing only
/// `uiState.expandedFolders`, `uiState.searchTerm` and `settings.sortConfig`;
/// every other field and the key order stay as they were. Electron saves
/// these only as a side effect of a board autosave, so they were often lost.
pub fn save_sidebar_state(data: &Path, s: &SidebarState) -> std::io::Result<()> {
    let path = app_state_path(data);
    let mut root = match Store::read_object(&path) {
        Ok(map) => map,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Map::new(),
        Err(e) => return Err(e),
    };
    let object = |m: &mut Map<String, Value>, k: &str| -> std::io::Result<()> {
        let v = m.entry(k.to_string()).or_insert_with(|| json!({}));
        if !v.is_object() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("app-state.json: {k} is not an object"),
            ));
        }
        Ok(())
    };
    object(&mut root, "uiState")?;
    object(&mut root, "settings")?;
    let ui = root["uiState"].as_object_mut().expect("checked");
    ui.insert("expandedFolders".into(), json!(s.expanded_folders));
    ui.insert("searchTerm".into(), json!(s.search_term));
    let settings = root["settings"].as_object_mut().expect("checked");
    let sort = settings.entry("sortConfig").or_insert_with(|| json!({}));
    if !sort.is_object() {
        *sort = json!({});
    }
    let sort = sort.as_object_mut().expect("just set");
    sort.insert("field".into(), json!(s.sort_field));
    sort.insert(
        "direction".into(),
        json!(if s.sort_ascending { "asc" } else { "desc" }),
    );
    Store::write_json(&path, &Value::Object(root))
}

pub fn load_startup_state(data: &Path) -> StartupState {
    let v: Value = std::fs::read_to_string(app_state_path(data))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null);
    StartupState {
        expanded_folders: v["uiState"]["expandedFolders"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|p| p.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default(),
        sort_field: v["settings"]["sortConfig"]["field"]
            .as_str()
            .unwrap_or("name")
            .to_string(),
        sort_ascending: v["settings"]["sortConfig"]["direction"] != "desc",
        search_term: v["uiState"]["searchTerm"]
            .as_str()
            .unwrap_or("")
            .to_string(),
        tutorial_shown: v["tutorial"]["tutorialShown"] == true,
        comic_tutorial_shown: v["tutorial"]["comicTutorialShown"] == true,
    }
}

/// Set `tutorial.tutorialShown` in app-state.json (and `currentTutorialStep`
/// to 0, as Electron's reset does), leaving every other field as it was.
/// Electron kept the flag in localStorage and wrote it here only with its
/// next board autosave.
pub fn save_tutorial_shown(data: &Path, shown: bool) -> std::io::Result<()> {
    save_tutorial(data, &[("tutorialShown", json!(shown)), ("currentTutorialStep", json!(0))])
}

/// Set `tutorial.comicTutorialShown`: the Comic view's tour opens by itself
/// only the first time the view is shown.
pub fn save_comic_tutorial_shown(data: &Path) -> std::io::Result<()> {
    save_tutorial(data, &[("comicTutorialShown", json!(true))])
}

/// App-wide choices made in the Settings dialog, kept in app-state.json's
/// `settings` object beside the sidebar's sort order.
#[derive(Debug, Clone, PartialEq)]
pub struct AppSettings {
    /// `settings.comicPageFormat`: the name of the page format a new comic's
    /// first page gets (see `comic::FORMATS`); empty is the usual page.
    pub page_format: String,
}

pub fn load_app_settings(data: &Path) -> AppSettings {
    let settings = Store::read_object(&app_state_path(data)).ok().and_then(|mut root| root.remove("settings")).unwrap_or(Value::Null);
    AppSettings {
        page_format: settings["comicPageFormat"].as_str().unwrap_or_default().to_string(),
    }
}

/// Write the field, leaving every other field of the file as it was (an
/// older file's `checkForUpdates` among them: nothing reads it since the
/// updater was removed in 2.1.0).
pub fn save_app_settings(data: &Path, s: &AppSettings) -> std::io::Result<()> {
    save_fields(data, "settings", &[("comicPageFormat", json!(s.page_format))])
}

/// The widths the panes were dragged to (app-state.json's `layout` object):
/// `pages`, `inspector`, `editSide`, `assistant`, in pixels; a missing one
/// keeps its usual width.
pub fn load_layout(data: &Path) -> Map<String, Value> {
    Store::read_object(&app_state_path(data)).ok()
        .and_then(|mut root| root.remove("layout"))
        .and_then(|v| match v { Value::Object(m) => Some(m), _ => None })
        .unwrap_or_default()
        .into_iter()
        .filter(|(k, v)| LAYOUT_KEYS.contains(&k.as_str()) && v.as_f64().is_some_and(|w| (0.0..=4000.0).contains(&w)))
        .collect()
}

const LAYOUT_KEYS: [&str; 4] = ["pages", "inspector", "editSide", "assistant"];

/// Keep the dragged widths; a key not in `widths` goes back to its usual width.
pub fn save_layout(data: &Path, widths: &Map<String, Value>) -> std::io::Result<()> {
    let fields: Vec<(&str, Value)> = LAYOUT_KEYS.iter()
        .map(|k| (*k, widths.get(*k).filter(|v| v.as_f64().is_some_and(|w| (0.0..=4000.0).contains(&w))).cloned().unwrap_or(Value::Null)))
        .collect();
    save_fields(data, "layout", &fields)
}

/// A choice kept as text in app-state.json's `settings` object, such as
/// Comic Edit's `editModelFile` (the redraw model) and `editInstructModel`
/// (`ideogram` or `fibo`); empty when none was made.
pub fn load_setting(data: &Path, key: &str) -> String {
    Store::read_object(&app_state_path(data)).ok()
        .and_then(|mut root| root.remove("settings"))
        .and_then(|s| s[key].as_str().map(String::from))
        .unwrap_or_default()
}

pub fn save_setting(data: &Path, key: &str, value: &str) -> std::io::Result<()> {
    save_fields(data, "settings", &[(key, json!(value))])
}

fn save_tutorial(data: &Path, fields: &[(&str, Value)]) -> std::io::Result<()> {
    save_fields(data, "tutorial", fields)
}

/// Set `fields` in the object `section` of app-state.json.
fn save_fields(data: &Path, section: &str, fields: &[(&str, Value)]) -> std::io::Result<()> {
    let path = app_state_path(data);
    let mut root = match Store::read_object(&path) {
        Ok(map) => map,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Map::new(),
        Err(e) => return Err(e),
    };
    let t = root.entry(section).or_insert_with(|| json!({}));
    if !t.is_object() {
        *t = json!({});
    }
    let t = t.as_object_mut().expect("just set");
    for (key, value) in fields {
        t.insert((*key).into(), value.clone());
    }
    Store::write_json(&path, &Value::Object(root))
}
