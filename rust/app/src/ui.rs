//! Shared UI state: one `Ui` of signals, provided at the root and read by
//! every component. The tree is always re-read from disk after a write, so
//! what the sidebar shows is what is in the data folder.

use dioxus::prelude::*;
use pw_core::store::Store;
use pw_core::tree::{build_tree, Entry};
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Clone, PartialEq, Debug)]
pub enum Modal {
    None,
    /// Settings (app menu): see settings.rs.
    Settings,
    /// Create Snippet, with the folder preselected (a tree path, "" = root).
    NewSnippet {
        folder: String,
        text: String,
        tags: String,
        /// Opened by "Save as Snippet": its title and button text.
        compiled: bool,
    },
    /// Create Board, with the folder preselected.
    NewBoard {
        folder: String,
        /// "Save a copy": the id of the board whose cards the new one gets.
        copy_of: Option<String>,
    },
    /// Edit Snippet: path relative to snippets/, current text and tags.
    EditSnippet {
        path: String,
        text: String,
        tags: String,
    },
    /// Create Folder (always at the top level, as in Electron).
    NewFolder,
    /// Rename a folder (`key` is its tree path) or a board (`key` is its id).
    Rename {
        folder: bool,
        key: String,
        name: String,
    },
    /// Move a snippet (path relative to snippets/) to a folder picked from
    /// a list: what a drag does, without the drag.
    MoveSnippet {
        path: String,
    },
    /// The keyboard shortcuts list (app menu).
    Shortcuts,
    /// Delete confirmation.
    Confirm {
        title: String,
        message: String,
        /// The confirm button's text.
        confirm: String,
        action: Pending,
    },
}

