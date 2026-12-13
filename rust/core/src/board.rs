//! Boards as the Electron app has them in memory after startup
//! (src/bootstrap/state.js loadApplicationState, load-initial-data.js
//! populateSnippetCache, sidebar.js migrateBoardCardSnippetPaths), and the
//! compiled prompt (board/compiled-prompt.js).
//!
//! Boards stay JSON objects so fields this app does not know survive a save.

use crate::model::{Snippet, Tags};
use crate::store::{iso_time, now_ms};
use crate::tree::Entry;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::Path;

/// One card, read from its board's JSON with Electron's defaults applied
/// (`card.x || 50` and so on: 0 counts as missing, as in JS).
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub id: String,
    pub snippet_path: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub locked: bool,
    pub color: Option<String>,
    pub custom_text: Option<String>,
    /// `linkedTo`: the card this one is snapped onto the right end of.
    pub linked_to: Option<String>,
    /// `linkLocked`: the joint to `linked_to` is locked, so dragging either
    /// card moves both.
    pub link_locked: bool,
}

fn num_or(v: &Value, default: f64) -> f64 {
    match v.as_f64() {
        Some(n) if n != 0.0 && !n.is_nan() => n,
        _ => default,
    }
}

fn nonempty(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(String::from)
}

impl Card {
    pub fn from_value(v: &Value) -> Card {
        Card {
            id: v["id"].as_str().unwrap_or_default().to_string(),
            snippet_path: v["snippetPath"].as_str().unwrap_or_default().to_string(),
            x: num_or(&v["x"], 50.0),
            y: num_or(&v["y"], 50.0),
            width: num_or(&v["width"], 220.0),
            height: num_or(&v["height"], 120.0),
            locked: v["locked"].as_bool().unwrap_or(false),
            color: nonempty(&v["color"]),
            custom_text: nonempty(&v["customText"]),
            linked_to: nonempty(&v["linkedTo"]),
            link_locked: v["linkLocked"].as_bool().unwrap_or(false),
        }
    }

    /// Card colour on the board and in the compiled prompt.
    pub fn color_or_default(&self) -> &str {
        self.color.as_deref().unwrap_or("#40444b")
    }
}

/// `settings` and `uiState` fields the board view reads, with Electron's
/// DEFAULT_STATE values for missing ones.
#[derive(Debug, Clone, PartialEq)]
pub struct BoardSettings {
    pub show_card_colors: bool,
    pub show_compiled_colors: bool,
    /// None when the saved value is null or empty: the board keeps its CSS colour.
    pub background: Option<String>,
    pub compiled_expanded: bool,
    /// The live preview's folder (settings.monitoredFolder).
    pub monitored_folder: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Boards {
    /// Board objects in Electron's order: app-state's, then new board files.
    pub boards: Vec<Map<String, Value>>,
    /// Snippets keyed by their '/'-joined path under snippets/.
    pub snippets: HashMap<String, Snippet>,
    /// Snippet keys in tree order (for the path migration's first match).
    pub snippet_order: Vec<String>,
    pub settings: BoardSettings,
    /// Cards whose snippet is missing: Electron deletes them from the board
    /// and saves; this app leaves the files alone and does not draw them.
    pub orphans: Vec<String>,
}

fn default_card(id: &str, file: &str, x: i64, y: i64, w: i64, h: i64, color: &str) -> Value {
    json!({
        "id": id, "snippetPath": format!("snippets/Start Here/{file}"),
        "x": x, "y": y, "width": w, "height": h, "locked": false, "color": color,
    })
}

fn new_board(id: &str, name: &str, cards: Vec<Value>) -> Map<String, Value> {
    let now = iso_time(now_ms());
    let Value::Object(m) = json!({
        "id": id, "name": name, "tags": [], "cards": cards, "groups": [],
        "images": [], "createdAt": now, "modifiedAt": now,
    }) else {
        unreachable!()
    };
    m
}

fn array_or_empty(v: Option<&Value>) -> Value {
    match v {
        Some(Value::Array(a)) => Value::Array(a.clone()),
        _ => Value::Array(Vec::new()),
    }
}

impl Boards {
    /// Read app-state (or boards.json) and sync it with the board files in
    /// `tree`, as Electron's startup does. Reads only.
    pub fn load(data: &Path, tree: &[Entry]) -> Boards {
        let read = |name: &str| -> Option<Value> {
            let s = std::fs::read_to_string(data.join("boards").join(name)).ok()?;
            serde_json::from_str::<Value>(&s)
                .ok()
                .filter(Value::is_object)
        };
        let state = read("app-state.json")
            .or_else(|| read("boards.json"))
            .unwrap_or(Value::Null);

        let boards: Vec<Map<String, Value>> = state["boards"]
            .as_array()
            .map(|a| a.iter().filter_map(|b| b.as_object().cloned()).collect())
            .unwrap_or_default();
        // No saved board list (a first run): the board files decide.
        let fresh = boards.is_empty();

        let mut out = Boards {
            boards,
            snippets: HashMap::new(),
            snippet_order: Vec::new(),
            settings: settings(&state),
            orphans: Vec::new(),
        };
        out.sync_tree(tree);
        if fresh {
            // The default board leads, under the name its file gives it
            // (the starter library calls it "Night portrait"); with no
            // such file it is the three Start Here cards.
            let at = out
                .boards
                .iter()
                .position(|b| b["id"] == "board-default" || b["name"] == "Default Board");
            let first = match at {
                Some(i) => out.boards.remove(i),
                None => new_board(
                    "board-default",
                    "Default Board",
                    vec![
                        default_card(
                            "card-default-photorealistic",
                            "default_photorealistic.json",
                            100,
                            100,
                            457,
                            152,
                            "#E74C3C",
                        ),
                        default_card(
                            "card-default-cyberpunk",
                            "default_cyberpunk.json",
                            572,
                            101,
                            352,
                            129,
                            "#3498DB",
                        ),
                        default_card(
                            "card-default-space",
                            "default_space.json",
                            936,
                            96,
                            372,
                            79,
                            "#2ECC71",
                        ),
                    ],
                ),
            };
            out.boards.insert(0, first);
        }
        if !out
            .boards
            .iter()
            .any(|b| b["id"] == "board-default" || b["name"] == "Default Board")
        {
            out.boards
                .push(new_board("board-default", "Default Board", Vec::new()));
        }
        out.migrate_card_paths();
        out
    }

