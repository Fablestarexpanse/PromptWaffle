//! The board's "Active Character" panel (#characterImagesDisplay,
//! src/utils/characterDisplay.js): the reference images of the first
//! character card on the active board, and a full-size viewer for them.
//!
//! Electron imports the class but never calls it, so its panel stays hidden
//! (and would show broken pictures: it sets a raw Buffer as `img.src`). This
//! panel works as the class was written to (see RUST_PORT_LOG.md, Electron
//! bugs the Rust app does not copy).

use crate::icons::Icon;
use crate::ui::Ui;
use dioxus::prelude::*;
use pw_core::characters as ch;
use serde_json::Value;

#[derive(Clone, Default, PartialEq)]
pub struct Panel {
    /// (board id, snippet path) the panel was closed for; it comes back when
    /// the board or its first character changes.
    closed: Option<(String, String)>,
    /// The picture open full size: (label, src).
    pub(crate) view: Option<(String, String)>,
}

/// What the panel shows: the character it is for, and its thumbs.
#[derive(Clone, PartialEq)]
struct Shown {
    key: (String, String),
    /// (label, data: URL) for each image that exists.
    thumbs: Vec<(String, String)>,
    /// characterData names an image (else the "No reference images" note).
    has_paths: bool,
}

/// updateCharacterDisplayForBoard: the first card whose snippet is a
/// character with characterData.
fn shown(ui: Ui) -> Option<Shown> {
    let boards = ui.boards.read();
    let board_id = ui.active_board_id.read().clone();
    let board = boards.get(&board_id)?;
    let (card, snippet) = boards.renderable(board).into_iter().find(|(_, s)| {
        s.kind.as_deref() == Some("character")
            && s.extra.get("characterData").is_some_and(|d| !d.is_null())
    })?;
    let data = snippet.extra.get("characterData")?;
    let path = |n: u8| match data.get(format!("imagePath{n}")) {
        Some(Value::String(p)) if !p.is_empty() => Some(p.clone()),
        _ => None,
    };
    let dir = ui.data.read().clone();
    let paths: Vec<(String, String)> = [1, 2]
        .into_iter()
        .filter_map(|n| path(n).map(|p| (format!("Image {n}"), p)))
        .collect();
    let thumbs = paths
        .iter()
        .filter_map(|(label, p)| {
            let file = ch::image_file(&dir, p)?;
            Some((label.clone(), crate::images::file_data_url(&file, p)?))
        })
        .collect();
    Some(Shown {
        key: (board_id, card.snippet_path),
        thumbs,
        has_paths: !paths.is_empty(),
    })
}

#[component]
pub fn CharacterPanel() -> Element {
    let mut ui = use_context::<Ui>();
    let shown = use_memo(move || shown(ui));
    let current = shown
        .read()
        .clone()
        .filter(|s| ui.char_panel.read().closed.as_ref() != Some(&s.key))
        // A character with no pictures has nothing to show here; the panel
        // sits in the toolbar and an empty one pushed it several rows tall.
        .filter(|s| !s.thumbs.is_empty());
    let style = if current.is_some() {
        "display: block;"
    } else {
        "display: none"
    };
    rsx! {
        div { id: "characterImagesDisplay", class: "character-images-display", style,
            div { class: "character-images-header",
                span { class: "character-images-title", "Active character" }
                " "
                button {
                    id: "closeCharacterImagesBtn",
                    class: "close-character-images-btn",
                    title: "Close character images",
                    onclick: move |_| {
                        let key = shown.peek().as_ref().map(|s| s.key.clone());
                        ui.char_panel.write().closed = key;
                    },
                    Icon { name: "x" }
                }
            }
            " "
            div { id: "characterImagesContainer", class: "character-images-container",
                if let Some(s) = current {
                    for (label , src) in s.thumbs {
                        div {
                            class: "character-image-thumb",
                            title: "Click to view full size: {label}",
                            onclick: {
                                let (label, src) = (label.clone(), src.clone());
                                move |_| ui.char_panel.write().view = Some((label.clone(), src.clone()))
                            },
                            img { src: "{src}", alt: "{label}", loading: "lazy" }
                            div { class: "image-label", "{label}" }
                        }
                    }
                    if !s.has_paths {
                        div {
                            class: "no-character-images",
                            style: "color: rgb(114, 118, 125); font-style: italic; font-size: 0.9rem; text-align: center; padding: 2rem; grid-column: 1 / -1;",
                            "No reference images for this character"
                        }
                    }
                }
            }
        }
    }
}

/// showFullSizeImage: the backdrop, the close button and Escape close it.
#[component]
pub fn CharacterImageViewer() -> Element {
    let mut ui = use_context::<Ui>();
    let mut hover = use_signal(|| None::<bool>);
    let Some((title, src)) = ui.char_panel.read().view.clone() else {
        return rsx! {};
    };
    let mut close = move || {
        ui.char_panel.write().view = None;
        hover.set(None);
    };
    let transform = match *hover.read() {
        Some(true) => " transform: scale(1.1);",
        Some(false) => " transform: scale(1);",
        None => "",
    };
    rsx! {
        div {
            class: "image-viewer-modal",
            role: "dialog",
            aria_modal: "true",
            tabindex: "-1",
            style: "position: fixed; top: 0px; left: 0px; width: 100%; height: 100%; background: rgba(0, 0, 0, 0.9); display: flex; align-items: center; justify-content: center; z-index: 10000; cursor: pointer;",
            onmounted: move |e| async move {
                let _ = e.set_focus(true).await;
            },
            onclick: move |_| close(),
            onkeydown: move |e| {
                if e.key() == Key::Escape {
                    close();
                }
            },
            div {
                style: "color: white; font-size: 1.2rem; font-weight: 600; text-align: center; margin-bottom: 1rem; text-shadow: rgba(0, 0, 0, 0.5) 0px 2px 4px;",
                onclick: move |e: MouseEvent| e.stop_propagation(),
                "{title}"
            }
            div {
                style: "max-width: 90%; max-height: 90%; position: relative; cursor: default;",
                onclick: move |e: MouseEvent| e.stop_propagation(),
                img {
                    src: "{src}",
                    alt: "{title}",
                    style: "max-width: 100%; max-height: 100%; object-fit: contain; border-radius: 8px; box-shadow: rgba(0, 0, 0, 0.5) 0px 4px 20px;",
                }
                button {
                    style: "position: absolute; top: -10px; right: -10px; background: rgb(237, 66, 69); border: none; border-radius: 50%; color: white; width: 32px; height: 32px; display: flex; align-items: center; justify-content: center; cursor: pointer; box-shadow: rgba(0, 0, 0, 0.3) 0px 2px 8px; transition: 0.2s; padding: 0px;{transform}",
                    onmouseenter: move |_| hover.set(Some(true)),
                    onmouseleave: move |_| hover.set(Some(false)),
                    onclick: move |e: MouseEvent| {
                        e.stop_propagation();
                        close();
                    },
                    Icon { name: "x" }
                }
            }
        }
    }
}