impl Modal {
    /// Plain Create Snippet in `folder`, holding any unsaved draft.
    pub fn new_snippet(folder: impl Into<String>) -> Modal {
        let (text, tags) = crate::dialogs::SNIPPET_DRAFT
            .lock()
            .map(|d| d.clone())
            .unwrap_or_default()
            .unwrap_or_default();
        Modal::NewSnippet {
            folder: folder.into(),
            text,
            tags,
            compiled: false,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Pending {
    DeleteSnippet(String),
    DeleteFolder(String),
    DeleteComicPage(EventHandler<()>),
    /// Go ahead with something that deletes nothing: the button is not red.
    Run(EventHandler<()>),
    /// Clear every card of this board.
    ClearBoard(String),
    /// Delete the character with this id.
    DeleteCharacter(String),
    /// Remove the Character Builder's image 1 or 2.
    RemoveCharacterImage(u8),
    /// Pick a backup ZIP and import it (after "this replaces your data").
    ImportData,
    /// Rebuild the UI from the data folder after an import.
    Reload,
    /// A restore is running: no buttons, cannot be closed.
    Wait,
    /// A notice: one OK button, nothing to do.
    Nothing,
    /// Discard Character Builder's unsaved changes and start a new one.
    ClearCharacter,
    /// Delete the board with this id and its file (`path`, "" for none).
    DeleteBoard { path: String, id: String },
}

#[derive(Clone, PartialEq, Debug)]
pub enum MenuKind {
    /// Right-click menu on a snippet.
    Context,
    /// Right-click menu on a board card (card id; `path` is its snippet).
    Card(String),
    /// Right-click menu on the empty board (showContextMenu).
    Board,
    /// The sidebar's app menu: settings, the releases page, backup, help.
    App,
    /// The toolbar's View menu: card colors and the board background.
    View,
    /// The dock's More menu: the prompt's rarer outputs.
    Dock,
}

/// A card being moved or resized with the mouse (board/card-drag.js).
/// Rects are client px: (left, top, width, height).
#[derive(Clone, PartialEq, Debug)]
pub struct Gesture {
    pub resize: bool,
    pub card_id: String,
    pub mouse: (f64, f64),
    /// Move: pointer offset inside the card. Unused for resize.
    pub offset: (f64, f64),
    pub board: (f64, f64, f64, f64),
    /// Card x, y, width, height when the gesture started (data values).
    pub start: (f64, f64, f64, f64),
    /// The card's rendered size (Electron's offsetWidth/Height).
    pub size: (f64, f64),
    /// Cards snapped on after this one, with their start x, y: a move
    /// carries the chain along.
    pub chain: Vec<(String, f64, f64)>,
}

/// The colour picker modal (ui/menus/color.js), open for a card, or for
/// the board background when `card_id` is None.
#[derive(Clone, PartialEq, Debug)]
pub struct Picker {
    pub card_id: Option<String>,
    /// currentColorPickerColor: what Apply writes.
    pub color: String,
    /// What the hex box shows (typed text is left as typed).
    pub input: String,
    pub pointer: Option<(f64, f64)>,
    pub preset: Option<String>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Menu {
    pub kind: MenuKind,
    pub x: f64,
    pub y: f64,
    pub path: String,
    pub promptkit: bool,
}

/// What a sidebar drag is carrying (Electron's `snippet-drag`,
/// `board-drag`, `folder-drag`). Paths are relative to snippets/.
#[derive(Clone, PartialEq, Debug)]
pub enum Drag {
    Snippet(String),
    Board {
        path: String,
        id: String,
        name: String,
    },
    Folder(String),
}

/// Drop target keys for the `drag-over` highlight, besides folder paths.
/// `<` cannot appear in a Windows folder name, so these never clash.
pub const ROOT_TARGET: &str = "<root>";
pub const TRASH_TARGET: &str = "<trash>";
pub const BOARD_TARGET: &str = "<board>";

/// Text selected inside a card, as Electron's handleTextSelection keeps it:
/// UTF-16 offsets into the card's text (start is -1 if not found).
#[derive(Clone, PartialEq, Debug)]
pub struct Selection {
    pub card_id: String,
    pub start: i64,
    pub end: i64,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Toast {
    pub id: u64,
    pub kind: &'static str,
    pub message: String,
}

#[derive(Clone, Copy)]
pub struct Ui {
    pub data: Signal<PathBuf>,
    pub tree: Signal<Vec<Entry>>,
    pub expanded: Signal<HashSet<String>>,
    pub modal: Signal<Modal>,
    pub menu: Signal<Option<Menu>>,
    pub toasts: Signal<Vec<Toast>>,
    /// Sidebar "New Folder Name" row: Some(parent folder path) while open.
    pub inline_folder: Signal<Option<String>>,
    pub sort_ascending: Signal<bool>,
    /// Sort menu field ("name", "modifiedAt", "createdAt"); saved, but only
    /// the direction changes the order (see `StartupState::sort_field`).
    pub sort_field: Signal<String>,
    pub sort_menu_open: Signal<bool>,
    /// Sidebar search box text.
    pub search: Signal<String>,
    /// Last "toggle all" expanded everything (sets its icon and title).
    pub all_expanded: Signal<bool>,
    pub active_board_id: Signal<String>,
    /// Boards and snippets as the board view sees them (pw_core::board).
    pub boards: Signal<pw_core::board::Boards>,
    /// `.compiled-prompt.expanded`.
    pub compiled_expanded: Signal<bool>,
    /// The compiled colours button was clicked this session (until then
    /// Electron's button reads "Toggle Colors" whatever the setting).
    pub compiled_colors_toggled: Signal<bool>,
    pub gesture: Signal<Option<Gesture>>,
    /// The card two cards were just merged into, while its flash plays.
    pub merged: Signal<Option<String>>,
    /// Saves so far, and whether the last one worked: the toolbar's mark.
    pub saved: Signal<(u64, bool)>,
    pub picker: Signal<Option<Picker>>,
    /// Mounted #promptBoard and cards, for their on-screen rects.
    pub board_el: Signal<Option<std::rc::Rc<MountedData>>>,
    pub card_els: Signal<std::collections::HashMap<String, std::rc::Rc<MountedData>>>,
    /// Snippet hover text: (x, y, text).
    pub tooltip: Signal<Option<(f64, f64, String)>>,
    pub drag: Signal<Option<Drag>>,
    /// The drop target under the pointer, highlighted with `drag-over`.
    pub drag_over: Signal<Option<String>>,
    /// The sidebar board item under the mouse (its path); kept here so a
    /// redraw of the item does not lose it.
    pub hovered_board: Signal<Option<String>>,
    pub selection: Signal<Option<Selection>>,
    /// The "Image Limit Reached" warning's message while shown.
    pub warning: Signal<Option<String>>,
    /// Wildcard Studio (#promptKitModal).
    pub studio: Signal<crate::wildcards::Studio>,
    pub builder: Signal<crate::characters::Builder>,
    /// The open Comic view's answer to Escape: it closes its menu or steps
    /// back out of a view mode and says whether it did. Given `true` while a
    /// text box has the focus, when only the menu closes.
    pub comic_escape: Signal<Option<Callback<bool, bool>>>,
    /// The sidebar board image hover preview.
    pub image_preview: Signal<Option<crate::images::Preview>>,
    /// The reference image open in the full-size viewer.
    pub viewer: Signal<Option<crate::images::Viewer>>,
    /// The watched folder and its newest picture.
    pub live: Signal<Option<crate::live::Live>>,
    /// Monitoring was stopped this session (the button then reads "Set
    /// Folder", as Electron's stopLivePreview rewrites it).
    pub stopped_live: Signal<bool>,
    /// Card lists before each saved board change (board id, cards), newest
    /// last, for Ctrl+Z.
    pub history: Signal<Vec<(String, serde_json::Value)>>,
    /// Undone changes Ctrl+Y puts back; a new change empties it.
    pub future: Signal<Vec<(String, serde_json::Value)>>,
    /// The active board's cards as last saved: the next save is diffed
    /// against this to decide whether it was a change worth undoing.
    pub baseline: Signal<Option<(String, serde_json::Value)>>,
    /// The Generate panel: ComfyUI settings, workflow, run and results.
    pub gen: Signal<crate::generate::Gen>,
    /// The Assistant panel: the model connection and the conversation.
    pub assistant: Signal<crate::assistant::Assistant>,
    /// A comic the Comic view is asked to switch to (one just imported).
    pub open_comic: Signal<Option<String>>,
    /// A revision the Assistant wrote, for the Comic view to put on its open
    /// page: that page's id, the revised page, and the chat turn it is from.
    pub page_revision: Signal<Option<(String, pw_core::comic::Page, usize)>>,
    /// A step the Assistant's user pressed Go on, for the Comic view to run
    /// with its page store: (run number, step).
    pub agent_step: Signal<Option<(u64, pw_core::assistant::Step)>>,
    /// What came of it: (run number, what was done or why it failed).
    pub agent_done: Signal<Option<(u64, Result<String, String>)>>,
    /// The Workflow view is showing (ComfyUI's editor in place of the board).
    pub workflow_view: Signal<bool>,
    /// The Comic view is showing (a page's panel layout in place of the
    /// board). Never set together with `workflow_view`.
    pub comic_view: Signal<bool>,
    pub comic_style_lab: Signal<bool>,
    /// The Comic view's Start tab is open; kept when another comic opens.
    pub comic_start: Signal<bool>,
    /// The first-run tour's open step.
    pub tour: Signal<Option<usize>>,
    /// The open tour is the Comic view's, not the first-run one.
    pub tour_comic: Signal<bool>,
    next_toast: Signal<u64>,
}

impl Ui {
    pub fn new(
        data: PathBuf,
        tree: Vec<Entry>,
        startup: &pw_core::state::StartupState,
        boards: pw_core::board::Boards,
    ) -> Self {
        Ui {
            data: Signal::new(data.clone()),
            tree: Signal::new(tree),
            expanded: Signal::new(startup.expanded_folders.iter().cloned().collect()),
            modal: Signal::new(if test_open("settings") { Modal::Settings } else { Modal::None }),
            menu: Signal::new(None),
            toasts: Signal::new(Vec::new()),
            inline_folder: Signal::new(None),
            sort_ascending: Signal::new(startup.sort_ascending),
            sort_field: Signal::new(startup.sort_field.clone()),
            sort_menu_open: Signal::new(false),
            search: Signal::new(startup.search_term.clone()),
            all_expanded: Signal::new(false),
            active_board_id: Signal::new(boards.first_id()),
            compiled_expanded: Signal::new(boards.settings.compiled_expanded),
            compiled_colors_toggled: Signal::new(false),
            boards: Signal::new(boards),
            gesture: Signal::new(None),
            merged: Signal::new(None),
            saved: Signal::new((0, true)),
            picker: Signal::new(None),
            board_el: Signal::new(None),
            card_els: Signal::new(Default::default()),
            tooltip: Signal::new(None),
            drag: Signal::new(None),
            tour: Signal::new(None),
            tour_comic: Signal::new(false),
            drag_over: Signal::new(None),
            hovered_board: Signal::new(None),
            selection: Signal::new(None),
            warning: Signal::new(None),
            studio: Signal::new(Default::default()),
            builder: Signal::new(Default::default()),
            comic_escape: Signal::new(None),
            image_preview: Signal::new(None),
            viewer: Signal::new(None),
            live: Signal::new(None),
            stopped_live: Signal::new(false),
            gen: Signal::new(crate::generate::Gen::load(&data)),
            assistant: Signal::new(crate::assistant::Assistant::load(&data)),
            open_comic: Signal::new(None),
            page_revision: Signal::new(None),
            agent_step: Signal::new(None),
            agent_done: Signal::new(None),
            workflow_view: Signal::new(false),
            comic_view: Signal::new(test_open("comic") || test_open("comic-open")),
            comic_style_lab: Signal::new(false),
            comic_start: Signal::new(false),
            history: Signal::new(Vec::new()),
            future: Signal::new(Vec::new()),
            baseline: Signal::new(None),
            next_toast: Signal::new(0),
        }
    }

    pub fn store(&self) -> Store {
        Store::new(self.data.peek().clone())
    }

    /// Re-read the sidebar tree from disk.
    pub fn reload(&mut self) {
        let mut errors = Vec::new();
        let tree = build_tree(&self.store().snippets_dir(), &mut errors);
        for e in errors {
            eprintln!("[pw] skipped {e}");
        }
        // The cards read their text from the boards' own copy of the
        // snippets: without this an edited snippet kept its old text on the
        // board and in the prompt until the app was restarted.
        if let Ok(mut boards) = self.boards.try_write() {
            boards.refresh_snippets(&tree);
        }
        self.tree.set(tree);
    }

    /// Notyf-style toast, top right (src/utils/toast.js). Errors stay until
    /// dismissed (they need reading), warnings 6 s, the rest 3 s. OS error
    /// text ("Access is denied. (os error 5)") becomes a plain sentence.
    pub fn toast(&mut self, kind: &'static str, message: impl Into<String>) {
        let id = *self.next_toast.peek();
        self.next_toast.set(id + 1);
        self.toasts.write().push(Toast {
            id,
            kind,
            message: plain_error(message.into()),
        });
        let ms = match kind {
            "error" => return,
            "warning" => 6000,
            _ => 3000,
        };
        let mut toasts = self.toasts;
        // spawn_forever: a toast raised from a component that then unmounts
        // (a removed card) must still go away.
        dioxus::core::spawn_forever(async move {
            tokio::time::sleep(Duration::from_millis(ms)).await;
            toasts.write().retain(|t| t.id != id);
        });
    }

    pub fn dismiss_toast(&mut self, id: u64) {
        self.toasts.write().retain(|t| t.id != id);
    }

    /// Run a store write; on success reload the tree and toast `ok`, on
    /// failure toast the error. Returns the write's result.
    pub fn write<T>(
        &mut self,
        ok: impl Into<String>,
        f: impl FnOnce(&Store) -> std::io::Result<T>,
    ) -> Option<T> {
        let v = self.try_write(f)?;
        self.toast("success", ok);
        Some(v)
    }

    /// `write` without the success toast, for callers whose message
    /// depends on the result.
    pub fn try_write<T>(&mut self, f: impl FnOnce(&Store) -> std::io::Result<T>) -> Option<T> {
        match f(&self.store()) {
            Ok(v) => {
                self.reload();
                Some(v)
            }
            Err(e) => {
                self.toast("error", e.to_string());
                None
            }
        }
    }

    /// The tree as the sidebar shows it: search applied, not yet sorted.
    pub fn shown_tree(&self) -> Vec<Entry> {
        pw_core::tree::filter_tree(&self.tree.read(), &self.search.read())
    }

    /// `collapseAllFolders`: if every shown folder is closed, open them all,
    /// else close them all. Folders hidden by the search keep their state.
    pub fn toggle_all(&mut self) {
        fn walk(entries: &[Entry], out: &mut Vec<String>, parent: &str) {
            for e in entries {
                if let Entry::Folder { name, children, .. } = e {
                    let p = if parent.is_empty() {
                        name.clone()
                    } else {
                        format!("{parent}/{name}")
                    };
                    walk(children, out, &p);
                    out.push(p);
                }
            }
        }
        let mut shown = Vec::new();
        walk(&self.shown_tree(), &mut shown, "");
        let mut set = self.expanded.write();
        let all_closed = shown.iter().all(|p| !set.contains(p));
        for p in shown {
            if all_closed {
                set.insert(p);
            } else {
                set.remove(&p);
            }
        }
        self.all_expanded.set(all_closed);
    }

    /// What app-state.json should hold for the sidebar now.
    pub fn sidebar_state(&self) -> pw_core::state::SidebarState {
        let mut expanded: Vec<String> = self.expanded.read().iter().cloned().collect();
        expanded.sort();
        pw_core::state::SidebarState {
            expanded_folders: expanded,
            search_term: self.search.read().clone(),
            sort_field: self.sort_field.read().clone(),
            sort_ascending: *self.sort_ascending.read(),
        }
    }

    /// End of a drag, dropped or not.
    pub fn drag_end(&mut self) {
        self.drag.set(None);
        self.drag_over.set(None);
    }

    /// Drop the dragged item into folder `target` ("" = top level), as
    /// drop-handlers.js does, with its toasts.
    pub fn drop_into(&mut self, target: &str) {
        let Some(drag) = self.drag.peek().clone() else {
            return;
        };
        self.drag_end();
        let (moved, ok, failed) = match &drag {
            Drag::Snippet(p) => (
                self.try_write(|s| s.move_snippet(p, target)),
                "Snippet moved successfully!".to_string(),
                "Failed to move snippet",
            ),
            Drag::Board { path, name, .. } => (
                self.try_write(|s| s.move_board(path, target)),
                format!("Board \"{name}\" moved successfully"),
                "Error moving board",
            ),
            Drag::Folder(p) => {
                if same_path(p, target) {
                    return;
                }
                let (p, t) = (p.replace('\\', "/"), target.replace('\\', "/"));
                if t.starts_with(&format!("{p}/")) {
                    self.toast(
                        "error",
                        "Cannot move a folder into itself or its subfolders",
                    );
                    return;
                }
                (
                    self.try_write(|s| s.move_folder(&p, &t)),
                    "Folder moved successfully".to_string(),
                    "Error moving folder",
                )
            }
        };
        // The store pointed the saved boards' cards at the new path; the
        // boards in memory get the same.
        if let Some(Some(new)) = &moved {
            match &drag {
                Drag::Snippet(p) => self.retarget_cards(p, new, false),
                Drag::Folder(p) => self.retarget_cards(p, new, true),
                // A moved board: no card changes, its file path does.
                Drag::Board { .. } => self.retarget_cards("", "", false),
            }
        }
        match moved {
            Some(Some(_)) => self.toast("success", ok),
            Some(None) => {}
            // try_write has already shown the reason; Electron showed this.
            None => self.toast("error", failed),
        }
    }

    /// Point the cards of the boards in memory from `old` to `new`: one
    /// snippet's path, or every path under a folder. Without it the next
    /// board save would write the old path back and the card would lose its
    /// snippet.
    pub fn retarget_cards(&mut self, old: &str, new: &str, folder: bool) {
        let old = old.replace(char::from(92), "/");
        let prefix = format!("{old}/");
        let tree = self.tree.peek().clone();
        let mut boards = self.boards.write();
        for b in boards.boards.iter_mut() {
            let Some(cards) = b.get_mut("cards").and_then(|c| c.as_array_mut()) else {
                continue;
            };
            for c in cards {
                let Some(path) = c.get("snippetPath").and_then(|p| p.as_str()) else {
                    continue;
                };
                let path = path.replace(char::from(92), "/");
                let to = if folder {
                    path.strip_prefix(&prefix).map(|rest| format!("{new}/{rest}"))
                } else {
                    (path == old).then(|| new.to_string())
                };
                if let Some(to) = to {
                    c["snippetPath"] = serde_json::Value::String(to);
                }
            }
        }
        // Each board's file, where the tree now has it: a board inside a
        // moved or renamed folder was saved back to its old path, which
        // made the old folder again with a second copy of the board in it.
        fn files(entries: &[Entry], out: &mut Vec<(String, String)>) {
            for e in entries {
                match e {
                    Entry::Board { path, board, .. } => out.push((board.id.clone(), path.clone())),
                    Entry::Folder { children, .. } => files(children, out),
                    Entry::Snippet { .. } => {}
                }
            }
        }
        let mut at = Vec::new();
        files(&tree, &mut at);
        for b in boards.boards.iter_mut() {
            if let Some((_, path)) = at.iter().find(|(id, _)| b["id"] == id.as_str()) {
                b.insert("filePath".into(), serde_json::Value::String(path.clone()));
            }
        }
        boards.refresh_snippets(&tree);
    }

    /// Drop on the Delete header tool: asks first, as the menus do (Electron
    /// deleted at once, and a stray drop lost the snippet or board).
    pub fn drop_on_trash(&mut self) {
        let Some(drag) = self.drag.peek().clone() else {
            return;
        };
        self.drag_end();
        match drag {
            Drag::Snippet(p) => {
                let text = self.find_snippet(&p).and_then(|s| s.text);
                let name = match text {
                    Some(t) if t.chars().count() > 50 => format!("{}…", t.chars().take(50).collect::<String>()),
                    Some(t) => t,
                    None => "this snippet".into(),
                };
                self.modal.set(crate::dialogs::delete_confirmation(&name, "snippet", Pending::DeleteSnippet(p)));
            }
            Drag::Board { id, .. } => crate::board::ask_delete_board(*self, &id),
            Drag::Folder(_) => {}
        }
    }

    /// The snippet at `path` (relative to snippets/), as last read from disk.
    pub fn find_snippet(&self, path: &str) -> Option<pw_core::model::Snippet> {
        fn walk(entries: &[Entry], path: &str) -> Option<pw_core::model::Snippet> {
            entries.iter().find_map(|e| match e {
                Entry::Snippet {
                    path: p, snippet, ..
                } if same_path(p, path) => Some(snippet.clone()),
                Entry::Folder { children, .. } => walk(children, path),
                _ => None,
            })
        }
        walk(&self.tree.peek(), path)
    }

    /// Every folder in disk order with its depth, for the folder dropdowns
    /// (`getAllFolders` in item-actions.js).
    pub fn all_folders(&self) -> Vec<(String, String, usize)> {
        fn walk(entries: &[Entry], depth: usize, out: &mut Vec<(String, String, usize)>) {
            // A to Z whatever the case, as the sidebar lists them; the tree
            // is in file order ("Starter" before "characters").
            let mut entries: Vec<&Entry> = entries.iter().collect();
            entries.sort_by_key(|e| e.name().to_lowercase());
            for e in entries {
                if let Entry::Folder {
                    name,
                    path,
                    children,
                } = e
                {
                    // As the sidebar: a folder that holds boards and no
                    // snippet is not shown there, so it is not offered here.
                    fn kinds(entries: &[Entry]) -> (usize, usize) {
                        entries.iter().fold((0, 0), |(s, b), e| match e {
                            Entry::Snippet { .. } => (s + 1, b),
                            Entry::Board { .. } => (s, b + 1),
                            Entry::Folder { children, .. } => {
                                let (cs, cb) = kinds(children);
                                (s + cs, b + cb)
                            }
                        })
                    }
                    if matches!(kinds(children), (0, b) if b > 0) {
                        continue;
                    }
                    out.push((name.clone(), path.clone(), depth));
                    walk(children, depth + 1, out);
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.tree.read(), 0, &mut out);
        out
    }
}

/// Paths compare equal whatever separator they use.
pub fn same_path(a: &str, b: &str) -> bool {
    a.replace('\\', "/") == b.replace('\\', "/")
}

/// "Could not save boards: Access is denied. (os error 5)" becomes
/// "Could not save boards: Windows denied access. …": the part before the
/// first ": " says what failed, the OS text after it is replaced.
/// Whether `PW_TEST_OPEN` names `what`. The variable starts the app on a
/// view that otherwise takes clicks to reach, so it can be looked at without
/// any: "settings" (the Settings dialog), "comic" (the Comic view),
/// "comic-open" (the Comic view with its Page tab's sections open). As
/// PW_TEST_SHOTS.
pub fn test_open(what: &str) -> bool {
    std::env::var("PW_TEST_OPEN").is_ok_and(|named| named == what)
}

/// This build's version, as Settings and the app menu show it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Where new versions are published. PromptWaffle has no updater: it never
/// asks this address anything and never downloads or runs an installer. The
/// page is opened in the user's browser, and the rest is theirs to do.
const RELEASES: &str = "https://github.com/Fablestarexpanse/PromptWaffle/releases/latest";

pub fn open_releases(mut ui: Ui) {
    let program = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    if let Err(e) = std::process::Command::new(program).arg(RELEASES).spawn() {
        ui.toast("error", format!("The releases page could not be opened: {e}. It is at {RELEASES}"));
    }
}

pub fn plain_error(message: String) -> String {
    // The web client's own words for a request that ran out of time
    // ("timeout: global", "timeout: connect", …).
    if let Some(at) = message.find(": timeout: ") {
        return format!("{}: it did not answer in time. Check that it is running and the address is right.", &message[..at]);
    }
    let Some(at) = message.find("(os error ") else {
        return message;
    };
    let code: u32 = message[at + 10..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .parse()
        .unwrap_or(0);
    let plain = match code {
        2 | 3 => "the file or folder could not be found.",
        5 => "Windows denied access. The file may be open in another program or read-only.",
        32 | 33 => "the file is in use by another program. Close it and try again.",
        39 | 112 => "the disk is full. Free some space and try again.",
        // Refused: almost always a program on this computer (ComfyUI, a
        // model server) that is not running, not the internet.
        10061 => "nothing is answering at that address. Check that the program is running and the address is right.",
        // No answer: most often ComfyUI or a model server on another
        // computer that is off or asleep.
        10060 | 10065 => "nothing answered at that address. Check that the computer and the program are on and the address is right.",
        10051 => "this computer has no way to that address. Check the network connection and the address.",
        11001 => "that address could not be found. Check that it is spelled right.",
        _ => return message,
    };
    match message.find(": ") {
        Some(i) if i < at => format!("{}: {plain}", &message[..i]),
        _ => {
            let mut p = plain.to_string();
            p[..1].make_ascii_uppercase();
            p
        }
    }
}

#[cfg(test)]
mod tests {
    use super::plain_error;

    #[test]
    fn os_errors_read_as_sentences() {
        assert_eq!(
            plain_error("Could not save boards: Access is denied. (os error 5)".into()),
            "Could not save boards: Windows denied access. The file may be open in another program or read-only."
        );
        assert_eq!(
            plain_error("Could not reach ComfyUI at http://127.0.0.1:8188: io: No connection could be made because the target machine actively refused it. (os error 10061)".into()),
            "Could not reach ComfyUI at http://127.0.0.1:8188: nothing is answering at that address. Check that the program is running and the address is right."
        );
        assert_eq!(
            plain_error("Could not reach a model server at http://192.168.1.20:1234: io: A connection attempt failed because the connected party did not properly respond (os error 10060)".into()),
            "Could not reach a model server at http://192.168.1.20:1234: nothing answered at that address. Check that the computer and the program are on and the address is right."
        );
        assert_eq!(
            plain_error("Could not reach ComfyUI at http://192.168.1.20:8188: timeout: global".into()),
            "Could not reach ComfyUI at http://192.168.1.20:8188: it did not answer in time. Check that it is running and the address is right."
        );
        assert_eq!(plain_error("Snippet saved".into()), "Snippet saved");
        assert_eq!(plain_error("odd (os error 999)".into()), "odd (os error 999)");
    }
}
