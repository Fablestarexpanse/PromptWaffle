//! What the UI needs from `boards/app-state.json` at startup. The full file
//! (settings, autosave, etc.) is ported with snippet editing in M1.

use serde_json::Value;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct StartupState {
    /// The board shown first. The Electron app takes the first board in the
    /// saved list and ignores `uiState.currentBoardId` (it never restores the
    /// last-open board); this mirrors that until boards are ported (M2).
    pub active_board_id: String,
    /// Folder paths ('/'-joined, as in `data-path`) left open last time.
    pub expanded_folders: Vec<String>,
    pub sort_ascending: bool,
}

pub fn load_startup_state(data: &Path) -> StartupState {
    let v: Value = std::fs::read_to_string(data.join("boards").join("app-state.json"))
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
        sort_ascending: v["settings"]["sortConfig"]["direction"] != "desc",
    }
}
