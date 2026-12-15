//! The sidebar tree. Same elements, classes, ids, `data-path`s and inline
//! styles as the Electron renderer (src/components/Sidebar/*.js,
//! src/bootstrap/sidebar.js), so style.css renders it identically.
//! M1: folder actions, snippet menus and tooltip write through `Ui`.

use crate::icons::Icon;
use crate::ui::{Drag, Menu, MenuKind, Modal, Pending, Ui};
use dioxus::prelude::*;
use pw_core::model::{Board, Snippet};
use pw_core::tree::{sort_children, sort_root, Entry};

const DEPTH: usize = 20; // CONSTANTS.TREE_DEPTH_SPACING
const LINE_BG: &str = "rgba(255, 255, 255, 0.1)";
const CONNECTOR_BG: &str = "rgba(255, 255, 255, 0.2)";

/// The library is one tab stop (a roving tabindex): Up/Down move between
/// rows, Right/Left open and close a folder (Left on a row goes to its
/// folder), Home/End jump, Shift+F10 or the menu key opens a row's actions
/// (a snippet's menu; a folder's action buttons, then Left/Right among
/// them and Escape back). Row buttons are out of the tab order, so Tab
/// leaves the library in one step. Installed once; it finds the tree by id
/// on each key, so a rebuilt UI keeps working.
const TREE_JS: &str = r#"
if (!window.__pwTree) {
  const ITEMS = '.folder-header-left, .snippet-item, .board-item';
  const items = () => [...(document.getElementById('foldersContainer')?.querySelectorAll(ITEMS) || [])]
    .filter(el => el.offsetParent !== null);
  const rove = (to) => {
    const all = items();
    if (!all.length) return;
    const t = to && all.includes(to) ? to : (all.find(el => el.tabIndex === 0) || all[0]);
    for (const el of all) if (el.tabIndex !== (el === t ? 0 : -1)) el.tabIndex = el === t ? 0 : -1;
    return t;
  };
  window.__pwTree = () => rove(window.__pwTreeAt);
  document.addEventListener('focusin', e => {
    const el = e.target.closest && e.target.closest(ITEMS);
    if (el && document.getElementById('foldersContainer')?.contains(el)) { window.__pwTreeAt = el; rove(el); }
  });
  document.addEventListener('keydown', e => {
    const tree = document.getElementById('foldersContainer');
    const a = document.activeElement;
    if (!tree || !a || !tree.contains(a)) return;
    // Inside a folder's action buttons: Left/Right move, Escape goes back.
    const acts = a.closest('.folder-actions');
    if (acts) {
      const bs = [...acts.querySelectorAll('button')];
      const i = bs.indexOf(a);
      if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') {
        e.preventDefault();
        bs[(i + (e.key === 'ArrowRight' ? 1 : bs.length - 1)) % bs.length].focus();
      } else if (e.key === 'Escape') {
        e.preventDefault(); e.stopPropagation();
        acts.parentElement.querySelector('.folder-header-left')?.focus();
      }
      return;
    }
    if (!a.matches(ITEMS)) return;
    const all = items();
    const i = all.indexOf(a);
    const folder = a.classList.contains('folder-header-left');
    const open = folder && a.getAttribute('aria-expanded') === 'true';
    let to = null;
    if (e.key === 'ArrowDown') to = all[i + 1];
    else if (e.key === 'ArrowUp') to = all[i - 1];
    else if (e.key === 'Home') to = all[0];
    else if (e.key === 'End') to = all[all.length - 1];
    else if (e.key === 'ArrowRight' && folder) { e.preventDefault(); if (!open) a.click(); else to = all[i + 1]; }
    else if (e.key === 'ArrowLeft') {
      e.preventDefault();
      if (open) a.click();
      else {
        const own = a.closest('[id^=folder-]');
        const parent = (folder ? own?.parentElement?.closest('[id^=folder-]') : own)?.querySelector('.folder-header-left');
        if (parent && parent !== a) to = parent;
      }
    } else if ((e.key === 'F10' && e.shiftKey) || e.key === 'ContextMenu') {
      e.preventDefault(); e.stopPropagation();
      if (folder) a.parentElement.querySelector('.folder-actions button')?.focus();
      else a.querySelector('.snippet-more')?.click();
      return;
    } else return;
    if (to) { e.preventDefault(); to.focus(); }
  }, true);
  new MutationObserver(() => window.__pwTree()).observe(document.body, { childList: true, subtree: true });
  window.__pwTree();
}
"#;


