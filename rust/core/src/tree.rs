//! The sidebar tree: a walk of `snippets/`, then the sidebar's sort order.
//! Port of `buildSidebarTree` (electron/ipc/files.js) and `sortEntries`
//! (src/bootstrap/sidebar/search.js).

use crate::model::{Board, Snippet, Tags};
use crate::txt::parse_snippet_text_file;
use serde_json::Value;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    Folder {
        name: String,
        path: String,
        children: Vec<Entry>,
    },
    Snippet {
        name: String,
        path: String,
        snippet: Snippet,
    },
    Board {
        name: String,
        path: String,
        board: Board,
    },
}

impl Entry {
    pub fn name(&self) -> &str {
        match self {
            Entry::Folder { name, .. }
            | Entry::Snippet { name, .. }
            | Entry::Board { name, .. } => name,
        }
    }

    pub fn path(&self) -> &str {
        match self {
            Entry::Folder { path, .. }
            | Entry::Snippet { path, .. }
            | Entry::Board { path, .. } => path,
        }
    }

    /// What the sidebar row shows, which is what the order goes by: a
    /// snippet's text (its file is `snippet_<ms>`, so by name "A to Z" was
    /// really oldest to newest), else the name.
    fn label(&self) -> &str {
        match self {
            Entry::Snippet { name, snippet, .. } => snippet
                .text
                .as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .unwrap_or(name),
            _ => self.name(),
        }
    }

    fn rank(&self) -> u8 {
        match self {
            Entry::Folder { .. } => 0,
            Entry::Board { .. } => 1,
            Entry::Snippet { .. } => 2,
        }
    }
}

const CUT_SNIPPETS: &str = "Cut Snippets";

/// Read `dir` (the `snippets` folder) into a tree. Paths are relative to it,
/// joined with the OS separator like Node's `path.join`. Unreadable files are
/// skipped, as in the Electron app; `errors` collects why.
pub fn build_tree(dir: &Path, errors: &mut Vec<String>) -> Vec<Entry> {
    build(dir, "", errors)
}

fn build(dir: &Path, rel: &str, errors: &mut Vec<String>) -> Vec<Entry> {
    let mut tree = Vec::new();
    let mut items: Vec<_> = match fs::read_dir(dir) {
        Ok(rd) => rd.filter_map(Result::ok).collect(),
        Err(e) => {
            errors.push(format!("{}: {e}", dir.display()));
            return tree;
        }
    };
    // Node's readdir order on NTFS is by name; make it the same everywhere.
    items.sort_by_key(|e| e.file_name());
    for item in items {
        let name = item.file_name().to_string_lossy().into_owned();
        let path = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}{}{name}", std::path::MAIN_SEPARATOR)
        };
        let Ok(ft) = item.file_type() else { continue };
        if ft.is_dir() {
            // The app's own picture folders (characters/images,
            // boards/images) are not sidebar items. A folder of the user's
            // named "images" anywhere else is. In any case: Windows
            // folder names are, so "Images" is the same folder.
            let app_folder = rel.eq_ignore_ascii_case("characters") || rel.eq_ignore_ascii_case("boards");
            if name.eq_ignore_ascii_case("images") && app_folder {
                continue;
            }
            let children = build(&item.path(), &path, errors);
            tree.push(Entry::Folder {
                name,
                path,
                children,
            });
        } else if ft.is_file() {
            if name.ends_with(".txt") {
                match fs::read_to_string(item.path()) {
                    Ok(content) => {
                        match serde_json::from_value(parse_snippet_text_file(&content)) {
                            Ok(snippet) => tree.push(Entry::Snippet {
                                name,
                                path,
                                snippet,
                            }),
                            Err(e) => errors.push(format!("{path}: {e}")),
                        }
                    }
                    Err(e) => errors.push(format!("{path}: {e}")),
                }
            } else if name.ends_with(".json") {
                match read_json_entry(&item.path(), name, path.clone()) {
                    Ok(entry) => tree.push(entry),
                    Err(e) => errors.push(format!("{path}: {e}")),
                }
            }
        }
    }
    if let Some(i) = tree
        .iter()
        .position(|e| matches!(e, Entry::Folder { name, .. } if name == CUT_SNIPPETS))
    {
        let cut = tree.remove(i);
        tree.insert(0, cut);
    }
    tree
}

