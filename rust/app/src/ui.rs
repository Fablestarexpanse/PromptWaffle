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
    /// Create Snippet, with the folder preselected (a tree path, "" = root).
    NewSnippet {
        folder: String,
    },
    /// Edit Snippet: path relative to snippets/, current text and tags.
    EditSnippet {
        path: String,
        text: String,
        tags: String,
    },
    /// Create Folder (always at the top level, as in Electron).
    NewFolder,
    /// Delete confirmation.
    Confirm {
        title: String,
        message: String,
        action: Pending,
    },
}

#[derive(Clone, PartialEq, Debug)]
pub enum Pending {
    DeleteSnippet(String),
    DeleteFolder(String),
}

#[derive(Clone, PartialEq, Debug)]
pub enum MenuKind {
    /// Right-click menu on a snippet.
    Context,
    /// Left-click quick actions under a snippet.
    Quick,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Menu {
    pub kind: MenuKind,
    pub x: f64,
    pub y: f64,
    pub path: String,
    pub promptkit: bool,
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
    pub active_board_id: Signal<String>,
    /// Snippet hover text: (x, y, text).
    pub tooltip: Signal<Option<(f64, f64, String)>>,
    next_toast: Signal<u64>,
}

impl Ui {
    pub fn new(data: PathBuf, tree: Vec<Entry>, startup: &pw_core::state::StartupState) -> Self {
        Ui {
            data: Signal::new(data),
            tree: Signal::new(tree),
            expanded: Signal::new(startup.expanded_folders.iter().cloned().collect()),
            modal: Signal::new(Modal::None),
            menu: Signal::new(None),
            toasts: Signal::new(Vec::new()),
            inline_folder: Signal::new(None),
            sort_ascending: Signal::new(startup.sort_ascending),
            active_board_id: Signal::new(startup.active_board_id.clone()),
            tooltip: Signal::new(None),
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
        self.tree.set(tree);
    }

    /// Notyf-style toast for 3 s, top right (src/utils/toast.js).
    pub fn toast(&mut self, kind: &'static str, message: impl Into<String>) {
        let id = *self.next_toast.peek();
        self.next_toast.set(id + 1);
        self.toasts.write().push(Toast {
            id,
            kind,
            message: message.into(),
        });
        let mut toasts = self.toasts;
        spawn(async move {
            tokio::time::sleep(Duration::from_millis(3000)).await;
            toasts.write().retain(|t| t.id != id);
        });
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
            for e in entries {
                if let Entry::Folder {
                    name,
                    path,
                    children,
                } = e
                {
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
