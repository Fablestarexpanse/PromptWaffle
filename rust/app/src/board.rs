//! The board side of the main content: the slots in board_markup.rs
//! (generated from index.html) and the buttons' clicks. Markup, ids,
//! classes, titles and inline styles follow src/bootstrap/boards.js and
//! board/*.js so style.css applies unchanged.

use crate::icons::Icon;
use crate::ui::{
    Drag, Gesture, Menu, MenuKind, Modal, Pending, Picker, Selection, Ui, BOARD_TARGET,
};
use dioxus::prelude::*;
use pw_core::board::{board_tags, card_tags, chain_after, drag_group, joints, js_num, snap_target, Card};
use pw_core::color::{is_hex6, lightness, pointer_for, wheel_pick, with_lightness};
use serde_json::json;

/// A main-content button with an id (wired by board_markup.rs).
pub fn click(id: &'static str) {
    let mut ui = consume_context::<Ui>();
    match id {
        "toggleSnippetColorsBtn" => toggle_card_colors(ui),
        "copyCompiledBtn" => copy_compiled(ui),
        "addImageBtn" => crate::images::upload(ui),
        "toggleColorBtn" => toggle_compiled_colors(ui),
        "saveCompiledBtn" => save_compiled(ui),
        "exportToObsidianBtn" => export_markdown(ui),
        "newBoardBtn" => ui.modal.set(Modal::NewBoard {
            folder: String::new(),
            copy_of: None,
        }),
        "clearBoardBtn" => ask_clear_board(ui),
        "openWildcardStudioBtn" => crate::wildcards::open(ui),
        "openCharacterBuilderBtn" => crate::characters::open(ui),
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
        // Every toolbar id is handled above; a new one is a bug, not news
        // for the user.
        _ => eprintln!("board::click: no handler for {id}"),
    }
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
    let (count, ok) = *ui.saved.read();
    let (saved_icon, saved_text) = if ok { ("check", "Saved") } else { ("alert-triangle", "Not saved") };
    rsx! {
        select {
            id: "boardSelect",
            class: "board-select",
            title: "Switch board",
            aria_label: "Board",
            onchange: move |e| {
                let id = e.value();
                if !id.is_empty() {
                    ui.active_board_id.set(id);
                }
            },
            
            for (id, name) in options {
                option { value: "{id}", selected: id == active, "{name}" }
            }
        }
        // Boards save themselves on every change; this says so. Keyed by
        // the save count, so each save plays its pulse again.
        for n in [count] {
            span {
                key: "{n}",
                class: if ok { "board-saved" } else { "board-saved failed" },
                role: "status",
                title: if ok { "Every change to a board is saved as you make it" } else { "The last change could not be saved" },
                Icon { name: saved_icon }
                "{saved_text}"
            }
        }
    }
}

