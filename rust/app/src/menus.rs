//! Snippet menus and tooltip: src/ui/menus/context.js (right click) and the
//! quick-action menu and tooltip in src/components/Sidebar/Snippet.js; the
//! empty board's right-click menu (showContextMenu in the same file).

use crate::dialogs::delete_confirmation;
use crate::icons::Icon;
use crate::ui::{Menu, MenuKind, Modal, Pending, Ui};
use dioxus::prelude::*;

/// Pull an open menu back inside the window. Menus open at the click point,
/// so one opened low or far right ran past the edge and its last items
/// (Duplicate, Delete) could not be reached.
const CLAMP: &str = r#"
// Focus follows the pointer inside a menu, so arrow keys carry on from
// the item under the mouse, not from where the keyboard left off
// (critique 8 F38). Installed once.
if (!window.__pwMenuHover) {
  window.__pwMenuHover = true;
  document.addEventListener('pointerover', e => {
    const it = e.target.closest && e.target.closest('[role=menuitem], [role=menuitemradio], [role=menuitemcheckbox]');
    if (it && it !== document.activeElement && !it.matches('[aria-disabled=true]')) it.focus({ preventScroll: true });
  });
}
requestAnimationFrame(() => {
  const W = document.documentElement.clientWidth, H = document.documentElement.clientHeight;
  for (const m of document.querySelectorAll('.context-menu, .quick-action-menu')) {
    let r = m.getBoundingClientRect();
    if (r.right > W - 4) {
      // Near the edge the menu shrinks to the space left; measure it at
      // the left edge to get its real width before placing it.
      const x = m.style.left;
      m.style.left = '0px';
      const w = m.getBoundingClientRect().width;
      m.style.left = (r.left + w > W - 4) ? Math.max(4, W - w - 4) + 'px' : x;
      r = m.getBoundingClientRect();
    }
    if (r.bottom > H - 4) m.style.top = Math.max(4, H - r.height - 4) + 'px';
  }
});
"#;

#[component]
pub fn Menus() -> Element {
    let ui = use_context::<Ui>();
    let menu = ui.menu.read().clone();
    let tooltip = ui.tooltip.read().clone();
    use_effect(move || {
        if ui.menu.read().is_some() {
            document::eval(CLAMP);
        }
    });
    rsx! {
        if let Some(menu) = menu {
            match menu.kind {
                MenuKind::Context => rsx! { ContextMenu { menu } },
                MenuKind::Card(_) => rsx! { crate::board::CardMenu { menu } },
                MenuKind::Board => rsx! { BoardMenu { menu } },
                MenuKind::App => rsx! { AppMenu { menu } },
                MenuKind::View => rsx! { ViewMenu { menu } },
                MenuKind::Dock => rsx! { DockMenu { menu } },
            }
        }
        if let Some((x, y, text)) = tooltip {
            div {
                class: "snippet-tooltip",
                style: "position: fixed; background: rgb(44, 62, 80); color: white; padding: 12px; border-radius: 6px; max-width: 400px; max-height: 200px; overflow-y: auto; z-index: 10000; font-size: 14px; line-height: 1.4; overflow-wrap: break-word; box-shadow: rgba(0, 0, 0, 0.3) 0px 4px 12px; border: 1px solid rgb(52, 73, 94); left: {x + 10.0}px; top: {y - 10.0}px; pointer-events: none;",
                "{text}"
            }
        }
    }
}

/// Open a menu under the element with this id: the row "…" buttons, where
/// a keyboard click has no pointer position.
pub fn open_under(mut ui: Ui, anchor: String, kind: MenuKind, path: String, promptkit: bool) {
    spawn(async move {
        let r = document::eval(&format!(
            "const r = document.getElementById({anchor:?}).getBoundingClientRect(); return [r.left, r.bottom];"
        ))
        .await;
        let Some((x, y)) = r.ok().and_then(|v| Some((v[0].as_f64()?, v[1].as_f64()?))) else {
            return;
        };
        ui.menu.set(Some(Menu { kind, x, y, path, promptkit }));
    });
}