    /// populateSnippetCache: snippets into the map; each board file replaces
    /// the cards, groups, tags and images of the board with the same name,
    /// or is added at the end.
    fn sync_tree(&mut self, tree: &[Entry]) {
        for e in tree {
            match e {
                Entry::Snippet { path, snippet, .. } => {
                    let key = path.replace('\\', "/");
                    if self.snippets.insert(key.clone(), snippet.clone()).is_none() {
                        self.snippet_order.push(key);
                    }
                }
                Entry::Board { path, board, .. } => {
                    let content = serde_json::to_value(board).unwrap_or(Value::Null);
                    let file_path = Value::String(path.clone());
                    // The file's id first, its name only when no loaded board
                    // has that id: two boards of one name each keep their
                    // own cards (by name alone, the second file's cards
                    // replaced the first board's).
                    let at = self
                        .boards
                        .iter()
                        .position(|b| b.get("id").is_some() && b.get("id") == content.get("id"))
                        .or_else(|| {
                            self.boards
                                .iter()
                                .position(|b| b.get("name") == content.get("name"))
                        });
                    if let Some(existing) = at.map(|i| &mut self.boards[i]) {
                        for k in ["cards", "groups", "tags", "images"] {
                            existing.insert(k.into(), array_or_empty(content.get(k)));
                        }
                        existing.insert("filePath".into(), file_path);
                    } else {
                        let now = iso_time(now_ms());
                        let pick = |k: &str, d: Value| match content.get(k) {
                            Some(v) if v.as_str().is_some_and(|s| !s.is_empty()) => v.clone(),
                            _ => d,
                        };
                        let mut b = Map::new();
                        b.insert(
                            "id".into(),
                            pick("id", json!(format!("board-{}", now_ms()))),
                        );
                        b.insert("name".into(), pick("name", json!("Untitled Board")));
                        b.insert("tags".into(), array_or_empty(content.get("tags")));
                        b.insert("cards".into(), array_or_empty(content.get("cards")));
                        b.insert("groups".into(), array_or_empty(content.get("groups")));
                        b.insert("images".into(), array_or_empty(content.get("images")));
                        b.insert("createdAt".into(), pick("createdAt", json!(now)));
                        b.insert("modifiedAt".into(), pick("modifiedAt", json!(now)));
                        b.insert("filePath".into(), file_path);
                        self.boards.push(b);
                    }
                }
                Entry::Folder { children, .. } => self.sync_tree(children),
            }
        }
    }

    /// migrateBoardCardSnippetPaths, in memory only: a card whose path is
    /// not a snippet key takes the first key equal to it or ending in
    /// "/" + it. Cards still unmatched are listed in `orphans`.
    fn migrate_card_paths(&mut self) {
        let mut orphans = Vec::new();
        for b in &mut self.boards {
            let Some(Value::Array(cards)) = b.get_mut("cards") else {
                continue;
            };
            for card in cards {
                let Some(p) = card.get("snippetPath").and_then(Value::as_str) else {
                    orphans.push(String::new());
                    continue;
                };
                if self.snippets.contains_key(p) {
                    continue;
                }
                let n = p.replace('\\', "/");
                let tail = format!("/{n}");
                match self
                    .snippet_order
                    .iter()
                    .find(|k| k.ends_with(&tail) || **k == n)
                {
                    Some(k) => card["snippetPath"] = Value::String(k.clone()),
                    None => orphans.push(p.to_string()),
                }
            }
        }
        self.orphans = orphans;
    }

    /// Take the cards whose snippet is missing off their boards (they are
    /// never drawn, so they could not be removed by hand) and empty
    /// `orphans`. Returns each board's name with how many it lost. Only for
    /// a library read without errors: a snippet that could not be read is
    /// not gone.
    pub fn remove_orphans(&mut self) -> Vec<(String, usize)> {
        let mut removed = Vec::new();
        for b in &mut self.boards {
            let name = b.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("Untitled Board").to_string();
            let Some(Value::Array(cards)) = b.get_mut("cards") else {
                continue;
            };
            let before = cards.len();
            cards.retain(|c| c.get("snippetPath").and_then(Value::as_str).is_some_and(|p| self.snippets.contains_key(p)));
            if cards.len() < before {
                removed.push((name, before - cards.len()));
            }
        }
        self.orphans.clear();
        if !removed.is_empty() {
            self.prune_links();
        }
        removed
    }

    /// The board shown at startup: Electron takes the first one.
    pub fn first_id(&self) -> String {
        self.boards
            .first()
            .and_then(|b| b["id"].as_str())
            .unwrap_or("board-default")
            .to_string()
    }

    pub fn get(&self, id: &str) -> Option<&Map<String, Value>> {
        self.boards.iter().find(|b| b["id"] == id)
    }

    /// Cards of a board that have a snippet, in board order, with it.
    pub fn renderable<'a>(&'a self, board: &Map<String, Value>) -> Vec<(Card, &'a Snippet)> {
        cards(board)
            .into_iter()
            .filter_map(|c| {
                let s = self.snippets.get(&c.snippet_path)?;
                Some((c, s))
            })
            .collect()
    }

    /// The prompt's parts, in order: (text, colour, joined). `joined` is
    /// true when the part continues a snapped chain, so it follows the part
    /// before it with a space instead of a comma. Cards with no text are
    /// left out (a chain carries on past them).
    pub fn compiled(&self, board: &Map<String, Value>) -> Vec<(String, String, bool)> {
        self.ordered(board)
            .into_iter()
            .map(|(c, text, joined)| (text, c.color_or_default().to_string(), joined))
            .collect()
    }