/// Snippets and boards in a (filtered) tree.
fn count_items(entries: &[Entry]) -> usize {
    entries
        .iter()
        .map(|e| match e {
            Entry::Folder { children, .. } => count_items(children),
            _ => 1,
        })
        .sum()
}

/// `text` cut into runs, each marked whether it matches `term` (case
/// ignored). Left whole when lowercasing would change its length.
fn split_hits(text: &str, term: &str) -> Vec<(String, bool)> {
    let term = term.trim().to_lowercase();
    let lower = text.to_lowercase();
    if term.is_empty() || lower.len() != text.len() {
        return vec![(text.to_string(), false)];
    }
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(i) = lower[at..].find(&term) {
        let (s, e) = (at + i, at + i + term.len());
        if s > at {
            out.push((text[at..s].to_string(), false));
        }
        out.push((text[s..e].to_string(), true));
        at = e;
    }
    if at < text.len() {
        out.push((text[at..].to_string(), false));
    }
    out
}

#[component]
pub fn FoldersContainer() -> Element {
    use_hook(|| {
        document::eval(TREE_JS);
    });
    let ui = use_context::<Ui>();
    let mut entries = ui.shown_tree();
    sort_root(&mut entries, *ui.sort_ascending.read());
    let query = ui.search.read().trim().to_string();
    let mut search = ui.search;
    let hits = count_items(&entries);
    rsx! {
        if !query.is_empty() && hits > 0 {
            div { class: "search-count", role: "status",
                if hits == 1 { "1 match" } else { "{hits} matches" }
            }
        }
        div { id: "foldersContainer", role: "tree", aria_label: "Snippet library",
            if entries.is_empty() && !query.is_empty() {
                div { class: "search-empty",
                    p { "No snippets match “{query}”." }
                    div { class: "search-empty-actions",
                        // The search is often the text you wanted: start a
                        // snippet from it.
                        button { class: "search-empty-create",
                            onclick: {
                                let q = query.clone();
                                move |_| {
                                    let mut ui = ui;
                                    ui.modal.set(Modal::NewSnippet { folder: String::new(), text: q.clone(), tags: String::new(), compiled: false });
                                }
                            },
                            Icon { name: "file-plus" }
                            "Create snippet"
                        }
                        button { class: "search-empty-clear", onclick: move |_| search.set(String::new()), "Clear search" }
                    }
                }
            }
            // Boards are where the work happens, snippets what goes on
            // them: each gets its own list. (Boards kept in folders are
            // listed here too; a folder holding only boards is not drawn.)
            {
                let boards = boards_in_order(&ui.tree.read(), *ui.sort_ascending.read());
                let (folders, loose): (Vec<Entry>, Vec<Entry>) = snippets_only(entries)
                    .into_iter()
                    .partition(|e| matches!(e, Entry::Folder { .. }));
                let heading = !folders.is_empty() && !loose.is_empty();
                rsx! {
                    if !boards.is_empty() && query.is_empty() {
                        div { class: "tree-heading tree-heading-first", role: "presentation", "Boards" }
                        for (path, board) in boards {
                            BoardItem { key: "{path}", path, board }
                        }
                        // A top-level folder in one click, where the folders are.
                        div { class: "tree-heading tree-heading-snippets",
                            span { role: "presentation", "Snippets" }
                            button { id: "newTopFolderBtn", class: "tree-heading-btn", r#type: "button",
                                title: "New folder at the top level", aria_label: "New folder at the top level",
                                onclick: move |e| { e.stop_propagation(); let mut ui = ui; ui.modal.set(crate::ui::Modal::NewFolder); },
                                Icon { name: "folder-plus" }
                                span { "New folder" }
                            }
                        }
                    }
                    Items { entries: folders, depth: 0, parent_path: String::new() }
                    if heading {
                        div { class: "tree-heading", role: "presentation", "Not in a folder" }
                    }
                    Items { entries: loose, depth: 0, parent_path: String::new() }
                }
            }
        }
    }
}