pub fn edit(mut ui: Ui, path: &str) {
    if let Some(s) = ui.find_snippet(path) {
        ui.modal.set(Modal::EditSnippet {
            path: path.to_string(),
            text: s.text.clone().unwrap_or_default(),
            tags: s.tags_display(),
        });
    }
}

#[component]
fn ContextMenu(menu: Menu) -> Element {
    let mut ui = use_context::<Ui>();
    let path = menu.path.clone();
    let (p_edit, p_dup, p_del, p_profile, p_add) =
        (path.clone(), path.clone(), path.clone(), path.clone(), path.clone());
    let p_move = path.clone();
    rsx! {
        div {
            id: "snippetContextMenu", aria_label: "Snippet actions",
            class: "context-menu", role: "menu",
            style: "position: fixed; left: {menu.x}px; top: {menu.y}px; z-index: 999999;",
            div { class: "context-menu-item", role: "menuitem", tabindex: "-1", onclick: move |_| {
                    ui.menu.set(None);
                    crate::board::add_to_board(ui, &p_add);
                },
                Icon { name: "plus-square" }
                "Add to board"
            }
            div { class: "context-menu-separator", role: "separator" }
            if menu.promptkit {
                // Electron then calls a loadFromSnippet that does not
                // exist and toasts "Error opening PromptKit"
                // (RUST_PORT_LOG.md); the studio opening is what works.
                div { class: "context-menu-item", role: "menuitem", tabindex: "-1", onclick: move |_| {
                        ui.menu.set(None);
                        crate::wildcards::open(ui);
                    },
                    Icon { name: "layers" }
                    "Edit in Wildcard Studio"
                }
            }
            div { class: "context-menu-item", role: "menuitem", tabindex: "-1", onclick: move |_| {
                    ui.menu.set(None);
                    crate::wildcards::profile_from_snippet(ui, &p_profile);
                },
                Icon { name: "shuffle" }
                "Use as Wildcard Studio profile…"
            }
            div { class: "context-menu-item", role: "menuitem", tabindex: "-1", onclick: move |_| { ui.menu.set(None); edit(ui, &p_edit); },
                Icon { name: "edit-3" }
                "Edit snippet"
            }
            div {
                class: "context-menu-item", role: "menuitem", tabindex: "-1",
                onclick: move |_| {
                    ui.menu.set(None);
                    ui.write("Snippet duplicated", |s| s.duplicate_snippet(&p_dup));
                },
                Icon { name: "copy" }
                "Duplicate snippet"
            }
            div {
                id: "moveSnippetItem",
                class: "context-menu-item", role: "menuitem", tabindex: "-1",
                onclick: move |_| {
                    ui.menu.set(None);
                    ui.modal.set(crate::ui::Modal::MoveSnippet { path: p_move.clone() });
                },
                Icon { name: "folder" }
                "Move to folder…"
            }
            div { class: "context-menu-separator", role: "separator" }
            div {
                class: "context-menu-item danger", role: "menuitem", tabindex: "-1",
                onclick: move |_| {
                    ui.menu.set(None);
                    let text = ui.find_snippet(&p_del).and_then(|s| s.text);
                    let name = match text {
                        Some(t) if t.chars().count() > 50 => format!("{}…", t.chars().take(50).collect::<String>()),
                        Some(t) => t,
                        None => "this snippet".into(),
                    };
                    ui.modal.set(delete_confirmation(&name, "snippet", Pending::DeleteSnippet(p_del.clone())));
                },
                Icon { name: "trash-2" }
                "Delete snippet"
            }
        }
    }
}