    /// Ids of the cards that reach the compiled prompt, in prompt order: the
    /// order badges on the board.
    pub fn compile_order(&self, board: &Map<String, Value>) -> Vec<String> {
        self.ordered(board)
            .into_iter()
            .map(|(c, _, _)| c.id)
            .collect()
    }

    /// Prompt order. Snapped cards make one phrase (Ronan, 2026-12-05): a
    /// chain is placed by its first card and read left to right along its
    /// links. Chains and loose cards are read in rows, top to bottom, then
    /// left to right; a row is every card whose top is less than ROW_BAND
    /// below the row's first (highest) card, so the order never depends on
    /// which pair is compared first.
    fn ordered(&self, board: &Map<String, Value>) -> Vec<(Card, String, bool)> {
        let all = cards(board);
        let links = joints(&all);
        let mut heads: Vec<&Card> = all
            .iter()
            .filter(|c| !links.iter().any(|(_, r)| *r == c.id))
            .collect();
        heads.sort_by(|a, b| a.y.total_cmp(&b.y));
        let mut rows: Vec<Vec<&Card>> = Vec::new();
        for c in heads {
            match rows.last_mut() {
                Some(row) if c.y - row[0].y < ROW_BAND => row.push(c),
                _ => rows.push(vec![c]),
            }
        }
        let mut out = Vec::new();
        for mut row in rows {
            row.sort_by(|a, b| a.x.total_cmp(&b.x));
            for head in row {
                let mut first = true;
                for id in std::iter::once(head.id.clone()).chain(chain_after(&all, &head.id)) {
                    let Some(c) = all.iter().find(|c| c.id == id) else {
                        continue;
                    };
                    let Some(text) = self.text_of(c) else {
                        continue;
                    };
                    out.push((c.clone(), text, !first));
                    first = false;
                }
            }
        }
        out
    }

    /// The text a card puts in the prompt: its own, else its snippet's.
    fn text_of(&self, c: &Card) -> Option<String> {
        let s = self.snippets.get(&c.snippet_path)?;
        c.custom_text
            .clone()
            .or_else(|| s.text.clone().filter(|t| !t.is_empty()))
    }
}

/// How far below a row's first card another card's top may sit and still
/// be read in that row.
pub const ROW_BAND: f64 = 30.0;

/// The cards of a board object.
pub fn cards(board: &Map<String, Value>) -> Vec<Card> {
    board
        .get("cards")
        .and_then(Value::as_array)
        .map(|a| a.iter().map(Card::from_value).collect())
        .unwrap_or_default()
}

/// A board's tags as text (non-string tags as JSON, like JS would print most).
pub fn board_tags(board: &Map<String, Value>) -> Vec<String> {
    board
        .get("tags")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|t| {
                    t.as_str()
                        .map(String::from)
                        .unwrap_or_else(|| t.to_string())
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Snippet tags for a card header: only a list counts, as in renderBoard.
pub fn card_tags(s: &Snippet) -> &[String] {
    match &s.tags {
        Some(Tags::List(l)) => l,
        _ => &[],
    }
}

fn settings(state: &Value) -> BoardSettings {
    let s = &state["settings"];
    let flag = |v: &Value| v.as_bool().unwrap_or(true);
    BoardSettings {
        show_card_colors: flag(&s["showCardColors"]),
        show_compiled_colors: flag(&s["showCompiledColors"]),
        background: match s.get("boardBackgroundColor") {
            None => Some("#2F3136".into()),
            Some(v) => nonempty(v),
        },
        compiled_expanded: state["uiState"]["compiledPromptExpanded"] == true,
        monitored_folder: s["monitoredFolder"]
            .as_str()
            .filter(|f| !f.is_empty())
            .map(String::from),
    }
}

/// A number as JS would store it: integral values become JSON integers, so
/// `JSON.stringify` and this app print the same digits.
pub fn js_num(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 9_007_199_254_740_992.0 {
        json!(n as i64)
    } else {
        json!(n)
    }
}

impl Boards {
    /// A card object of a board, for editing in place.
    pub fn card_mut(&mut self, board_id: &str, card_id: &str) -> Option<&mut Map<String, Value>> {
        self.boards
            .iter_mut()
            .find(|b| b["id"] == board_id)?
            .get_mut("cards")?
            .as_array_mut()?
            .iter_mut()
            .find(|c| c["id"] == card_id)?
            .as_object_mut()
    }

    /// removeCardFromBoard: take a card off the board and hand it back with
    /// its position; None if there is no such card.
    pub fn take_card(&mut self, board_id: &str, card_id: &str) -> Option<(usize, Value)> {
        let cards = self
            .boards
            .iter_mut()
            .find(|b| b["id"] == board_id)?
            .get_mut("cards")?
            .as_array_mut()?;
        let i = cards.iter().position(|c| c["id"] == card_id)?;
        let taken = cards.remove(i);
        self.prune_links();
        Some((i, taken))
    }

    /// saveApplicationState: boards/boards.json (the board list),
    /// boards/app-state.json, and every board that has a `filePath`, with
    /// Electron's eight board-file keys. app-state.json is edited in place
    /// (Electron rebuilt it), so fields this app does not know survive;
    /// the sidebar fields are saved on their own (state.rs).
    pub fn save(
        &self,
        data: &Path,
        current_board_id: &str,
        compiled_expanded: bool,
    ) -> std::io::Result<()> {
        use crate::store::Store;
        let list = Value::Array(self.boards.iter().cloned().map(Value::Object).collect());
        Store::write_json(&data.join("boards").join("boards.json"), &list)?;

        let path = crate::state::app_state_path(data);
        let mut root = match Store::read_object(&path) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => app_state_template(),
            Err(e) => return Err(e),
        };
        root.insert("timestamp".into(), json!(now_ms()));
        root.insert("boards".into(), list);
        let s = &self.settings;
        let section = |root: &mut Map<String, Value>, k: &str| -> std::io::Result<()> {
            let v = root.entry(k.to_string()).or_insert_with(|| json!({}));
            if v.is_object() {
                Ok(())
            } else {
                Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("app-state.json: {k} is not an object"),
                ))
            }
        };
        section(&mut root, "settings")?;
        section(&mut root, "uiState")?;
        let settings = root["settings"].as_object_mut().expect("checked");
        settings.insert("showCompiledColors".into(), json!(s.show_compiled_colors));
        settings.insert("showCardColors".into(), json!(s.show_card_colors));
        settings.insert("monitoredFolder".into(), json!(s.monitored_folder));
        settings.insert("boardBackgroundColor".into(), json!(s.background));
        let ui = root["uiState"].as_object_mut().expect("checked");
        ui.insert("currentBoardId".into(), json!(current_board_id));
        ui.insert("compiledPromptExpanded".into(), json!(compiled_expanded));
        Store::write_json(&path, &Value::Object(root))?;

        let store = Store::new(data);
        for b in &self.boards {
            let Some(fp) = b
                .get("filePath")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let rel = fp.replace(char::from(92), "/");
            let rel = rel.strip_prefix("snippets/").unwrap_or(&rel);
            let or_empty = |k: &str| match b.get(k) {
                Some(v) if truthy(v) => v.clone(),
                _ => json!([]),
            };
            let mut file = Map::new();
            for k in ["id", "name"] {
                if let Some(v) = b.get(k) {
                    file.insert(k.into(), v.clone());
                }
            }
            for k in ["tags", "cards", "groups", "images"] {
                file.insert(k.into(), or_empty(k));
            }
            for k in ["createdAt", "modifiedAt"] {
                if let Some(v) = b.get(k) {
                    file.insert(k.into(), v.clone());
                }
            }
            let path = store.resolve(rel)?;
            let text = crate::store::to_json(&Value::Object(file));
            // A board file that could not be read was left out of the
            // tree; this board's copy is written in its place, so the
            // unreadable one is kept first (in boards/damaged/, not under
            // snippets/, where a .txt would be read as a snippet), once a
            // session: a file that then cannot be replaced got a new copy
            // on every save.
            let unreadable = match std::fs::read_to_string(&path) {
                // Unchanged: each save wrote (and flushed) every board.
                Ok(old) if old == text => continue,
                Ok(old) => serde_json::from_str::<Value>(&old).is_err(),
                Err(e) => e.kind() != std::io::ErrorKind::NotFound,
            };
            if unreadable && first_set_aside(&path) {
                Store::set_aside(&path, &data.join("boards").join("damaged"))?;
            }
            Store::write_file(&path, text.as_bytes())?;
        }
        Ok(())
    }
}

