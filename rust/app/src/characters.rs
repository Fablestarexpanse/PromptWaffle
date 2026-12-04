//! Character Builder (#characterBuilderModal, src/utils/characterBuilder.js):
//! the character library on the left, the editor with its live prompt
//! preview on the right.

use crate::icons::Icon;
use crate::ui::Ui;
use dioxus::prelude::*;
use pw_core::characters::{self as ch, Character, Form};

#[derive(Clone, Default, PartialEq)]
pub struct Builder {
    pub open: bool,
    pub characters: Vec<Character>,
    /// The character being edited (currentCharacter).
    current: Character,
    form: Form,
    /// closeModal leaves `transform: translate(0px, 0px)` on the content.
    closed_once: bool,
}

/// Electron's form: label, id, placeholder, in page order (FIELDS index).
const INPUTS: [(&str, &str, &str, usize); 10] = [
    (
        "Character Name:",
        "characterName",
        "Enter character name...",
        0,
    ),
    (
        "Gender:",
        "characterGender",
        "e.g., male, female, non-binary...",
        1,
    ),
    (
        "Age:",
        "characterAge",
        "e.g., young adult, middle-aged, elderly...",
        2,
    ),
    (
        "Hair:",
        "characterHair",
        "e.g., long blonde hair, short black hair...",
        3,
    ),
    (
        "Eyes:",
        "characterEyes",
        "e.g., blue eyes, cybernetic eyes...",
        4,
    ),
    (
        "Clothing:",
        "characterClothing",
        "e.g., leather jacket, formal suit...",
        5,
    ),
    (
        "Style/Theme:",
        "characterStyle",
        "e.g., cyberpunk, medieval, modern...",
        6,
    ),
    (
        "Personality:",
        "characterPersonality",
        "e.g., confident, mysterious, cheerful...",
        7,
    ),
    (
        "Genitals:",
        "characterGenitals",
        "e.g., penis, vagina, both, none...",
        8,
    ),
    (
        "Tags:",
        "characterTags",
        "e.g., warrior, mage, engineer (comma separated)",
        9,
    ),
];

/// openModal: the library read from disk, a new empty character, the
/// name field focused. (Electron reads the library once at startup.)
pub fn open(mut ui: Ui) {
    let data = ui.data.peek().clone();
    let characters = ch::load(&data);
    {
        let mut b = ui.builder.write();
        b.characters = characters;
        b.current = ch::new_character();
        b.form = Default::default();
        b.open = true;
    }
    document::eval(
        "const t = setInterval(() => {
           const n = document.getElementById('characterName');
           if (!n) return;
           clearInterval(t);
           n.focus();
         }, 20);
         setTimeout(() => clearInterval(t), 2000);",
    );
}

fn close(mut ui: Ui) {
    let mut b = ui.builder.write();
    b.open = false;
    b.closed_once = true;
}

fn select(mut ui: Ui, i: usize) {
    let mut b = ui.builder.write();
    if let Some(c) = b.characters.get(i).cloned() {
        b.form = c.form();
        b.current = c;
    }
}

/// clearEditor: a new empty character.
fn clear(mut ui: Ui) {
    let mut b = ui.builder.write();
    b.current = ch::new_character();
    b.form = Default::default();
}

/// saveCharacter: write the file, put it in the library and the sidebar.
fn save(mut ui: Ui) -> bool {
    let (mut current, form, refused) = {
        let b = ui.builder.peek();
        let refused = ch::check_save(&b.form, b.current.id(), &b.characters).err();
        (b.current.clone(), b.form.clone(), refused)
    };
    if let Some(message) = refused {
        ui.toast("warning", message);
        return false;
    }
    let data = ui.data.peek().clone();
    if let Err(e) = ch::save(&data, &mut current, &form) {
        eprintln!("Error saving character: {e}");
        ui.toast("error", "Error saving character");
        return false;
    }
    {
        let mut b = ui.builder.write();
        match b.characters.iter().position(|c| c.id() == current.id()) {
            Some(i) => b.characters[i] = current.clone(),
            None => b.characters.push(current.clone()),
        }
        b.current = current;
    }
    ui.reload();
    let name = if form[0].is_empty() {
        "Unnamed"
    } else {
        &form[0]
    };
    ui.toast(
        "success",
        format!("Character \"{name}\" added successfully!"),
    );
    true
}