/// "Save a copy": the New board dialog, named after the open board.
pub fn save_copy(mut ui: Ui, id: &str) {
    ui.modal.set(Modal::NewBoard {
        folder: String::new(),
        copy_of: Some(id.to_string()),
    });
}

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
    // Each board shown starts a fresh baseline for Ctrl+Z. Arrow-key moves
    // still waiting for their save are saved first, as a step of the board
    // they were made on.
    use_effect(move || {
        let _ = ui.active_board_id.read();
        flush_nudges(ui);
        reset_baseline(ui);
    });
    let boards = ui.boards.read();
    let active = ui.active_board_id.read();
    let board = boards.get(&active);
    let cards = board.map(|b| boards.renderable(b)).unwrap_or_default();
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
            // A character's card carries its first picture at the front.
            let portrait = s
                .extra
                .get("characterData")
                .and_then(|c| c.get("imagePath1"))
                .and_then(|p| p.as_str())
                .and_then(|p| crate::images::portrait_url(&ui.data.peek(), p));
            (c, card_tags(s).to_vec(), s.text.clone(), promptkit, portrait)
        })
        .collect();
    let order = board.map(|b| boards.compile_order(b)).unwrap_or_default();
    let total = order.len();
    // Snapped pairs drawn joined, and where a dragged card would snap.
    let laid: Vec<Card> = cards.iter().map(|c| c.0.clone()).collect();
    let joined = joints(&laid);
    let bg_of = |c: &Card| if show_colors { c.color_or_default().to_string() } else { "#36393f".to_string() };
    let joint_at = |l: &Card, r: &Card| {
        let y = l.y + l.height.min(r.height) / 2.0 - 20.0;
        format!("left: {}px; top: {y}px; background-color: {};", l.x + l.width - 1.0, bg_of(l))
    };
    // (key, style, left card id, right card id, joint locked)
    let joint_els: Vec<(String, String, String, String, bool)> = joined
        .iter()
        .filter_map(|(l, r)| {
            let (l, r) = (laid.iter().find(|c| c.id == *l)?, laid.iter().find(|c| c.id == *r)?);
            Some((format!("{}-{}", l.id, r.id), joint_at(l, r), l.id.clone(), r.id.clone(), r.link_locked))
        })
        .collect();
    let preview = ui
        .gesture
        .read()
        .clone()
        .filter(|g| !g.resize)
        .and_then(|g| {
            let m = laid.iter().find(|c| c.id == g.card_id)?;
            let (to, x, y) = snap_target(&laid, m)?;
            let t = laid.iter().find(|c| c.id == to)?;
            let ghost = format!("left: {x}px; top: {y}px; width: {}px; height: {}px;", m.width, m.height);
            let at = Card { x, y, ..m.clone() };
            Some((ghost, joint_at(t, &at)))
        });
    let over = ui.drag_over.read().as_deref() == Some(BOARD_TARGET);
    rsx! {
        div { id: "promptBoard",
            class: if over { "prompt-board drag-over-board" } else { "prompt-board" },
            style,
            onmounted: move |e| ui.board_el.set(Some(e.data())),
            // Cards stop this: Electron opens the menu only when the board
            // or its placeholder is hit (the board name lets clicks through).
            oncontextmenu: move |e: MouseEvent| {
                e.prevent_default();
                let p = e.client_coordinates();
                ui.menu.set(Some(Menu {
                    kind: MenuKind::Board,
                    x: p.x,
                    y: p.y,
                    path: String::new(),
                    promptkit: false,
                }));
            },
            ondragover: move |e| {
                e.prevent_default();
                if !over {
                    ui.drag_over.set(Some(BOARD_TARGET.to_string()));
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
                let at = e.client_coordinates();
                let drag = ui.drag.peek().clone();
                ui.drag_end();
                // As onBoardDrop: the highlight (scale 1.02, its transition
                // in the same class) comes off, then the rect is read, so
                // it is unscaled. Done in the page, before the next render.
                spawn(async move {
                    let r = document::eval(
                        "const b = document.getElementById('promptBoard'); b.classList.remove('drag-over-board'); const r = b.getBoundingClientRect(); return [r.left, r.top];",
                    )
                    .await;
                    let Some((left, top)) = r.ok().and_then(|v| Some((v[0].as_f64()?, v[1].as_f64()?))) else {
                        return;
                    };
                    if let Some(drag) = drag {
                        drop_on_board(ui, drag, (at.x - left, at.y - top));
                    }
                });
            },
            // The board's name is the toolbar's board picker; it is not repeated here.
            div { class: "board-placeholder", style: placeholder,
                "Click or drag a snippet to add it to the board"
            }
            for (card, tags, text, promptkit, portrait) in cards {
                BoardCard {
                    key: "{card.id}",
                    card: card.clone(),
                    tags,
                    text: card.custom_text.clone().or(text.filter(|t| !t.is_empty())).unwrap_or_else(|| "No text available".into()),
                    promptkit,
                    portrait,
                    order: order.iter().position(|id| *id == card.id).map(|i| i + 1),
                    total,
                    bg: bg_of(&card),
                    joined_left: joined.iter().any(|(_, r)| *r == card.id),
                    joined_right: joined.iter().any(|(l, _)| *l == card.id),
                }
            }
            for (key, style, left, right, locked) in joint_els {
                Fragment { key: "{key}",
                    // Under the lock: make one snippet and one card of the two.
                    button {
                        r#type: "button",
                        class: "card-merge",
                        style: "{style}",
                        title: "Merge these two into one snippet and one card",
                        aria_label: "Merge these two cards into one",
                        onmousedown: move |e| e.stop_propagation(),
                        onclick: {
                            let right = right.clone();
                            move |e: MouseEvent| {
                                e.stop_propagation();
                                merge(ui, &left, &right);
                            }
                        },
                        Icon { name: "git-merge" }
                    }
                    // The joint is the lock: locked, the two cards move as one
                    // whichever is dragged.
                    button {
                        r#type: "button",
                        class: if locked { "card-joint locked" } else { "card-joint" },
                        style,
                        title: if locked { "Locked together: click to unlock" } else { "Lock these two together, so dragging either moves both" },
                        aria_label: if locked { "Unlock these two cards from each other" } else { "Lock these two cards together" },
                        aria_pressed: "{locked}",
                        onmousedown: move |e| e.stop_propagation(),
                        onclick: move |e| {
                            e.stop_propagation();
                            toggle_joint_lock(ui, &right);
                        },
                        Icon { name: ["unlock", "lock"][usize::from(locked)] }
                    }
                }
            }
            if let Some((ghost, joint)) = preview {
                div { class: "snap-ghost", style: ghost, aria_hidden: "true" }
                div { class: "card-joint preview", style: joint, aria_hidden: "true" }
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
    /// A character's picture, as a data URL.
    portrait: Option<String>,
    /// Place in the compiled prompt; None when the card adds no text.
    order: Option<usize>,
    total: usize,
    /// Snapped onto the card to its left / has a card snapped to its right.
    joined_left: bool,
    joined_right: bool,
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
    if ui.merged.read().as_deref() == Some(c.id.as_str()) {
        class.push("just-merged");
    }
    if props.portrait.is_some() {
        class.push("has-portrait");
    }
    if c.width <= 220.0 {
        class.push("min-width");
    }
    if props.joined_left {
        class.push("joined-left");
    }
    if props.joined_right {
        class.push("joined-right");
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
    let (id_k, path_k) = (c.id.clone(), c.snippet_path.clone());
    let (id_a, text_a) = (c.id.clone(), props.text.clone());
    let assist = ui.assistant.read().settings.enabled;
    let excerpt: String = props.text.chars().take(60).collect();
    let label = match props.order {
        Some(n) => format!("Card {n} of {}: {excerpt}", props.total),
        None => format!("Card, not in the prompt: {excerpt}"),
    };
    rsx! {
        div {
            id: "{c.id}",
            class,
            style,
            draggable: "false",
            tabindex: "0",
            role: "group",
            aria_label: "{label}",
            aria_keyshortcuts: "ArrowUp ArrowDown ArrowLeft ArrowRight Alt+ArrowUp Alt+ArrowDown Delete Enter",
            // Keyboard: arrows move, Alt+Up/Down swap prompt order, Delete
            // removes, Enter edits the snippet, Shift+F10 opens the menu.
            onkeydown: move |e: KeyboardEvent| {
                let step = if e.modifiers().shift() { 50.0 } else { 10.0 };
                let alt = e.modifiers().alt();
                let (dx, dy) = match e.key() {
                    Key::ArrowUp if alt => return { e.prevent_default(); reorder(ui, &id_k, true) },
                    Key::ArrowDown if alt => return { e.prevent_default(); reorder(ui, &id_k, false) },
                    Key::ArrowUp => (0.0, -step),
                    Key::ArrowDown => (0.0, step),
                    Key::ArrowLeft => (-step, 0.0),
                    Key::ArrowRight => (step, 0.0),
                    Key::Delete | Key::Backspace => return { e.prevent_default(); remove_card(ui, &id_k) },
                    Key::Enter => return { e.prevent_default(); crate::menus::edit(ui, &path_k) },
                    _ => return,
                };
                e.prevent_default();
                nudge(ui, &id_k, dx, dy);
            },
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
            if let Some(src) = props.portrait.clone() {
                img { class: "card-portrait", src, alt: "", draggable: "false" }
            }
            div {
                // No tags: the header is just the badge, with no divider
                // under an empty row.
                class: if props.tags.is_empty() { "card-header no-tags" } else { "card-header" },
                title: "Drag to move card",
                draggable: "true",
                onmousedown: move |e: MouseEvent| {
                    // The right button opens the card menu; only the left
                    // one drags (else the card follows the pointer to the menu).
                    if e.trigger_button() != Some(dioxus::html::input_data::MouseButton::Primary) {
                        return;
                    }
                    e.prevent_default();
                    start_gesture(ui, &id_d, false, e.client_coordinates());
                },
                if let Some(n) = props.order {
                    span { class: "card-order", aria_hidden: "true", title: "Place in the prompt", "{n}" }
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
                title: "Select text to split this card. Right-click for more.",
                style: "user-select: text; cursor: text; pointer-events: auto; white-space: pre-wrap; overflow-wrap: break-word;",
                "data-text": "{props.text}",
                contenteditable: "false",
                spellcheck: "false",
                "{props.text}"
            }
            div { class: "card-actions",
                onkeydown: move |e: KeyboardEvent| e.stop_propagation(),
                // Only with LLM assist on: no card grows a button for a
                // feature that is off.
                if assist {
                    button {
                        class: "card-assist",
                        title: "Rewrite this card with the Assistant",
                        aria_label: "Rewrite with the Assistant",
                        onclick: move |e: MouseEvent| {
                            e.stop_propagation();
                            crate::assistant::ask_about_card(ui, &id_a, &text_a);
                        },
                        Icon { name: "message-square" }
                    }
                }
                button {
                    title: color_title,
                    aria_label: "Card color",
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
                    aria_label: if locked { "Unlock card" } else { "Lock card" },
                    onclick: move |e: MouseEvent| {
                        e.stop_propagation();
                        toggle_lock(ui, &id_l);
                    },
                    Icon { name: lock_icon }
                }
                button {
                    title: "Remove card from board",
                    aria_label: "Remove card",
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
    // This save carries any arrow-key moves still waiting for theirs.
    NUDGE_PENDING.store(false, std::sync::atomic::Ordering::SeqCst);
    let data = ui.data.peek().clone();
    let active = ui.active_board_id.peek().clone();
    let expanded = *ui.compiled_expanded.peek();
    // Links whose cards were moved apart or removed go with this save.
    ui.boards.write().prune_links();
    let result = ui.boards.peek().save(&data, &active, expanded);
    let count = ui.saved.peek().0 + 1;
    ui.saved.set((count, result.is_ok()));
    match result {
        Ok(()) => {
            record(ui);
            true
        }
        Err(e) => {
            ui.toast("error", format!("Could not save boards: {e}"));
            false
        }
    }
}

fn cards_of(ui: Ui, id: &str) -> Option<serde_json::Value> {
    ui.boards
        .peek()
        .get(id)
        .map(|b| b.get("cards").cloned().unwrap_or_else(|| json!([])))
}

/// After a save: if the cards of the board last shown changed since the
/// last save, keep the old list for Ctrl+Z (the last 50 changes). That is
/// the active board, or the one just left when a waiting save lands after
/// a switch.
fn record(mut ui: Ui) {
    if let Some((id, before)) = ui.baseline.peek().clone() {
        if cards_of(ui, &id).is_some_and(|now| now != before) {
            let mut h = ui.history.write();
            h.push((id, before));
            if h.len() > 50 {
                h.remove(0);
            }
            ui.future.write().clear();
        }
    }
    let active = ui.active_board_id.peek().clone();
    let Some(now) = cards_of(ui, &active) else { return };
    ui.baseline.set(Some((active, now)));
}

/// A board was shown: its current cards are what the first change undoes to.
pub fn reset_baseline(mut ui: Ui) {
    let active = ui.active_board_id.peek().clone();
    let cards = cards_of(ui, &active);
    ui.baseline.set(cards.map(|c| (active, c)));
}

/// Ctrl+Z: put the cards of the last changed board back as they were
/// before that change (a move, removal, clear, lock, colour or split).
pub fn undo(mut ui: Ui) {
    flush_nudges(ui);
    let Some((id, cards)) = ui.history.write().pop() else {
        ui.toast("info", "Nothing to undo");
        return;
    };
    if let Some(now) = cards_of(ui, &id) {
        ui.future.write().push((id.clone(), now));
    }
    restore(ui, id, cards);
}

/// Ctrl+Y (or Ctrl+Shift+Z): put back the change Ctrl+Z took away.
pub fn redo(mut ui: Ui) {
    flush_nudges(ui);
    let Some((id, cards)) = ui.future.write().pop() else {
        ui.toast("info", "Nothing to redo");
        return;
    };
    if let Some(now) = cards_of(ui, &id) {
        ui.history.write().push((id.clone(), now));
    }
    restore(ui, id, cards);
}

fn restore(mut ui: Ui, id: String, cards: serde_json::Value) {
    {
        let mut boards = ui.boards.write();
        let Some(b) = boards.boards.iter_mut().find(|b| b["id"] == id.as_str()) else {
            return;
        };
        b.insert("cards".into(), cards.clone());
    }
    if *ui.active_board_id.peek() != id {
        ui.active_board_id.set(id.clone());
    }
    // The restored list is the new baseline, so this save adds no step.
    ui.baseline.set(Some((id, cards)));
    save(ui);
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
fn toggle_lock(ui: Ui, id: &str) {
    // The lock icon on the card shows the change; no toast.
    if edit_card(ui, id, |c| {
        let locked = c.get("locked").and_then(|v| v.as_bool()) != Some(true);
        c.insert("locked".into(), json!(locked));
    }) {
        save(ui);
    }
}

/// The last arrow-key move, and whether its save is still to come.
static NUDGES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static NUDGE_PENDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Save now if arrow-key moves are waiting (before Ctrl+Z, so it undoes
/// them and not the change before; before another board is shown).
fn flush_nudges(ui: Ui) {
    if NUDGE_PENDING.load(std::sync::atomic::Ordering::SeqCst) {
        save(ui);
    }
}

/// Forget arrow-key moves waiting for their save: the window is about to
/// be rebuilt from the data folder (Reload after a restore), and the old
/// boards must not be written over the restored files.
pub fn cancel_nudges() {
    use std::sync::atomic::Ordering::SeqCst;
    NUDGES.fetch_add(1, SeqCst);
    NUDGE_PENDING.store(false, SeqCst);
}

/// Arrow keys on a focused card: move it, as a drag would. A run of
/// presses is saved once, half a second after the last, so it is one
/// Ctrl+Z step (each press wrote every board and took a step).
fn nudge(mut ui: Ui, id: &str, dx: f64, dy: f64) {
    let Some(c) = card(ui, id) else { return };
    if c.locked {
        ui.toast("warning", "Card is locked. Unlock it to move it.");
        return;
    }
    let before = prompt_place(ui, id);
    let chain = group_with_starts(ui, id);
    let floor = group_floor((c.x, c.y), &chain);
    let (x, y) = (c.x + dx.max(floor.0), c.y + dy.max(floor.1));
    edit_card(ui, id, |m| {
        m.insert("x".into(), js_num(x));
        m.insert("y".into(), js_num(y));
    });
    move_chain(ui, &chain, x - c.x, y - c.y);
    use std::sync::atomic::Ordering::SeqCst;
    let run = NUDGES.fetch_add(1, SeqCst) + 1;
    NUDGE_PENDING.store(true, SeqCst);
    // spawn_forever: tied to the card, the save was lost when the card went
    // away within the half second (a board switch, a removal), and the
    // pending mark stayed set. `cancel_nudges` (Reload) stops it.
    dioxus::core::spawn_forever(async move {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        if NUDGES.load(SeqCst) == run && NUDGE_PENDING.load(SeqCst) && ui.data.try_peek().is_ok() {
            save(ui);
        }
    });
    // A move that changes the prompt order is read out.
    let after = prompt_place(ui, id);
    if after != before {
        if let Some((i, n)) = after {
            announce(&format!("Card now {} of {n} in the prompt", i + 1));
        }
    }
}

/// The cards snapped on after `id`, with where they are now: what a drag
/// or nudge of `id` carries along. The chain stops at a locked card.
fn chain_with_starts(ui: Ui, id: &str) -> Vec<(String, f64, f64)> {
    let all = ui
        .boards
        .peek()
        .get(&ui.active_board_id.peek())
        .map(pw_core::board::cards)
        .unwrap_or_default();
    chain_after(&all, id)
        .into_iter()
        .filter_map(|r| all.iter().find(|c| c.id == r).cloned())
        .take_while(|c| !c.locked)
        .map(|c| (c.id, c.x, c.y))
        .collect()
}

/// What a drag or nudge of `id` moves with it, with where each is now:
/// the snapped chain after it, and across locked joints the cards before it.
fn group_with_starts(ui: Ui, id: &str) -> Vec<(String, f64, f64)> {
    let all = ui
        .boards
        .peek()
        .get(&ui.active_board_id.peek())
        .map(pw_core::board::cards)
        .unwrap_or_default();
    drag_group(&all, id)
        .into_iter()
        .filter_map(|r| all.iter().find(|c| c.id == r))
        .map(|c| (c.id.clone(), c.x, c.y))
        .collect()
}

/// The joint's lock button: lock or unlock the card `right` to the card it
/// is snapped onto.
fn toggle_joint_lock(ui: Ui, right: &str) {
    let locked = card(ui, right).is_some_and(|c| c.link_locked);
    edit_card(ui, right, |m| {
        if locked {
            m.remove("linkLocked");
        } else {
            m.insert("linkLocked".into(), json!(true));
        }
    });
    if save(ui) {
        announce(if locked { "Cards unlocked from each other" } else { "Cards locked together" });
    }
}

/// The merge button under a joint: the two cards become one snippet and
/// one card, which flashes once.
fn merge(mut ui: Ui, left: &str, right: &str) {
    let data = ui.data.peek().clone();
    let active = ui.active_board_id.peek().clone();
    let result = ui.boards.write().merge_cards(&data, &active, left, right, pw_core::store::now_ms());
    match result {
        Ok(_) => {
            ui.reload();
            if save(ui) {
                ui.merged.set(Some(left.to_string()));
                announce("Cards merged into one snippet");
                spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(900)).await;
                    ui.merged.set(None);
                });
            }
        }
        Err(msg) => ui.toast("error", msg),
    }
}

/// The furthest a group may move left and up (as negative numbers): no
/// card of it goes past the board's left or top edge.
fn group_floor(start: (f64, f64), chain: &[(String, f64, f64)]) -> (f64, f64) {
    chain.iter().fold((-start.0, -start.1), |(fx, fy), (_, x, y)| (fx.max(-x), fy.max(-y)))
}

/// Put each chained card at its start plus (dx, dy).
fn move_chain(ui: Ui, chain: &[(String, f64, f64)], dx: f64, dy: f64) {
    for (id, x, y) in chain {
        edit_card(ui, id, |m| {
            m.insert("x".into(), js_num(x + dx));
            m.insert("y".into(), js_num(y + dy));
        });
    }
}

/// The card's place in the prompt order, and how many cards there are.
fn prompt_place(ui: Ui, id: &str) -> Option<(usize, usize)> {
    let boards = ui.boards.peek();
    let order = boards
        .get(&ui.active_board_id.peek())
        .map(|b| boards.compile_order(b))
        .unwrap_or_default();
    order.iter().position(|o| o == id).map(|i| (i, order.len()))
}

/// Say something to a screen reader through the page's polite live region
/// (#srAnnounce, in Toasts). Cleared first so the same words are re-read.
pub fn announce(text: &str) {
    document::eval(&format!(
        "const r = document.getElementById('srAnnounce'); if (r) {{ r.textContent = ''; setTimeout(() => r.textContent = {text:?}, 50); }}"
    ));
}

/// "Fit cards to view": every unlocked card that runs past the visible
/// board moves just inside it, so nothing has to be scrolled to. One save,
/// so one Ctrl+Z puts them all back.
pub fn fit_cards(mut ui: Ui) {
    spawn(async move {
        let mut ev = document::eval(
            "const b = document.getElementById('promptBoard');              dioxus.send(b ? [b.scrollLeft, b.scrollTop, b.clientWidth, b.clientHeight] : []);",
        );
        let Ok(v) = ev.recv::<Vec<f64>>().await else { return };
        let [sl, st, w, h] = v[..] else { return };
        let cards = {
            let boards = ui.boards.peek();
            boards
                .get(&ui.active_board_id.peek())
                .map(pw_core::board::cards)
                .unwrap_or_default()
        };
        const PAD: f64 = 12.0;
        let mut moved = 0;
        let mut locked = 0;
        for c in cards {
            let x = c.x.min(sl + w - c.width - PAD).max(sl + PAD);
            let y = c.y.min(st + h - c.height - PAD).max(st + PAD);
            if (x - c.x).abs() < 0.5 && (y - c.y).abs() < 0.5 {
                continue;
            }
            if c.locked {
                locked += 1;
                continue;
            }
            edit_card(ui, &c.id, |m| {
                m.insert("x".into(), js_num(x));
                m.insert("y".into(), js_num(y));
            });
            moved += 1;
        }
        if moved > 0 {
            save(ui);
        }
        if locked > 0 {
            let msg = if locked == 1 {
                "1 locked card stayed where it is. Unlock it to move it.".to_string()
            } else {
                format!("{locked} locked cards stayed where they are. Unlock them to move them.")
            };
            ui.toast("warning", msg);
        }
    });
}

/// Alt+Up/Down on a focused card: swap places with the card before or
/// after it in the prompt, so the prompt order changes and nothing else.
fn reorder(mut ui: Ui, id: &str, earlier: bool) {
    let order = {
        let boards = ui.boards.peek();
        let active = ui.active_board_id.peek();
        boards.get(&active).map(|b| boards.compile_order(b)).unwrap_or_default()
    };
    let Some(i) = order.iter().position(|o| o == id) else { return };
    let j = if earlier { i.checked_sub(1) } else { Some(i + 1) };
    let Some(other) = j.and_then(|j| order.get(j)) else { return };
    let (Some(a), Some(b)) = (card(ui, id), card(ui, other)) else { return };
    if a.locked || b.locked {
        ui.toast("warning", "A locked card can't change places. Unlock it first.");
        return;
    }
    edit_card(ui, id, |m| {
        m.insert("x".into(), js_num(b.x));
        m.insert("y".into(), js_num(b.y));
    });
    edit_card(ui, other, |m| {
        m.insert("x".into(), js_num(a.x));
        m.insert("y".into(), js_num(a.y));
    });
    save(ui);
    if let Some((i, n)) = prompt_place(ui, id) {
        announce(&format!("Card now {} of {n} in the prompt", i + 1));
    }
}

/// "1 card", "3 cards".
fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Give a card its own text in place of its snippet's (the snippet file is
/// not touched). One undo step. False if the card is locked or gone.
pub(crate) fn set_card_text(mut ui: Ui, id: &str, text: &str) -> bool {
    if card(ui, id).is_some_and(|c| c.locked) {
        ui.toast("warning", "Card is locked. Unlock it to change its text.");
        return false;
    }
    if !edit_card(ui, id, |c| {
        c.insert("customText".into(), json!(text));
    }) {
        ui.toast("error", "That card is no longer on this board.");
        return false;
    }
    save(ui)
}

/// removeCardFromBoard: a locked card stays.
fn remove_card(mut ui: Ui, id: &str) {
    if card(ui, id).is_some_and(|c| c.locked) {
        ui.toast("warning", "Cannot remove locked card. Unlock it first.");
        return;
    }
    let active = ui.active_board_id.peek().clone();
    if ui.boards.write().take_card(&active, id).is_none() {
        return;
    }
    if save(ui) {
        ui.toast("info", "Card removed. Press Ctrl+Z to undo.");
    }
}

/// toggleCardColors. Electron saves the setting only with the next board
/// save; this saves it now.
fn toggle_card_colors(mut ui: Ui) {
    // The cards show the change; no toast.
    let mut b = ui.boards.write();
    b.settings.show_card_colors = !b.settings.show_card_colors;
    drop(b);
    save(ui);
}

/// The active board's compiled prompt, as #compiledPrompt's textContent.
pub(crate) fn compiled_text(ui: Ui) -> String {
    let boards = ui.boards.peek();
    let parts = boards
        .get(&ui.active_board_id.peek())
        .map(|b| boards.compiled(b))
        .unwrap_or_default();
    pw_core::board::compiled_text(&parts)
}

/// navigator.clipboard.writeText. The system clipboard directly: the
/// webview's clipboard API fails unless its page has focus. A failure is
/// shown; false then, so the caller does not also say "copied".
pub(crate) fn write_clipboard(text: &str) -> bool {
    match arboard::Clipboard::new().and_then(|mut c| c.set_text(text)) {
        Ok(()) => true,
        Err(e) => {
            if let Some(mut ui) = try_consume_context::<Ui>() {
                ui.toast("error", format!("Could not copy to the clipboard: {e}"));
            }
            false
        }
    }
}

/// navigator.clipboard.readText: "" when the clipboard holds no text.
pub(crate) fn read_clipboard() -> Result<String, arboard::Error> {
    match arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
        Err(arboard::Error::ContentNotAvailable) => Ok(String::new()),
        r => r,
    }
}

/// copyCompiledPrompt.
fn copy_compiled(mut ui: Ui) {
    let text = compiled_text(ui);
    if text.is_empty() {
        ui.toast("warning", "The board is empty. Add a snippet to build a prompt.");
        return;
    }
    if write_clipboard(&text) {
        ui.toast("success", "Compiled prompt copied to clipboard");
    }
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
        ui.toast("warning", "The board is empty. Add a snippet to build a prompt.");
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

/// Click or Enter on a snippet: add it at the first free spot on the board,
/// so the primary action no longer needs a drag.
pub fn add_to_board(ui: Ui, snippet_path: &str) {
    let path = snippet_path.replace(char::from(92), "/");
    let text = ui.find_snippet(&path).and_then(|s| s.text).unwrap_or_default();
    // spawn_forever: also called from dialogs that close (and unmount) at once.
    dioxus::core::spawn_forever(async move {
        let board_w = document::eval("return document.getElementById('promptBoard')?.clientWidth ?? 800")
            .join::<f64>()
            .await
            .unwrap_or(800.0);
        let cards = {
            let boards = ui.boards.peek();
            boards
                .get(&ui.active_board_id.peek())
                .map(pw_core::board::cards)
                .unwrap_or_default()
        };
        let (w, h) = pw_core::board::optimal_card_size(&text);
        let (x, y) = pw_core::board::free_spot(&cards, w as f64, h as f64, board_w);
        add_card(ui, &path, x, y);
    });
}

/// addCardToBoard on the active board, after a snippet was written.
pub fn add_card(mut ui: Ui, snippet_path: &str, x: f64, y: f64) {
    let active = ui.active_board_id.peek().clone();
    let id = format!("card-{}", pw_core::store::now_ms());
    // Not exactly on top of a card already there (new snippets all arrive at
    // one spot): step down and right until the corner is free.
    let (mut x, mut y) = (x, y);
    if let Some(b) = ui.boards.peek().get(&active) {
        let cards = pw_core::board::cards(b);
        while cards.iter().any(|c| (c.x - x).abs() < 12.0 && (c.y - y).abs() < 12.0) {
            x += 24.0;
            y += 24.0;
        }
    }
    let added = {
        let tree = ui.tree.peek().clone();
        let mut boards = ui.boards.write();
        boards.refresh_snippets(&tree);
        boards.add_card(&active, snippet_path, x, y, id).is_some()
    };
    if !added {
        ui.toast("error", "That snippet's file is gone. Refresh the library and try again.");
        return;
    }
    // The new card is the feedback; no toast.
    save(ui);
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
    // Locked cards stay: that is what the lock is for.
    if locked == n {
        ui.toast("warning", "Every card on this board is locked; nothing to clear.");
        return;
    }
    let kept = if locked > 0 {
        format!(" {} stay.", plural(locked, "locked card", "locked cards"))
    } else {
        String::new()
    };
    ui.modal.set(Modal::Confirm {
        title: "Clear board".into(),
        message: format!(
            "Clear \"{name}\"? This removes {} from the board.{kept} Ctrl+Z puts them back.",
            plural(n - locked, "card", "cards")
        ),
        confirm: "Clear board".into(),
        action: Pending::ClearBoard(active),
    });
}

pub fn clear_board(mut ui: Ui, id: &str) {
    let n = {
        let mut boards = ui.boards.write();
        let Some(b) = boards.boards.iter_mut().find(|b| b["id"] == id) else {
            return;
        };
        let Some(serde_json::Value::Array(list)) = b.get_mut("cards") else {
            return;
        };
        let before = list.len();
        list.retain(|c| c["locked"].as_bool() == Some(true));
        before - list.len()
    };
    if save(ui) {
        ui.toast("info", format!("Cleared {}. Press Ctrl+Z to undo.", plural(n, "card", "cards")));
    }
}

/// onBoardDrop: a snippet becomes a card at (x, y) on the board; a board
/// becomes the active one.
fn drop_on_board(mut ui: Ui, drag: Drag, (x, y): (f64, f64)) {
    match drag {
        Drag::Snippet(path) => add_card(ui, &path.replace(char::from(92), "/"), x, y),
        Drag::Board { id, .. } => {
            let name = ui
                .boards
                .peek()
                .get(&id)
                .map(|b| b["name"].as_str().unwrap_or("").to_string());
            match name {
                Some(_) => ui.active_board_id.set(id),
                None => ui.toast("error", "Dropped board not found"),
            }
        }
        Drag::Folder(_) => {}
    }
}

/// Ask before deleting the board with this id (the board menu, a drop on
/// Delete). The default board is never deleted.
pub fn ask_delete_board(mut ui: Ui, id: &str) {
    let found = ui.boards.peek().get(id).map(|b| {
        let text = |k: &str| b.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        (text("name"), text("filePath"))
    });
    let Some((name, path)) = found else {
        ui.toast("error", "Board not found");
        return;
    };
    if name == "Default Board" || id == "board-default" {
        ui.toast("error", "Cannot delete the default board");
        return;
    }
    let shown = if name.is_empty() { "Untitled Board" } else { &name };
    ui.modal.set(crate::dialogs::delete_confirmation(shown, "board", Pending::DeleteBoard { path, id: id.to_string() }));
}

/// deleteBoardFileImmediate. Electron removes `boards/<path>` (so the file
/// stays) and saves nothing; this deletes the file and saves.
pub fn delete_board(mut ui: Ui, path: &str, id: &str) {
    if !path.is_empty() && ui.try_write(|s| s.delete_file(path)).is_none() {
        return;
    }
    let first = {
        let mut boards = ui.boards.write();
        boards.remove_board(id);
        boards.first_id()
    };
    if *ui.active_board_id.peek() == id {
        ui.active_board_id.set(first);
    }
    if save(ui) {
        ui.toast("success", "Board deleted successfully");
    }
}

/// splitSelectedText.
fn split_selection(mut ui: Ui) {
    let sel = ui.selection.peek().clone();
    hide_selection_toolbar(ui);
    let Some(sel) = sel else {
        ui.toast("error", "No text selected for splitting");
        return;
    };
    if sel.start < 0 {
        ui.toast("error", "Invalid text selection range");
        return;
    }
    let ms = pw_core::store::now_ms();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    let new_id = format!("card_{ms}_{}", base36(nanos as u64 ^ ms as u64));
    let data = ui.data.peek().clone();
    let active = ui.active_board_id.peek().clone();
    let result = ui.boards.write().split_card(
        &data,
        &active,
        &sel.card_id,
        (sel.start as usize, sel.end.max(0) as usize),
        ms,
        new_id,
    );
    match result {
        Ok(_) => {
            ui.reload();
            let tree = ui.tree.peek().clone();
            ui.boards.write().refresh_snippets(&tree);
            if save(ui) {
                ui.toast("success", "Created new snippet from selected text");
            }
        }
        Err(msg) => ui.toast("error", msg),
    }
}

pub fn base36(mut n: u64) -> String {
    let digits = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = Vec::new();
    while out.len() < 9 {
        out.push(digits[(n % 36) as usize]);
        n /= 36;
    }
    String::from_utf8(out).unwrap_or_default()
}

fn hide_selection_toolbar(mut ui: Ui) {
    ui.selection.set(None);
    document::eval("const t = document.getElementById('textSelectionToolbar'); if (t) t.style.display = 'none';");
}

/// handleTextSelection / showSelectionToolbar, run in the page (they need
/// window.getSelection and the toolbar's size); the selection is posted
/// back here. A mousedown outside the toolbar hides it, except inside card
/// text (Electron's card content stops that mousedown).
const SELECTION_JS: &str = r#"
const tb = () => document.getElementById('textSelectionToolbar');
const hide = () => { const t = tb(); if (t) t.style.display = 'none'; dioxus.send(null); };
document.addEventListener('mouseup', ev => {
  const sel = window.getSelection();
  if (!sel || !sel.toString().trim()) return hide();
  let node = sel.anchorNode;
  while (node && node.nodeType !== Node.ELEMENT_NODE) node = node.parentNode;
  const content = node ? node.closest('.board-card .card-content') : null;
  const card = content ? content.closest('.board-card') : null;
  if (!card) return hide();
  const full = content.textContent || '';
  const text = sel.toString() || '';
  const start = full.indexOf(text);
  dioxus.send({ card: card.id, start, end: start >= 0 ? start + text.length : 0 });
  const t = tb(), x = ev.pageX, y = ev.pageY;
  if (!t) return;
  t.style.left = `${x - 100}px`;
  t.style.top = `${y - 50}px`;
  t.style.display = 'flex';
  const r = t.getBoundingClientRect();
  if (r && r.width > 0) {
    if (r.right > window.innerWidth) t.style.left = `${window.innerWidth - r.width - 10}px`;
    if (r.left < 0) t.style.left = '10px';
    if (r.top < 0) t.style.top = `${y + 20}px`;
  }
});
document.addEventListener('mousedown', e => {
  const t = tb();
  if (t && !t.contains(e.target) && !(e.target.closest && e.target.closest('.board-card .card-content'))) hide();
});
await new Promise(() => {});
"#;

/// #textSelectionToolbar (index.html); its position and display are set
/// by SELECTION_JS, as Electron sets them.
#[component]
pub fn SelectionToolbar() -> Element {
    let mut ui = use_context::<Ui>();
    use_hook(move || {
        spawn(async move {
            let mut ev = document::eval(SELECTION_JS);
            while let Ok(v) = ev.recv::<serde_json::Value>().await {
                let sel = v["card"].as_str().map(|card| Selection {
                    card_id: card.to_string(),
                    start: v["start"].as_i64().unwrap_or(-1),
                    end: v["end"].as_i64().unwrap_or(0),
                });
                ui.selection.set(sel);
            }
        });
    });
    rsx! {
        div { id: "textSelectionToolbar", class: "text-selection-toolbar",
            button {
                id: "splitTextBtn",
                onclick: move |e: MouseEvent| {
                    e.prevent_default();
                    e.stop_propagation();
                    split_selection(ui);
                },
                Icon { name: "scissors" }
                " Split into new snippet"
            }
        }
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
    // A resize shifts only what is snapped on after the card.
    let chain = if resize { chain_with_starts(ui, id) } else { group_with_starts(ui, id) };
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
            chain,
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
                if g.resize {
                    let w = (g.start.2 + p.x - g.mouse.0).max(220.0);
                    let h = (g.start.3 + p.y - g.mouse.1).max(140.0);
                    edit_card(ui, &g.card_id, |c| {
                        c.insert("width".into(), js_num(w));
                        c.insert("height".into(), js_num(h));
                    });
                    // Cards snapped on its right end ride along as it widens
                    // or narrows, or the joint would break.
                    move_chain(ui, &g.chain, w - g.start.2, 0.0);
                } else {
                    // The card follows the pointer from where it started.
                    // No clamp at the right or bottom: the board scrolls, and
                    // a clamp to the visible width made a card that already
                    // ran past the edge jump on grab.
                    let floor = group_floor((g.start.0, g.start.1), &g.chain);
                    let (dx, dy) = ((p.x - g.mouse.0).max(floor.0), (p.y - g.mouse.1).max(floor.1));
                    let (x, y) = (g.start.0 + dx, g.start.1 + dy);
                    edit_card(ui, &g.card_id, |c| {
                        c.insert("x".into(), js_num(x));
                        c.insert("y".into(), js_num(y));
                    });
                    move_chain(ui, &g.chain, dx, dy);
                }
            },
            onmouseup: move |_| {
                let Some(g) = ui.gesture.peek().clone() else { return };
                ui.gesture.set(None);
                let Some(c) = card(ui, &g.card_id) else { return };
                // Locked to the card on its left, which came along: the
                // joint stays, and the card does not snap elsewhere.
                let held = c.link_locked
                    && g.chain.iter().any(|(id, ..)| Some(id) == c.linked_to.as_ref());
                let snap = if g.resize || held {
                    None
                } else {
                    let all = ui
                        .boards
                        .peek()
                        .get(&ui.active_board_id.peek())
                        .map(pw_core::board::cards)
                        .unwrap_or_default();
                    snap_target(&all, &c)
                };
                // The chain shifts with the lead's snap or rounding.
                let end = snap.as_ref().map_or(((c.x + 0.5).floor(), (c.y + 0.5).floor()), |s| (s.1, s.2));
                if g.resize {
                    // Flush against the width the resize ends on.
                    move_chain(ui, &g.chain, c.width.trunc().max(220.0) - g.start.2, 0.0);
                } else {
                    move_chain(ui, &g.chain, end.0 - g.start.0, end.1 - g.start.1);
                }
                edit_card(ui, &g.card_id, |m| {
                    if g.resize {
                        // stopResize: parseInt of the style, then the minimums.
                        m.insert("width".into(), js_num(c.width.trunc().max(220.0)));
                        m.insert("height".into(), js_num(c.height.trunc().max(140.0)));
                    } else {
                        // Near another card's right end: snap flush beside
                        // it and join the two into one phrase. Otherwise
                        // stopDrag's Math.round, and any old link goes.
                        match snap.clone() {
                            Some((to, x, y)) => {
                                m.insert("x".into(), js_num(x));
                                m.insert("y".into(), js_num(y));
                                m.insert("linkedTo".into(), json!(to));
                            }
                            None => {
                                m.insert("x".into(), js_num((c.x + 0.5).floor()));
                                m.insert("y".into(), js_num((c.y + 0.5).floor()));
                                if !held {
                                    m.remove("linkedTo");
                                    m.remove("linkLocked");
                                }
                            }
                        }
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
    let (dup_path, dup_x, dup_y) = (c.snippet_path.clone(), c.x + 24.0, c.y + 24.0);
    let (id_c, id_l, id_x) = (id.clone(), id.clone(), id.clone());
    let color = c.color_or_default().to_string();
    let (lock_text, lock_icon) = if c.locked {
        ("Unlock", "unlock")
    } else {
        ("Lock", "lock")
    };
    rsx! {
        div {
            id: "cardContextMenu", aria_label: "Card actions",
            class: "context-menu", role: "menu",
            style: "position: fixed; left: {menu.x}px; top: {menu.y}px; z-index: 999999;",
            div {
                class: "context-menu-item", role: "menuitem", tabindex: "-1",
                onclick: move |_| {
                    ui.menu.set(None);
                    crate::menus::edit(ui, &path);
                },
                Icon { name: "edit-3" }
                "Edit snippet"
            }
            if menu.promptkit {
                div {
                    class: "context-menu-item", role: "menuitem", tabindex: "-1",
                    onclick: move |_| {
                        ui.menu.set(None);
                        crate::wildcards::open(ui);
                    },
                    Icon { name: "layers" }
                    "Edit in Wildcard Studio"
                }
            }
            div {
                class: "context-menu-item", role: "menuitem", tabindex: "-1",
                onclick: move |_| {
                    ui.menu.set(None);
                    open_picker(ui, Some(&id_c), &color);
                },
                Icon { name: "droplet" }
                "Change color"
            }
            div {
                class: "context-menu-item", role: "menuitem", tabindex: "-1",
                onclick: move |_| {
                    ui.menu.set(None);
                    toggle_lock(ui, &id_l);
                },
                Icon { name: lock_icon }
                "{lock_text}"
            }
            // A second card of the same snippet, just off this one.
            div {
                id: "duplicateCardItem",
                class: "context-menu-item", role: "menuitem", tabindex: "-1",
                onclick: move |_| {
                    ui.menu.set(None);
                    add_card(ui, &dup_path, dup_x, dup_y);
                },
                Icon { name: "copy" }
                "Duplicate"
            }
            div { class: "context-menu-separator", role: "separator" }
            div {
                class: "context-menu-item danger", role: "menuitem", tabindex: "-1",
                onclick: move |_| {
                    ui.menu.set(None);
                    remove_card(ui, &id_x);
                },
                Icon { name: "trash-2" }
                "Remove from board"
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

/// Card presets: the card palette's own hues, each at least 4.5:1 for the
/// white card text under the 38% dark overlay. The light presets above are
/// for the board background only; on a card they gave about 2.7:1.
const CARD_PRESETS: [(&str, &str); 8] = [
    ("#E74C3C", "Red"),
    ("#E91E63", "Pink"),
    ("#9B59B6", "Purple"),
    ("#3498DB", "Blue"),
    ("#1ABC9C", "Teal"),
    ("#2ECC71", "Green"),
    ("#F39C12", "Orange"),
    ("#607D8B", "Slate"),
];

/// Contrast of white card text on `hex` under the card overlay.
pub fn card_text_contrast(hex: &str) -> f64 {
    let h = hex.trim_start_matches('#');
    let ch = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0);
    let lin = |v: u8| {
        let c = f64::from(v) / 255.0 * 0.62;
        if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    let l = 0.2126 * lin(ch(0)) + 0.7152 * lin(ch(2)) + 0.0722 * lin(ch(4));
    1.05 / (l + 0.05)
}

/// #colorPickerModal (index.html), shown while `ui.picker` is set.
#[component]
pub fn ColorPicker() -> Element {
    let mut ui = use_context::<Ui>();
    let mut wheel = use_signal(|| None::<std::rc::Rc<MountedData>>);
    let Some(p) = ui.picker.read().clone() else {
        return rsx! {};
    };
    let card = p.card_id.is_some();
    let (title, reset) = if card {
        ("Card color", "#40444b")
    } else {
        ("Board background", "#2F3136")
    };
    let presets: Vec<(&'static str, &'static str, String)> = if card {
        CARD_PRESETS.iter().map(|(h, n)| (*h, *n, format!("background: {h}"))).collect()
    } else {
        PRESETS.iter().map(|(h, n, s)| (*h, *n, s.to_string())).collect()
    };
    let unreadable = card && is_hex6(&p.color) && card_text_contrast(&p.color) < 4.5;
    // What is typed must be a whole colour before Apply takes it.
    let typed = p.input.trim();
    let hex_ok = is_hex6(&if typed.starts_with('#') { typed.to_string() } else { format!("#{typed}") });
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
            role: "dialog",
            aria_modal: "true",
            aria_labelledby: "colorPickerTitle",
            style: "display: flex;",
            onclick: move |e: MouseEvent| {
                e.stop_propagation();
                ui.picker.set(None);
            },
            div { class: "color-picker-content", onclick: move |e: MouseEvent| e.stop_propagation(),
                h3 { id: "colorPickerTitle", {title} }
                div { class: "preset-colors-section",
                    h4 { if card { "Presets" } else { "Easy-on-the-eyes backgrounds" } }
                    div { class: "preset-colors-grid",
                        for (hex, name, swatch) in presets {
                            // The colour in use is marked, picked here or
                            // not.
                            div {
                                class: if p.color.eq_ignore_ascii_case(hex) { "preset-color selected" } else { "preset-color" },
                                "data-color": hex,
                                title: name,
                                role: "button",
                                tabindex: "0",
                                aria_pressed: "{p.color.eq_ignore_ascii_case(hex)}",
                                onclick: move |_| picker_set_hex(ui, hex, Some(hex.to_string())),
                                onkeydown: move |e: KeyboardEvent| {
                                    if matches!(e.key(), Key::Enter) || e.key() == Key::Character(" ".into()) {
                                        e.prevent_default();
                                        picker_set_hex(ui, hex, Some(hex.to_string()));
                                    }
                                },
                                div { class: "preset-color-swatch", style: swatch }
                                " "
                                span { "{name}" }
                            }
                        }
                    }
                }
                " "
                div { class: "custom-color-section",
                    h4 { "Custom color" }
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
                    // The wheel gives 50% lightness only; this reaches the
                    // deeper and paler shades.
                    label { class: "color-lightness",
                        span { "Lightness" }
                        input {
                            id: "colorLightness",
                            r#type: "range",
                            min: "5",
                            max: "95",
                            step: "1",
                            disabled: !is_hex6(&p.color),
                            value: "{lightness(&p.color).unwrap_or(50.0).round()}",
                            oninput: move |e: FormEvent| {
                                let Ok(l) = e.value().parse::<f64>() else { return };
                                let Some(cur) = ui.picker.peek().as_ref().map(|p| p.color.clone()) else { return };
                                if let Some(hex) = with_lightness(&cur, l) {
                                    if let Some(p) = ui.picker.write().as_mut() {
                                        p.input = hex.clone();
                                        p.color = hex;
                                        p.preset = None;
                                    }
                                }
                            },
                        }
                    }
                    " "
                    div { class: "color-picker-preview",
                        div { class: "color-preview-box", id: "colorPreview", style: "background-color: {p.color};" }
                        " "
                        input {
                            r#type: "text",
                            class: "color-hex-input",
                            id: "colorHexInput",
                            // Opening focus stays on the hex box, ahead of
                            // the lightness slider.
                            autofocus: true,
                            placeholder: "#FF0000",
                            maxlength: "7",
                            aria_label: "Hex color",
                            aria_invalid: "{!hex_ok}",
                            aria_describedby: if hex_ok { "" } else { "colorHexError" },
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
                if !hex_ok {
                    p { id: "colorHexError", class: "promptkit-field-error", role: "status",
                        "Type six hex digits, like #3A7BD5."
                    }
                }
                if unreadable {
                    p { class: "promptkit-field-error", role: "status",
                        "Card text is hard to read on this color. Pick a deeper shade."
                    }
                }
                div { class: "color-picker-buttons",
                    button { class: "reset-btn", id: "colorPickerReset",
                        onclick: move |_| picker_set_hex(ui, reset, None),
                        "Reset to default"
                    }
                    " "
                    button { class: "cancel-btn", id: "colorPickerCancel",
                        onclick: move |_| ui.picker.set(None),
                        "Cancel"
                    }
                    " "
                    button { class: "apply-btn", id: "colorPickerApply",
                        disabled: !hex_ok,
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

/// .compiled-prompt: one command row (label, count, actions, Copy) over the
/// prompt (generateCompiledPrompt), which grows with its text. Folded, the
/// dock is one line of prompt and its actions; expanded, it covers the board.
#[component]
pub fn CompiledPrompt() -> Element {
    let mut ui = use_context::<Ui>();
    let boards = ui.boards.read();
    let parts = boards
        .get(&ui.active_board_id.read())
        .map(|b| boards.compiled(b))
        .unwrap_or_default();
    let colors = boards.settings.show_compiled_colors;
    let expanded = *ui.compiled_expanded.read();
    let cards = parts.len();
    let words: usize = parts.iter().map(|(t, _, _)| t.split_whitespace().count()).sum();
    let meta = match (cards, words) {
        (0, _) => "empty".to_string(),
        (1, w) => format!("1 card · {w} {}", if w == 1 { "word" } else { "words" }),
        (c, w) => format!("{c} cards · {w} {}", if w == 1 { "word" } else { "words" }),
    };
    let class = if expanded { "compiled-prompt expanded" } else { "compiled-prompt" };
    rsx! {
        div { class, role: "region", aria_label: "Compiled prompt",
            div { class: "compiled-prompt-header",
                div { class: "compiled-prompt-title",
                    h3 { "Prompt" }
                    span { class: "compiled-prompt-meta", "{meta}" }
                    // Shown by OFF_BOARD_JS while cards sit past the board's
                    // visible edge; a click brings the next one into view. In
                    // the dock's header, so it never covers a card.
                    div { id: "offBoardCue", class: "off-board-cue", hidden: true,
                        button {
                            r#type: "button",
                            title: "Scroll the board to the next card out of view",
                            onclick: move |_| {
                                document::eval("const o = document.getElementById('offBoardCue')?.__off; if (o && o.length) o[0].scrollIntoView({ behavior: 'smooth', block: 'nearest', inline: 'nearest' });");
                            },
                            Icon { name: "arrow-right" }
                            span {}
                        }
                        button {
                            r#type: "button",
                            id: "fitCardsBtn",
                            title: "Move the cards that are out of view onto the visible board (Ctrl+Z puts them back)",
                            onclick: move |_| fit_cards(ui),
                            Icon { name: "minimize" }
                            "Fit to view"
                        }
                    }
                }
                div { class: "compiled-prompt-buttons",
                    button { id: "toggleColorBtn", class: "dock-btn", title: "Show card colors in the prompt",
                        aria_pressed: "{colors}",
                        disabled: cards == 0,
                        onclick: move |_| click("toggleColorBtn"),
                        Icon { name: "droplet" }
                        span { "Card colors" }
                    }
                    // Save as snippet and Export .md live in More.
                    button { id: "dockMoreBtn", class: "dock-btn",
                        title: "Save the prompt as a snippet, or export it",
                        aria_haspopup: "menu",
                        aria_expanded: if ui.menu.read().as_ref().is_some_and(|m| m.kind == MenuKind::Dock) { "true" } else { "false" },
                        disabled: cards == 0,
                        onclick: move |_| crate::menus::open_under(ui, "dockMoreBtn".into(), MenuKind::Dock, String::new(), false),
                        Icon { name: "more-horizontal" }
                        span { "More" }
                    }
                    button {
                        id: "expandCompiledBtn",
                        class: "dock-btn dock-icon",
                        title: if expanded { "Shrink back to the dock" } else { "Expand over the board" },
                        aria_label: if expanded { "Shrink back to the dock" } else { "Expand over the board" },
                        aria_pressed: "{expanded}",
                        onclick: move |_| {
                            let v = !*ui.compiled_expanded.peek();
                            ui.compiled_expanded.set(v);
                        },
                        if expanded {
                            Icon { name: "minimize-2" }
                            span { "Shrink" }
                        } else {
                            Icon { name: "maximize-2" }
                            span { "Expand" }
                        }
                    }
                    // Send to ComfyUI is gone until it is reworked; copying is
                    // the payoff for now, so it is the one primary action.
                    button { id: "copyCompiledBtn", class: "dock-primary", title: "Copy the prompt to the clipboard (Ctrl+Shift+C)",
                        disabled: cards == 0,
                        onclick: move |_| click("copyCompiledBtn"),
                        Icon { name: "copy" }
                        span { "Copy" }
                    }
                }
            }
            div { id: "compiledPrompt", class: "compiled-prompt-output", tabindex: "0",
                if cards == 0 {
                    span { class: "compiled-prompt-empty", "Add snippets to the board to build a prompt." }
                }
                // A snapped chain is one phrase: its cards follow with a
                // space, phrases with a comma.
                for (i, (text, color, joined)) in parts.into_iter().enumerate() {
                    if i > 0 { if joined { " " } else { "," } }
                    if colors {
                        span { style: "background-color: {color}; background-image: linear-gradient(rgba(0,0,0,0.38), rgba(0,0,0,0.38)); color: white;", "{text}" }
                    } else {
                        span { "{text}" }
                    }
                }
            }
        }
    }
}