/// True the first time it is asked about `path` in this run.
fn first_set_aside(path: &Path) -> bool {
    static DONE: std::sync::Mutex<Vec<std::path::PathBuf>> = std::sync::Mutex::new(Vec::new());
    let mut done = DONE.lock().unwrap_or_else(|e| e.into_inner());
    if done.iter().any(|p| p == path) {
        return false;
    }
    done.push(path.to_path_buf());
    true
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null | Value::Bool(false) => false,
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        _ => true,
    }
}

/// Which of `boards/app-state.json` and `boards/boards.json` are there but
/// cannot be used: not JSON, or (app-state) not an object whose `settings`
/// and `uiState` are objects. `Boards::load` reads such a file as absent;
/// every writer of app-state.json refuses to write over it, so until it is
/// moved (`set_aside_damaged`) no board, setting or tour flag can be saved.
pub fn damaged_in(data: &Path) -> Vec<&'static str> {
    let read = |name: &str| std::fs::read_to_string(data.join("boards").join(name)).ok().map(|s| serde_json::from_str::<Value>(&s).ok());
    let mut out = Vec::new();
    if let Some(state) = read("app-state.json") {
        let sound = state.as_ref().and_then(Value::as_object).is_some_and(|m| ["settings", "uiState"].iter().all(|k| m.get(*k).is_none_or(Value::is_object)));
        if !sound {
            out.push("app-state.json");
        }
    }
    if read("boards.json") == Some(None) {
        out.push("boards.json");
    }
    out
}

/// Moves each file `damaged_in` names to `<name> (damaged <time>).txt` in
/// `boards/` (`Store::move_aside`) and returns the names. Called at start,
/// before anything is loaded: the app then starts as it does with the file
/// missing (boards from their own files, default settings) and can save
/// again, and the old file is still there.
pub fn set_aside_damaged(data: &Path) -> std::io::Result<Vec<&'static str>> {
    let found = damaged_in(data);
    for name in &found {
        crate::store::Store::move_aside(&data.join("boards").join(name), &data.join("boards"))?;
    }
    Ok(found)
}

/// captureApplicationState's shape, for a data folder with no app-state.json.
fn app_state_template() -> Map<String, Value> {
    let Value::Object(m) = json!({
        "version": "1.0.0",
        "timestamp": 0,
        "boards": [],
        "settings": {
            "sortConfig": {"field": "name", "direction": "asc"},
            "showCompiledColors": true,
            "showCardColors": true,
            "autosaveEnabled": true,
            "autosaveInterval": 30000,
            "monitoredFolder": null,
            "boardBackgroundColor": "#2F3136"
        },
        "uiState": {
            "expandedFolders": [],
            "currentBoardId": null,
            "searchTerm": "",
            "compiledPromptExpanded": false
        },
        "tutorial": {"tutorialShown": false, "currentTutorialStep": 0},
        "performance": {
            "enableImageLazyLoading": true,
            "enableDOMPooling": true,
            "enableSearchDebouncing": true,
            "cacheSize": 50
        }
    }) else {
        unreachable!()
    };
    m
}

/// UI_CONSTANTS.CARD_COLOR_PALETTE.
pub const PALETTE: [&str; 15] = [
    "#E74C3C", "#3498DB", "#2ECC71", "#F39C12", "#9B59B6", "#1ABC9C", "#F1C40F", "#E91E63",
    "#FF5722", "#607D8B", "#8BC34A", "#FF9800", "#795548", "#9C27B0", "#00BCD4",
];

