//! PromptWaffle, Rust edition. Opens the user's data folder (the same one the
//! Electron app uses), seeds bundled defaults on first run, and shows the
//! sidebar. M1: snippets and folders can be created, edited and deleted.
//! See docs/RUST_PORT_PLAN.md.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod backup;
mod board;
mod board_markup;
mod character_panel;
mod characters;
mod dialogs;
mod icons;
mod images;
mod live;
mod menus;
mod metadata;
mod sidebar;
mod tutorial;
mod ui;
mod update;
mod wildcards;

use base64::Engine;
use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
use dioxus::prelude::*;
use icons::Icon;
use pw_core::paths::{data_dir, seed_data_dir, user_data_dir};
use pw_core::state::{load_startup_state, save_sidebar_state, SidebarState, StartupState};
use pw_core::store::Store;
use pw_core::tree::{build_tree, Entry};
use std::path::{Path, PathBuf};

const STYLE: &str = include_str!("../assets/style.css");
/// The rules Electron's setupEventListeners adds to <head> at startup.
const DRAG_CSS: &str = "
.drag-over-board { background: rgba(74, 144, 226, 0.1) !important; border: 2px dashed #4a90e2 !important; transform: scale(1.02); transition: all 0.2s ease; }
.drag-over-folder { background: rgba(52, 152, 219, 0.15) !important; border-left: 4px solid #3498db !important; transform: translateX(4px); }
.drag-over-delete { background: rgba(231, 76, 60, 0.2) !important; color: #e74c3c !important; transform: scale(1.1); }
.drop-zone-hint { position: fixed; background: rgba(0,0,0,0.8); color: white; padding: 8px 12px; border-radius: 4px; font-size: 12px; pointer-events: none; z-index: 1000; transition: opacity 0.2s ease; }
";
const NOTYF_CSS: &str = include_str!("../assets/notyf.min.css");
/// Inter 4.1 variable (SIL OFL 1.1, assets/Inter.LICENSE.txt), compiled in
/// so the UI font is Inter on every machine, not whatever is installed.
const INTER_WOFF2: &[u8] = include_bytes!("../assets/InterVariable.woff2");

/// The @font-face for the bundled Inter, as a data URL (the page has no
/// file server for assets).
fn inter_css() -> String {
    let b64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, INTER_WOFF2);
    format!(
        "@font-face {{ font-family: 'Inter'; font-style: normal; font-weight: 100 900; font-display: block; src: url(data:font/woff2;base64,{b64}) format('woff2'); }}"
    )
}
const LOGO_SVG: &[u8] = include_bytes!("../assets/logo.svg");

/// Read at startup and again after a backup import; `Main` turns it into
/// the `Ui` signals.
#[derive(Clone)]
pub struct AppData {
    pub data: PathBuf,
    pub tree: Vec<Entry>,
    pub startup: StartupState,
    pub boards: pw_core::board::Boards,
}

impl AppData {
    fn load(data: PathBuf) -> Self {
        let mut errors = Vec::new();
        let tree = build_tree(&data.join("snippets"), &mut errors);
        for e in &errors {
            eprintln!("[pw] skipped {e}");
        }
        let boards = pw_core::board::Boards::load(&data, &tree);
        if !boards.orphans.is_empty() {
            // Electron deletes these cards at startup; they are kept, not drawn.
            eprintln!(
                "[pw] cards with no snippet (not drawn): {:?}",
                boards.orphans
            );
        }
        AppData {
            boards,
            startup: load_startup_state(&data),
            data,
            tree,
        }
    }
}

/// Bumped to rebuild the whole UI from the data folder (Electron reloads
/// the window after a backup import).
#[derive(Clone, Copy)]
pub struct Restart(pub Signal<u32>);

#[component]
fn App() -> Element {
    let restart = use_context_provider(|| Restart(Signal::new(0)));
    let generation = *restart.0.read();
    // A one-item keyed list: a new key replaces Main (a key on a lone child
    // only updates it), so every Main hook starts over.
    // The page's own title (was Dioxus's "Dioxus app", which assistive tech
    // reads); the window title is set separately. document::Title leaves
    // the template's <title> in place here.
    use_hook(|| {
        document::eval("document.title = 'PromptWaffle';");
    });
    rsx! {
        for g in [generation] {
            Main { key: "{g}", generation: g }
        }
    }
}

/// `--user-data-dir=<dir>` or `--user-data-dir <dir>`, as Electron takes it.
fn user_data_arg() -> Option<PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if let Some(v) = arg.strip_prefix("--user-data-dir=") {
            return Some(v.into());
        }
        if arg == "--user-data-dir" {
            return args.next().map(Into::into);
        }
    }
    None
}

