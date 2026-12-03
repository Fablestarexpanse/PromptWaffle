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

        let mut boards: Vec<Map<String, Value>> = state["boards"]
            .as_array()
            .map(|a| a.iter().filter_map(|b| b.as_object().cloned()).collect())
            .unwrap_or_default();
        if boards.is_empty() {
            boards.push(new_board(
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
            ));
        }

        let mut out = Boards {
            boards,
            snippets: HashMap::new(),
            snippet_order: Vec::new(),
            settings: settings(&state),
            orphans: Vec::new(),
        };
        out.sync_tree(tree);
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
                    if let Some(existing) = self
                        .boards
                        .iter_mut()
                        .find(|b| b.get("name") == content.get("name"))
                    {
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

    /// generateCompiledPrompt: (text, colour) per card, top to bottom with a
    /// 30 px same-row tolerance, then left to right; cards with no text are
    /// left out.
    pub fn compiled(&self, board: &Map<String, Value>) -> Vec<(String, String)> {
        let raw: Vec<&Value> = board
            .get("cards")
            .and_then(Value::as_array)
            .map(|a| a.iter().collect())
            .unwrap_or_default();
        let pos = |v: &Value, k: &str| v[k].as_f64().unwrap_or(0.0);
        let mut sorted = raw.clone();
        // JS sort with this comparator; a stable sort gives the same result
        // for the consistent cases and the same input order for ties.
        sorted.sort_by(|a, b| {
            let dy = pos(a, "y") - pos(b, "y");
            let d = if dy.abs() < 30.0 {
                pos(a, "x") - pos(b, "x")
            } else {
                dy
            };
            d.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
        });
        sorted
            .into_iter()
            .filter_map(|v| {
                let c = Card::from_value(v);
                let s = self.snippets.get(&c.snippet_path)?;
                let text = c
                    .custom_text
                    .clone()
                    .or_else(|| s.text.clone().filter(|t| !t.is_empty()))?;
                Some((text, c.color_or_default().to_string()))
            })
            .collect()
    }
}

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

    /// removeCardFromBoard's filter; false if no such card.
    pub fn remove_card(&mut self, board_id: &str, card_id: &str) -> bool {
        let Some(Value::Array(cards)) = self
            .boards
            .iter_mut()
            .find(|b| b["id"] == board_id)
            .and_then(|b| b.get_mut("cards"))
        else {
            return false;
        };
        let before = cards.len();
        cards.retain(|c| c["id"] != card_id);
        cards.len() != before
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
            Store::write_json(&store.resolve(rel)?, &Value::Object(file))?;
        }
        Ok(())
    }
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null | Value::Bool(false) => false,
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        _ => true,
    }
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
