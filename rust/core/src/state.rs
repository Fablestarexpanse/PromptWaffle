//! `boards/app-state.json`: what the UI reads at startup, and the sidebar
//! fields it writes back. Boards and the rest of the file come in M2.

use crate::store::Store;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct StartupState {
    /// The board shown first. The Electron app takes the first board in the
    /// saved list and ignores `uiState.currentBoardId` (it never restores the
    /// last-open board); this mirrors that until boards are ported (M2).
    pub active_board_id: String,
    /// Folder paths ('/'-joined, as in `data-path`) left open last time.
    pub expanded_folders: Vec<String>,
    /// `settings.sortConfig`: field as picked in the Sort menu ("name",
    /// "modifiedAt", "createdAt"); only the direction changes the order,
    /// as in Electron, which sorts by name whatever the field.
    pub sort_field: String,
    pub sort_ascending: bool,
    /// `uiState.searchTerm`, the sidebar search left in the box last time.
    pub search_term: String,
}

/// The sidebar part of app-state.json the Rust app writes.
#[derive(Debug, Clone, PartialEq)]
pub struct SidebarState {
    pub expanded_folders: Vec<String>,
    pub search_term: String,
    pub sort_field: String,
    pub sort_ascending: bool,
}

fn app_state_path(data: &Path) -> PathBuf {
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
        active_board_id: v["boards"][0]["id"]
            .as_str()
            .unwrap_or("board-default")
            .to_string(),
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
    }
}