/// Bundled defaults: `resources/` beside the executable once packaged (M6),
/// else the repository root this was built from.
fn bundled_dir() -> PathBuf {
    let packaged = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.join("resources")));
    match packaged {
        Some(dir) if dir.join("snippets").is_dir() => dir,
        _ => Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(".."),
    }
}

fn main() {
    let user_data = user_data_dir(user_data_arg().as_deref()).expect("no user data folder");
    let data = data_dir(&user_data);
    match seed_data_dir(&data, &bundled_dir()) {
        Ok(seeded) if !seeded.is_empty() => {
            eprintln!("[pw] seeded {seeded:?} into {}", data.display())
        }
        Ok(_) => {}
        Err(e) => eprintln!("[pw] could not set up {}: {e}", data.display()),
    }
    // Electron's startup writes (Start Here, default board and snippets,
    // .txt migration), before the tree is read.
    match Store::new(data.clone()).startup() {
        Ok(r) if !r.created.is_empty() || !r.migrated.is_empty() => {
            eprintln!(
                "[pw] startup created {:?}, migrated {:?}",
                r.created, r.migrated
            )
        }
        Ok(_) => {}
        Err(e) => eprintln!("[pw] startup writes failed: {e}"),
    }
    // The metadata panel's values, from Electron's localStorage, once.
    match pw_core::metadata::import_once(&data, &user_data) {
        Ok(0) => {}
        Ok(n) => eprintln!("[pw] metadata panel: imported {n} board(s) from Electron"),
        Err(e) => eprintln!("[pw] metadata panel import failed: {e}"),
    }
    eprintln!("[pw] data folder {}", data.display());
    let app = AppData::load(data);

    let window = WindowBuilder::new()
        .with_title("PromptWaffle")
        .with_inner_size(LogicalSize::new(1400.0, 900.0));
    dioxus::LaunchBuilder::desktop()
        .with_cfg(
            Config::new()
                .with_window(window)
                .with_menu(None)
                // Off, or WebView2 never delivers HTML drag-and-drop events.
                .with_disable_drag_drop_handler(true)
                // The charset first: without it WebView2 reads style.css's
                // non-ASCII (the category arrow '▼') as Windows-1252.
                .with_custom_head(format!(
                    "<meta charset=\"UTF-8\" /><style>{inter}</style><style>{STYLE}</style><style>{NOTYF_CSS}</style><style>{DRAG_CSS}</style>",
                    inter = inter_css()
                )),
        )
        .with_context(app)
        .launch(App);
}