fn read_json_entry(file: &Path, file_name: String, path: String) -> Result<Entry, String> {
    let text = fs::read_to_string(file).map_err(|e| e.to_string())?;
    let value: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if Board::looks_like_board(&value) {
        if let Ok(board) = serde_json::from_value::<Board>(value.clone()) {
            return Ok(Entry::Board {
                name: board.name.clone(),
                path,
                board,
            });
        }
    }
    // A JSON snippet (has string `text`) is named without ".json"; anything
    // else is a legacy snippet and keeps its file name.
    let name = if value
        .get("text")
        .and_then(Value::as_str)
        .is_some_and(|t| !t.is_empty())
    {
        file_name.replacen(".json", "", 1)
    } else {
        file_name
    };
    let snippet = serde_json::from_value(value).map_err(|e| e.to_string())?;
    Ok(Entry::Snippet {
        name,
        path,
        snippet,
    })
}

/// Sidebar order. Root: "Cut Snippets" first, then folders, boards, snippets,
/// each by name. Inside a folder the Electron app groups by type first and
/// then applies the same order within each group.
pub fn sort_root(entries: &mut [Entry], ascending: bool) {
    entries.sort_by(|a, b| compare(a, b, ascending));
}

pub fn sort_children(entries: &mut Vec<Entry>, ascending: bool) {
    let mut all = std::mem::take(entries);
    all.sort_by_key(Entry::rank); // stable: keeps read order within a type
    for rank in 0..3 {
        let mut group: Vec<Entry> = all.iter().filter(|e| e.rank() == rank).cloned().collect();
        group.sort_by(|a, b| compare(a, b, ascending));
        entries.extend(group);
    }
}

fn compare(a: &Entry, b: &Entry, ascending: bool) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    if a.name() == CUT_SNIPPETS && b.name() != CUT_SNIPPETS {
        return Ordering::Less;
    }
    if b.name() == CUT_SNIPPETS && a.name() != CUT_SNIPPETS {
        return Ordering::Greater;
    }
    a.rank().cmp(&b.rank()).then_with(|| {
        // Case ignored, so "boards" sits with "Macro", not after every
        // capital; exact case only breaks ties.
        let by_name = a
            .label()
            .to_lowercase()
            .cmp(&b.label().to_lowercase())
            .then_with(|| a.label().cmp(b.label()))
            .then_with(|| a.name().cmp(b.name()));
        if ascending {
            by_name
        } else {
            by_name.reverse()
        }
    })
}

/// The sidebar search (`filterTreeBySearch` in search.js): snippets whose
/// list tags or text contain `term`, boards whose name or string tags do,
/// and the folders holding them. Matching ignores case. Electron lowercases
/// only the tags and text, so a term with a capital never matched; the Rust
/// app lowercases the term too.
pub fn filter_tree(entries: &[Entry], term: &str) -> Vec<Entry> {
    let term = term.to_lowercase();
    if term.is_empty() {
        return entries.to_vec();
    }
    let has = |s: &str| s.to_lowercase().contains(&term);
    let mut out = Vec::new();
    for e in entries {
        match e {
            Entry::Snippet { snippet, .. } => {
                let tags = matches!(&snippet.tags, Some(Tags::List(l)) if l.iter().any(|t| has(t)));
                if tags || snippet.text.as_deref().is_some_and(has) {
                    out.push(e.clone());
                }
            }
            Entry::Board { board, .. } => {
                if has(&board.name) || board.tags.iter().any(|t| t.as_str().is_some_and(has)) {
                    out.push(e.clone());
                }
            }
            Entry::Folder {
                name,
                path,
                children,
            } => {
                let children = filter_tree(children, &term);
                if !children.is_empty() {
                    out.push(Entry::Folder {
                        name: name.clone(),
                        path: path.clone(),
                        children,
                    });
                }
            }
        }
    }
    out
}