/// updateCharacter: save, then the board shows the new text. Stops at a
/// refusal (Electron toasts "updated" anyway).
fn update(mut ui: Ui) {
    if ui.builder.peek().form[0].trim().is_empty() {
        ui.toast(
            "warning",
            "Please enter a character name before updating the character",
        );
        return;
    }
    if !save(ui) {
        return;
    }
    let name = ui.builder.peek().current.get("name").to_string();
    let name = if name.is_empty() {
        "Unnamed".to_string()
    } else {
        name
    };
    ui.toast(
        "success",
        format!("Character \"{name}\" updated successfully!"),
    );
}

fn copy(mut ui: Ui) {
    let prompt = ch::prompt(&ui.builder.peek().form);
    if prompt.trim().is_empty() {
        ui.toast("error", "No character data to copy");
        return;
    }
    crate::board::write_clipboard(&prompt);
    ui.toast("success", "Character prompt copied to clipboard!");
}

/// addCharacterToBoard: a card for the saved character at a random spot.
fn add_to_board(mut ui: Ui) {
    let (prompt, file) = {
        let b = ui.builder.peek();
        (ch::prompt(&b.form), b.current.get("filePath").to_string())
    };
    if prompt.trim().is_empty() {
        ui.toast("error", "Character has no content to add to board");
        return;
    }
    let Some(rel) = file.strip_prefix("snippets/").map(String::from) else {
        ui.toast("error", "Save the character before adding it to the board");
        return;
    };
    let (x, y) = (100.0 + random() * 200.0, 100.0 + random() * 200.0);
    crate::board::add_card(ui, &rel, x, y);
    close(ui);
    ui.toast("success", "Character added to board successfully!");
}

/// A number in [0, 1).
fn random() -> f64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u8(0);
    (h.finish() >> 11) as f64 / (1u64 << 53) as f64
}