#[component]
fn Main(generation: u32) -> Element {
    let first = use_context::<AppData>();
    // The first mount uses what main() read; later ones read the folder again.
    let app = use_hook(move || match generation {
        0 => first,
        _ => AppData::load(first.data.clone()),
    });
    let mut ui = use_context_provider(|| ui::Ui::new(app.data, app.tree, &app.startup, app.boards));
    update::use_install_on_quit(ui);
    // The startup update check, once per launch (not after an import restart).
    use_hook(move || {
        if generation == 0 {
            update::check_at_start(ui);
        }
    });
    // Write the sidebar fields of app-state.json whenever they change
    // (not on the first run: nothing has changed yet).
    let mut saved = use_signal(|| None::<SidebarState>);
    use_effect(move || {
        let now = ui.sidebar_state();
        let before = saved.peek().clone();
        saved.set(Some(now.clone()));
        if before.is_none() || before.as_ref() == Some(&now) {
            return;
        }
        let data = ui.data.peek().clone();
        if let Err(e) = save_sidebar_state(&data, &now) {
            ui.toast("error", format!("Could not save sidebar state: {e}"));
        }
    });
    let searching = !ui.search.read().trim().is_empty();
    let root_over = ui.drag_over.read().as_deref() == Some(ui::ROOT_TARGET);
    // The root drop zone and Trash are drop targets only: they appear while
    // something is being dragged (Trash only for what it can delete).
    let dragging = ui.drag.read().is_some();
    let trashable = matches!(*ui.drag.read(), Some(ui::Drag::Snippet(_) | ui::Drag::Board { .. }));
    // Electron changes the title but its icon never flips (feather has
    // already replaced the <i> it looks for); the Rust app flips both.
    let (toggle_title, toggle_icon, toggle_label) = match *ui.all_expanded.read() {
        true => ("Collapse all folders", "chevrons-up", "Collapse"),
        false => ("Expand all folders", "chevrons-down", "Expand"),
    };
    // #sidebarExpandBtn: widens the sidebar (`sidebar-expanded`).
    let mut wide = use_signal(|| false);
    let mut menu_btn: Signal<Option<std::rc::Rc<MountedData>>> = use_signal(|| None);
    let logo = format!(
        "data:image/svg+xml;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(LOGO_SVG)
    );
    rsx! {
        div { class: "app-layout", id: "mainApp", onclick: move |_| {
                ui.menu.set(None);
                ui.sort_menu_open.set(false);
            },
            aside { class: if wide() { "sidebar sidebar-expanded" } else { "sidebar" },
                div { class: "sidebar-top",
                    // One compact row: the library below gets the height
                    // the logo, tagline and backup buttons used to take.
                    div { class: "sidebar-brand",
                        img { src: "{logo}", alt: "", title: "Break it. Remix it. Generate better." }
                        div { class: "sidebar-brand-text",
                            span { class: "sidebar-brand-name", "PromptWaffle" }
                            span { class: "version", "v" span { id: "currentVersion", "{env!(\"CARGO_PKG_VERSION\")}" } }
                        }
                        button {
                            id: "sidebarExpandBtn",
                            class: "sidebar-brand-menu sidebar-expand-btn",
                            title: if wide() { "Narrow the sidebar" } else { "Widen the sidebar" },
                            aria_label: if wide() { "Narrow the sidebar" } else { "Widen the sidebar" },
                            aria_pressed: "{wide()}",
                            onclick: move |_| wide.toggle(),
                            Icon { name: "chevron-right" }
                        }
                        button {
                            id: "appMenuBtn",
                            class: if ui.updater.read().checking { "sidebar-brand-menu loading" } else { "sidebar-brand-menu" },
                            title: "Updates, backup and support",
                            aria_label: "App menu: updates, backup and support",
                            onmounted: move |e| menu_btn.set(Some(e.data())),
                            onclick: move |e| {
                                e.stop_propagation();
                                ui.sort_menu_open.set(false);
                                spawn(async move {
                                    let Some(b) = menu_btn.peek().clone() else { return };
                                    let Ok(r) = b.get_client_rect().await else { return };
                                    ui.menu.set(Some(ui::Menu { kind: ui::MenuKind::App, x: r.min_x(), y: r.max_y() + 4.0, path: String::new(), promptkit: false }));
                                });
                            },
                            Icon { name: "more-horizontal" }
                        }
                    }
                    div { class: "sidebar-header",
                        div { class: "header-tools-row",
                            HeaderTool { id: "newFolderBtn", title: "Create new folder", icon: "folder-plus", label: "Folder",
                                onclick: move |_| ui.modal.set(ui::Modal::NewFolder) }
                            HeaderTool { id: "newSnippetBtn", title: "Create new snippet (Ctrl+N)", icon: "file-plus", label: "Snippet",
                                onclick: move |_| ui.modal.set(ui::Modal::new_snippet("")) }
                            SortTool {}
                            HeaderTool {
                                id: "collapseAllBtn",
                                title: toggle_title,
                                icon: toggle_icon,
                                label: toggle_label,
                                onclick: move |_| ui.toggle_all(),
                            }
                            if trashable {
                                div { class: "vr" }
                                TrashTool {}
                            }
                        }
                    }
                    div { class: "search-container",
                        input {
                            r#type: "text",
                            id: "tagSearchInput",
                            aria_label: "Search snippets by tag",
                            placeholder: "Search snippets and tags (Ctrl+F)",
                            value: "{ui.search}",
                            oninput: move |e| ui.search.set(e.value()),
                        }
                        button {
                            id: "clearSearchBtn",
                            class: "search-clear-btn",
                            title: "Clear search",
                            style: if searching { "display: block;" } else { "display: none;" },
                            onclick: move |_| ui.search.set(String::new()),
                            Icon { name: "x" }
                        }
                    }
                }
                if dragging {
                    div {
                        id: "rootDropZone",
                        class: if root_over { "root-drop-zone drag-over" } else { "root-drop-zone" },
                        ondragover: move |e| {
                            e.prevent_default();
                            if !root_over {
                                ui.drag_over.set(Some(ui::ROOT_TARGET.to_string()));
                            }
                        },
                        ondragleave: move |_| {
                            if root_over {
                                ui.drag_over.set(None);
                            }
                        },
                        ondrop: move |e| {
                            e.prevent_default();
                            e.stop_propagation();
                            ui.drop_into("");
                        }, title: "Drop here to move to root level", style: "display: flex;",
                        div { class: "root-drop-content",
                            Icon { name: "folder" }
                            span { "Drop here to move to root" }
                        }
                    }
                }
                sidebar::InlineFolderCreation {}
                sidebar::FoldersContainer {}
            }
            board_markup::MainContent {}
        }
        // Electron's page order: the studio and the builder come before the
        // dialogs (the delete confirmation must cover the builder).
        wildcards::WildcardStudio {}
        characters::CharacterBuilder {}
        dialogs::Dialogs {}
        menus::Menus {}
        board::ColorPicker {}
        board::GestureLayer {}
        board::SelectionToolbar {}
        images::CenteredWarning {}
        images::ImagePreview {}
        images::ImageViewer {}
        tutorial::Tutorial { shown: app.startup.tutorial_shown }
        dialogs::Toasts {}
        update::UpdateModals {}
        character_panel::CharacterImageViewer {}
    }
}

