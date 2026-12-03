//! The sidebar tree. Same elements, classes, ids, `data-path`s and inline
//! styles as the Electron renderer (src/components/Sidebar/*.js,
//! src/bootstrap/sidebar.js), so style.css renders it identically.
//! Read-only in M0: folders open and close; nothing is written.

use crate::icons::Icon;
use crate::AppData;
use dioxus::prelude::*;
use pw_core::model::{Board, Snippet};
use pw_core::tree::{sort_children, sort_root, Entry};

const DEPTH: usize = 20; // CONSTANTS.TREE_DEPTH_SPACING
const LINE_BG: &str = "rgba(255, 255, 255, 0.1)";
const CONNECTOR_BG: &str = "rgba(255, 255, 255, 0.2)";

#[component]
pub fn FoldersContainer() -> Element {
    let app = use_context::<AppData>();
    let mut entries = app.tree.clone();
    sort_root(&mut entries, app.startup.sort_ascending);
    rsx! {
        div { id: "foldersContainer",
            Items { entries, depth: 0, parent_path: String::new() }
        }
    }
}

#[component]
fn Items(entries: Vec<Entry>, depth: usize, parent_path: String) -> Element {
    let last = entries.len().saturating_sub(1);
    rsx! {
        for (i, entry) in entries.into_iter().enumerate() {
            match entry {
                Entry::Folder { name, children, .. } => rsx! {
                    Folder {
                        key: "{name}",
                        full_path: if parent_path.is_empty() { name.clone() } else { format!("{parent_path}/{name}") },
                        name,
                        entries: children,
                        depth,
                        is_last: i == last,
                    }
                },
                Entry::Snippet { path, snippet, .. } => rsx! {
                    SnippetItem { key: "{path}", path, snippet, depth, is_last: i == last }
                },
                Entry::Board { path, board, .. } => rsx! {
                    BoardItem { key: "{path}", path, board, depth, is_last: i == last }
                },
            }
        }
    }
}

/// `tree-indicator` for folders and snippets (`createTreeStyles` in utils.js).
#[component]
fn TreeIndicator(depth: usize, is_last: bool) -> Element {
    let line_left = depth * DEPTH + 10;
    rsx! {
        div {
            class: "tree-indicator",
            style: "position: absolute; left: 0px; top: 0px; width: {depth * DEPTH}px; height: 100%; pointer-events: none;",
            for i in 0..depth {
                div {
                    class: "tree-line",
                    style: "position: absolute; left: {i * DEPTH + 10}px; top: 0px; width: 1px; height: {line_height(is_last && i + 1 == depth)}; background: {LINE_BG};",
                }
            }
            if depth > 0 {
                div {
                    class: "tree-connector",
                    style: "position: absolute; left: {line_left}px; top: 20px; width: 10px; height: 1px; background: {CONNECTOR_BG};",
                }
            }
        }
    }
}

fn line_height(cut: bool) -> &'static str {
    if cut {
        "20px"
    } else {
        "100%"
    }
}

fn css_id(path: &str) -> String {
    path.replace(['\\', '/'], "-")
}

#[component]
fn Folder(
    name: String,
    full_path: String,
    entries: Vec<Entry>,
    depth: usize,
    is_last: bool,
) -> Element {
    let app = use_context::<AppData>();
    let mut open = use_signal(|| app.startup.expanded_folders.contains(&full_path));
    let mut entries = entries;
    sort_children(&mut entries, app.startup.sort_ascending);
    let class = if open() { "folder" } else { "folder collapsed" };
    let chevron = if open() {
        "chevron-down"
    } else {
        "chevron-right"
    };
    rsx! {
        div {
            class,
            id: "folder-{css_id(&full_path)}",
            "data-path": "{full_path}",
            draggable: "false",
            style: "position: relative;",
            TreeIndicator { depth, is_last }
            div {
                class: "folder-header",
                draggable: "true",
                style: "position: relative; padding-left: {depth * DEPTH + 8}px;",
                onclick: move |_| open.toggle(),
                div { class: "folder-header-left",
                    Icon { name: chevron, class: "collapse-icon" }
                    Icon { name: "folder", class: "folder-icon" }
                    span { "{name}" }
                }
                div { class: "folder-actions",
                    button { class: "action-button", title: "New subfolder", Icon { name: "folder-plus" } }
                    button { class: "action-button", title: "New snippet in folder", Icon { name: "file-plus" } }
                    button { class: "action-button", title: "New board in folder", Icon { name: "grid" } }
                    button { class: "action-button", title: "Delete folder", Icon { name: "trash-2" } }
                }
            }
            div { class: "folder-content",
                Items { entries, depth: depth + 1, parent_path: full_path.clone() }
            }
        }
    }
}

/// Sidebar text for a snippet: characters show their name; others the text,
/// cut at 80 characters with "...".
fn snippet_display_text(s: &Snippet) -> String {
    if s.is_character() {
        return s
            .name
            .clone()
            .filter(|n| !n.is_empty())
            .or_else(|| {
                s.text
                    .as_ref()
                    .map(|t| t.split(',').next().unwrap_or("").to_string())
            })
            .unwrap_or_else(|| "Unnamed Character".into());
    }
    let text = s.text.clone().unwrap_or_default();
    // JS substring counts UTF-16 units; chars differ only past the BMP.
    if text.chars().count() > 80 {
        format!("{}...", text.chars().take(80).collect::<String>())
    } else {
        text
    }
}

