//! PromptWaffle, Rust edition. Opens the user's data folder (the same one the
//! Electron app used), seeds bundled defaults on first run, and shows the
//! sidebar and the board. See docs/ARCHITECTURE.md.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assistant;
mod backup;
mod board;
mod board_markup;
mod characters;
mod style_library;
mod style_workflow;
mod comic;
mod comic_edit;
mod edit_models;
mod comic_lettering;
mod comic_production;
mod comic_proof;
mod dialogs;
mod generate;
mod icons;
mod images;
mod live;
mod menus;
mod settings;
mod sidebar;
mod tutorial;
mod ui;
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
    let b64 = |bytes: &[u8]| base64::Engine::encode(&base64::engine::general_purpose::STANDARD, bytes);
    let mut css = format!(
        "@font-face {{ font-family: 'Inter'; font-style: normal; font-weight: 100 900; font-display: block; src: url(data:font/woff2;base64,{}) format('woff2'); }}",
        b64(INTER_WOFF2)
    );
    for (family, style, weight, bytes) in COMIC_FONTS {
        css.push_str(&format!(
            "@font-face {{ font-family: '{family}'; font-style: {style}; font-weight: {weight}; font-display: block; src: url(data:font/ttf;base64,{}) format('truetype'); }}",
            b64(bytes)
        ));
    }
    css
}

/// Lettering faces for comics (SIL OFL 1.1, assets/ComicNeue.LICENSE.txt and
/// assets/Bangers.LICENSE.txt), compiled in so a page letters the same on
/// every machine. Each is loaded by the page only when a piece uses it.
const COMIC_FONTS: &[(&str, &str, &str, &[u8])] = &[
    ("Comic Neue", "normal", "400", include_bytes!("../assets/ComicNeue-Regular.ttf")),
    ("Comic Neue", "normal", "700", include_bytes!("../assets/ComicNeue-Bold.ttf")),
    ("Comic Neue", "italic", "400", include_bytes!("../assets/ComicNeue-Italic.ttf")),
    ("Comic Neue", "italic", "700", include_bytes!("../assets/ComicNeue-BoldItalic.ttf")),
    ("Bangers", "normal", "400", include_bytes!("../assets/Bangers-Regular.ttf")),
];
const LOGO_SVG: &[u8] = include_bytes!("../assets/logo.svg");

/// The logo build.rs put in the exe (resource 1), for the title bar and the
/// taskbar. None where there is no such resource: the window keeps the
/// system's plain icon.
pub(crate) fn app_icon() -> Option<dioxus::desktop::tao::window::Icon> {
    #[cfg(windows)]
    {
        use dioxus::desktop::tao::platform::windows::IconExtWindows;
        dioxus::desktop::tao::window::Icon::from_resource(1, None).ok()
    }
    #[cfg(not(windows))]
    None
}

/// Read at startup and again after a backup import; `Main` turns it into
/// the `Ui` signals.
#[derive(Clone)]
pub struct AppData {
    pub data: PathBuf,
    pub tree: Vec<Entry>,
    pub startup: StartupState,
    pub boards: pw_core::board::Boards,
    /// `boards/` files that could not be read and were set aside at start.
    pub damaged: Vec<&'static str>,
    /// What went wrong while reading or setting up the library, shown once
    /// as notices (it went only to a console nobody sees).
    pub notices: Vec<String>,
    /// Shown once as information, not as errors.
    pub infos: Vec<String>,
}