/// Right click on the board itself (not a card): new snippet, a snippet from
/// the clipboard, new board, reference image.
#[component]
fn BoardMenu(menu: Menu) -> Element {
    let mut ui = use_context::<Ui>();
    rsx! {
        div {
            id: "contextMenu", aria_label: "Board actions",
            class: "context-menu", role: "menu",
            style: "position: fixed; left: {menu.x}px; top: {menu.y}px; z-index: 999999;",
            div { class: "context-menu-item", role: "menuitem", tabindex: "-1", onclick: move |_| {
                    ui.menu.set(None);
                    ui.modal.set(Modal::new_snippet(""));
                },
                Icon { name: "file-plus" }
                "New snippet"
            }
            div { class: "context-menu-item", role: "menuitem", tabindex: "-1", onclick: move |_| {
                    ui.menu.set(None);
                    snippet_from_clipboard(ui);
                },
                Icon { name: "clipboard" }
                "New snippet from clipboard"
            }
            div { class: "context-menu-separator", role: "separator" }
            div { class: "context-menu-item", role: "menuitem", tabindex: "-1", onclick: move |_| {
                    ui.menu.set(None);
                    ui.modal.set(Modal::NewBoard { folder: String::new(), copy_of: None });
                },
                Icon { name: "layout" }
                "New board"
            }
            div { class: "context-menu-item", role: "menuitem", tabindex: "-1", onclick: move |_| {
                    ui.menu.set(None);
                    let id = ui.active_board_id.peek().clone();
                    crate::board::save_copy(ui, &id);
                },
                Icon { name: "copy" }
                "Save a copy of this board"
            }
            div { class: "context-menu-item", role: "menuitem", tabindex: "-1", onclick: move |_| {
                    ui.menu.set(None);
                    crate::images::upload(ui);
                },
                Icon { name: "image" }
                "Add reference image"
            }
            div { class: "context-menu-separator", role: "separator" }
            div { class: "context-menu-item danger", role: "menuitem", tabindex: "-1", onclick: move |_| {
                    ui.menu.set(None);
                    let id = ui.active_board_id.peek().clone();
                    crate::board::ask_delete_board(ui, &id);
                },
                Icon { name: "trash-2" }
                "Delete board"
            }
        }
    }
}

/// The toolbar's View menu.
#[component]
fn ViewMenu(menu: Menu) -> Element {
    let mut ui = use_context::<Ui>();
    let on = ui.boards.read().settings.show_card_colors;
    let prompt_colors = ui.boards.read().settings.show_compiled_colors;
    rsx! {
        div {
            id: "viewMenu", aria_label: "View",
            class: "context-menu", role: "menu",
            style: "position: fixed; left: {menu.x}px; top: {menu.y}px; z-index: 999999;",
            div { id: "toggleSnippetColorsBtn", class: "context-menu-item", role: "menuitemcheckbox", tabindex: "-1",
                aria_checked: if on { "true" } else { "false" },
                onclick: move |_| { ui.menu.set(None); crate::board::click("toggleSnippetColorsBtn"); },
                if on { Icon { name: "check" } } else { span { class: "menu-check-space" } }
                "Card colors on the board"
            }
            div { id: "toggleColorMenuItem", class: "context-menu-item", role: "menuitemcheckbox", tabindex: "-1",
                aria_checked: if prompt_colors { "true" } else { "false" },
                onclick: move |_| { ui.menu.set(None); crate::board::click("toggleColorBtn"); },
                if prompt_colors { Icon { name: "check" } } else { span { class: "menu-check-space" } }
                "Card colors in the prompt"
            }
            div { class: "context-menu-separator", role: "separator" }
            div { id: "backgroundColorBtn", class: "context-menu-item", role: "menuitem", tabindex: "-1",
                onclick: move |_| { ui.menu.set(None); crate::board::click("backgroundColorBtn"); },
                Icon { name: "grid" }
                "Board background…"
            }
        }
    }
}

/// The dock's More menu: saving the prompt as a snippet and exporting it
/// are occasional, so they sit here, not beside Copy (critique 8 F37).
#[component]
fn DockMenu(menu: Menu) -> Element {
    let mut ui = use_context::<Ui>();
    rsx! {
        div {
            id: "dockMenu", aria_label: "More prompt actions",
            class: "context-menu", role: "menu",
            style: "position: fixed; left: {menu.x}px; top: {menu.y}px; z-index: 999999;",
            div { id: "saveCompiledMenuItem", class: "context-menu-item", role: "menuitem", tabindex: "-1",
                onclick: move |_| { ui.menu.set(None); crate::board::click("saveCompiledBtn"); },
                Icon { name: "file-plus" }
                "Save prompt as snippet…"
            }
            div { id: "exportMarkdownMenuItem", class: "context-menu-item", role: "menuitem", tabindex: "-1",
                onclick: move |_| { ui.menu.set(None); crate::board::click("exportToObsidianBtn"); },
                Icon { name: "file-text" }
                "Export to Markdown (.md)…"
            }
        }
    }
}

