//! PromptWaffle, Rust edition. Opens the user's data folder (the same one the
//! Electron app uses), seeds bundled defaults on first run, and shows the
//! sidebar. M1: snippets and folders can be created, edited and deleted.
//! See docs/RUST_PORT_PLAN.md.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod dialogs;
mod icons;
mod menus;
mod sidebar;
mod ui;

use base64::Engine;
use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
use dioxus::prelude::*;
use icons::Icon;
use pw_core::paths::{data_dir, seed_data_dir, user_data_dir};
use pw_core::state::{load_startup_state, StartupState};
use pw_core::store::Store;
use pw_core::tree::{build_tree, Entry};
use std::path::{Path, PathBuf};

const STYLE: &str = include_str!("../../../src/style.css");
const NOTYF_CSS: &str = include_str!("../assets/notyf.min.css");
const LOGO_SVG: &[u8] = include_bytes!("../../../src/assets/logo.svg");

/// Loaded once at startup; `App` turns it into the `Ui` signals.
#[derive(Clone)]
pub struct AppData {
    pub data: PathBuf,
    pub tree: Vec<Entry>,
    pub startup: StartupState,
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
    let mut errors = Vec::new();
    let tree = build_tree(&data.join("snippets"), &mut errors);
    for e in &errors {
        eprintln!("[pw] skipped {e}");
    }
    eprintln!("[pw] data folder {}", data.display());
    let app = AppData {
        data: data.clone(),
        tree,
        startup: load_startup_state(&data),
    };

    let window = WindowBuilder::new()
        .with_title("PromptWaffle")
        .with_inner_size(LogicalSize::new(1400.0, 900.0));
    dioxus::LaunchBuilder::desktop()
        .with_cfg(
            Config::new()
                .with_window(window)
                .with_menu(None)
                .with_custom_head(format!("<style>{STYLE}</style><style>{NOTYF_CSS}</style>")),
        )
        .with_context(app)
        .launch(App);
}

#[component]
fn App() -> Element {
    let app = use_context::<AppData>();
    let mut ui = use_context_provider(|| ui::Ui::new(app.data, app.tree, &app.startup));
    let logo = format!(
        "data:image/svg+xml;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(LOGO_SVG)
    );
    rsx! {
        div { class: "app-layout", id: "mainApp", onclick: move |_| ui.menu.set(None),
            aside { class: "sidebar",
                div { class: "sidebar-top",
                    div { class: "sidebar-logo",
                        img { src: "{logo}", alt: "PromptWaffle Logo" }
                        p { class: "tagline", "Break it. Remix it. Generate better." }
                        p { class: "version", "v" span { id: "currentVersion", "{env!(\"CARGO_PKG_VERSION\")}" } }
                    }
                    div { class: "sidebar-header",
                        div { class: "header-tools-row",
                            HeaderTool { id: "newFolderBtn", title: "Create new folder", icon: "folder-plus", label: "Folder",
                                onclick: move |_| ui.modal.set(ui::Modal::NewFolder) }
                            HeaderTool { id: "newSnippetBtn", title: "Create new snippet", icon: "file-plus", label: "Snippet",
                                onclick: move |_| ui.modal.set(ui::Modal::NewSnippet { folder: String::new() }) }
                            HeaderTool { id: "promptKitBtn", title: "Wildcard Studio - Build prompts with wildcards", icon: "smile", label: "Wildcard Studio" }
                            HeaderTool { id: "sortBtn", title: "Sort", icon: "menu", label: "Sort" }
                            HeaderTool { id: "collapseAllBtn", title: "Expand all folders", icon: "chevrons-down", label: "Toggle" }
                            div { class: "vr" }
                            HeaderTool { id: "deleteDropZone", title: "Drag snippets here to delete", icon: "trash-2", label: "Trash" }
                        }
                    }
                    div { class: "search-container",
                        input { r#type: "text", id: "tagSearchInput", placeholder: "Search by tags..." }
                        button { id: "clearSearchBtn", class: "search-clear-btn", title: "Clear search", style: "display: none;", Icon { name: "x" } }
                    }
                }
                div { id: "rootDropZone", class: "root-drop-zone", title: "Drop here to move to root level", style: "display: flex;",
                    div { class: "root-drop-content",
                        Icon { name: "folder" }
                        span { "Drop here to move to root" }
                    }
                }
                sidebar::InlineFolderCreation {}
                sidebar::FoldersContainer {}
            }
            main { class: "main-content",
                div { id: "currentBoardInfo", class: "current-board-info" }
            }
        }
        dialogs::Dialogs {}
        menus::Menus {}
        dialogs::Toasts {}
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
            button { class: "action-button", id, title,
                onclick: move |e: MouseEvent| {
                    if let Some(h) = &onclick {
                        e.stop_propagation();
                        h.call(e);
                    }
                },
                Icon { name: icon }
            }
            span { class: "header-tool-label", "{label}" }
        }
    }
}