/// JS string length (UTF-16 code units).
fn js_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// Where a card of `w` x `h` goes when it is added without a drop point
/// (click or Enter on a snippet): the first spot, row by row from the top
/// left, that keeps a gap from every card already on a board `board_w`
/// wide. Below the lowest card when the rows are full.
pub fn free_spot(cards: &[Card], w: f64, h: f64, board_w: f64) -> (f64, f64) {
    const LEFT: f64 = 20.0;
    const TOP: f64 = 70.0; // clear of the board-name chip
    const GAP: f64 = 12.0;
    const STEP: f64 = 20.0;
    let fits = |x: f64, y: f64| {
        cards.iter().all(|c| {
            x + w + GAP <= c.x
                || c.x + c.width + GAP <= x
                || y + h + GAP <= c.y
                || c.y + c.height + GAP <= y
        })
    };
    let max_x = (board_w - w - LEFT).max(LEFT);
    let bottom = cards.iter().map(|c| c.y + c.height).fold(TOP, f64::max);
    let mut y = TOP;
    while y <= bottom {
        let mut x = LEFT;
        while x <= max_x {
            if fits(x, y) {
                return (x, y);
            }
            x += STEP;
        }
        y += STEP;
    }
    (LEFT, bottom + GAP)
}

/// calculateOptimalCardSize: a size from the text's longest line and line
/// count, 220x140 to 800x600.
pub fn optimal_card_size(text: &str) -> (i64, i64) {
    let (min_w, min_h, max_w, max_h) = (220.0_f64, 140.0_f64, 800.0_f64, 600.0_f64);
    if text.trim().is_empty() {
        return (min_w as i64, min_h as i64);
    }
    let (char_w, line_h, pad) = (7.5_f64, 17.0, 24.0);
    let lines: Vec<&str> = text.split('\n').collect();
    let longest = lines.iter().map(|l| js_len(l)).max().unwrap_or(0) as f64;
    let target = 40.0 * char_w + pad + 20.0;
    // Sized to the text: short snippets get small cards, long ones wrap at
    // about 40 characters (~344 px), so three new cards fit side by side on
    // a 1366 px window's board (was 70, ~570 px). Electron
    // used 70 characters as the minimum width.
    let width = max_w.min(min_w.max(target.min(longest * char_w + pad + 30.0)));
    let per_line = ((width - pad - 20.0) / char_w).floor();
    let total: f64 = lines
        .iter()
        .map(|l| {
            let n = js_len(l) as f64;
            if n <= per_line {
                1.0
            } else {
                (n / per_line).ceil()
            }
        })
        .sum();
    let height = max_h.min(min_h.max(36.0 + total * line_h + 20.0 + 32.0));
    ((width + 0.5).floor() as i64, (height + 0.5).floor() as i64)
}

impl Boards {
    /// Re-read the snippets from a fresh tree (after a sidebar write); the
    /// boards are left as they are.
    pub fn refresh_snippets(&mut self, tree: &[Entry]) {
        self.snippets.clear();
        self.snippet_order.clear();
        walk_snippets(tree, &mut self.snippets, &mut self.snippet_order);
    }

    /// addCardToBoard: a new card at (x, y), sized for its text, in the
    /// first palette colour the board does not use yet. None if the
    /// snippet or board is unknown.
    pub fn add_card(
        &mut self,
        board_id: &str,
        snippet_path: &str,
        x: f64,
        y: f64,
        id: String,
    ) -> Option<Value> {
        let text = {
            let s = self.snippets.get(snippet_path)?;
            s.text.clone().unwrap_or_default()
        };
        let board = self.boards.iter_mut().find(|b| b["id"] == board_id)?;
        let cards = board.entry("cards").or_insert_with(|| json!([]));
        if !cards.is_array() {
            *cards = json!([]);
        }
        let cards = cards.as_array_mut().expect("just made an array");
        let used: std::collections::HashSet<&str> = cards
            .iter()
            .filter_map(|c| c["color"].as_str())
            .filter(|c| !c.is_empty())
            .collect();
        let color = if used.len() >= PALETTE.len() {
            PALETTE[cards.len() % PALETTE.len()]
        } else {
            PALETTE
                .iter()
                .copied()
                .find(|c| !used.contains(c))
                .unwrap_or(PALETTE[0])
        };
        let (w, h) = optimal_card_size(&text);
        let card = json!({
            "id": id, "snippetPath": snippet_path, "x": js_num(x), "y": js_num(y),
            "width": w, "height": h, "locked": false, "color": color,
        });
        cards.push(card.clone());
        Some(card)
    }
}

fn walk_snippets(entries: &[Entry], map: &mut HashMap<String, Snippet>, order: &mut Vec<String>) {
    for e in entries {
        match e {
            Entry::Snippet { path, snippet, .. } => {
                let key = path.replace('\\', "/");
                if map.insert(key.clone(), snippet.clone()).is_none() {
                    order.push(key);
                }
            }
            Entry::Folder { children, .. } => walk_snippets(children, map, order),
            Entry::Board { .. } => {}
        }
    }
}

/// createNewBoard: check the name and tags as Electron does, write
/// `snippets/<folder>/<safe name>_<ms>.json`, and return the board with its
/// `filePath` (tree style: the folder path and the OS separator).
pub fn create_board_file(
    data: &Path,
    folder: &str,
    name: &str,
    tags_text: &str,
) -> std::io::Result<Map<String, Value>> {
    create_board_with(data, folder, name, tags_text, Vec::new())
}

/// "Save a copy": a new board under `name` holding `source`'s cards as they
/// are (places, colours, locks and snaps). Its reference images are not
/// copied: their files belong to the source board.
pub fn copy_board_file(
    data: &Path,
    source: &Map<String, Value>,
    name: &str,
    tags_text: &str,
) -> std::io::Result<Map<String, Value>> {
    let cards = source.get("cards").and_then(|c| c.as_array()).cloned().unwrap_or_default();
    create_board_with(data, "", name, tags_text, cards)
}

