//! The board side of the main content: the slots in board_markup.rs
//! (generated from index.html) and the buttons' clicks. Markup, ids,
//! classes, titles and inline styles follow src/bootstrap/boards.js and
//! board/*.js so style.css applies unchanged.

use crate::icons::Icon;
use crate::ui::{Gesture, Menu, MenuKind, Modal, Pending, Picker, Ui};
use dioxus::prelude::*;
use pw_core::board::{board_tags, card_tags, js_num, Card};
use pw_core::color::{is_hex6, pointer_for, wheel_pick};
use serde_json::json;

/// A main-content button with an id (wired by board_markup.rs).
pub fn click(id: &'static str) {
    let mut ui = consume_context::<Ui>();
    match id {
        "toggleSnippetColorsBtn" => toggle_card_colors(ui),
        "copyCompiledBtn" => copy_compiled(ui),
        "toggleColorBtn" => toggle_compiled_colors(ui),
        "saveCompiledBtn" => save_compiled(ui),
        "exportToObsidianBtn" => export_markdown(ui),
        "sendToComfyUIBtn" => send_to_comfyui(ui),
        "newBoardBtn" => ui.modal.set(Modal::NewBoard {
            folder: String::new(),
        }),
        "clearBoardBtn" => ask_clear_board(ui),
        "backgroundColorBtn" => {
            let current = ui
                .boards
                .peek()
                .settings
                .background
                .clone()
                .map(|c| c.to_lowercase())
                // getComputedStyle(--bg-app) when no colour is set.
                .unwrap_or_else(|| "#0f1115".into());
            open_picker(ui, None, &current);
        }
        _ => ui.toast("info", format!("{id}: not in the Rust app yet")),
    }
}

/// #currentBoardInfo: Electron's updateCurrentBoardInfo is never called,
/// so it stays empty there; kept empty here to match.
#[component]
pub fn CurrentBoardInfo() -> Element {
    rsx! { div { id: "currentBoardInfo", class: "current-board-info" } }
}