#[component]
fn SnippetItem(path: String, snippet: Snippet, depth: usize, is_last: bool) -> Element {
    let character = snippet.is_character();
    let pad = depth * DEPTH + 8;
    rsx! {
        div {
            class: if character { "snippet-item character-snippet" } else { "snippet-item" },
            id: "snippet-{css_id(&path)}",
            "data-path": "{path}",
            draggable: "true",
            style: "position: relative; display: flex; align-items: center; min-height: 60px; max-height: 60px; overflow: hidden; padding: 8px 8px 8px {pad}px; margin: 2px 0px;",
            TreeIndicator { depth, is_last }
            span {
                class: if character { "snippet-indicator character-indicator" } else { "snippet-indicator" },
                style: "flex-shrink: 0; width: 8px; height: 8px; margin-right: 8px; display: flex; align-items: center; justify-content: center; font-size: 12px; line-height: 1;",
                if character { Icon { name: "user" } } else { "•" }
            }
            div { class: "snippet-content", style: "flex: 1 1 0%; min-width: 0px; overflow: hidden;",
                div {
                    class: "snippet-text",
                    style: "font-size: 13px; line-height: 1.3; margin-bottom: 4px; overflow: hidden; display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow-wrap: break-word;",
                    "{snippet_display_text(&snippet)}"
                }
                div {
                    class: "snippet-tags",
                    style: "font-size: 11px; opacity: 0.7; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;",
                    "{snippet.tags_display()}"
                }
            }
        }
    }
}

fn board_info(b: &Board) -> String {
    let plural = |n: usize, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
    let mut info = plural(b.cards.len(), "snippet");
    if b.image_count() > 0 {
        info += &format!(" • {}", plural(b.image_count(), "image"));
    }
    info
}

#[component]
fn BoardItem(path: String, board: Board, depth: usize, is_last: bool) -> Element {
    let app = use_context::<AppData>();
    let active = board.id == app.startup.active_board_id;
    let (rgb, bg) = if active {
        ("46, 204, 113", "0.2")
    } else {
        ("243, 156, 18", "0.1")
    };
    let name = if board.name.is_empty() {
        "Untitled Board".to_string()
    } else {
        board.name.clone()
    };
    let tags: Vec<String> = board
        .tags
        .iter()
        .map(|t| {
            t.as_str()
                .map(String::from)
                .unwrap_or_else(|| t.to_string())
        })
        .collect();
    // Electron leaves every line full height for boards: its "cut the last
    // line" query matches the connector, not the line. Kept for parity.
    rsx! {
        div {
            class: "board-item",
            id: "board-{css_id(&path)}",
            "data-path": "{path}",
            draggable: "true",
            style: "position: relative; display: flex; align-items: flex-start; min-height: 50px; padding: 8px 8px 8px {depth * DEPTH + 8}px; margin: 2px 0px; cursor: pointer; border-radius: 4px; border-left: 3px solid rgb({rgb}); background: rgba({rgb}, {bg});",
            div {
                class: "tree-indicator",
                style: "position: absolute; left: 0px; top: 0px; width: {depth * DEPTH}px; height: 100%; pointer-events: none;",
                for i in 0..depth {
                    div {
                        class: "tree-line",
                        style: "position: absolute; left: {i * DEPTH + 10}px; top: 0px; width: 1px; height: 100%; background: {LINE_BG};",
                    }
                }
                if depth > 0 {
                    div {
                        class: "tree-connector",
                        style: "position: absolute; left: {(depth - 1) * DEPTH + 10}px; top: 25px; width: 10px; height: 1px; background: {CONNECTOR_BG};",
                    }
                }
            }
            span {
                class: "board-indicator",
                style: "flex-shrink: 0; width: 20px; height: 20px; margin-right: 8px; display: flex; align-items: center; justify-content: center; font-size: 14px; line-height: 1;",
                "🧇"
            }
            div { class: "board-content", style: "flex: 1 1 0%; min-width: 0px; overflow: hidden;",
                div {
                    class: "board-name",
                    style: "font-size: 13px; font-weight: 500; line-height: 1.3; margin-bottom: 2px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: rgb({rgb});",
                    "{name}"
                }
                div {
                    class: "board-info",
                    style: "font-size: 11px; opacity: 0.7; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;",
                    "{board_info(&board)}"
                }
                if !tags.is_empty() {
                    div { class: "board-tags",
                        for tag in tags {
                            span {
                                class: "tag",
                                title: "Click to filter by tag: {tag}",
                                style: "display: inline-block; background: rgba(255, 255, 255, 0.2); color: rgb(255, 255, 255); padding: 2px 6px; border-radius: 3px; font-size: 10px; font-weight: 500; cursor: pointer; user-select: none; transition: 0.2s;",
                                "{tag}"
                            }
                        }
                    }
                }
            }
        }
    }
}