/// Every board in the tree, whatever folder it is in, by name.
fn all_boards(entries: &[Entry]) -> Vec<(String, Board)> {
    fn walk(entries: &[Entry], out: &mut Vec<(String, Board)>) {
        for e in entries {
            match e {
                Entry::Board { path, board, .. } => out.push((path.clone(), board.clone())),
                Entry::Folder { children, .. } => walk(children, out),
                Entry::Snippet { .. } => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(entries, &mut out);
    out.sort_by_key(|(_, b)| b.name.to_lowercase());
    out
}

/// The Boards list in the library's order: Z to A when that is picked.
fn boards_in_order(entries: &[Entry], ascending: bool) -> Vec<(String, Board)> {
    let mut out = all_boards(entries);
    if !ascending {
        out.reverse();
    }
    out
}

/// (snippets, boards) under these entries, at any depth.
fn count_kinds(entries: &[Entry]) -> (usize, usize) {
    entries.iter().fold((0, 0), |(s, b), e| match e {
        Entry::Snippet { .. } => (s + 1, b),
        Entry::Board { .. } => (s, b + 1),
        Entry::Folder { children, .. } => {
            let (cs, cb) = count_kinds(children);
            (s + cs, b + cb)
        }
    })
}

/// The tree without its boards. A folder that holds boards and no snippet
/// goes with them; an empty folder stays (it is there to be filled).
fn snippets_only(entries: Vec<Entry>) -> Vec<Entry> {
    entries
        .into_iter()
        .filter_map(|e| match e {
            Entry::Board { .. } => None,
            Entry::Folder { children, .. } if matches!(count_kinds(&children), (0, b) if b > 0) => None,
            Entry::Folder { name, path, children } => Some(Entry::Folder { name, path, children: snippets_only(children) }),
            e => Some(e),
        })
        .collect()
}

/// The tags used most across the library, as chips: a click searches for
/// the tag, a second click clears it.
#[component]
pub fn TagChips() -> Element {
    const SHOWN: usize = 6;
    let mut ui = use_context::<Ui>();
    let mut all = use_signal(|| false);
    fn walk(entries: &[Entry], counts: &mut std::collections::BTreeMap<String, usize>) {
        for e in entries {
            match e {
                Entry::Snippet { snippet, .. } => {
                    if let Some(pw_core::model::Tags::List(tags)) = &snippet.tags {
                        for t in tags.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
                            // One chip per tag whatever its case: the search it
                            // sets does not tell "Lighting" from "lighting".
                            *counts.entry(t.to_lowercase()).or_default() += 1;
                        }
                    }
                }
                Entry::Folder { children, .. } => walk(children, counts),
                Entry::Board { .. } => {}
            }
        }
    }
    let mut counts = std::collections::BTreeMap::new();
    walk(&ui.tree.read(), &mut counts);
    let mut tags: Vec<(String, usize)> = counts.into_iter().collect();
    tags.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase())));
    if tags.is_empty() {
        return rsx! {};
    }
    let rest = tags.len().saturating_sub(SHOWN);
    if !all() {
        tags.truncate(SHOWN);
    }
    let current = ui.search.read().trim().to_lowercase();
    rsx! {
        div { class: "tag-chips", role: "group", aria_label: "Filter by tag",
            for (tag, n) in tags {
                button {
                    key: "{tag}",
                    class: if tag.to_lowercase() == current { "tag-chip active" } else { "tag-chip" },
                    title: if n == 1 { "1 snippet".to_string() } else { format!("{n} snippets") },
                    aria_pressed: "{tag.to_lowercase() == current}",
                    onclick: {
                        let tag = tag.clone();
                        move |_| {
                            let on = ui.search.peek().trim().to_lowercase() == tag.to_lowercase();
                            ui.search.set(if on { String::new() } else { tag.clone() });
                        }
                    },
                    "{tag}"
                }
            }
            if rest > 0 {
                button {
                    class: "tag-chip tag-chip-more",
                    title: if all() { "Show fewer tags" } else { "Show all tags" },
                    aria_expanded: "{all()}",
                    onclick: move |_| all.toggle(),
                    if all() { "Fewer" } else { "+{rest}" }
                }
            }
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
                // Boards have their own list (FoldersContainer).
                Entry::Board { .. } => rsx! {},
            }
        }
    }
}