/// The sidebar's app menu. These chores used to fill the top of the
/// sidebar; the snippet library gets that space now.
#[component]
fn AppMenu(menu: Menu) -> Element {
    let mut ui = use_context::<Ui>();
    rsx! {
        div {
            id: "appMenu", aria_label: "App menu",
            class: "context-menu", role: "menu",
            style: "position: fixed; left: {menu.x}px; top: {menu.y}px; z-index: 999999;",
            div { id: "settingsBtn", class: "context-menu-item", role: "menuitem", tabindex: "-1",
                onclick: move |_| { ui.menu.set(None); ui.modal.set(Modal::Settings); },
                Icon { name: "settings" }
                "Settings…"
            }
            div { class: "context-menu-separator", role: "separator" }
            // PromptWaffle never looks for or installs a new version itself:
            // this opens the releases page in the browser.
            div { id: "releasesBtn", class: "context-menu-item", role: "menuitem", tabindex: "-1",
                title: "Open the releases page in your browser, to see what is new. To update, run update.bat. This is version {crate::ui::VERSION}.",
                onclick: move |_| {
                    ui.menu.set(None);
                    crate::ui::open_releases(ui);
                },
                Icon { name: "external-link" }
                "What's new"
            }
            div { class: "context-menu-separator", role: "separator" }
            div { id: "exportDataBtn", class: "context-menu-item", role: "menuitem", tabindex: "-1", title: "Export all data to ZIP file",
                onclick: move |_| { ui.menu.set(None); crate::backup::export(ui); },
                Icon { name: "download" }
                "Back up…"
            }
            div { id: "importDataBtn", class: "context-menu-item", role: "menuitem", tabindex: "-1", title: "Import data from ZIP file",
                onclick: move |_| { ui.menu.set(None); crate::backup::import(ui); },
                Icon { name: "upload" }
                "Restore backup…"
            }
            div { id: "verifyBackupBtn", class: "context-menu-item", role: "menuitem", tabindex: "-1", title: "Verify backup ZIP file",
                onclick: move |_| { ui.menu.set(None); crate::backup::verify(ui); },
                Icon { name: "check-circle" }
                "Verify backup"
            }
            div { class: "context-menu-separator", role: "separator" }
            div { id: "shortcutsBtn", class: "context-menu-item", role: "menuitem", tabindex: "-1",
                onclick: move |_| { ui.menu.set(None); ui.modal.set(Modal::Shortcuts); },
                Icon { name: "keyboard" }
                "Keyboard shortcuts"
            }
            div { id: "restartTourBtn", class: "context-menu-item", role: "menuitem", tabindex: "-1",
                onclick: move |_| { ui.menu.set(None); crate::tutorial::start(ui); },
                Icon { name: "help-circle" }
                "Restart tour"
            }
            div { id: "addExamplesBtn", class: "context-menu-item", role: "menuitem", tabindex: "-1",
                title: "Add the example snippets, boards, characters and wildcards. Nothing of yours is changed.",
                onclick: move |_| { ui.menu.set(None); crate::backup::add_examples(ui); },
                Icon { name: "book-open" }
                "Add example library"
            }
        }
    }
}

/// Create from Clipboard: Create Snippet holding the clipboard's text, all
/// of it selected.
fn snippet_from_clipboard(mut ui: Ui) {
    let text = match crate::board::read_clipboard() {
        Ok(t) => t,
        Err(_) => {
            ui.toast("warning", "Could not read clipboard content. Please copy text first.");
            return;
        }
    };
    if text.trim().is_empty() {
        ui.toast("warning", "Clipboard is empty. Please copy some text first.");
        return;
    }
    ui.modal.set(Modal::NewSnippet {
        folder: String::new(),
        text,
        tags: String::new(),
        compiled: false,
    });
    // input.select() once the box is on the page.
    document::eval(
        "let n = 0; const t = setInterval(() => { const i = document.getElementById('snippetTextInput'); if (i || ++n > 50) { clearInterval(t); i?.focus(); i?.select(); } }, 10);",
    );
}
