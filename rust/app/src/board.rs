//! The board side of the main content: the slots in board_markup.rs
//! (generated from index.html) and the buttons' clicks. Markup, ids,
//! classes, titles and inline styles follow src/bootstrap/boards.js and
//! board/*.js so style.css applies unchanged.

use crate::icons::Icon;
use crate::ui::Ui;
use dioxus::prelude::*;
use pw_core::board::{board_tags, card_tags};

/// A main-content button with an id (wired by board_markup.rs).
pub fn click(id: &'static str) {
    let mut ui = consume_context::<Ui>();
    // M2b/M2c route the board buttons here.
    ui.toast("info", format!("{id}: not in the Rust app yet"));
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
    let ui = use_context::<Ui>();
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
        .map(|(c, s)| (c, card_tags(s).to_vec(), s.text.clone()))
        .collect();
    rsx! {
        div { id: "promptBoard", class: "prompt-board", style,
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
            for (card, tags, text) in cards {
                BoardCard {
                    key: "{card.id}",
                    card: card.clone(),
                    tags,
                    text: card.custom_text.clone().or(text.filter(|t| !t.is_empty())).unwrap_or_else(|| "No text available".into()),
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
}

#[component]
fn BoardCard(props: BoardCardProps) -> Element {
    let mut ui = use_context::<Ui>();
    let c = &props.card;
    let class = match (c.locked, c.width <= 220.0) {
        (true, true) => "board-card locked min-width",
        (true, false) => "board-card locked",
        (false, true) => "board-card min-width",
        (false, false) => "board-card",
    };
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
    rsx! {
        div { id: "{c.id}", class, style, draggable: "false",
            div { class: "card-header", title: "Drag to move card", draggable: "true",
                if n == 0 {
                    "Snippet"
                }
                for (i, tag) in props.tags.iter().cloned().enumerate() {
                    span {
                        class: "tag-item",
                        title: "Click to filter by tag: {tag}",
                        style: "pointer-events: auto; z-index: 10;",
                        draggable: "false",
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
                button { title: color_title, Icon { name: "droplet" } }
                button { title: lock_title, Icon { name: lock_icon } }
                button { title: "Remove card from board", Icon { name: "trash-2" } }
            }
            div { class: "resize-handle", title: "Drag to resize card" }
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
                    onclick: move |_| click("toggleColorBtn"), "Toggle Colors" }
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