/// `tree-indicator` for folders and snippets (`createTreeStyles` in utils.js).
#[component]
fn TreeIndicator(depth: usize, is_last: bool) -> Element {
    // The stub leaves the parent's line and stops short of the chevron (it
    // started at the chevron and read as an arrow).
    let line_left = depth.saturating_sub(1) * DEPTH + 10;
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
                    style: "position: absolute; left: {line_left}px; top: 20px; width: 6px; height: 1px; background: {CONNECTOR_BG};",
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
    let mut ui = use_context::<Ui>();
    // While searching, every folder left in the tree holds a hit, so it is
    // shown open: hits are seen, not guessed at.
    let searching = !ui.search.read().trim().is_empty();
    let open = searching || ui.expanded.read().contains(&full_path);
    let mut entries = entries;
    sort_children(&mut entries, *ui.sort_ascending.read());
    let p_key = full_path.clone();
    let (p_toggle, p_sub, p_new, p_del) = (
        full_path.clone(),
        full_path.clone(),
        full_path.clone(),
        full_path.clone(),
    );
    let (p_drag, p_over, p_drop) = (full_path.clone(), full_path.clone(), full_path.clone());
    let holds = count_kinds(&entries).0;
    let over = ui.drag_over.read().as_deref() == Some(full_path.as_str());
    let class = if open { "folder" } else { "folder collapsed" };
    let chevron = if open {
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
                class: if over { "folder-header drag-over" } else { "folder-header" },
                draggable: "true",
                style: "position: relative; padding-left: {depth * DEPTH + 8}px;",
                // Folder.js: the header is the drag source and drop target.
                ondragstart: move |e| {
                    e.stop_propagation();
                    ui.tooltip.set(None);
                    ui.drag.set(Some(Drag::Folder(p_drag.clone())));
                },
                ondragend: move |_| ui.drag_end(),
                ondragover: move |e| {
                    e.prevent_default();
                    e.stop_propagation();
                    if !over {
                        ui.drag_over.set(Some(p_over.clone()));
                    }
                },
                ondragleave: move |_| {
                    if over {
                        ui.drag_over.set(None);
                    }
                },
                ondrop: move |e| {
                    e.prevent_default();
                    e.stop_propagation();
                    ui.drop_into(&p_drop);
                },
                div {
                    class: "folder-header-left",
                    // Only this part toggles, as in Folder.js; Enter, Space or
                    // Right/Left to the keyboard (TREE_JS).
                    role: "treeitem",
                    aria_keyshortcuts: "Shift+F10",
                    tabindex: "-1",
                    aria_expanded: if open { "true" } else { "false" },
                    onclick: move |e| {
                        e.stop_propagation();
                        let mut set = ui.expanded.write();
                        if !set.remove(&p_toggle) {
                            set.insert(p_toggle.clone());
                        }
                    },
                    onkeydown: move |e| {
                        if e.key() == Key::Enter || e.key() == Key::Character(" ".into()) {
                            e.prevent_default();
                            let mut set = ui.expanded.write();
                            if !set.remove(&p_key) {
                                set.insert(p_key.clone());
                            }
                        }
                    },
                    Icon { name: chevron, class: "collapse-icon" }
                    Icon { name: "folder", class: "folder-icon" }
                    span { "{name}" }
                    span { class: "folder-count", aria_label: "{holds} snippets", "{holds}" }
                }
                div { class: "folder-actions",
                    button { tabindex: "-1", class: "action-button", title: "New subfolder", aria_label: "New subfolder in {name}",
                        onclick: move |e| { e.stop_propagation(); ui.inline_folder.set(Some(p_sub.clone())); },
                        Icon { name: "folder-plus" }
                    }
                    button { tabindex: "-1", class: "action-button", title: "New snippet in folder", aria_label: "New snippet in {name}",
                        onclick: move |e| { e.stop_propagation(); ui.modal.set(Modal::new_snippet(p_new.clone())); },
                        Icon { name: "file-plus" }
                    }
                    button { tabindex: "-1", class: "action-button", title: "Rename folder", aria_label: "Rename folder {name}",
                        onclick: {
                            let (key, n) = (full_path.to_string(), name.to_string());
                            move |e: MouseEvent| {
                                e.stop_propagation();
                                ui.modal.set(Modal::Rename { folder: true, key: key.clone(), name: n.clone() });
                            }
                        },
                        Icon { name: "edit-3" }
                    }
                    // Set apart and red on hover, so it is not hit while reaching
                    // for the create actions.
                    span { class: "folder-actions-gap", aria_hidden: "true" }
                    button { tabindex: "-1", class: "action-button folder-delete", title: "Delete folder", aria_label: "Delete folder {name}",
                        onclick: move |e| {
                            e.stop_propagation();
                            ui.modal.set(folder_delete_confirmation(ui, &p_del));
                        },
                        Icon { name: "trash-2" }
                    }
                }
            }
            div { class: "folder-content",
                Items { entries, depth: depth + 1, parent_path: full_path.clone() }
            }
        }
    }
}

