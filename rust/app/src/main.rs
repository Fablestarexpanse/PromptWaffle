//! PromptWaffle, Rust edition. M0: opens the user's data folder (the same one
//! the Electron app uses), seeds bundled defaults on first run, and shows the
//! sidebar tree read-only. See docs/RUST_PORT_PLAN.md.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod icons;
mod sidebar;

use base64::Engine;
use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
use dioxus::prelude::*;
use icons::Icon;
use pw_core::paths::{data_dir, seed_data_dir, user_data_dir};
use pw_core::state::{load_startup_state, StartupState};
use pw_core::tree::{build_tree, Entry};
use std::path::{Path, PathBuf};

const STYLE: &str = include_str!("../../../src/style.css");
const LOGO_SVG: &[u8] = include_bytes!("../../../src/assets/logo.svg");

/// Loaded once at startup, shared with every component.
#[derive(Clone)]
pub struct AppData {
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
    let mut errors = Vec::new();
    let tree = build_tree(&data.join("snippets"), &mut errors);
    for e in &errors {
        eprintln!("[pw] skipped {e}");
    }
    eprintln!("[pw] data folder {}", data.display());
    let app = AppData {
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
                .with_custom_head(format!("<style>{STYLE}</style>")),
        )
        .with_context(app)
        .launch(App);
}

#[component]
fn App() -> Element {
    let logo = format!(
        "data:image/svg+xml;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(LOGO_SVG)
    );
    rsx! {
        div { class: "app-layout", id: "mainApp",
            aside { class: "sidebar",
                div { class: "sidebar-top",
                    div { class: "sidebar-logo",
                        img { src: "{logo}", alt: "PromptWaffle Logo" }
                        p { class: "tagline", "Break it. Remix it. Generate better." }
                        p { class: "version", "v" span { id: "currentVersion", "{env!(\"CARGO_PKG_VERSION\")}" } }
                    }
                    div { class: "sidebar-header",
                        div { class: "header-tools-row",
                            HeaderTool { id: "newFolderBtn", title: "Create new folder", icon: "folder-plus", label: "Folder" }
                            HeaderTool { id: "newSnippetBtn", title: "Create new snippet", icon: "file-plus", label: "Snippet" }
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
                sidebar::FoldersContainer {}
            }
            main { class: "main-content",
                div { id: "currentBoardInfo", class: "current-board-info" }
            }
        }
    }
}

/// A sidebar header button. Inert in M0; wired up in M1.
#[component]
fn HeaderTool(
    id: &'static str,
    title: &'static str,
    icon: &'static str,
    label: &'static str,
) -> Element {
    rsx! {
        div { class: "header-tool",
            button { class: "action-button", id, title, Icon { name: icon } }
            span { class: "header-tool-label", "{label}" }
        }
    }
}