fn create_board_with(
    data: &Path,
    folder: &str,
    name: &str,
    tags_text: &str,
    cards: Vec<Value>,
) -> std::io::Result<Map<String, Value>> {
    let bad = |m: &str| std::io::Error::new(std::io::ErrorKind::InvalidInput, m.to_string());
    let name = name.trim();
    if name.is_empty() {
        return Err(bad("Please enter a board name"));
    }
    if js_len(name) > 100 {
        return Err(bad("Board name is too long (max 100 characters)"));
    }
    let tags: Vec<String> = tags_text
        .trim()
        .split(',')
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty() && js_len(t) <= 50)
        .collect();
    if tags.len() > 20 {
        return Err(bad("Too many tags (max 20)"));
    }
    let ms = now_ms();
    let now = iso_time(ms);
    let safe: String = name
        .chars()
        .flat_map(|c| {
            if c.is_ascii_alphanumeric() {
                vec![c.to_ascii_lowercase()]
            } else {
                vec!['_'; c.len_utf16()]
            }
        })
        .collect();
    let file = format!("{safe}_{ms}.json");
    let Value::Object(mut board) = json!({
        "id": format!("board-{ms}"), "name": name, "tags": tags, "cards": cards, "groups": [],
        "images": [], "createdAt": now, "modifiedAt": now,
    }) else {
        unreachable!()
    };
    let folder = folder.trim();
    let rel = if folder.is_empty() {
        file.clone()
    } else {
        format!("{folder}/{file}")
    };
    let store = crate::store::Store::new(data);
    let path = store.resolve(&rel)?;
    crate::store::Store::write_json(&path, &Value::Object(board.clone()))?;
    let tree_path = if folder.is_empty() {
        file
    } else {
        format!("{folder}{}{file}", std::path::MAIN_SEPARATOR)
    };
    board.insert("filePath".into(), json!(tree_path));
    Ok(board)
}

/// The compiled prompt as text (the element's textContent): phrases
/// joined by ",", the cards of a snapped chain by " ".
pub fn compiled_text(parts: &[(String, String, bool)]) -> String {
    let mut out = String::new();
    for (i, (text, _, joined)) in parts.iter().enumerate() {
        if i > 0 {
            out.push_str(if *joined { " " } else { "," });
        }
        out.push_str(text);
    }
    out
}

/// getPlainTextPrompt: whitespace runs to one space, trimmed.
pub fn plain_prompt(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// saveExportToFile's default name: letters, digits, spaces and '-' kept.
pub fn export_file_name(board_name: &str) -> String {
    let kept: String = board_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || c.is_whitespace() || *c == '-')
        .collect();
    let kept = kept.trim();
    format!("{}.md", if kept.is_empty() { "Untitled" } else { kept })
}