/// #boardSelect, filled by populateBoardSelectDropdown.
#[component]
pub fn BoardSelect() -> Element {
    let mut ui = use_context::<Ui>();
    let options: Vec<(String, String)> = ui
        .boards
        .read()
        .boards
        .iter()
        .filter_map(|b| {
            let id = b["id"].as_str().filter(|s| !s.is_empty())?;
            let name = b["name"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or("Untitled Board");
            Some((id.to_string(), name.to_string()))
        })
        .collect();
    let active = ui.active_board_id.read().clone();
    rsx! {
        select {
            id: "boardSelect",
            class: "board-select",
            title: "Select an existing board",
            onchange: move |e| {
                let id = e.value();
                if !id.is_empty() {
                    ui.active_board_id.set(id);
                }
            },
            option { value: "", "Select Board..." }
            for (id, name) in options {
                option { value: "{id}", selected: id == active, "{name}" }
            }
        }
    }
}

/// #toggleSnippetColorsBtn as app.js leaves it after startup.
#[component]
pub fn CardColorsButton() -> Element {
    let ui = use_context::<Ui>();
    let on = ui.boards.read().settings.show_card_colors;
    rsx! {
        button {
            id: "toggleSnippetColorsBtn",
            class: if on { "control-btn active" } else { "control-btn" },
            title: "Toggle snippet colors on board",
            onclick: move |_| click("toggleSnippetColorsBtn"),
            Icon { name: "droplet" }
            if on { "Hide Colors" } else { "Colors" }
        }
    }
}

/// updateBoardTagsDisplay.
#[component]
pub fn BoardTags() -> Element {
    let mut ui = use_context::<Ui>();
    let tags = ui
        .boards
        .read()
        .get(&ui.active_board_id.read())
        .map(board_tags)
        .unwrap_or_default();
    rsx! {
        div { id: "boardTagsDisplay", class: "board-tags-display",
            for t in tags {
                span {
                    class: "board-tag",
                    onclick: {
                        let t = t.clone();
                        move |_| ui.search.set(t.clone())
                    },
                    "{t}"
                }
            }
        }
    }
}

/// #promptBoard: board name, placeholder, then the cards (renderBoard).
#[component]
pub fn PromptBoard() -> Element {
    let mut ui = use_context::<Ui>();
    let boards = ui.boards.read();
    let active = ui.active_board_id.read();
    let board = boards.get(&active);
    let cards = board.map(|b| boards.renderable(b)).unwrap_or_default();
    let name = board
        .and_then(|b| b["name"].as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("Untitled Board")
        .to_string();
    let show_colors = boards.settings.show_card_colors;
    let style = boards
        .settings
        .background
        .as_ref()
        .map(|c| format!("background-color: {c};"))
        .unwrap_or_default();
    let placeholder = if cards.is_empty() {
        "display: block;"
    } else {
        "display: none;"
    };
    let cards: Vec<_> = cards
        .into_iter()
        .map(|(c, s)| {
            let promptkit = s
                .extra
                .get("promptkit")
                .is_some_and(|v| !v.is_null() && v != false);
            (c, card_tags(s).to_vec(), s.text.clone(), promptkit)
        })
        .collect();
    rsx! {
        div { id: "promptBoard", class: "prompt-board", style,
            onmounted: move |e| ui.board_el.set(Some(e.data())),
            if board.is_some() {
                div { class: "board-name-display",
                    div { class: "board-name-content",
                        Icon { name: "layout" }
                        span { class: "board-name-text", "{name}" }
                    }
                }
            }
            div { class: "board-placeholder", style: placeholder,
                "Drag snippets here to build your prompt"
            }
            for (card, tags, text, promptkit) in cards {
                BoardCard {
                    key: "{card.id}",
                    card: card.clone(),
                    tags,
                    text: card.custom_text.clone().or(text.filter(|t| !t.is_empty())).unwrap_or_else(|| "No text available".into()),
                    promptkit,
                    bg: if show_colors { card.color_or_default().to_string() } else { "#36393f".to_string() },
                }
            }
        }
    }
}

#[derive(Props, Clone, PartialEq)]
struct BoardCardProps {
    card: pw_core::board::Card,
    tags: Vec<String>,
    text: String,
    bg: String,
    promptkit: bool,
}

#[component]
fn BoardCard(props: BoardCardProps) -> Element {
    let mut ui = use_context::<Ui>();
    let c = props.card.clone();
    let gesture = ui.gesture.read().clone().filter(|g| g.card_id == c.id);
    let mut class = vec!["board-card"];
    if c.locked {
        class.push("locked");
    }
    if c.width <= 220.0 {
        class.push("min-width");
    }
    match &gesture {
        Some(g) if g.resize => class.push("resizing"),
        Some(_) => class.push("dragging"),
        None => {}
    }
    let class = class.join(" ");
    let style = format!(
        "left: {}px; top: {}px; width: {}px; height: {}px; background-color: {};",
        c.x, c.y, c.width, c.height, props.bg
    );
    let n = props.tags.len();
    let (color_title, lock_icon, lock_title) = if c.locked {
        (
            "Cannot change color - card is locked",
            "lock",
            "Unlock card (allow moving and resizing)",
        )
    } else {
        (
            "Open color picker",
            "unlock",
            "Lock card (prevent moving and resizing)",
        )
    };
    let (id_m, id_d, id_r, id_c, id_l, id_x, id_ctx) = (
        c.id.clone(),
        c.id.clone(),
        c.id.clone(),
        c.id.clone(),
        c.id.clone(),
        c.id.clone(),
        c.id.clone(),
    );
    let color = c.color_or_default().to_string();
    let locked = c.locked;
    let snippet_path = c.snippet_path.clone();
    let promptkit = props.promptkit;
    rsx! {
        div {
            id: "{c.id}",
            class,
            style,
            draggable: "false",
            onmounted: move |e| {
                ui.card_els.write().insert(id_m.clone(), e.data());
            },
            oncontextmenu: move |e: MouseEvent| {
                e.prevent_default();
                e.stop_propagation();
                let p = e.client_coordinates();
                ui.menu.set(Some(Menu {
                    kind: MenuKind::Card(id_ctx.clone()),
                    x: p.x,
                    y: p.y,
                    path: snippet_path.clone(),
                    promptkit,
                }));
            },
            div {
                class: "card-header",
                title: "Drag to move card",
                draggable: "true",
                onmousedown: move |e: MouseEvent| {
                    e.prevent_default();
                    start_gesture(ui, &id_d, false, e.client_coordinates());
                },
                if n == 0 {
                    "Snippet"
                }
                for (i, tag) in props.tags.iter().cloned().enumerate() {
                    span {
                        class: "tag-item",
                        title: "Click to filter by tag: {tag}",
                        style: "pointer-events: auto; z-index: 10;",
                        draggable: "false",
                        onmousedown: move |e: MouseEvent| {
                            e.stop_propagation();
                            e.prevent_default();
                        },
                        onclick: {
                            let tag = tag.clone();
                            move |e: MouseEvent| {
                                e.stop_propagation();
                                ui.search.set(tag.clone());
                            }
                        },
                        "{tag}"
                    }
                    if i + 1 < n {
                        span { class: "tag-separator", ", " }
                    }
                }
            }
            div {
                class: "card-content",
                title: "Right-click to edit snippet or select text to split",
                style: "user-select: text; cursor: text; pointer-events: auto; white-space: pre-wrap; overflow-wrap: break-word;",
                "data-text": "{props.text}",
                contenteditable: "false",
                spellcheck: "false",
                "{props.text}"
            }
            div { class: "card-actions",
                button {
                    title: color_title,
                    onclick: move |e: MouseEvent| {
                        e.stop_propagation();
                        if locked {
                            ui.toast("warning", "Cannot change color - card is locked");
                        } else {
                            open_picker(ui, Some(&id_c), &color);
                        }
                    },
                    Icon { name: "droplet" }
                }
                button {
                    title: lock_title,
                    onclick: move |e: MouseEvent| {
                        e.stop_propagation();
                        toggle_lock(ui, &id_l);
                    },
                    Icon { name: lock_icon }
                }
                button {
                    title: "Remove card from board",
                    onclick: move |e: MouseEvent| {
                        e.stop_propagation();
                        remove_card(ui, &id_x);
                    },
                    Icon { name: "trash-2" }
                }
            }
            div {
                class: "resize-handle",
                title: "Drag to resize card",
                onmousedown: move |e: MouseEvent| {
                    e.prevent_default();
                    e.stop_propagation();
                    start_gesture(ui, &id_r, true, e.client_coordinates());
                },
            }
        }
    }
}

/// Write the boards (saveBoards); a failure is shown, not lost.
pub fn save(mut ui: Ui) -> bool {
    let data = ui.data.peek().clone();
    let active = ui.active_board_id.peek().clone();
    let expanded = *ui.compiled_expanded.peek();
    let result = ui.boards.peek().save(&data, &active, expanded);
    match result {
        Ok(()) => true,
        Err(e) => {
            ui.toast("error", format!("Could not save boards: {e}"));
            false
        }
    }
}

/// Change a card of the active board; false if it is not there.
fn edit_card(
    mut ui: Ui,
    id: &str,
    f: impl FnOnce(&mut serde_json::Map<String, serde_json::Value>),
) -> bool {
    let active = ui.active_board_id.peek().clone();
    let mut boards = ui.boards.write();
    match boards.card_mut(&active, id) {
        Some(card) => {
            f(card);
            true
        }
        None => false,
    }
}

fn card(ui: Ui, id: &str) -> Option<Card> {
    let boards = ui.boards.peek();
    boards
        .get(&ui.active_board_id.peek())
        .and_then(|b| pw_core::board::cards(b).into_iter().find(|c| c.id == id))
}

/// toggleCardLock.
fn toggle_lock(mut ui: Ui, id: &str) {
    let mut locked = false;
    if !edit_card(ui, id, |c| {
        locked = c.get("locked").and_then(|v| v.as_bool()) != Some(true);
        c.insert("locked".into(), json!(locked));
    }) {
        return;
    }
    if save(ui) {
        ui.toast(
            "success",
            if locked {
                "Card locked"
            } else {
                "Card unlocked"
            },
        );
    }
}

/// removeCardFromBoard: a locked card stays.
fn remove_card(mut ui: Ui, id: &str) {
    if card(ui, id).is_some_and(|c| c.locked) {
        ui.toast("warning", "Cannot remove locked card. Unlock it first.");
        return;
    }
    let active = ui.active_board_id.peek().clone();
    if !ui.boards.write().remove_card(&active, id) {
        return;
    }
    if save(ui) {
        ui.toast("success", "Card removed from board");
    }
}

/// toggleCardColors. Electron saves the setting only with the next board
/// save; this saves it now.
fn toggle_card_colors(mut ui: Ui) {
    let on = {
        let mut b = ui.boards.write();
        b.settings.show_card_colors = !b.settings.show_card_colors;
        b.settings.show_card_colors
    };
    save(ui);
    ui.toast(
        "success",
        if on {
            "Card colors enabled"
        } else {
            "Card colors disabled"
        },
    );
}

/// The active board's compiled prompt, as #compiledPrompt's textContent.
fn compiled_text(ui: Ui) -> String {
    let boards = ui.boards.peek();
    let parts = boards
        .get(&ui.active_board_id.peek())
        .map(|b| boards.compiled(b))
        .unwrap_or_default();
    pw_core::board::compiled_text(&parts)
}

/// navigator.clipboard.writeText in the webview.
fn write_clipboard(text: &str) {
    let js = format!(
        "navigator.clipboard.writeText({})",
        serde_json::to_string(text).unwrap_or_default()
    );
    document::eval(&js);
}

/// copyCompiledPrompt.
fn copy_compiled(mut ui: Ui) {
    let text = compiled_text(ui);
    if text.is_empty() {
        ui.toast("error", "No compiled prompt to copy");
        return;
    }
    write_clipboard(&text);
    ui.toast("success", "Compiled prompt copied to clipboard");
}

/// toggleCompiledColors. Electron does not save the setting; this does.
fn toggle_compiled_colors(mut ui: Ui) {
    let on = {
        let mut b = ui.boards.write();
        b.settings.show_compiled_colors = !b.settings.show_compiled_colors;
        b.settings.show_compiled_colors
    };
    ui.compiled_colors_toggled.set(true);
    save(ui);
    ui.toast(
        "success",
        if on {
            "Colors enabled"
        } else {
            "Colors disabled"
        },
    );
}

/// saveCompiledSnippet: the snippet modal, filled with the prompt and the
/// tags of every card's snippet (first seen first).
fn save_compiled(mut ui: Ui) {
    let text = compiled_text(ui);
    if text.trim().is_empty() {
        ui.toast("error", "No compiled prompt to save");
        return;
    }
    let tags = {
        let boards = ui.boards.peek();
        let mut tags: Vec<String> = Vec::new();
        if let Some(b) = boards.get(&ui.active_board_id.peek()) {
            // Array tags only: a "a, b" string is skipped, as in Electron.
            for (_, s) in boards.renderable(b) {
                let Some(pw_core::model::Tags::List(list)) = &s.tags else {
                    continue;
                };
                for t in list {
                    let t = t.trim().to_string();
                    if !t.is_empty() && !tags.contains(&t) {
                        tags.push(t);
                    }
                }
            }
        }
        tags.join(", ")
    };
    ui.modal.set(Modal::NewSnippet {
        folder: String::new(),
        text,
        tags,
        compiled: true,
    });
    ui.toast("info", "Ready to save compiled prompt as snippet");
}

/// exportToObsidian. Electron's write is always refused (its guard strips
/// the drive colon and only allows .md under exports/); this writes where
/// the save dialog says, then copies the text as Electron also does.
fn export_markdown(ui: Ui) {
    let (name, tags) = {
        let boards = ui.boards.peek();
        match boards.get(&ui.active_board_id.peek()) {
            Some(b) => (
                b["name"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Untitled Board")
                    .to_string(),
                board_tags(b).to_vec(),
            ),
            None => ("Untitled Board".to_string(), Vec::new()),
        }
    };
    let compiled = compiled_text(ui);
    let mut ui = ui;
    spawn(async move {
        let iso = pw_core::store::iso_time(pw_core::store::now_ms());
        let local = document::eval(&format!("return new Date({iso:?}).toLocaleString();"))
            .await
            .ok()
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_else(|| iso.clone());
        let md = pw_core::board::export_markdown(&name, &tags, &compiled, &iso, &local);
        let Some(file) = rfd::AsyncFileDialog::new()
            .set_title("Export Markdown File")
            .set_file_name(pw_core::board::export_file_name(&name))
            .add_filter("Markdown", &["md"])
            .add_filter("All Files", &["*"])
            .save_file()
            .await
        else {
            return;
        };
        let path = file.path().to_path_buf();
        match std::fs::write(&path, &md) {
            Ok(()) => {
                write_clipboard(&md);
                ui.toast("success", format!("Exported to file: {}", path.display()));
            }
            Err(e) => ui.toast("error", format!("Failed to export: {e}")),
        }
    });
}

/// sendToComfyUI: the prompt on one line in <data>/comfyui/promptwaffle_prompt.txt.
fn send_to_comfyui(mut ui: Ui) {
    let prompt = pw_core::board::plain_prompt(&compiled_text(ui));
    if prompt.is_empty() {
        ui.toast("error", "No compiled prompt to save");
        return;
    }
    ui.toast("info", "Saving prompt to file...");
    let dir = ui.data.peek().join("comfyui");
    let result = std::fs::create_dir_all(&dir)
        .and_then(|_| std::fs::write(dir.join("promptwaffle_prompt.txt"), &prompt));
    match result {
        Ok(()) => ui.toast("success", "Prompt saved to promptwaffle_prompt.txt"),
        Err(e) => ui.toast("error", format!("Failed to save: {e}")),
    }
}

/// addCardToBoard on the active board, after a snippet was written.
pub fn add_card(mut ui: Ui, snippet_path: &str, x: f64, y: f64) {
    let active = ui.active_board_id.peek().clone();
    let id = format!("card-{}", pw_core::store::now_ms());
    let added = {
        let tree = ui.tree.peek().clone();
        let mut boards = ui.boards.write();
        boards.refresh_snippets(&tree);
        boards.add_card(&active, snippet_path, x, y, id).is_some()
    };
    if !added {
        ui.toast("error", "Snippet not found");
        return;
    }
    if save(ui) {
        ui.toast("success", "Card added to board successfully");
    }
}

/// clearBoard: refused while any card is locked, else confirmed first.
fn ask_clear_board(mut ui: Ui) {
    let active = ui.active_board_id.peek().clone();
    let (name, n, locked) = {
        let boards = ui.boards.peek();
        let Some(b) = boards.get(&active) else {
            drop(boards);
            ui.toast("error", "No active board found");
            return;
        };
        let cards = pw_core::board::cards(b);
        (
            b["name"].as_str().unwrap_or("").to_string(),
            b["cards"].as_array().map_or(0, |c| c.len()),
            cards.iter().filter(|c| c.locked).count(),
        )
    };
    if locked > 0 {
        ui.toast(
            "warning",
            format!("Cannot clear board: {locked} card(s) are locked. Unlock them first."),
        );
        return;
    }
    ui.modal.set(Modal::Confirm {
        title: "Clear Board".into(),
        message: format!(
            "Are you sure you want to clear \"{name}\"? This will remove all {n} card(s) from the board. This action cannot be undone."
        ),
        confirm: "Clear Board".into(),
        action: Pending::ClearBoard(active),
    });
}

pub fn clear_board(mut ui: Ui, id: &str) {
    let n = {
        let mut boards = ui.boards.write();
        let Some(b) = boards.boards.iter_mut().find(|b| b["id"] == id) else {
            return;
        };
        let n = b
            .get("cards")
            .and_then(|c| c.as_array())
            .map_or(0, |c| c.len());
        b.insert("cards".into(), json!([]));
        n
    };
    if save(ui) {
        ui.toast("success", format!("Cleared {n} card(s) from board"));
    }
}

/// startDrag / startResize: needs the card's and the board's rects, which
/// only the webview knows, so the gesture starts once they arrive.
fn start_gesture(mut ui: Ui, id: &str, resize: bool, at: dioxus::html::geometry::ClientPoint) {
    let Some(c) = card(ui, id) else { return };
    if c.locked {
        return;
    }
    let el = ui.card_els.peek().get(id).cloned();
    let board = ui.board_el.peek().clone();
    let id = id.to_string();
    spawn(async move {
        let (Some(el), Some(board)) = (el, board) else {
            return;
        };
        let (Ok(cr), Ok(br)) = (el.get_client_rect().await, board.get_client_rect().await) else {
            return;
        };
        ui.gesture.set(Some(Gesture {
            resize,
            card_id: id,
            mouse: (at.x, at.y),
            offset: (at.x - cr.min_x(), at.y - cr.min_y()),
            board: (br.min_x(), br.min_y(), br.width(), br.height()),
            start: (c.x, c.y, c.width, c.height),
            size: (cr.width(), cr.height()),
        }));
    });
}

/// Full-window layer that takes the mouse while a card moves or resizes
/// (Electron listens on document for the same).
#[component]
pub fn GestureLayer() -> Element {
    let mut ui = use_context::<Ui>();
    if ui.gesture.read().is_none() {
        return rsx! {};
    }
    rsx! {
        div {
            style: "position: fixed; inset: 0; z-index: 2147483647;",
            onmousemove: move |e: MouseEvent| {
                let Some(g) = ui.gesture.peek().clone() else { return };
                let p = e.client_coordinates();
                let (bl, bt, bw, bh) = g.board;
                if g.resize {
                    let w = (g.start.2 + p.x - g.mouse.0).max(220.0);
                    let h = (g.start.3 + p.y - g.mouse.1).max(140.0);
                    edit_card(ui, &g.card_id, |c| {
                        c.insert("width".into(), js_num(w));
                        c.insert("height".into(), js_num(h));
                    });
                } else {
                    let x = (p.x - bl - g.offset.0).min(bw - g.size.0).max(0.0);
                    let y = (p.y - bt - g.offset.1).min(bh - g.size.1).max(0.0);
                    edit_card(ui, &g.card_id, |c| {
                        c.insert("x".into(), js_num(x));
                        c.insert("y".into(), js_num(y));
                    });
                }
            },
            onmouseup: move |_| {
                let Some(g) = ui.gesture.peek().clone() else { return };
                ui.gesture.set(None);
                let Some(c) = card(ui, &g.card_id) else { return };
                edit_card(ui, &g.card_id, |m| {
                    if g.resize {
                        // stopResize: parseInt of the style, then the minimums.
                        m.insert("width".into(), js_num(c.width.trunc().max(220.0)));
                        m.insert("height".into(), js_num(c.height.trunc().max(140.0)));
                    } else {
                        // stopDrag: Math.round.
                        m.insert("x".into(), js_num((c.x + 0.5).floor()));
                        m.insert("y".into(), js_num((c.y + 0.5).floor()));
                    }
                });
                save(ui);
            },
        }
    }
}

/// The card right-click menu (showCardContextMenu).
#[component]
pub fn CardMenu(menu: Menu) -> Element {
    let mut ui = use_context::<Ui>();
    let MenuKind::Card(id) = menu.kind.clone() else {
        return rsx! {};
    };
    let Some(c) = card(ui, &id) else {
        return rsx! {};
    };
    let path = menu.path.clone();
    let (id_c, id_l, id_x) = (id.clone(), id.clone(), id.clone());
    let color = c.color_or_default().to_string();
    let (lock_text, lock_icon) = if c.locked {
        ("Unlock", "unlock")
    } else {
        ("Lock", "lock")
    };
    rsx! {
        div {
            id: "cardContextMenu",
            class: "context-menu",
            style: "position: fixed; left: {menu.x}px; top: {menu.y}px; z-index: 999999;",
            div {
                class: "context-menu-item",
                onclick: move |_| {
                    ui.menu.set(None);
                    crate::menus::edit(ui, &path);
                },
                Icon { name: "edit-3" }
                "Edit Snippet"
            }
            if menu.promptkit {
                div {
                    class: "context-menu-item",
                    onclick: move |_| ui.toast("info", "PromptKit is not in the Rust app yet"),
                    Icon { name: "layers" }
                    "Edit with PromptKit"
                }
            }
            div {
                class: "context-menu-item",
                onclick: move |_| {
                    ui.menu.set(None);
                    open_picker(ui, Some(&id_c), &color);
                },
                Icon { name: "droplet" }
                "Change Color"
            }
            div {
                class: "context-menu-item",
                onclick: move |_| {
                    ui.menu.set(None);
                    toggle_lock(ui, &id_l);
                },
                Icon { name: lock_icon }
                "{lock_text}"
            }
            div {
                class: "context-menu-item",
                onclick: move |_| {
                    ui.menu.set(None);
                    remove_card(ui, &id_x);
                },
                Icon { name: "trash-2" }
                "Remove from Board"
            }
        }
    }
}

/// showColorPicker for a card, or the board background (None).
fn open_picker(mut ui: Ui, id: Option<&str>, current: &str) {
    let color = if is_hex6(current) {
        current.to_string()
    } else {
        "#ff0000".to_string()
    };
    ui.picker.set(Some(Picker {
        card_id: id.map(String::from),
        input: color.to_uppercase(),
        pointer: pointer_for(&color),
        color,
        preset: None,
    }));
}

/// updateColorFromWheel({ hex }): a preset or Reset.
fn picker_set_hex(mut ui: Ui, hex: &str, preset: Option<String>) {
    if let Some(p) = ui.picker.write().as_mut() {
        p.color = hex.to_string();
        p.input = hex.to_uppercase();
        p.pointer = pointer_for(hex);
        p.preset = preset;
    }
}

const PRESETS: [(&str, &str, &str); 8] = [
    ("#2F3136", "Default", "background: #2f3136"),
    (
        "#FFFDF8",
        "Paper White",
        "background: #fffdf8; border: 1px solid #ddd",
    ),
    (
        "#F7F7F7",
        "Soft Gray",
        "background: #f7f7f7; border: 1px solid #ddd",
    ),
    (
        "#F4F1EC",
        "Warm Gray",
        "background: #f4f1ec; border: 1px solid #ddd",
    ),
    (
        "#FFF8E7",
        "Ivory",
        "background: #fff8e7; border: 1px solid #ddd",
    ),
    (
        "#F2F4F7",
        "Cool Gray",
        "background: #f2f4f7; border: 1px solid #ddd",
    ),
    (
        "#F5FBF7",
        "Mint Mist",
        "background: #f5fbf7; border: 1px solid #ddd",
    ),
    (
        "#F6FAFF",
        "Blue Fog",
        "background: #f6faff; border: 1px solid #ddd",
    ),
];

/// #colorPickerModal (index.html), shown while `ui.picker` is set.
#[component]
pub fn ColorPicker() -> Element {
    let mut ui = use_context::<Ui>();
    let mut wheel = use_signal(|| None::<std::rc::Rc<MountedData>>);
    let Some(p) = ui.picker.read().clone() else {
        return rsx! {};
    };
    let (title, reset) = match p.card_id {
        Some(_) => ("Choose Card Color", "#40444b"),
        None => ("Choose Board Background Color", "#2F3136"),
    };
    let pointer = p
        .pointer
        .map(|(x, y)| format!("left: {x}px; top: {y}px;"))
        .unwrap_or_default();
    let pick = move |e: MouseEvent| {
        let at = e.client_coordinates();
        let Some(w) = wheel.peek().clone() else {
            return;
        };
        spawn(async move {
            let Ok(r) = w.get_client_rect().await else {
                return;
            };
            if r.width() == 0.0 || r.height() == 0.0 {
                return;
            }
            let (hex, x, y) = wheel_pick(at.x - r.min_x(), at.y - r.min_y(), r.width(), r.height());
            if let Some(p) = ui.picker.write().as_mut() {
                p.input = hex.to_uppercase();
                p.color = hex;
                p.pointer = Some((x, y));
                p.preset = None;
            }
        });
    };
    rsx! {
        div {
            id: "colorPickerModal",
            class: "color-picker-modal",
            style: "display: flex;",
            onclick: move |e: MouseEvent| {
                e.stop_propagation();
                ui.picker.set(None);
            },
            div { class: "color-picker-content", onclick: move |e: MouseEvent| e.stop_propagation(),
                h3 { {title} }
                div { class: "preset-colors-section",
                    h4 { "Eye-Friendly Background Colors" }
                    div { class: "preset-colors-grid",
                        for (hex, name, swatch) in PRESETS {
                            div {
                                class: if p.preset.as_deref() == Some(hex) { "preset-color selected" } else { "preset-color" },
                                "data-color": hex,
                                title: name,
                                onclick: move |_| picker_set_hex(ui, hex, Some(hex.to_string())),
                                div { class: "preset-color-swatch", style: swatch }
                                " "
                                span { "{name}" }
                            }
                        }
                    }
                }
                " "
                div { class: "custom-color-section",
                    h4 { "Custom Color" }
                    " "
                    div {
                        class: "color-picker-wheel",
                        id: "colorWheel",
                        onmounted: move |e| wheel.set(Some(e.data())),
                        onclick: pick,
                        onmousemove: move |e: MouseEvent| {
                            if e.held_buttons().contains(dioxus::html::input_data::MouseButton::Primary) {
                                pick(e);
                            }
                        },
                        div { class: "color-picker-pointer", id: "colorPointer", style: pointer }
                    }
                    " "
                    div { class: "color-picker-preview",
                        div { class: "color-preview-box", id: "colorPreview", style: "background-color: {p.color};" }
                        " "
                        input {
                            r#type: "text",
                            class: "color-hex-input",
                            id: "colorHexInput",
                            placeholder: "#FF0000",
                            maxlength: "7",
                            value: "{p.input}",
                            oninput: move |e| {
                                let typed = e.value();
                                let hex = if typed.starts_with('#') { typed.clone() } else { format!("#{typed}") };
                                if let Some(p) = ui.picker.write().as_mut() {
                                    p.input = typed;
                                    p.preset = None;
                                    if is_hex6(&hex) {
                                        p.pointer = pointer_for(&hex);
                                        p.color = hex;
                                    }
                                }
                            },
                        }
                    }
                }
                " "
                div { class: "color-picker-buttons",
                    button { class: "reset-btn", id: "colorPickerReset",
                        onclick: move |_| picker_set_hex(ui, reset, None),
                        "Reset to Default"
                    }
                    " "
                    button { class: "cancel-btn", id: "colorPickerCancel",
                        onclick: move |_| ui.picker.set(None),
                        "Cancel"
                    }
                    " "
                    button { class: "apply-btn", id: "colorPickerApply",
                        onclick: move |_| {
                            let Some(p) = ui.picker.peek().clone() else { return };
                            ui.picker.set(None);
                            let color = p.color.clone();
                            match &p.card_id {
                                Some(id) => {
                                    if edit_card(ui, id, |c| {
                                        c.insert("color".into(), json!(color));
                                    }) && save(ui)
                                    {
                                        ui.toast("success", "Card color updated");
                                    }
                                }
                                None => {
                                    ui.boards.write().settings.background = Some(color.clone());
                                    if save(ui) {
                                        ui.toast("success", format!("Background color applied: {color}"));
                                    }
                                }
                            }
                        },
                        "Apply"
                    }
                }
            }
        }
    }
}

/// .compiled-prompt: header, the prompt (generateCompiledPrompt), buttons.
#[component]
pub fn CompiledPrompt() -> Element {
    let mut ui = use_context::<Ui>();
    let boards = ui.boards.read();
    let parts = boards
        .get(&ui.active_board_id.read())
        .map(|b| boards.compiled(b))
        .unwrap_or_default();
    let colors = boards.settings.show_compiled_colors;
    // Electron's button keeps its HTML text until first clicked.
    let colors_label = if colors && *ui.compiled_colors_toggled.read() {
        "Hide Colors"
    } else {
        "Toggle Colors"
    };
    let expanded = *ui.compiled_expanded.read();
    let chevron = if expanded {
        "chevron-down"
    } else {
        "chevron-up"
    };
    rsx! {
        div { class: if expanded { "compiled-prompt expanded" } else { "compiled-prompt" },
            div { class: "compiled-prompt-header",
                h3 { "Compiled Prompt:" }
                button {
                    id: "expandCompiledBtn",
                    class: "expand-button",
                    title: "Expand/Collapse",
                    onclick: move |_| {
                        let v = !*ui.compiled_expanded.peek();
                        ui.compiled_expanded.set(v);
                    },
                    Icon { name: chevron }
                }
            }
            div { id: "compiledPrompt", class: "compiled-prompt-output",
                for (i, (text, color)) in parts.into_iter().enumerate() {
                    if i > 0 { "," }
                    if colors {
                        span { style: "background-color: {color}; color: white; text-shadow: 0 0 5px rgba(0,0,0,0.4);", "{text}" }
                    } else {
                        span { "{text}" }
                    }
                }
            }
            div { class: "compiled-prompt-buttons",
                button { id: "copyCompiledBtn", title: "Copy compiled prompt to clipboard",
                    onclick: move |_| click("copyCompiledBtn"), "Copy to Clipboard" }
                button { id: "toggleColorBtn", class: if colors { "active" } else { "" }, title: "Show/hide card colors in compiled prompt",
                    onclick: move |_| click("toggleColorBtn"), "{colors_label}" }
                button { id: "saveCompiledBtn", title: "Save compiled prompt as a new snippet",
                    onclick: move |_| click("saveCompiledBtn"), "Save as Snippet" }
                button { id: "exportToObsidianBtn", title: "Export to Markdown file for Obsidian",
                    onclick: move |_| click("exportToObsidianBtn"),
                    Icon { name: "file-text" }
                    " Export to Markdown"
                }
                button { id: "sendToComfyUIBtn", title: "Send compiled prompt to ComfyUI",
                    onclick: move |_| click("sendToComfyUIBtn"),
                    Icon { name: "send" }
                    " Send to ComfyUI"
                }
            }
        }
    }
}