impl AppData {
    fn load(data: PathBuf) -> Self {
        // First, so everything below starts as it does without the file.
        let mut notices = Vec::new();
        let damaged = pw_core::board::set_aside_damaged(&data).unwrap_or_else(|e| {
            notices.push(format!("A damaged file in the boards folder could not be moved aside ({e}), so boards cannot be saved. Close PromptWaffle and move it out of the folder."));
            pw_core::board::damaged_in(&data)
        });
        let mut errors = Vec::new();
        let tree = build_tree(&data.join("snippets"), &mut errors);
        if !errors.is_empty() {
            for e in &errors {
                eprintln!("[pw] skipped {e}");
            }
            notices.push(format!("Some files in your library could not be read and are not shown: {}", errors.join("; ")));
        }
        let mut boards = pw_core::board::Boards::load(&data, &tree);
        let mut infos = Vec::new();
        // Cards whose snippet was deleted are never drawn, so they could
        // not be removed by hand, and an error said so on every start. They
        // are taken off (as Electron did) and saved, and said once. Not when
        // some files could not be read: a snippet among them is not gone.
        if !boards.orphans.is_empty() && errors.is_empty() {
            eprintln!("[pw] cards with no snippet, removed: {:?}", boards.orphans);
            let removed = boards.remove_orphans();
            let n: usize = removed.iter().map(|(_, n)| n).sum();
            let names: Vec<_> = removed.into_iter().map(|(name, _)| name).collect();
            infos.push(format!("{n} card{} whose snippet was deleted {} removed from {}.", if n == 1 { "" } else { "s" }, if n == 1 { "was" } else { "were" }, names.join(", ")));
            if let Err(e) = boards.save(&data, &boards.first_id(), boards.settings.compiled_expanded) {
                eprintln!("[pw] could not save the boards after removing those cards: {e}");
            }
        } else if !boards.orphans.is_empty() {
            eprintln!("[pw] cards with no snippet (not drawn): {:?}", boards.orphans);
        }
        AppData {
            notices,
            infos,
            damaged,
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
pub(crate) fn bundled_dir() -> PathBuf {
    let packaged = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.join("resources")));
    match packaged {
        Some(dir) if dir.join("snippets").is_dir() => dir,
        _ => Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(".."),
    }
}

/// The release build has no console: say why it cannot start, then quit.
fn refuse_to_start(why: &str) -> ! {
    eprintln!("[pw] {why}");
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("PromptWaffle cannot start")
        .set_description(why)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
    std::process::exit(1);
}

fn main() {
    let user_data = user_data_dir(user_data_arg().as_deref()).unwrap_or_else(|e| {
        refuse_to_start(&format!(
            "PromptWaffle could not find a folder to keep your library in ({e})."
        ))
    });
    let data = data_dir(&user_data);
    if let Err(e) = std::fs::create_dir_all(&data) {
        refuse_to_start(&format!(
            "PromptWaffle could not make its library folder:\n{}\n\n{e}\n\nCheck that the drive is there and that you may write to it.",
            data.display()
        ));
    }

    // One copy of the app per library: a second one would save its own
    // copy of every board over the first one's.
    let _lock = match Store::new(data.clone()).lock() {
        Ok(Some(lock)) => Some(lock),
        Ok(None) => {
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Info)
                .set_title("PromptWaffle is already open")
                .set_description("PromptWaffle is already open on this library. Use the window that is open; this one will close. If you cannot see it, end PromptWaffle in Task Manager and start it again.")
                .set_buttons(rfd::MessageButtons::Ok)
                .show();
            return;
        }
        // The lock could not be made (a read-only folder, say): start
        // anyway, as before.
        Err(e) => {
            eprintln!("[pw] could not lock {}: {e}", data.display());
            None
        }
    };
    let mut notices = Vec::new();
    match seed_data_dir(&data, &bundled_dir()) {
        Ok(seeded) if !seeded.is_empty() => {
            eprintln!("[pw] seeded {seeded:?} into {}", data.display())
        }
        Ok(_) => {}
        Err(e) => notices.push(format!("The starter library could not be copied into {}: {e}", data.display())),
    }
    // Electron's startup writes (Start Here, default board and snippets,
    // .txt migration), before the tree is read.
    match Store::new(data.clone()).startup() {
        Ok(r) => {
            if !r.created.is_empty() || !r.migrated.is_empty() {
                eprintln!(
                    "[pw] startup created {:?}, migrated {:?}",
                    r.created, r.migrated
                )
            }
            if !r.skipped.is_empty() {
                notices.push(format!("Some old .txt snippets were left as they are: {}", r.skipped.join("; ")));
            }
        }
        Err(e) => notices.push(format!("PromptWaffle could not finish setting up your library: {e}")),
    }
    eprintln!("[pw] data folder {}", data.display());
    let mut app = AppData::load(data);
    notices.append(&mut app.notices);
    app.notices = notices;