/// formatForObsidian, without generation parameters (the metadata panel is
/// not ported; with every field empty Electron leaves that section out too).
/// `local` is `new Date(created).toLocaleString()`.
pub fn export_markdown(
    board_name: &str,
    tags: &[String],
    compiled: &str,
    created_iso: &str,
    local: &str,
) -> String {
    let tag_list = if tags.is_empty() {
        "[]".to_string()
    } else {
        format!(
            "[{}]",
            tags.iter()
                .map(|t| format!("\"{t}\""))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    let tag_line = if tags.is_empty() {
        String::new()
    } else {
        format!(
            "**Tags:** {}\n\n",
            tags.iter()
                .map(|t| format!("#{t}"))
                .collect::<Vec<_>>()
                .join(" ")
        )
    };
    let prompt = if compiled.is_empty() {
        "*No prompt compiled*"
    } else {
        compiled
    };
    format!(
        "---\ntitle: \"{board_name}\"\ncreated: \"{created_iso}\"\ntags: {tag_list}\n---\n\n# \u{1F3A8} {board_name}\n\n> [!info] Export Info\n> **Created:** {local}\n> **Source:** PromptWaffle\n> **Type:** AI Image Generation Prompt\n\n{tag_line}\n## \u{1F4DD} Compiled Prompt\n\n> [!quote] Generated Prompt\n> {prompt}\n\n\n\n\n\n---\n\n"
    )
}

/// JS `substring` on UTF-16 offsets.
fn js_substring(s: &[u16], from: usize, to: usize) -> String {
    String::from_utf16_lossy(&s[from.min(s.len())..to.min(s.len())])
}

impl Boards {
    /// splitSelectedText: the UTF-16 range `start..end` of a card's text
    /// becomes `Cut Snippets/snippet_<ms>.json` and a new card 20 px down
    /// and right; the rest stays as the card's custom text, or the card
    /// goes if nothing is left. Returns the new snippet's path; the error
    /// is Electron's toast. The new card's colour is the first palette
    /// colour unlike the card's (Electron picks one at random).
    pub fn split_card(
        &mut self,
        data: &Path,
        board_id: &str,
        card_id: &str,
        (start, end): (usize, usize),
        ms: i64,
        new_card_id: String,
    ) -> Result<String, &'static str> {
        let board = self
            .boards
            .iter()
            .find(|b| b["id"] == board_id)
            .ok_or("No active board found")?;
        let card = board["cards"]
            .as_array()
            .and_then(|cs| cs.iter().find(|c| c["id"] == card_id))
            .and_then(|c| c.as_object())
            .cloned()
            .ok_or("Card not found in board")?;
        let path = card
            .get("snippetPath")
            .and_then(|p| p.as_str())
            .unwrap_or("");
        let snippet = self
            .snippets
            .get(path)
            .map(|s| serde_json::to_value(s).unwrap_or(Value::Null));
        let truthy = |v: Option<&Value>| {
            v.and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(String::from)
        };
        let text = truthy(card.get("customText"))
            .or_else(|| truthy(snippet.as_ref().and_then(|s| s.get("text"))))
            .ok_or("No text content found in card")?;
        let units: Vec<u16> = text.encode_utf16().collect();
        if end <= start || end > units.len() {
            return Err("Invalid text selection range");
        }
        let selected = js_substring(&units, start, end);
        let rest = format!(
            "{}{}",
            js_substring(&units, 0, start),
            js_substring(&units, end, units.len())
        );
        let rest = rest.trim();
        if selected.trim().is_empty() {
            return Err("Selected text is empty");
        }
        // `[...(snippet.tags || [])]`: a string spreads into characters.
        let tags: Vec<Value> = match snippet.as_ref().and_then(|s| s.get("tags")) {
            Some(Value::Array(a)) => a.clone(),
            Some(Value::String(s)) => s.chars().map(|c| json!(c.to_string())).collect(),
            _ => Vec::new(),
        };
        let category = truthy(snippet.as_ref().and_then(|s| s.get("category"))).unwrap_or_default();
        let title_end = units.len().min(start + 50).min(end);
        let rel = format!("Cut Snippets/snippet_{ms}.json");
        let file = json!({
            "id": format!("snippet_{ms}"), "text": selected, "tags": tags,
            "created": ms, "modified": ms,
            "title": js_substring(&units, start, title_end),
            "description": "", "category": category, "version": "1.0",
        });
        let store = crate::store::Store::new(data);
        store
            .resolve(&rel)
            .and_then(|p| crate::store::Store::write_json(&p, &file))
            .map_err(|_| "Error creating new snippet file")?;

        let old = card.get("color").and_then(|c| c.as_str()).unwrap_or("");
        let color = if PALETTE.contains(&old) {
            PALETTE
                .iter()
                .copied()
                .find(|c| *c != old)
                .unwrap_or(PALETTE[0])
        } else {
            PALETTE[0]
        };
        let plus20 = |k: &str| {
            card.get(k)
                .and_then(|v| v.as_f64())
                .map_or(Value::Null, |v| js_num(v + 20.0))
        };
        let mut new_card = Map::new();
        new_card.insert("id".into(), json!(new_card_id));
        new_card.insert("snippetPath".into(), json!(rel));
        new_card.insert("x".into(), plus20("x"));
        new_card.insert("y".into(), plus20("y"));
        for k in ["width", "height"] {
            if let Some(v) = card.get(k) {
                new_card.insert(k.into(), v.clone());
            }
        }
        new_card.insert("color".into(), json!(color));
        new_card.insert("locked".into(), json!(false));
        new_card.insert("customText".into(), json!(selected));

        let board = self
            .boards
            .iter_mut()
            .find(|b| b["id"] == board_id)
            .expect("found above");
        let cards = board
            .get_mut("cards")
            .and_then(|c| c.as_array_mut())
            .expect("found above");
        if rest.is_empty() {
            cards.retain(|c| c["id"] != card_id);
        } else if let Some(c) = cards
            .iter_mut()
            .find(|c| c["id"] == card_id)
            .and_then(|c| c.as_object_mut())
        {
            c.insert("customText".into(), json!(rest));
        }
        cards.push(Value::Object(new_card));
        Ok(rel)
    }

    /// Merge the card `right_id` into `left_id`, the card it is snapped
    /// onto: their texts become one new snippet in "Merged Snippets" (a
    /// space between, as a snapped pair reads in the prompt, with both
    /// snippets' tags), the left card shows it at both cards' width, the
    /// right card leaves the board and what was snapped onto it follows the
    /// merged card. The two original snippets stay in the library.
    pub fn merge_cards(
        &mut self,
        data: &Path,
        board_id: &str,
        left_id: &str,
        right_id: &str,
        ms: i64,
    ) -> Result<String, &'static str> {
        let cards = self
            .boards
            .iter()
            .find(|b| b["id"] == board_id)
            .and_then(|b| b["cards"].as_array())
            .ok_or("No active board found")?;
        let find = |id: &str| cards.iter().find(|c| c["id"] == id).ok_or("Card not found in board");
        let (left, right) = (find(left_id)?, find(right_id)?);
        let part = |c: &Value| {
            let snippet = self.snippets.get(c["snippetPath"].as_str().unwrap_or(""));
            let text = c["customText"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(String::from)
                .or_else(|| snippet.and_then(|s| s.text.clone()))
                .unwrap_or_default();
            let tags = snippet
                .and_then(|s| serde_json::to_value(s).ok())
                .and_then(|v| v["tags"].as_array().cloned())
                .unwrap_or_default();
            (text.trim().to_string(), tags)
        };
        let ((a, mut tags), (b, more)) = (part(left), part(right));
        if a.is_empty() || b.is_empty() {
            return Err("Both cards need text to merge");
        }
        for t in more {
            if !tags.contains(&t) {
                tags.push(t);
            }
        }
        let text = format!("{a} {b}");
        let width = left["width"].as_f64().unwrap_or(0.0) + right["width"].as_f64().unwrap_or(0.0);
        let rel = format!("Merged Snippets/snippet_{ms}.json");
        let file = json!({
            "id": format!("snippet_{ms}"), "text": text, "tags": tags,
            "created": ms, "modified": ms,
            "title": text.chars().take(50).collect::<String>(),
            "description": "", "category": "Merged Snippets", "version": "1.0",
        });
        let store = crate::store::Store::new(data);
        store
            .resolve(&rel)
            .and_then(|p| crate::store::Store::write_json(&p, &file))
            .map_err(|_| "Error creating the merged snippet file")?;

        let cards = self
            .boards
            .iter_mut()
            .find(|b| b["id"] == board_id)
            .and_then(|b| b.get_mut("cards"))
            .and_then(|c| c.as_array_mut())
            .expect("found above");
        cards.retain(|c| c["id"] != right_id);
        for c in cards.iter_mut().filter_map(|c| c.as_object_mut()) {
            if c.get("id") == Some(&json!(left_id)) {
                c.insert("snippetPath".into(), json!(rel));
                c.insert("customText".into(), json!(text));
                c.insert("width".into(), js_num(width));
            } else if c.get("linkedTo") == Some(&json!(right_id)) {
                c.insert("linkedTo".into(), json!(left_id));
            }
        }
        Ok(rel)
    }

    /// deleteBoardFileImmediate: the board leaves the list. None for the
    /// default board.
    pub fn remove_board(&mut self, id: &str) -> Option<Map<String, Value>> {
        let i = self.boards.iter().position(|b| b["id"] == id)?;
        let b = &self.boards[i];
        if b["name"] == "Default Board" || b["id"] == "board-default" {
            return None;
        }
        Some(self.boards.remove(i))
    }

    /// After folder `folder` (relative to snippets/) was deleted: every
    /// board whose file was inside it leaves the list, so the next save
    /// does not write the folder back. The default board stays, without a
    /// file. Returns how many left.
    pub fn remove_boards_under(&mut self, folder: &str) -> usize {
        let prefix = format!("{}/", folder.replace('\\', "/").trim_matches('/'));
        let inside = |b: &Map<String, Value>| {
            b.get("filePath")
                .and_then(Value::as_str)
                .map(|p| p.replace('\\', "/"))
                .is_some_and(|p| {
                    let p = p.trim_start_matches('/');
                    p.strip_prefix("snippets/").unwrap_or(p).starts_with(&prefix)
                })
        };
        let before = self.boards.len();
        self.boards.retain(|b| !inside(b) || b["name"] == "Default Board" || b["id"] == "board-default");
        for b in self.boards.iter_mut().filter(|b| inside(b)) {
            b.remove("filePath");
        }
        before - self.boards.len()
    }
}

/// How far (px) a dragged card's left edge may be from another card's right
/// end and still snap onto it.
pub const SNAP_DISTANCE: f64 = 24.0;

/// Slack for "flush", since positions are rounded on drop.
const TOUCH: f64 = 1.0;

fn touching(left: &Card, right: &Card) -> bool {
    (right.x - (left.x + left.width)).abs() <= TOUCH && (right.y - left.y).abs() <= TOUCH
}

/// Snapped pairs that still sit flush, as (left id, right id). A link whose
/// cards were pulled apart, or whose left card is gone, is not one.
pub fn joints(cards: &[Card]) -> Vec<(String, String)> {
    cards
        .iter()
        .filter_map(|r| {
            let to = r.linked_to.as_deref()?;
            let l = cards.iter().find(|c| c.id == to && c.id != r.id)?;
            touching(l, r).then(|| (l.id.clone(), r.id.clone()))
        })
        .collect()
}

/// The cards snapped on after `id`, in chain order: its right partner,
/// that card's, and so on. A drag or nudge carries them along.
pub fn chain_after(cards: &[Card], id: &str) -> Vec<String> {
    let links = joints(cards);
    let mut out: Vec<String> = Vec::new();
    let mut at = id.to_string();
    while let Some((_, r)) = links.iter().find(|(l, _)| *l == at) {
        if r == id || out.contains(r) {
            break;
        }
        out.push(r.clone());
        at = r.clone();
    }
    out
}

/// The other cards a drag or nudge of `id` moves: back along locked joints
/// to the first card of its locked run, then everything snapped on after
/// that card. An unlocked joint to the left is left behind (pulling a card
/// off the end of a chain detaches it); a position-locked card stops the
/// walk in either direction.
pub fn drag_group(cards: &[Card], id: &str) -> Vec<String> {
    let links = joints(cards);
    let get = |id: &str| cards.iter().find(|c| c.id == id);
    let mut head = id.to_string();
    let mut seen = vec![head.clone()];
    while let Some(left) = get(&head)
        .filter(|c| c.link_locked)
        .and_then(|c| links.iter().find(|(_, r)| *r == c.id))
        .and_then(|(l, _)| get(l))
        .filter(|l| !l.locked && !seen.contains(&l.id))
    {
        head = left.id.clone();
        seen.push(head.clone());
    }
    let after: Vec<String> = chain_after(cards, &head)
        .into_iter()
        .take_while(|r| get(r).is_some_and(|c| !c.locked))
        .collect();
    std::iter::once(head)
        .chain(after)
        .filter(|c| c != id)
        .collect()
}

/// Where `moving` would snap while dragged: the nearest card whose right end
/// its left edge is within SNAP_DISTANCE of, with half the shorter card's
/// height overlapping, and that has nothing snapped to it yet. Returns the
/// card's id and the flush position (its right end, its top).
pub fn snap_target(cards: &[Card], moving: &Card) -> Option<(String, f64, f64)> {
    let taken: Vec<String> = joints(cards)
        .into_iter()
        .filter(|(_, r)| *r != moving.id)
        .map(|(l, _)| l)
        .collect();
    cards
        .iter()
        .filter(|t| t.id != moving.id && t.linked_to.as_deref() != Some(&moving.id))
        .filter(|t| !taken.contains(&t.id))
        .filter_map(|t| {
            let dx = moving.x - (t.x + t.width);
            let overlap = (moving.y + moving.height).min(t.y + t.height) - moving.y.max(t.y);
            (dx.abs() <= SNAP_DISTANCE && overlap >= moving.height.min(t.height) / 2.0)
                .then(|| (dx.abs() + (moving.y - t.y).abs(), t))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, t)| (t.id.clone(), t.x + t.width, t.y))
}

impl Boards {
    /// Drop every `linkedTo` that no longer joins two flush cards (moved
    /// apart, or the other card removed). True if any went.
    pub fn prune_links(&mut self) -> bool {
        let mut changed = false;
        for b in &mut self.boards {
            let all = cards(b);
            let keep: Vec<String> = joints(&all).into_iter().map(|(_, r)| r).collect();
            let Some(Value::Array(list)) = b.get_mut("cards") else {
                continue;
            };
            for c in list.iter_mut().filter_map(Value::as_object_mut) {
                let id = c.get("id").and_then(Value::as_str).unwrap_or_default();
                if c.contains_key("linkedTo") && !keep.iter().any(|k| k == id) {
                    c.remove("linkedTo");
                    c.remove("linkLocked");
                    changed = true;
                }
            }
        }
        changed
    }
}