/// Sidebar text for a snippet: characters show their name; others the text,
/// cut at 80 characters with "…".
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
            .unwrap_or_else(|| "Unnamed character".into());
    }
    let text = s.text.clone().unwrap_or_default();
    // JS substring counts UTF-16 units; chars differ only past the BMP.
    if text.chars().count() > 80 {
        format!("{}…", text.chars().take(80).collect::<String>())
    } else {
        text
    }
}

#[component]
fn SnippetItem(path: String, snippet: Snippet, depth: usize, is_last: bool) -> Element {
    let mut ui = use_context::<Ui>();
    let character = snippet.is_character();
    let pad = depth * DEPTH + 8;
    let text = snippet.text.clone().unwrap_or_default();
    // A character is called by its name, as the row shows it.
    let aria = if character { format!("Add to board: {}", snippet_display_text(&snippet)) } else { format!("Add to board: {}", text.chars().take(60).collect::<String>()) };
    // The row is one line: the tooltip has the whole text and the tags.
    let tags = if character || matches!(snippet.tags, Some(pw_core::model::Tags::List(_))) {
        snippet.tags_display()
    } else {
        String::new()
    };
    let tip = (!text.is_empty()).then(|| if tags.is_empty() { text.clone() } else { format!("{text}\n{tags}") });
    // On the open board already: its dot takes the card's colour.
    let on_board = {
        let boards = ui.boards.read();
        boards.get(&ui.active_board_id.read()).and_then(|b| {
            pw_core::board::cards(b)
                .into_iter()
                .find(|c| crate::ui::same_path(&c.snippet_path, &path))
                .map(|c| c.color_or_default().to_string())
        })
    };
    let class = match (character, on_board.is_some()) {
        (true, true) => "snippet-item character-snippet on-board",
        (true, false) => "snippet-item character-snippet",
        (false, true) => "snippet-item on-board",
        (false, false) => "snippet-item",
    };
    let dot = on_board.as_ref().map(|c| format!("background: {c};")).unwrap_or_default();
    let (tip_enter, tip_move) = (tip.clone(), tip);
    let promptkit = snippet.extra.get("promptkit").is_some_and(|v| !v.is_null());
    let (p_ctx, p_quick, p_drag, p_key, p_more) =
        (path.clone(), path.clone(), path.clone(), path.clone(), path.clone());
    rsx! {
        div {
            class,
            id: "snippet-{css_id(&path)}",
            "data-path": "{path}",
            draggable: "true",
            onmouseenter: move |e| {
                if let Some(t) = &tip_enter {
                    let p = e.client_coordinates();
                    ui.tooltip.set(Some((p.x, p.y, t.clone())));
                }
            },
            onmousemove: move |e| {
                if let Some(t) = &tip_move {
                    let p = e.client_coordinates();
                    ui.tooltip.set(Some((p.x, p.y, t.clone())));
                }
            },
            onmouseleave: move |_| ui.tooltip.set(None),
            ondragstart: move |_| {
                ui.tooltip.set(None);
                ui.drag.set(Some(Drag::Snippet(p_drag.clone())));
            },
            ondragend: move |_| ui.drag_end(),
            oncontextmenu: move |e| {
                e.prevent_default();
                e.stop_propagation();
                let p = e.client_coordinates();
                ui.menu.set(Some(Menu { kind: MenuKind::Context, x: p.x, y: p.y, path: p_ctx.clone(), promptkit }));
            },
            tabindex: "-1",
            // A tree row, not a button: it holds the "…" button, and a
            // button inside a button is not allowed.
            role: "treeitem",
            aria_keyshortcuts: "Shift+F10",
            aria_label: "{aria}",
            onclick: move |e| {
                e.stop_propagation();
                ui.menu.set(None);
                crate::board::add_to_board(ui, &p_quick);
            },
            onkeydown: move |e| {
                if e.key() == Key::Enter {
                    crate::board::add_to_board(ui, &p_key);
                }
            },
            style: "position: relative; display: flex; align-items: center; min-height: 30px; overflow: hidden; padding: 4px 8px 4px {pad}px; margin: 1px 0px;",
            TreeIndicator { depth, is_last }
            span {
                class: if character { "snippet-indicator character-indicator" } else { "snippet-indicator" },
                style: "flex-shrink: 0; width: 8px; height: 8px; margin-right: 8px; display: flex; align-items: center; justify-content: center; font-size: 12px; line-height: 1;",
                if character { Icon { name: "user" } } else { span { class: "snippet-dot", style: "{dot}" } }
            }
            div { class: "snippet-content", style: "flex: 1 1 0%; min-width: 0px; overflow: hidden;",
                div {
                    class: "snippet-text",
                    style: "font-size: 13px; line-height: 1.3; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;",
                    for (part, hit) in split_hits(&snippet_display_text(&snippet), &ui.search.read()) {
                        if hit { mark { class: "search-hit", "{part}" } } else { "{part}" }
                    }
                }
            }
            if on_board.is_some() {
                span { class: "snippet-on-board", title: "On this board", aria_label: "On this board",
                    Icon { name: "check" }
                }
            }
            // What a click does, shown on hover (the row itself is the button).
            span { class: "snippet-add-cue", aria_hidden: "true",
                Icon { name: "plus" }
                "Add"
            }
            // Edit, duplicate and delete without a right click.
            button {
                class: "snippet-more",
                id: "more-{css_id(&path)}",
                aria_label: "More actions",
                title: "More actions",
                aria_haspopup: "menu",
                tabindex: "-1",
                onkeydown: move |e: KeyboardEvent| e.stop_propagation(),
                onclick: move |e: MouseEvent| {
                    e.stop_propagation();
                    ui.tooltip.set(None);
                    crate::menus::open_under(ui, format!("more-{}", css_id(&p_more)), MenuKind::Context, p_more.clone(), promptkit);
                },
                Icon { name: "more-horizontal" }
            }
        }
    }
}