    let window = WindowBuilder::new()
        .with_title("PromptWaffle")
        .with_window_icon(app_icon())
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
    let damaged = app.damaged.clone();
    let notices = app.notices.clone();
    let infos = app.infos.clone();
    let mut ui = use_context_provider(|| ui::Ui::new(app.data, app.tree, &app.startup, app.boards));
    // A state file that could not be read was loaded as if it were not
    // there. Say so once; an error notice stays until it is closed.
    use_hook(move || {
        for name in damaged {
            let (lost, kept) = match name {
                "app-state.json" => ("The board list was rebuilt from the board files, and settings are back to their defaults.", "app-state"),
                _ => ("The board list was rebuilt from the board files.", "boards"),
            };
            ui.toast("error", format!("PromptWaffle found boards/{name} damaged and did not use it. {lost} The damaged file is kept in the boards folder of the data folder as \"{kept} (damaged …).txt\"."));
        }
        for notice in notices {
            ui.toast("error", notice);
        }
        for info in infos {
            ui.toast("info", info);
        }
    });
    generate::use_status_lights(ui);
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
    let (toggle_title, toggle_icon) = match *ui.all_expanded.read() {
        // "Open all" / "Close all": the dock's Expand is another thing.
        true => ("Close all folders", "chevrons-up"),
        false => ("Open all folders", "chevrons-down"),
    };
    // The library's "more" menu (the flag the old sort menu used).
    let more_open = *ui.sort_menu_open.read();
    let ascending = *ui.sort_ascending.read();
    let workflow = *ui.workflow_view.read();
    let comic = *ui.comic_view.read();
    let mut library_open = use_signal(|| false);
    let rail = (workflow || comic) && !library_open();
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
            aside { class: match (rail, wide()) { (true, _) => "sidebar rail", (false, true) => "sidebar sidebar-expanded", (false, false) => "sidebar" },
                // The editors use the width of the window. One button brings
                // the shared library back when it is needed.
                if workflow || comic {
                    button {
                        id: "libraryRailBtn",
                        class: "sidebar-rail-btn",
                        title: if rail { "Show the library" } else { "Hide the library" },
                        aria_label: if rail { "Show the library" } else { "Hide the library" },
                        aria_expanded: "{!rail}",
                        onclick: move |_| library_open.toggle(),
                        Icon { name: ["chevrons-left", "sidebar"][usize::from(rail)] }
                        if !rail { span { "Hide library" } }
                    }
                }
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
                            // A panel icon: a bare chevron read as "go" or
                            // "collapse", not "widen".
                            Icon { name: "sidebar" }
                        }
                        button {
                            id: "appMenuBtn",
                            class: "sidebar-brand-menu",
                            title: "Settings, backup and help",
                            aria_label: "App menu: settings, backup and help",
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
                            // The app's menu, unlike the library's "…" below.
                            Icon { name: "menu" }
                        }
                    }
                    // Search first; one button to make a snippet, one menu
                    // for the rarer library actions.
                    div { class: "library-bar",
                        div { class: "search-container",
                            input {
                                r#type: "text",
                                id: "tagSearchInput",
                                // The browser's list of past searches took the
                                // first Escape; without it Escape clears the box.
                                autocomplete: "off",
                                aria_label: "Search snippets by tag",
                                placeholder: "Search (Ctrl+F)",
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
                        button {
                            class: "action-button library-btn",
                            id: "newSnippetBtn",
                            title: "New snippet (Ctrl+N)",
                            aria_label: "New snippet",
                            onclick: move |e| {
                                e.stop_propagation();
                                ui.modal.set(ui::Modal::new_snippet(""));
                            },
                            Icon { name: "plus" }
                        }
                        div { class: "library-more",
                            button {
                                class: "action-button library-btn",
                                id: "libraryMoreBtn",
                                title: "New folder, sort, open or close all folders",
                                aria_label: "Library actions",
                                aria_haspopup: "menu",
                                aria_expanded: "{more_open}",
                                onclick: move |e| {
                                    e.stop_propagation();
                                    ui.menu.set(None);
                                    ui.sort_menu_open.set(!more_open);
                                },
                                Icon { name: "more-horizontal" }
                            }
                            if more_open {
                                div { class: "library-menu", role: "menu",
                                    button { role: "menuitem", id: "newFolderBtn",
                                        onclick: move |_| ui.modal.set(ui::Modal::NewFolder),
                                        Icon { name: "folder-plus" }
                                        "New folder"
                                    }
                                    button { role: "menuitem", id: "sortBtn",
                                        onclick: move |_| {
                                            ui.sort_field.set("name".to_string());
                                            ui.sort_ascending.set(!ascending);
                                        },
                                        Icon { name: "list" }
                                        if ascending { "Sort Z to A" } else { "Sort A to Z" }
                                    }
                                    button { role: "menuitem", id: "collapseAllBtn",
                                        onclick: move |_| ui.toggle_all(),
                                        Icon { name: toggle_icon }
                                        "{toggle_title}"
                                    }
                                }
                            }
                        }
                        if trashable {
                            TrashTool {}
                        }
                    }
                    sidebar::TagChips {}
                }
                sidebar::InlineFolderCreation {}
                sidebar::FoldersContainer {}
                // Under the list, not over it: at the top it pushed every row
                // down the moment a drag began, out from under the pointer.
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
                        }, title: "Drop here to move to the top level, out of any folder", style: "display: flex;",
                        div { class: "root-drop-content",
                            Icon { name: "folder" }
                            span { "Drop here to take out of its folder" }
                        }
                    }
                }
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