#[component]
pub fn CharacterBuilder() -> Element {
    let mut ui = use_context::<Ui>();
    let b = ui.builder.read();
    if !b.open {
        return rsx! {};
    }
    let preview = ch::prompt(&b.form);
    let current_id = b.current.id().to_string();
    let characters = b.characters.clone();
    let form = b.form.clone();
    let content_style = if b.closed_once {
        "transform: translate(0px, 0px);"
    } else {
        ""
    };
    rsx! {
        div {
            id: "characterBuilderModal",
            class: "character-builder-modal",
            style: "display: block;",
            onclick: move |_| close(ui),
            div {
                class: "character-builder-modal-content",
                style: content_style,
                onclick: move |e| e.stop_propagation(),
                div { class: "character-builder-header",
                    h2 { "Character Builder" }
                    button { class: "close-btn", id: "closeCharacterBuilder", onclick: move |_| close(ui), "×" }
                }
                div { class: "character-builder-body",
                    div { class: "character-builder-left",
                        div { class: "character-builder-section",
                            h3 { "Character Library" }
                            div { id: "characterLibrary", class: "character-library",
                                if characters.is_empty() {
                                    div { class: "character-item",
                                        div { class: "character-info",
                                            div { class: "character-name", "No characters yet" }
                                            div { class: "character-description",
                                                "Use the Character Editor to create your first character"
                                            }
                                        }
                                    }
                                }
                                for (i, c) in characters.into_iter().enumerate() {
                                    LibraryItem { key: "{c.id()}", i, selected: c.id() == current_id, character: c }
                                }
                            }
                        }
                    }
                    div { class: "character-builder-right",
                        div { class: "character-builder-section",
                            h3 { "Character Editor" }
                            div { id: "characterEditor", class: "character-editor",
                                div { class: "character-form-section",
                                    for (label, id, placeholder, f) in INPUTS {
                                        div { class: "form-group",
                                            label { r#for: id, "{label}" }
                                            input {
                                                r#type: "text",
                                                id,
                                                placeholder,
                                                value: "{form[f]}",
                                                oninput: move |e| ui.builder.write().form[f] = e.value(),
                                            }
                                        }
                                    }
                                }
                                div { class: "form-group",
                                    label { "Reference Images:" }
                                    div { class: "character-image-sections",
                                        ImageSlot { n: 1 }
                                        ImageSlot { n: 2 }
                                    }
                                }
                                div { class: "character-preview-section",
                                    h4 { "Preview:" }
                                    div { id: "characterPreview", class: "character-preview-text", "{preview}" }
                                    div { class: "preview-actions",
                                        button {
                                            id: "copyToClipboardBtn",
                                            class: "character-builder-btn character-builder-btn-info",
                                            onclick: move |_| copy(ui),
                                            "Copy to Clipboard"
                                        }
                                        button {
                                            id: "exportMarkdownBtn",
                                            class: "character-builder-btn character-builder-btn-warning",
                                            onclick: move |_| ui.toast("info", "Export Markdown is not in the Rust app yet"),
                                            "Export Markdown"
                                        }
                                    }
                                }
                            }
                            div { class: "character-builder-actions",
                                div { class: "image-controls" }
                                div { class: "main-actions",
                                    button {
                                        id: "saveCharacterBtn",
                                        class: "character-builder-btn character-builder-btn-primary",
                                        onclick: move |_| {
                                            save(ui);
                                        },
                                        "Add Character"
                                    }
                                    button {
                                        id: "updateCharacterBtn",
                                        class: "character-builder-btn character-builder-btn-secondary",
                                        onclick: move |_| update(ui),
                                        "Update Character"
                                    }
                                    button {
                                        id: "clearCharacterBtn",
                                        class: "character-builder-btn character-builder-btn-warning",
                                        onclick: move |_| clear(ui),
                                        "Clear"
                                    }
                                    button {
                                        id: "addToBoardBtn",
                                        class: "character-builder-btn character-builder-btn-success",
                                        onclick: move |_| add_to_board(ui),
                                        "Add to Board"
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn LibraryItem(i: usize, selected: bool, character: Character) -> Element {
    let ui = use_context::<Ui>();
    let name = match character.get("name") {
        "" => "Unnamed Character".to_string(),
        n => n.to_string(),
    };
    let image = character.get("imagePath1").to_string();
    let id = character.id().to_string();
    rsx! {
        div {
            class: if selected { "character-item selected" } else { "character-item" },
            onclick: move |_| select(ui, i),
            div { class: "character-image-container",
                if image.is_empty() {
                    div { class: "character-library-image-placeholder",
                        i { "data-feather": "user", Icon { name: "user" } }
                    }
                } else {
                    img { src: "", alt: "{name}", class: "character-library-image", "data-image-path": "{image}" }
                }
            }
            div { class: "character-info",
                div { class: "character-name", "{name}" }
                div { class: "character-description", "{character.description()}" }
            }
            div { class: "character-actions",
                button {
                    class: "character-action-btn secondary",
                    "data-action": "duplicate",
                    "data-character-id": "{id}",
                    onclick: move |e| {
                        e.stop_propagation();
                        let mut ui = ui;
                        ui.toast("info", "Duplicate is not in the Rust app yet");
                    },
                    "Duplicate"
                }
                button {
                    class: "character-action-btn danger",
                    "data-action": "delete",
                    "data-character-id": "{id}",
                    onclick: move |e| {
                        e.stop_propagation();
                        let mut ui = ui;
                        ui.toast("info", "Delete is not in the Rust app yet");
                    },
                    "Delete"
                }
            }
        }
    }
}

/// One reference image slot; images come in M5b.
#[component]
fn ImageSlot(n: u8) -> Element {
    let mut ui = use_context::<Ui>();
    rsx! {
        div { class: "character-image-section",
            div { class: "character-image-preview", id: "characterImagePreview{n}",
                // feather.replace() swaps the <i> for the <svg>.
                div { class: "image-placeholder",
                    Icon { name: "image" }
                    span { "No image" }
                }
            }
            input { r#type: "file", id: "characterImage{n}", accept: "image/*", style: "display: none" }
            div { class: "image-section-buttons",
                button {
                    r#type: "button",
                    id: "characterImageBtn{n}",
                    class: "character-image-btn",
                    onclick: move |_| ui.toast("info", "Character images are not in the Rust app yet"),
                    "Choose Image {n}"
                }
                button { r#type: "button", id: "removeImageBtn{n}", class: "character-image-remove", style: "display: none", "Remove" }
                button {
                    r#type: "button",
                    id: "updateImageBtn{n}",
                    class: "character-image-btn",
                    onclick: move |_| {
                        // Update: refuses for an unsaved character, else redraws the library.
                        if ui.builder.peek().current.get("filePath").is_empty() {
                            ui.toast("warning", "Please save the character first before updating images");
                        }
                    },
                    "Update"
                }
            }
        }
    }
}