/// setCurrentBoard with the id of the loaded board of that name (Electron's
/// fullBoardData), else the file's own id. A loaded board with the file's
/// id wins, so two boards of one name each open their own.
fn open_board(mut ui: Ui, name: &str, id: &str) {
    let boards = ui.boards.peek();
    let found = boards.boards.iter()
        .find(|b| b["id"] == id)
        .or_else(|| boards.boards.iter().find(|b| b["name"] == name))
        .and_then(|b| b["id"].as_str().map(String::from));
    drop(boards);
    ui.active_board_id.set(found.unwrap_or_else(|| id.to_string()));
}

fn board_info(b: &Board) -> String {
    let plural = |n: usize, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
    let mut info = plural(b.cards.len(), "card");
    if b.image_count() > 0 {
        info += &format!(" • {}", plural(b.image_count(), "image"));
    }
    info
}

#[component]
fn BoardItem(path: String, board: Board) -> Element {
    let mut ui = use_context::<Ui>();
    // Electron draws the loaded board of that name (fullBoardData), so the
    // counts and tags follow unsaved changes.
    let mut board = board;
    // By id first: two boards of one name are not each other.
    let boards = ui.boards.read();
    let live = boards
        .boards
        .iter()
        .find(|b| b["id"] == board.id.as_str())
        .or_else(|| boards.boards.iter().find(|b| b["name"] == board.name.as_str()))
        .cloned();
    drop(boards);
    if let Some(live) = live {
        if let Ok(b) = serde_json::from_value::<Board>(serde_json::Value::Object(live)) {
            board = b;
        }
    }
    let active = board.id == *ui.active_board_id.read();
    let drag = Drag::Board {
        path: path.clone(),
        id: board.id.clone(),
        name: board.name.clone(),
    };
    let hover = ui.hovered_board.read().as_deref() == Some(path.as_str());
    let mut item_el = use_signal(|| None::<std::rc::Rc<MountedData>>);
    let images: Vec<serde_json::Map<String, serde_json::Value>> = board
        .images
        .clone()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|v| match v {
            serde_json::Value::Object(m) => Some(m),
            _ => None,
        })
        .collect();
    // The open board: a full indigo border and tint, no side stripe.
    let (border, bg) = match (active, hover) {
        (true, false) => ("rgba(99, 102, 241, 0.6)", "rgba(99, 102, 241, 0.14)"),
        (true, true) => ("rgba(99, 102, 241, 0.6)", "rgba(99, 102, 241, 0.2)"),
        (false, false) => ("transparent", "transparent"),
        (false, true) => ("transparent", "var(--bg-hover)"),
    };
    let name = if board.name.is_empty() {
        "Untitled Board".to_string()
    } else {
        board.name.clone()
    };
    let cards = board.cards.len();
    rsx! {
        div {
            class: if active { "board-item current" } else { "board-item" },
            id: "board-{css_id(&path)}",
            tabindex: "-1",
            role: "treeitem",
            aria_current: if active { "true" } else { "false" },
            aria_label: "Open board {name}",
            "data-path": "{path}",
            draggable: "true",
            ondragstart: move |_| ui.drag.set(Some(drag.clone())),
            ondragend: move |_| ui.drag_end(),
            onmounted: move |e| item_el.set(Some(e.data())),
            onmouseenter: {
                let p = path.clone();
                let images = images.clone();
                move |_| {
                    ui.hovered_board.set(Some(p.clone()));
                    if let (false, Some(el)) = (images.is_empty(), item_el.peek().clone()) {
                        crate::images::show_preview(ui, el, images.clone());
                    }
                }
            },
            onmouseleave: move |_| {
                ui.hovered_board.set(None);
                ui.image_preview.set(None);
            },
            // setCurrentBoard with the id of the loaded board of that name
            // (Electron's fullBoardData), else the file's own id.
            onclick: {
                let (name, id) = (board.name.clone(), board.id.clone());
                move |_| open_board(ui, &name, &id)
            },
            onkeydown: {
                let (name, id) = (board.name.clone(), board.id.clone());
                move |e: KeyboardEvent| if e.key() == Key::Enter || e.key() == Key::Character(" ".into()) {
                    e.prevent_default();
                    open_board(ui, &name, &id);
                }
            },
            title: "{board_info(&board)}",
            style: "display: flex; align-items: center; min-height: 30px; padding: 4px 8px; margin: 1px 0px; cursor: pointer; border-radius: 6px; border: 1px solid {border}; background: {bg};",
            span { class: "board-indicator", Icon { name: "layout" } }
            span { class: "board-name", "{name}" }
            if !images.is_empty() {
                crate::images::BoardImageIndicator { count: images.len() }
            }
            // Shown on hover, in the count's place.
            button { tabindex: "-1", class: "action-button board-rename", title: "Save a copy of this board", aria_label: "Save a copy of board {name}",
                onclick: {
                    let id = board.id.clone();
                    move |e: MouseEvent| {
                        e.stop_propagation();
                        crate::board::save_copy(ui, &id);
                    }
                },
                Icon { name: "copy" }
            }
            button { tabindex: "-1", class: "action-button board-rename", title: "Rename board", aria_label: "Rename board {name}",
                onclick: {
                    let (key, n) = (board.id.clone(), board.name.clone());
                    move |e: MouseEvent| {
                        e.stop_propagation();
                        ui.modal.set(Modal::Rename { folder: false, key: key.clone(), name: n.clone() });
                    }
                },
                Icon { name: "edit-3" }
            }
            span { class: "board-count", aria_label: "{cards} cards", "{cards}" }
        }
    }
}

