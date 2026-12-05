//! Modals and toasts, with the ids and classes of src/index.html so
//! style.css applies and scripted checks can drive both apps the same way.

use crate::icons::Icon;
use crate::ui::{same_path, Modal, Pending, Ui};
use dioxus::prelude::*;

#[component]
pub fn Dialogs() -> Element {
    let ui = use_context::<Ui>();
    let modal = ui.modal.read().clone();
    match modal {
        Modal::None => rsx! {},
        Modal::NewSnippet {
            folder,
            text,
            tags,
            compiled,
        } => rsx! { SnippetModal { folder, text, tags, compiled } },
        Modal::NewBoard { folder } => rsx! { BoardModal { folder } },
        Modal::EditSnippet { path, text, tags } => rsx! { EditSnippetModal { path, text, tags } },
        Modal::NewFolder => rsx! { FolderModal {} },
        Modal::Shortcuts => rsx! { ShortcutsModal {} },
        Modal::Confirm {
            title,
            message,
            confirm,
            action,
        } => rsx! { ConfirmModal { title, message, confirm, action } },
    }
}

async fn focus(e: MountedEvent) {
    let _ = e.set_focus(true).await;
}

/// The `<option>`s of every folder: "Top level (no folder)", then each
/// folder by its path ("snippets / characters"), so two folders with one
/// name can be told apart. Shared by the dialogs and Wildcard Studio.
#[component]
pub fn FolderOptions(selected: String) -> Element {
    let ui = use_context::<Ui>();
    rsx! {
        option { value: "", selected: selected.is_empty(), "Top level (no folder)" }
        for (_name, path, _depth) in ui.all_folders() {
            option {
                value: "{path}",
                selected: !selected.is_empty() && same_path(&path, &selected),
                {path.split(['/', '\\']).collect::<Vec<_>>().join(" / ")}
            }
        }
    }
}

