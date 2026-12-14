//! Modals and toasts, with the ids and classes of src/index.html so
//! style.css applies and scripted checks can drive both apps the same way.

use crate::icons::Icon;
use crate::ui::{same_path, Modal, Pending, Ui};
use dioxus::prelude::*;

#[component]
pub fn Dialogs() -> Element {
    let ui = use_context::<Ui>();
    let modal = ui.modal.read().clone();
    // A restore's dialog stays whatever else sets `ui.modal` meanwhile: the
    // old library must not be used or saved until Reload.
    let modal = crate::backup::held().unwrap_or(modal);
    match modal {
        Modal::None => rsx! {},
        Modal::NewSnippet {
            folder,
            text,
            tags,
            compiled,
        } => rsx! { SnippetModal { folder, text, tags, compiled } },
        Modal::NewBoard { folder, copy_of } => rsx! { BoardModal { folder, copy_of } },
        Modal::EditSnippet { path, text, tags } => rsx! { EditSnippetModal { path, text, tags } },
        Modal::NewFolder => rsx! { FolderModal {} },
        Modal::Rename { folder, key, name } => rsx! { RenameModal { folder, target: key, name } },
        Modal::MoveSnippet { path } => rsx! { MoveSnippetModal { path } },
        Modal::Shortcuts => rsx! { ShortcutsModal {} },
        Modal::Settings => rsx! { crate::settings::SettingsModal {} },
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

/// Every dialog's title row: the title and a close X.
#[component]
fn DialogHeader(title: String, title_id: String) -> Element {
    let mut ui = use_context::<Ui>();
    rsx! {
        div { class: "dialog-header",
            h3 { id: "{title_id}", "{title}" }
            button {
                r#type: "button",
                class: "dialog-close",
                title: "Close (Esc)",
                aria_label: "Close {title}",
                onclick: move |_| ui.modal.set(Modal::None),
                Icon { name: "x" }
            }
        }
    }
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

/// The last unsaved New snippet text and tags. Escape, the X or a
/// backdrop click used to lose them; the next New snippet starts from
/// here instead, until a snippet is created.
pub static SNIPPET_DRAFT: std::sync::Mutex<Option<(String, String)>> = std::sync::Mutex::new(None);

fn keep_draft(text: &str, tags: &str) {
    let draft = (!text.trim().is_empty() || !tags.trim().is_empty())
        .then(|| (text.to_string(), tags.to_string()));
    *SNIPPET_DRAFT.lock().unwrap_or_else(|e| e.into_inner()) = draft;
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
            if !compiled {
                keep_draft("", "");
            }
            ui.modal.set(Modal::None);
            // Electron adds the card before its "Created snippet" toast.
            crate::board::add_to_board(ui, &rel);
            // Not the file's name ("snippet_1796..."): that means nothing here.
            ui.toast("success", "Snippet created and added to the board");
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
        div { id: "snippetModal", class: "modal", role: "dialog", aria_modal: "true", aria_labelledby: "snippetModalTitle", style: "display: flex;",
            div { class: "modal-content",
                DialogHeader {
                    title: if compiled { "Save prompt as snippet" } else { "New snippet" },
                    title_id: "snippetModalTitle",
                }
                label { r#for: "snippetTextInput", "Snippet text" }
                textarea {
                    id: "snippetTextInput",
                    placeholder: "e.g., cinematic lighting, 35mm film grain",
                    rows: "6",
                    value: "{text}",
                    aria_keyshortcuts: "Control+Enter",
                    oninput: move |e| {
                        text.set(e.value());
                        if !compiled {
                            keep_draft(&text.peek(), &tags.peek());
                        }
                    },
                    // Ctrl+Enter saves; Enter alone is a new line.
                    onkeydown: move |e| if e.key() == Key::Enter && e.modifiers().ctrl() && !text.peek().trim().is_empty() { e.prevent_default(); create() },
                    onmounted: focus,
                }
                label { r#for: "snippetTagsInput", "Tags" }
                input {
                    id: "snippetTagsInput",
                    placeholder: "e.g., lighting, film",
                    value: "{tags}",
                    oninput: move |e| {
                        tags.set(e.value());
                        if !compiled {
                            keep_draft(&text.peek(), &tags.peek());
                        }
                    },
                    onkeydown: move |e| if e.key() == Key::Enter && !text.peek().trim().is_empty() { create() },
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
                        label { r#for: "newFolderNameInput", "New folder name" }
                        div { class: "inline-folder-input-container",
                            input {
                                r#type: "text",
                                id: "newFolderNameInput",
                                placeholder: "Enter folder name…",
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
                    // Why Create is off, in words, not only a tooltip.
                    if text().trim().is_empty() {
                        span { class: "modal-hint", "Write the snippet text first" }
                    }
                    button { id: "cancelSnippetBtn", class: "character-builder-btn character-builder-btn-secondary", onclick: move |_| ui.modal.set(Modal::None), "Cancel" }
                    button { id: "createSnippetConfirmBtn", class: "character-builder-btn character-builder-btn-primary",
                        disabled: text().trim().is_empty(),
                        title: if text().trim().is_empty() { "Write the snippet text first" } else { "" },
                        onclick: move |_| create(),
                        if compiled { "Save snippet" } else { "Create snippet" }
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
fn BoardModal(folder: String, copy_of: Option<String>) -> Element {
    let mut ui = use_context::<Ui>();
    // A copy starts from the source's name and tags.
    let source = use_signal(move || copy_of.as_ref().and_then(|id| ui.boards.peek().get(id).cloned()));
    let copying = source.peek().is_some();
    let (name0, tags0) = match &*source.peek() {
        Some(b) => (
            format!("{} copy", b["name"].as_str().unwrap_or("Board")),
            pw_core::board::board_tags(b).join(", "),
        ),
        None => Default::default(),
    };
    let mut name = use_signal(move || name0);
    let mut tags = use_signal(move || tags0);
    let folder = use_signal(move || folder);
    let mut error: Signal<Option<String>> = use_signal(|| None);
    let mut create = move || {
        if name.peek().trim().is_empty() {
            return;
        }
        let (n, t, f) = (
            name.peek().clone(),
            tags.peek().clone(),
            folder.peek().clone(),
        );
        // Two boards of one name cannot be told apart in the list or picker.
        let taken = ui.boards.peek().boards.iter().any(|b| {
            b["name"].as_str().is_some_and(|x| x.trim().to_lowercase() == n.trim().to_lowercase())
        });
        if taken {
            error.set(Some(format!("A board named \"{}\" already exists. Pick another name.", n.trim())));
            return;
        }
        let data = ui.data.peek().clone();
        let made = match &*source.peek() {
            Some(b) => pw_core::board::copy_board_file(&data, b, &n, &t),
            None => pw_core::board::create_board_file(&data, &f, &n, &t),
        };
        match made {
            Ok(board) => {
                ui.modal.set(Modal::None);
                // The new board opens: it was made to be worked on.
                if let Some(id) = board["id"].as_str() {
                    ui.active_board_id.set(id.to_string());
                }
                ui.boards.write().boards.push(board);
                ui.reload();
                crate::board::save(ui);
                let what = if copying { "Saved a copy as" } else { "Created new board:" };
                ui.toast("success", format!("{what} \"{}\"", n.trim()));
            }
            // Shown under the name, where it can be fixed.
            Err(e) => error.set(Some(crate::ui::plain_error(e.to_string()))),
        }
    };
    rsx! {
        div { id: "boardModal", class: "modal", role: "dialog", aria_modal: "true", aria_labelledby: "boardModalTitle", style: "display: flex;",
            div { class: "modal-content",
                DialogHeader { title: if copying { "Save a copy" } else { "New board" }, title_id: "boardModalTitle" }
                label { r#for: "boardNameInput", "Board name" }
                input {
                    id: "boardNameInput",
                    placeholder: "e.g., Portrait studies",
                    value: "{name}",
                    aria_invalid: if error().is_some() { "true" } else { "false" },
                    aria_describedby: if error().is_some() { "boardNameError" } else { "" },
                    oninput: move |e| { name.set(e.value()); error.set(None); },
                    onkeydown: move |e| if e.key() == Key::Enter { create() },
                    onmounted: focus,
                }
                if let Some(msg) = error() {
                    span { id: "boardNameError", class: "promptkit-field-error", role: "alert", "{msg}" }
                }
                label { r#for: "boardTagsInput", "Tags" }
                input {
                    id: "boardTagsInput",
                    placeholder: "e.g., portrait, studio",
                    value: "{tags}",
                    oninput: move |e| tags.set(e.value()),
                    onkeydown: move |e| if e.key() == Key::Enter { create() },
                }
                // No Folder: the sidebar lists every board in one place.
                div { class: "modal-buttons",
                    if name().trim().is_empty() {
                        span { class: "modal-hint", "Name the board first" }
                    }
                    button { id: "cancelBoardBtn", class: "character-builder-btn character-builder-btn-secondary", onclick: move |_| ui.modal.set(Modal::None), "Cancel" }
                    button { id: "createBoardConfirmBtn", class: "character-builder-btn character-builder-btn-primary",
                        disabled: name().trim().is_empty(),
                        title: if name().trim().is_empty() { "Name the board first" } else { "" },
                        onclick: move |_| create(),
                        if copying { "Save copy" } else { "Create board" }
                    }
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
    let path = use_signal(move || path);
    let mut save = move || {
        let path = path.peek().clone();
        let (t, g) = (text.peek().clone(), tags.peek().clone());
        if t.trim().is_empty() {
            return;
        }
        if ui
            .write("Snippet updated", |s| s.update_snippet(&path, &t, &g))
            .is_some()
        {
            ui.modal.set(Modal::None);
        }
    };
    rsx! {
        div { id: "editSnippetModal", class: "modal", role: "dialog", aria_modal: "true", aria_labelledby: "editSnippetTitle", style: "display: flex;",
            div { class: "modal-content",
                DialogHeader { title: "Edit snippet", title_id: "editSnippetTitle" }
                label { r#for: "editSnippetTextInput", "Snippet text" }
                textarea {
                    id: "editSnippetTextInput",
                    placeholder: "e.g., cinematic lighting, 35mm film grain",
                    rows: "6",
                    value: "{text}",
                    aria_keyshortcuts: "Control+Enter",
                    oninput: move |e| text.set(e.value()),
                    onkeydown: move |e| if e.key() == Key::Enter && e.modifiers().ctrl() { e.prevent_default(); save() },
                    onmounted: focus,
                }
                label { r#for: "editSnippetTagsInput", "Tags" }
                input {
                    id: "editSnippetTagsInput",
                    placeholder: "e.g., lighting, film",
                    value: "{tags}",
                    oninput: move |e| tags.set(e.value()),
                    onkeydown: move |e| if e.key() == Key::Enter { save() },
                }
                div { class: "modal-buttons",
                    button { id: "cancelEditSnippetBtn", class: "character-builder-btn character-builder-btn-secondary", onclick: move |_| ui.modal.set(Modal::None), "Cancel" }
                    button { id: "saveEditedSnippetBtn", class: "character-builder-btn character-builder-btn-primary", disabled: text().trim().is_empty(), onclick: move |_| save(), "Save" }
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
        div { id: "folderModal", class: "modal", role: "dialog", aria_modal: "true", aria_labelledby: "folderModalTitle", style: "display: flex;",
            div { class: "modal-content",
                DialogHeader { title: "New folder", title_id: "folderModalTitle" }
                label { r#for: "folderNameInput", "Folder name" }
                input {
                    id: "folderNameInput",
                    placeholder: "e.g., Lighting",
                    value: "{name}",
                    oninput: move |e| name.set(e.value()),
                    onkeydown: move |e| if e.key() == Key::Enter { create() },
                    onmounted: focus,
                }
                div { class: "modal-buttons",
                    button { id: "cancelFolderBtn", class: "character-builder-btn character-builder-btn-secondary", onclick: move |_| ui.modal.set(Modal::None), "Cancel" }
                    button { id: "createFolderConfirmBtn", class: "character-builder-btn character-builder-btn-primary", disabled: name().trim().is_empty(), onclick: move |_| create(), "Create folder" }
                }
            }
        }
    }
}

/// Rename a folder or a board. A folder is renamed on disk and the cards
/// under it follow; a board keeps its file and id and takes the new name.
#[component]
fn RenameModal(folder: bool, target: String, name: String) -> Element {
    let mut ui = use_context::<Ui>();
    let old = use_signal({
        let name = name.clone();
        move || name
    });
    let target = use_signal(move || target);
    let mut name = use_signal(move || name);
    let mut rename = move || {
        let n = name.peek().trim().to_string();
        if n.is_empty() {
            return;
        }
        if n == *old.peek() {
            ui.modal.set(Modal::None);
            return;
        }
        let key = target.peek().clone();
        if folder {
            let Some(new) = ui.try_write(|s| s.rename_folder(&key, &n)) else {
                return;
            };
            ui.retarget_cards(&key, &new, true);
            // An open folder stays open under its new name.
            let from = key.replace(char::from(92), "/");
            let mut open = ui.expanded.write();
            let moved: Vec<String> = open
                .iter()
                .filter(|p| {
                    let p = p.replace(char::from(92), "/");
                    p == from || p.starts_with(&format!("{from}/"))
                })
                .cloned()
                .collect();
            for p in moved {
                open.remove(&p);
                open.insert(format!("{new}{}", &p.replace(char::from(92), "/")[from.len()..]));
            }
            drop(open);
            crate::board::save(ui);
            ui.toast("success", format!("Folder renamed to \"{n}\""));
        } else {
            let taken = ui.boards.peek().boards.iter().any(|b| {
                b["id"] != key.as_str()
                    && b["name"].as_str().is_some_and(|x| x.trim().to_lowercase() == n.to_lowercase())
            });
            if taken {
                ui.toast("error", format!("A board named \"{n}\" already exists. Pick another name."));
                return;
            }
            if let Some(b) = ui.boards.write().boards.iter_mut().find(|b| b["id"] == key.as_str()) {
                b.insert("name".into(), serde_json::Value::String(n.clone()));
            }
            crate::board::save(ui);
            ui.reload();
            ui.toast("success", format!("Board renamed to \"{n}\""));
        }
        ui.modal.set(Modal::None);
    };
    let title = if folder { "Rename folder" } else { "Rename board" };
    rsx! {
        div { id: "renameModal", class: "modal", role: "dialog", aria_modal: "true", aria_labelledby: "renameModalTitle", style: "display: flex;",
            div { class: "modal-content",
                DialogHeader { title, title_id: "renameModalTitle" }
                label { r#for: "renameInput", "Name" }
                input {
                    id: "renameInput",
                    value: "{name}",
                    oninput: move |e| name.set(e.value()),
                    onkeydown: move |e| if e.key() == Key::Enter { rename() },
                    onmounted: focus,
                }
                div { class: "modal-buttons",
                    button { id: "cancelRenameBtn", class: "character-builder-btn character-builder-btn-secondary", onclick: move |_| ui.modal.set(Modal::None), "Cancel" }
                    button { id: "renameConfirmBtn", class: "character-builder-btn character-builder-btn-primary", disabled: name().trim().is_empty(), onclick: move |_| rename(), "Rename" }
                }
            }
        }
    }
}

/// Move a snippet to a folder picked from the list: the same move a drag
/// onto that folder makes.
#[component]
fn MoveSnippetModal(path: String) -> Element {
    let mut ui = use_context::<Ui>();
    let current = path
        .replace(char::from(92), "/")
        .rsplit_once('/')
        .map_or(String::new(), |(f, _)| f.to_string());
    let path = use_signal(move || path);
    let mut folder = use_signal(move || current);
    let mut go = move || {
        ui.modal.set(Modal::None);
        ui.drag.set(Some(crate::ui::Drag::Snippet(path.peek().clone())));
        let to = folder.peek().clone();
        ui.drop_into(&to);
    };
    rsx! {
        div { id: "moveSnippetModal", class: "modal", role: "dialog", aria_modal: "true", aria_labelledby: "moveSnippetTitle", style: "display: flex;",
            div { class: "modal-content",
                DialogHeader { title: "Move to folder", title_id: "moveSnippetTitle" }
                label { r#for: "moveFolderSelect", "Folder" }
                select {
                    id: "moveFolderSelect",
                    onchange: move |e| folder.set(e.value()),
                    onkeydown: move |e| if e.key() == Key::Enter { go() },
                    onmounted: focus,
                    FolderOptions { selected: folder() }
                }
                div { class: "modal-buttons",
                    button { id: "cancelMoveBtn", class: "character-builder-btn character-builder-btn-secondary", onclick: move |_| ui.modal.set(Modal::None), "Cancel" }
                    button { id: "moveConfirmBtn", class: "character-builder-btn character-builder-btn-primary", onclick: move |_| go(), "Move" }
                }
            }
        }
    }
}

#[component]
fn ConfirmModal(title: String, message: String, confirm: String, action: Pending) -> Element {
    let mut ui = use_context::<Ui>();
    let label = confirm;
    let notice = action == Pending::Nothing;
    // After a restore the boards in memory are the old ones: closing this
    // without reloading let the next save write them over the restored
    // files. Reload is the only way out (and while it runs, no way out).
    let must = matches!(action, Pending::Reload | Pending::Wait);
    let wait = action == Pending::Wait;
    let danger = matches!(action, Pending::DeleteSnippet(_) | Pending::DeleteFolder(_) | Pending::DeleteComicPage(_) | Pending::ClearBoard(_) | Pending::DeleteCharacter(_) | Pending::RemoveCharacterImage(_) | Pending::ClearCharacter);
    let danger = danger || matches!(action, Pending::DeleteBoard { .. });
    let confirm = move |_| {
        ui.modal.set(Modal::None);
        match &action {
            Pending::DeleteSnippet(path) => {
                ui.write("Snippet deleted successfully", |s| s.delete_file(path));
            }
            Pending::DeleteFolder(path) => {
                if ui.write("Folder and all contents deleted", |s| s.delete_folder(path)).is_some() {
                    // Boards that were in it leave memory too: the next save
                    // wrote them, and so the folder, back.
                    let first = {
                        let mut boards = ui.boards.write();
                        (boards.remove_boards_under(path) > 0).then(|| boards.first_id())
                    };
                    if let Some(first) = first {
                        if ui.boards.peek().get(&ui.active_board_id.peek()).is_none() {
                            ui.active_board_id.set(first);
                        }
                        crate::board::save(ui);
                    }
                }
            }
            Pending::DeleteComicPage(delete) => delete.call(()),
            Pending::Run(run) => run.call(()),
            Pending::ClearBoard(id) => crate::board::clear_board(ui, id),
            Pending::DeleteCharacter(id) => crate::characters::delete(ui, id),
            Pending::RemoveCharacterImage(n) => crate::characters::remove_image(ui, *n),
            Pending::ImportData => crate::backup::import_now(ui),
            Pending::Reload => {
                crate::board::cancel_nudges();
                crate::backup::release(ui);
                let mut generation = consume_context::<crate::Restart>().0;
                generation += 1;
            }
            Pending::Nothing | Pending::Wait => {}
            Pending::ClearCharacter => crate::characters::clear(ui),
            Pending::DeleteBoard { path, id } => crate::board::delete_board(ui, path, id),
        }
    };
    rsx! {
        div {
            id: "confirmationModal",
            class: "modal", role: "dialog", aria_modal: "true", aria_labelledby: "confirmationTitle",
            style: "display: flex;",
            tabindex: "-1",
            // Backdrop click and Escape cancel, as in confirmationModal.js.
            onclick: move |_| if !must { ui.modal.set(Modal::None) },
            onkeydown: move |e| if e.key() == Key::Escape && !must { ui.modal.set(Modal::None) },
            div { class: "modal-content", onclick: move |e| e.stop_propagation(),
                if must {
                    div { class: "dialog-header", h3 { id: "confirmationTitle", "{title}" } }
                } else {
                    DialogHeader { title: "{title}", title_id: "confirmationTitle" }
                }
                if danger {
                    // A delete reads as one: red, with a warning sign.
                    div { class: "confirm-danger", role: "alert",
                        Icon { name: "alert-triangle" }
                        p { id: "confirmationMessage", style: "white-space: pre-line;", "{message}" }
                    }
                } else {
                    p { id: "confirmationMessage", style: "white-space: pre-line;", "{message}" }
                }
                div { class: "modal-buttons",
                    if !notice && !must { button {
                        id: "confirmationCancel",
                        class: "character-builder-btn character-builder-btn-secondary",
                        // A destructive confirm starts on Cancel, so Enter
                        // never deletes by accident.
                        autofocus: danger,
                        onmounted: move |e: MountedEvent| async move { if danger { focus(e).await } },
                        onclick: move |_| ui.modal.set(Modal::None),
                        "Cancel"
                    } }
                    if !wait { button { id: "confirmationConfirm",
                        autofocus: !danger || notice,
                        onmounted: move |e: MountedEvent| async move { if !danger || notice { focus(e).await } },
                        class: if danger { "character-builder-btn character-builder-btn-danger" } else { "character-builder-btn character-builder-btn-primary" },
                        onclick: confirm, "{label}" } }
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
                div { class: "shortcuts-scroll",
                for (group, keys_list) in crate::tutorial::SHORTCUTS {
                    h4 { class: "shortcuts-group", "{group}" }
                    dl { class: "shortcuts-list",
                        for (keys, what) in keys_list.iter().copied() {
                            dt {
                                for (n, k) in keys.split(" or ").enumerate() {
                                    if n > 0 { " or " }
                                    // A gesture, not keys: plain text.
                                    if k.starts_with("Select") { span { "{k}" } } else { kbd { "{k}" } }
                                }
                            }
                            dd { "{what}" }
                        }
                    }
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
    // Sentence case, as every other title: "Delete folder".
    let title = format!("Delete {item_type}").trim_end().to_string();
    Modal::Confirm {
        title,
        message: format!(
            "Are you sure you want to delete \"{item_name}\"? This action cannot be undone."
        ),
        confirm: "Delete".into(),
        action,
    }
}

/// Toasts at the bottom centre, above the dock, so they never cover a
/// dialog's Close: Graphite with a border and icon in the kind's colour.
/// While Wildcard Studio or Character Builder fills the window they sit
/// top right instead, off the work. The container is
/// always in the page as a polite live region, so a toast added to it is
/// read out; errors are alerts. #srAnnounce carries words for screen
/// readers only, such as a card's new place in the prompt.
#[component]
pub fn Toasts() -> Element {
    let mut ui = use_context::<Ui>();
    let over_work = ui.studio.read().open || ui.builder.read().open;
    rsx! {
        div { id: "srAnnounce", class: "sr-only", role: "status", aria_live: "polite" }
        div { class: if over_work { "notyf notyf--top" } else { "notyf" },
            aria_live: "polite",
            for t in ui.toasts.read().iter().cloned() {
                div { key: "{t.id}", class: "notyf__toast notyf__toast--upper notyf__toast--{t.kind}",
                    role: if t.kind == "error" { "alert" },
                    style: "border-color: {toast_color(t.kind)};",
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