/// The sidebar "New Folder Name" row (`showInlineFolderCreation` /
/// `createInlineFolder` in item-actions.js), opened by a folder's
/// "New subfolder" button.
#[component]
pub fn InlineFolderCreation() -> Element {
    let mut ui = use_context::<Ui>();
    let mut name = use_signal(String::new);
    let Some(parent) = ui.inline_folder.read().clone() else {
        return rsx! {};
    };
    let p2 = parent.clone();
    let mut create = move |parent: String| {
        let n = name.peek().trim().to_string();
        if n.is_empty() {
            ui.toast("error", "Please enter a folder name");
            return;
        }
        let msg = match parent.is_empty() {
            true => format!("Created folder: {n}"),
            false => format!("Created folder: {n} in {parent}"),
        };
        if ui.write(msg, |s| s.create_folder(&parent, &n)).is_some() {
            name.set(String::new());
            ui.inline_folder.set(None);
        }
    };
    rsx! {
        div { id: "inlineFolderCreation", class: "inline-folder-creation", style: "display: block;",
            label { r#for: "newFolderNameInput", "New folder name" }
            div { class: "inline-folder-input-container",
                input {
                    r#type: "text",
                    id: "newFolderNameInput",
                    placeholder: "Enter folder name…",
                    value: "{name}",
                    oninput: move |e| name.set(e.value()),
                    onkeydown: move |e| if e.key() == Key::Enter { create(parent.clone()) },
                    onmounted: |e| async move { let _ = e.set_focus(true).await; },
                }
                button { r#type: "button", id: "createInlineFolderBtn", class: "small-button", title: "Create folder",
                    onclick: move |_| create(p2.clone()),
                    Icon { name: "check" }
                }
                button { r#type: "button", id: "cancelInlineFolderBtn", class: "small-button secondary", title: "Cancel",
                    onclick: move |_| { name.set(String::new()); ui.inline_folder.set(None); },
                    Icon { name: "x" }
                }
            }
        }
    }
}

/// Delete folder, saying what goes with it: "3 snippets, 1 board and 2
/// folders", so nobody deletes a full folder thinking it is empty.
fn folder_delete_confirmation(ui: Ui, path: &str) -> Modal {
    fn find<'a>(entries: &'a [Entry], path: &str) -> Option<&'a [Entry]> {
        entries.iter().find_map(|e| match e {
            Entry::Folder { path: p, children, .. } if crate::ui::same_path(p, path) => Some(children.as_slice()),
            Entry::Folder { children, .. } => find(children, path),
            _ => None,
        })
    }
    fn count(entries: &[Entry], n: &mut [usize; 3]) {
        for e in entries {
            match e {
                Entry::Snippet { .. } => n[0] += 1,
                Entry::Board { .. } => n[1] += 1,
                Entry::Folder { children, .. } => {
                    n[2] += 1;
                    count(children, n);
                }
            }
        }
    }
    let mut n = [0usize; 3];
    if let Some(children) = find(&ui.tree.read(), path) {
        count(children, &mut n);
    }
    let parts: Vec<String> = [(n[0], "snippet", "snippets"), (n[1], "board", "boards"), (n[2], "folder", "folders")]
        .into_iter()
        .filter(|(c, _, _)| *c > 0)
        .map(|(c, one, many)| format!("{c} {}", if c == 1 { one } else { many }))
        .collect();
    let what = match parts.as_slice() {
        [] => "It is empty.".to_string(),
        [one] => format!("It holds {one}, deleted with it."),
        [rest @ .., last] => format!("It holds {} and {last}, deleted with it.", rest.join(", ")),
    };
    let name = path.rsplit(['/', char::from(92)]).next().unwrap_or(path);
    Modal::Confirm {
        title: "Delete folder".into(),
        message: format!("Delete the folder \"{name}\"? {what} This can't be undone."),
        confirm: "Delete folder".into(),
        action: Pending::DeleteFolder(path.to_string()),
    }
}