#[component]
fn SnippetModal(folder: String, text: String, tags: String, compiled: bool) -> Element {
    let mut ui = use_context::<Ui>();
    let mut text = use_signal(move || text);
    let mut tags = use_signal(move || tags);
    let mut folder = use_signal(move || folder);
    let mut new_folder: Signal<Option<String>> = use_signal(|| None);
    let mut create = move || {
        let f = folder.peek().clone();
        let (t, g) = (text.peek().clone(), tags.peek().clone());
        if let Some(rel) = ui.try_write(|s| s.create_snippet(&f, &t, &g)) {
            let name = rel
                .rsplit('/')
                .next()
                .unwrap_or(&rel)
                .trim_end_matches(".json")
                .to_string();
            ui.modal.set(Modal::None);
            // Electron adds the card before its "Created snippet" toast.
            crate::board::add_card(ui, &rel, 100.0, 100.0);
            ui.toast("success", format!("Created snippet: {name}"));
        }
    };
    let mut add_folder = move || {
        let Some(name) = new_folder.peek().clone() else {
            return;
        };
        let parent = folder.peek().clone();
        let msg = match parent.is_empty() {
            true => format!("Created folder: {}", name.trim()),
            false => format!(
                "Created folder: {} in {}",
                name.trim(),
                parent.replace('\\', "/")
            ),
        };
        if let Some(rel) = ui.write(msg, |s| s.create_folder(&parent, &name)) {
            folder.set(rel);
            new_folder.set(None);
        }
    };
    rsx! {
        div { id: "snippetModal", class: "modal", role: "dialog", aria_modal: "true", style: "display: flex;",
            div { class: "modal-content",
                h3 { id: "snippetModalTitle",
                    if compiled { "Save prompt as snippet" } else { "New snippet" }
                }
                label { r#for: "snippetTextInput", "Snippet Text" }
                textarea {
                    id: "snippetTextInput",
                    placeholder: "Enter your snippet text here...",
                    rows: "6",
                    value: "{text}",
                    oninput: move |e| text.set(e.value()),
                    onmounted: focus,
                }
                label { r#for: "snippetTagsInput", "Tags" }
                input {
                    id: "snippetTagsInput",
                    placeholder: "comma, separated, tags",
                    value: "{tags}",
                    oninput: move |e| tags.set(e.value()),
                }
                label { r#for: "snippetFolderSelect", "Folder" }
                div { class: "folder-selector-container",
                    select {
                        id: "snippetFolderSelect",
                        onchange: move |e| folder.set(e.value()),
                        FolderOptions { selected: folder() }
                    }
                    button {
                        r#type: "button",
                        id: "newFolderFromSnippetBtn",
                        class: "small-button",
                        title: "Create new folder",
                        onclick: move |_| new_folder.set(Some(String::new())),
                        Icon { name: "folder-plus" }
                    }
                }
                // Always in the page (index.html), hidden until opened.
                {
                    let shown = new_folder().is_some();
                    let name = new_folder().unwrap_or_default();
                    rsx! {
                    div { id: "inlineFolderCreation", class: "inline-folder-creation",
                        style: if shown { "display: block;" } else { "display: none;" },
                        label { r#for: "newFolderNameInput", "New Folder Name" }
                        div { class: "inline-folder-input-container",
                            input {
                                r#type: "text",
                                id: "newFolderNameInput",
                                placeholder: "Enter folder name...",
                                value: "{name}",
                                oninput: move |e| new_folder.set(Some(e.value())),
                                onkeydown: move |e| if e.key() == Key::Enter { add_folder() },
                                onmounted: focus,
                            }
                            button { r#type: "button", id: "createInlineFolderBtn", class: "small-button", title: "Create folder",
                                onclick: move |_| add_folder(),
                                Icon { name: "check" }
                            }
                            button { r#type: "button", id: "cancelInlineFolderBtn", class: "small-button secondary", title: "Cancel",
                                onclick: move |_| new_folder.set(None),
                                Icon { name: "x" }
                            }
                        }
                    }
                    }
                }
                div { class: "modal-buttons",
                    button { id: "cancelSnippetBtn", class: "character-builder-btn character-builder-btn-secondary", onclick: move |_| ui.modal.set(Modal::None), "Cancel" }
                    button { id: "createSnippetConfirmBtn", class: "character-builder-btn character-builder-btn-primary", onclick: move |_| create(),
                        if compiled { "Save Snippet" } else { "Create" }
                    }
                }
            }
        }
    }
}

/// #boardModal (createNewBoard). The board is written, joins the list and
/// is saved; Electron leaves app-state for a later save. The folder button
/// opens the sidebar's inline folder row, as Electron's does.
#[component]
fn BoardModal(folder: String) -> Element {
    let mut ui = use_context::<Ui>();
    let mut name = use_signal(String::new);
    let mut tags = use_signal(String::new);
    let mut folder = use_signal(move || folder);
    let create = move |_| {
        let (n, t, f) = (
            name.peek().clone(),
            tags.peek().clone(),
            folder.peek().clone(),
        );
        let data = ui.data.peek().clone();
        match pw_core::board::create_board_file(&data, &f, &n, &t) {
            Ok(board) => {
                ui.modal.set(Modal::None);
                ui.boards.write().boards.push(board);
                ui.reload();
                crate::board::save(ui);
                ui.toast("success", format!("Created new board: \"{}\"", n.trim()));
            }
            Err(e) => ui.toast("error", e.to_string()),
        }
    };
    rsx! {
        div { id: "boardModal", class: "modal", role: "dialog", aria_modal: "true", style: "display: flex;",
            div { class: "modal-content",
                h3 { id: "boardModalTitle", "New board" }
                label { r#for: "boardNameInput", "Board Name" }
                input {
                    id: "boardNameInput",
                    placeholder: "Enter board name...",
                    value: "{name}",
                    oninput: move |e| name.set(e.value()),
                    onmounted: focus,
                }
                label { r#for: "boardTagsInput", "Tags" }
                input {
                    id: "boardTagsInput",
                    placeholder: "comma, separated, tags",
                    value: "{tags}",
                    oninput: move |e| tags.set(e.value()),
                }
                label { r#for: "boardFolderSelect", "Folder" }
                div { class: "folder-selector-container",
                    select {
                        id: "boardFolderSelect",
                        onchange: move |e| folder.set(e.value()),
                        FolderOptions { selected: folder() }
                    }
                    button {
                        r#type: "button",
                        id: "newFolderFromBoardBtn",
                        class: "small-button",
                        title: "Create new folder",
                        onclick: move |_| ui.inline_folder.set(Some(String::new())),
                        Icon { name: "folder-plus" }
                    }
                }
                div { class: "modal-buttons",
                    button { id: "cancelBoardBtn", class: "character-builder-btn character-builder-btn-secondary", onclick: move |_| ui.modal.set(Modal::None), "Cancel" }
                    button { id: "createBoardConfirmBtn", class: "character-builder-btn character-builder-btn-primary", onclick: create, "Create" }
                }
            }
        }
    }
}

#[component]
fn EditSnippetModal(path: String, text: String, tags: String) -> Element {
    let mut ui = use_context::<Ui>();
    let mut text = use_signal(move || text);
    let mut tags = use_signal(move || tags);
    let save = move |_| {
        let (t, g) = (text.peek().clone(), tags.peek().clone());
        if ui
            .write("Snippet updated", |s| s.update_snippet(&path, &t, &g))
            .is_some()
        {
            ui.modal.set(Modal::None);
        }
    };
    rsx! {
        div { id: "editSnippetModal", class: "modal", role: "dialog", aria_modal: "true", style: "display: flex;",
            div { class: "modal-content",
                h3 { "Edit snippet" }
                label { r#for: "editSnippetTextInput", "Snippet Text" }
                textarea {
                    id: "editSnippetTextInput",
                    placeholder: "Enter your snippet text here...",
                    rows: "6",
                    value: "{text}",
                    oninput: move |e| text.set(e.value()),
                    onmounted: focus,
                }
                label { r#for: "editSnippetTagsInput", "Tags" }
                input {
                    id: "editSnippetTagsInput",
                    placeholder: "comma, separated, tags",
                    value: "{tags}",
                    oninput: move |e| tags.set(e.value()),
                }
                div { class: "modal-buttons",
                    button { id: "cancelEditSnippetBtn", class: "character-builder-btn character-builder-btn-secondary", onclick: move |_| ui.modal.set(Modal::None), "Cancel" }
                    button { id: "saveEditedSnippetBtn", class: "character-builder-btn character-builder-btn-primary", onclick: save, "Save" }
                }
            }
        }
    }
}

#[component]
fn FolderModal() -> Element {
    let mut ui = use_context::<Ui>();
    let mut name = use_signal(String::new);
    let mut create = move || {
        let n = name.peek().clone();
        if ui
            .write(format!("Created folder: {}", n.trim()), |s| {
                s.create_folder("", &n)
            })
            .is_some()
        {
            ui.modal.set(Modal::None);
        }
    };
    rsx! {
        div { id: "folderModal", class: "modal", role: "dialog", aria_modal: "true", style: "display: flex;",
            div { class: "modal-content",
                h3 { "New folder" }
                input {
                    id: "folderNameInput",
                    placeholder: "Folder name",
                    value: "{name}",
                    oninput: move |e| name.set(e.value()),
                    onkeydown: move |e| if e.key() == Key::Enter { create() },
                    onmounted: focus,
                }
                div { class: "modal-buttons",
                    button { id: "cancelFolderBtn", class: "character-builder-btn character-builder-btn-secondary", onclick: move |_| ui.modal.set(Modal::None), "Cancel" }
                    button { id: "createFolderConfirmBtn", class: "character-builder-btn character-builder-btn-primary", onclick: move |_| create(), "Create" }
                }
            }
        }
    }
}

#[component]
fn ConfirmModal(title: String, message: String, confirm: String, action: Pending) -> Element {
    let mut ui = use_context::<Ui>();
    let label = confirm;
    let confirm = move |_| {
        ui.modal.set(Modal::None);
        match &action {
            Pending::DeleteSnippet(path) => {
                ui.write("Snippet deleted successfully", |s| s.delete_file(path));
            }
            Pending::DeleteFolder(path) => {
                ui.write("Folder and all contents deleted", |s| s.delete_folder(path));
            }
            Pending::ClearBoard(id) => crate::board::clear_board(ui, id),
            Pending::DeleteCharacter(id) => crate::characters::delete(ui, id),
            Pending::RemoveCharacterImage(n) => crate::characters::remove_image(ui, *n),
        }
    };
    rsx! {
        div {
            id: "confirmationModal",
            class: "modal", role: "dialog", aria_modal: "true",
            style: "display: flex;",
            tabindex: "-1",
            onmounted: focus,
            // Backdrop click and Escape cancel, as in confirmationModal.js.
            onclick: move |_| ui.modal.set(Modal::None),
            onkeydown: move |e| if e.key() == Key::Escape { ui.modal.set(Modal::None) },
            div { class: "modal-content", onclick: move |e| e.stop_propagation(),
                h3 { id: "confirmationTitle", "{title}" }
                p { id: "confirmationMessage", "{message}" }
                div { class: "modal-buttons",
                    button {
                        id: "confirmationCancel",
                        class: "character-builder-btn character-builder-btn-secondary",
                        onclick: move |_| ui.modal.set(Modal::None),
                        "Cancel"
                    }
                    button { id: "confirmationConfirm", class: "character-builder-btn character-builder-btn-danger", onclick: confirm, "{label}" }
                }
            }
        }
    }
}

/// Keyboard Shortcuts (app menu): the keys tutorial.rs listens for.
#[component]
fn ShortcutsModal() -> Element {
    let mut ui = use_context::<Ui>();
    rsx! {
        div {
            id: "shortcutsModal",
            class: "modal", role: "dialog", aria_modal: "true", aria_labelledby: "shortcutsTitle",
            style: "display: flex;",
            tabindex: "-1",
            onclick: move |_| ui.modal.set(Modal::None),
            div { class: "modal-content", onclick: move |e| e.stop_propagation(),
                div { class: "dialog-header",
                    h3 { id: "shortcutsTitle", "Keyboard shortcuts" }
                    button {
                        class: "dialog-close",
                        title: "Close (Esc)",
                        aria_label: "Close Keyboard Shortcuts",
                        onclick: move |_| ui.modal.set(Modal::None),
                        Icon { name: "x" }
                    }
                }
                dl { class: "shortcuts-list",
                    for (keys, what) in crate::tutorial::SHORTCUTS {
                        dt {
                            for (n, k) in keys.split(" or ").enumerate() {
                                if n > 0 { " or " }
                                kbd { "{k}" }
                            }
                        }
                        dd { "{what}" }
                    }
                }
                div { class: "modal-buttons",
                    button {
                        class: "character-builder-btn character-builder-btn-secondary",
                        onmounted: focus,
                        onclick: move |_| ui.modal.set(Modal::None),
                        "Close"
                    }
                }
            }
        }
    }
}

/// `showDeleteConfirmation(itemName, itemType)`.
pub fn delete_confirmation(item_name: &str, item_type: &str, action: Pending) -> Modal {
    let mut t = item_type.chars();
    let title = match t.next() {
        Some(c) => format!("Delete {}{}", c.to_uppercase(), t.as_str()),
        None => "Delete".into(),
    };
    Modal::Confirm {
        title,
        message: format!(
            "Are you sure you want to delete \"{item_name}\"? This action cannot be undone."
        ),
        confirm: "Delete".into(),
        action,
    }
}

/// Notyf toasts, top right, 3 s (src/utils/toast.js colours).
#[component]
pub fn Toasts() -> Element {
    let mut ui = use_context::<Ui>();
    rsx! {
        div { class: "notyf", style: "justify-content: flex-start;",
            for t in ui.toasts.read().iter().cloned() {
                div { key: "{t.id}", class: "notyf__toast notyf__toast--upper notyf__toast--{t.kind}",
                    role: if t.kind == "error" { "alert" } else { "status" },
                    div { class: "notyf__ripple", style: "background: {toast_color(t.kind)};" }
                    div { class: "notyf__wrapper",
                        if t.kind == "success" || t.kind == "error" {
                            div { class: "notyf__icon",
                                i { class: "notyf__icon--{t.kind}", style: "color: {toast_color(t.kind)};" }
                            }
                        }
                        div { class: "notyf__message", "{t.message}" }
                        button {
                            class: "toast-dismiss",
                            title: "Dismiss",
                            aria_label: "Dismiss notification",
                            onclick: move |_| ui.dismiss_toast(t.id),
                            crate::icons::Icon { name: "x" }
                        }
                    }
                }
            }
        }
    }
}

fn toast_color(kind: &str) -> &'static str {
    match kind {
        // DESIGN.md semantic tokens.
        "success" => "#10b981",
        "error" => "#ef4444",
        "warning" => "#f59e0b",
        _ => "#3b82f6",
    }
}