/// A sidebar header button; ones without `onclick` are not wired up yet.
#[component]
fn HeaderTool(
    id: &'static str,
    title: &'static str,
    icon: &'static str,
    label: &'static str,
    onclick: Option<EventHandler<MouseEvent>>,
) -> Element {
    rsx! {
        div { class: "header-tool",
            button { class: "action-button", id, title, aria_label: title,
                onclick: move |e: MouseEvent| {
                    if let Some(h) = &onclick {
                        e.stop_propagation();
                        h.call(e);
                    }
                },
                Icon { name: icon }
                // Visible word, so the tour and new users can name it.
                span { class: "header-tool-label", "{label}" }
            }
        }
    }
}

/// Sort button and its menu (#sortMenu in index.html). Electron offered
/// six choices, but every one sorted by name and the time ones only set
/// the direction (critique 7 F20), so the menu offers the two that are
/// true. It is a context menu like the others (arrows, Escape, focus back).
#[component]
fn SortTool() -> Element {
    let mut ui = use_context::<ui::Ui>();
    let mut button: Signal<Option<std::rc::Rc<MountedData>>> = use_signal(|| None);
    let mut at: Signal<(f64, f64)> = use_signal(|| (0.0, 0.0));
    let open = *ui.sort_menu_open.read();
    let (top, left) = at();
    const CHOICES: [(&str, &str, &str); 2] = [
        ("name", "asc", "Name, A to Z"),
        ("name", "desc", "Name, Z to A"),
    ];
    let ascending = *ui.sort_ascending.read();
    rsx! {
        div { class: "header-tool",
            div { class: "dropdown", onclick: move |e| e.stop_propagation(),
                button {
                    class: "action-button",
                    id: "sortBtn",
                    title: "Sort the library",
                    aria_label: "Sort the library",
                    aria_haspopup: "menu",
                    aria_expanded: "{open}",
                    onmounted: move |e| button.set(Some(e.data())),
                    onclick: move |_| {
                        if open {
                            ui.sort_menu_open.set(false);
                            return;
                        }
                        ui.menu.set(None);
                        spawn(async move {
                            let Some(b) = button.peek().clone() else { return };
                            if let Ok(r) = b.get_client_rect().await {
                                at.set((r.max_y() + 5.0, r.min_x()));
                            }
                            ui.sort_menu_open.set(true);
                        });
                    },
                    Icon { name: "list" }
                    span { class: "header-tool-label", "Sort" }
                }
                if open {
                div {
                    id: "sortMenu",
                    class: "context-menu",
                    role: "menu",
                    aria_label: "Sort the library",
                    style: "position: fixed; top: {top}px; left: {left}px; z-index: 999999;",
                    for (field, direction, label) in CHOICES {
                        {
                            let on = ascending == (direction == "asc");
                            rsx! {
                                div {
                                    class: "context-menu-item",
                                    role: "menuitemradio",
                                    tabindex: "-1",
                                    aria_checked: if on { "true" } else { "false" },
                                    "data-sort": field,
                                    "data-direction": direction,
                                    onclick: move |_| {
                                        ui.sort_field.set(field.to_string());
                                        ui.sort_ascending.set(direction == "asc");
                                        ui.sort_menu_open.set(false);
                                    },
                                    if on { Icon { name: "check" } } else { span { class: "menu-check-space" } }
                                    "{label}"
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

/// Trash header tool (#deleteDropZone): both the button and its
/// `.header-tool` take drops and light up together, as in Electron.
#[component]
fn TrashTool() -> Element {
    let mut ui = use_context::<ui::Ui>();
    let over = ui.drag_over.read().as_deref() == Some(ui::TRASH_TARGET);
    let on = |base: &str| {
        if over {
            format!("{base} drag-over")
        } else {
            base.to_string()
        }
    };
    rsx! {
        div {
            class: on("header-tool"),
            ondragover: move |e| {
                e.prevent_default();
                if !over {
                    ui.drag_over.set(Some(ui::TRASH_TARGET.to_string()));
                }
            },
            ondragleave: move |_| {
                if over {
                    ui.drag_over.set(None);
                }
            },
            ondrop: move |e| {
                e.prevent_default();
                ui.drop_on_trash();
            },
            button {
                class: on("action-button"),
                id: "deleteDropZone",
                title: "Drag snippets here to delete",
                Icon { name: "trash-2" }
                span { class: "header-tool-label", "Delete" }
            }
        }
    }
}
