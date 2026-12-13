//! Live preview (src/bootstrap/images/live-preview.js): the Monitor button
//! picks a folder, its newest picture shows as a "LIVE" thumbnail beside
//! the board controls, checked every 3 s; the folder is saved as
//! settings.monitoredFolder and watched again at the next start. A click on
//! the thumbnail opens the floating image viewer window
//! (electron/image-viewer.js, src/image-viewer.html); its Expand button the
//! in-page viewer.
//!
//! Electron's floating window never works: its inline script calls
//! `require('electron')` with node integration off (and the page's CSP
//! blocks inline scripts), so it stays on "Loading image…" and its
//! frameless window has no working buttons. Here it shows the picture and
//! its buttons work.

use crate::icons::Icon;
use crate::images::{file_data_url, Viewer};
use crate::ui::Ui;
use dioxus::desktop::{Config, DesktopContext, LogicalSize, WindowBuilder};
use dioxus::prelude::*;
use pw_core::images::{folder_name, newest_image, LiveImage};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Weak;
use std::sync::LazyLock;
use tokio::sync::watch;

/// What the live thumbnail shows.
#[derive(Clone, PartialEq)]
pub enum Shown {
    /// The newest picture, it as a data: URL (None if unreadable), and
    /// whether it replaced an earlier one (Electron then also titles the
    /// <img>).
    Newest(LiveImage, Option<String>, bool),
    /// The folder has no pictures.
    Empty,
    /// The folder could not be read when monitoring started.
    Error,
}

#[derive(Clone, PartialEq)]
pub struct Live {
    pub folder: String,
    pub shown: Shown,
}

fn scan(folder: &str, before: Option<&Shown>) -> Option<Shown> {
    match newest_image(folder) {
        Ok(Some(img)) => {
            let mut updated = false;
            if let Some(Shown::Newest(old, _, _)) = before {
                if old.key() == img.key() {
                    return None;
                }
                updated = true;
            }
            let src = file_data_url(Path::new(&img.path), &img.name);
            Some(Shown::Newest(img, src, updated))
        }
        Ok(None) => (before != Some(&Shown::Empty)).then_some(Shown::Empty),
        // updateLivePreview only logs a failed check; the first render
        // shows the error thumbnail.
        Err(_) => before.is_none().then_some(Shown::Error),
    }
}

/// startLivePreview.
pub fn start(mut ui: Ui, folder: String) {
    let shown = scan(&folder, None).unwrap_or(Shown::Error);
    ui.boards.write().settings.monitored_folder = Some(folder.clone());
    crate::board::save(ui);
    ui.live.set(Some(Live {
        folder: folder.clone(),
        shown,
    }));
    ui.toast(
        "success",
        format!("Started monitoring folder: {}", folder_name(&folder)),
    );
}

/// The Monitor button: stop if watching, else pick a folder and watch it.
fn toggle(mut ui: Ui) {
    if ui.live.peek().is_some() {
        ui.live.set(None);
        ui.stopped_live.set(true);
        ui.boards.write().settings.monitored_folder = None;
        crate::board::save(ui);
        close_window();
        ui.toast("info", "Stopped monitoring folder");
        return;
    }
    spawn(async move {
        let Some(dir) = rfd::AsyncFileDialog::new().pick_folder().await else {
            return;
        };
        start(ui, dir.path().to_string_lossy().into_owned());
    });
}

/// #setFolderBtn, as startLivePreview / stopLivePreview rewrite it.
#[component]
pub fn FolderButton() -> Element {
    let ui = use_context::<Ui>();
    let live = ui.live.read();
    let (class, title) = match live.as_ref() {
        Some(l) => (
            "control-btn monitoring",
            format!("Monitoring: {}", l.folder),
        ),
        None => ("control-btn", "Watch a folder and show its newest image (e.g. ComfyUI output)".to_string()),
    };
    rsx! {
        button {
            id: "setFolderBtn",
            class,
            title,
            onclick: move |_| toggle(ui),
            Icon { name: "folder" }
            if let Some(l) = live.as_ref() {
                "{folder_name(&l.folder)}"
            } else {
                " "
                span { class: "label-long", "Watch folder" }
                span { class: "label-short", "Watch" }
            }
        }
    }
}

/// The "LIVE" badge, styled property by property in Electron's order (so
/// the style attribute reads the same).
#[component]
fn Badge() -> Element {
    rsx! {
        div {
            position: "absolute",
            top: "4px",
            left: "4px",
            background: "#7289da",
            color: "white",
            padding: "2px 6px",
            border_radius: "4px",
            font_size: "10px",
            font_weight: "bold",
            "LIVE"
        }
    }
}

#[component]
fn Newest() -> Element {
    rsx! {
        div {
            position: "absolute",
            bottom: "0",
            left: "0",
            right: "0",
            background: "rgba(0, 0, 0, 0.8)",
            color: "white",
            padding: "4px 6px",
            font_size: "10px",
            font_weight: "bold",
            text_align: "center",
            border_bottom_left_radius: "6px",
            border_bottom_right_radius: "6px",
            "NEWEST GENERATION"
        }
    }
}

/// The red "LIVE / NO IMAGES" and "LIVE / ERROR" boxes.
#[component]
fn RedBox(class: &'static str, title: &'static str, text: &'static str) -> Element {
    rsx! {
        div {
            class,
            title,
            display: "flex",
            margin: "0 8px 8px 128px",
            vertical_align: "top",
            width: "96px",
            height: "96px",
            background: "#ff4444",
            border_radius: "8px",
            overflow: "hidden",
            position: "relative",
            box_shadow: "0 2px 8px rgba(0,0,0,0.12)",
            border: "2px solid #ff6666",
            border_left: "4px solid #ff6666",
            align_items: "center",
            justify_content: "center",
            color: "white",
            font_size: "12px",
            font_weight: "bold",
            text_align: "center",
            "LIVE"
            br {}
            "{text}"
            // Electron appends the badge, the label, then the same badge
            // again, which moves it last.
            Newest {}
            Badge {}
        }
    }
}

/// #livePreviewContainer: the live thumbnail while a folder is watched.
#[component]
pub fn LivePreview() -> Element {
    let mut ui = use_context::<Ui>();
    // App start: watch the saved folder again if it still exists.
    use_hook(move || {
        let saved = ui.boards.peek().settings.monitored_folder.clone();
        if let Some(folder) = saved {
            if Path::new(&folder).exists() {
                start(ui, folder);
            } else {
                ui.boards.write().settings.monitored_folder = None;
                crate::board::save(ui);
            }
        }
    });
    use_future(move || async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            let Some(live) = ui.live.peek().clone() else {
                continue;
            };
            // Off the window's thread: a big folder, or a big newest
            // picture, would make the window stutter every 3 s.
            let (folder, before) = (live.folder.clone(), live.shown.clone());
            let scanned = tokio::task::spawn_blocking(move || scan(&folder, Some(&before))).await;
            // Stopped, or another folder chosen, while it was read.
            if ui.live.peek().as_ref().map(|now| &now.folder) != Some(&live.folder) {
                continue;
            }
            if let Ok(Some(shown)) = scanned {
                ui.live.set(Some(Live { shown, ..live }));
            }
        }
    });
    let mut hover = use_signal(|| false);
    // None until first hovered: Electron sets transform only on hover.
    let mut hover_btn = use_signal(|| None::<bool>);
    let live = ui.live.read().clone();
    let btn = *hover_btn.read();
    rsx! {
        div { id: "livePreviewContainer", class: "live-preview-container",
            match live.map(|l| l.shown) {
                None => rsx! {},
                Some(Shown::Newest(img, src, updated)) => {
                    let name = img.name.clone();
                    let path = img.path.clone();
                    let src_viewer = src.clone();
                    let img_title = updated.then(|| format!("Live: {name}"));
                    rsx! {
                        div {
                            class: "live-preview-thumb",
                            title: "Live: {name}",
                            display: "inline-block",
                            margin: "0",
                            vertical_align: "top",
                            width: "96px",
                            height: "96px",
                            background: "#23272e",
                            border_radius: "8px",
                            overflow: "hidden",
                            position: "relative",
                            box_shadow: "0 2px 8px rgba(0,0,0,0.12)",
                            border: "2px solid #7289da",
                            border_left: "4px solid #7289da",
                            onmouseenter: move |_| hover.set(true),
                            onmouseleave: move |_| hover.set(false),
                            // Electron ignores clicks inside .controls-overlay,
                            // which covers the whole thumbnail, so its window
                            // never opens; here only the button is excluded.
                            onclick: move |_| open_window(img.clone()),
                            if let Some(src) = src {
                                img {
                                    src,
                                    alt: "Live: {name}",
                                    title: img_title,
                                    style: "width: 100%; height: 100%; object-fit: cover;",
                                }
                            } else {
                                div {
                                    style: "width: 100%; height: 100%; display: flex; align-items: center; justify-content: center; color: rgb(136, 136, 136); font-size: 12px;",
                                    "Live preview error"
                                }
                            }
                            Badge {}
                            Newest {}
                            div {
                                class: "controls-overlay",
                                position: "absolute",
                                top: "4px",
                                right: "4px",
                                display: "flex",
                                flex_direction: "column",
                                gap: "4px",
                                z_index: "10",
                                opacity: if hover() { "1" } else { "0" },
                                transition: "opacity 0.2s ease",
                                button {
                                    title: "View full size",
                                    cursor: "pointer",
                                    background: if btn == Some(true) { "#5865f2" } else { "#40444b" },
                                    border: "none",
                                    border_radius: "4px",
                                    color: "#dcddde",
                                    padding: "4px",
                                    width: "24px",
                                    height: "24px",
                                    display: "flex",
                                    align_items: "center",
                                    justify_content: "center",
                                    transition: "all 0.2s ease",
                                    opacity: if btn == Some(true) { "1" } else { "0.8" },
                                    transform: btn.map(|h| if h { "scale(1.1)" } else { "scale(1)" }),
                                    onmouseenter: move |_| hover_btn.set(Some(true)),
                                    onmouseleave: move |_| hover_btn.set(Some(false)),
                                    onclick: move |e: MouseEvent| {
                                        e.stop_propagation();
                                        ui.viewer.set(Some(Viewer {
                                            title: format!("{name} (Live Preview)"),
                                            alt: name.clone(),
                                            path: path.clone(),
                                            src: src_viewer.clone(),
                                        }));
                                    },
                                    Icon { name: "maximize-2" }
                                }
                            }
                        }
                    }
                }
                Some(Shown::Empty) => rsx! {
                    RedBox {
                        class: "live-preview-thumb-placeholder",
                        title: "No images found in monitored folder",
                        text: "NO IMAGES",
                    }
                },
                Some(Shown::Error) => rsx! {
                    RedBox {
                        class: "live-preview-thumb-error",
                        title: "Error monitoring folder",
                        text: "ERROR",
                    }
                },
            }
        }
    }
}

// The floating image viewer window: one at a time, reused for the next
// picture (createImageViewerWindow focuses the open one).

static PICTURE: LazyLock<watch::Sender<Option<LiveImage>>> =
    LazyLock::new(|| watch::channel(None).0);

thread_local! {
    static WINDOW: RefCell<Option<Weak<dioxus::desktop::DesktopService>>> = const { RefCell::new(None) };
}

fn open_window_handle() -> Option<DesktopContext> {
    WINDOW.with(|w| w.borrow().as_ref().and_then(Weak::upgrade))
}

fn open_window(img: LiveImage) {
    PICTURE.send_replace(Some(img));
    if let Some(win) = open_window_handle() {
        win.set_focus();
        return;
    }
    let style = VIEWER_HTML
        .split_once("<style>")
        .and_then(|(_, rest)| rest.split_once("</style>"))
        .map_or("", |(css, _)| css);
    let window = WindowBuilder::new()
        .with_title("Image Viewer - PromptWaffle")
        .with_window_icon(crate::app_icon())
        .with_inner_size(LogicalSize::new(600.0, 500.0))
        .with_min_inner_size(LogicalSize::new(300.0, 200.0))
        .with_decorations(false)
        .with_resizable(true);
    let cfg = Config::new()
        .with_window(window)
        .with_menu(None)
        .with_custom_head(format!("<style>{style}</style>"));
    let pending = dioxus::desktop::window().new_window(VirtualDom::new(FloatingViewer), cfg);
    spawn(async move {
        let ctx = pending.resolve().await;
        WINDOW.with(|w| *w.borrow_mut() = Some(std::rc::Rc::downgrade(&ctx)));
    });
}

fn close_window() {
    if let Some(win) = open_window_handle() {
        win.close();
    }
}

const VIEWER_HTML: &str = include_str!("../assets/image-viewer.html");

/// src/image-viewer.html's page.
#[component]
fn FloatingViewer() -> Element {
    let mut picture = use_signal(|| PICTURE.borrow().clone());
    use_future(move || async move {
        let mut rx = PICTURE.subscribe();
        while rx.changed().await.is_ok() {
            let next = rx.borrow_and_update().clone();
            picture.set(next);
        }
    });
    // Date#toLocaleString, as the page formats the modified time.
    let modified = use_resource(move || async move {
        let ms = picture.read().as_ref()?.mtime;
        document::eval(&format!("return new Date({ms}).toLocaleString()"))
            .await
            .ok()?
            .as_str()
            .map(String::from)
    });
    let img = picture.read().clone();
    let src = img
        .as_ref()
        .and_then(|i| file_data_url(Path::new(&i.path), &i.name));
    let title = img
        .as_ref()
        .map(|i| i.name.clone())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "Image Viewer".into());
    // Shown once the picture has loaded.
    let info = img.as_ref().filter(|_| src.is_some()).map(|i| {
        let mut parts = vec![format!("Size: {:.2} KB", i.size as f64 / 1024.0)];
        if let Some(Some(m)) = modified.read().as_ref() {
            parts.push(format!("Modified: {m}"));
        }
        parts.push(format!("Path: {}", i.path));
        parts.join(" | ")
    });
    let info_text = info.clone().unwrap_or_default();
    let info_class = if info.is_some() {
        "image-viewer-info visible"
    } else {
        "image-viewer-info"
    };
    let win = dioxus::desktop::use_window();
    // The page's <title>; document::Title does not reach a second window.
    use_hook(|| {
        document::eval("document.title = 'Image Viewer - PromptWaffle'");
    });
    rsx! {
        div {
            class: "image-viewer-header",
            // -webkit-app-region does nothing in this web view; drag by hand.
            onmousedown: {
                let win = win.clone();
                move |_| win.drag()
            },
            h3 { id: "imageTitle", "{title}" }
            div { class: "controls", onmousedown: move |e| e.stop_propagation(),
                button {
                    id: "minimizeBtn",
                    title: "Minimize",
                    onclick: {
                        let win = win.clone();
                        move |_| win.set_minimized(true)
                    },
                    svg { width: "16", height: "16", view_box: "0 0 16 16", fill: "none", stroke: "currentColor", stroke_width: "2",
                        line { x1: "2", y1: "8", x2: "14", y2: "8" }
                    }
                }
                button {
                    id: "maximizeBtn",
                    title: "Maximize",
                    onclick: {
                        let win = win.clone();
                        move |_| win.toggle_maximized()
                    },
                    svg { width: "16", height: "16", view_box: "0 0 16 16", fill: "none", stroke: "currentColor", stroke_width: "2",
                        rect { x: "2", y: "2", width: "12", height: "12" }
                    }
                }
                button {
                    id: "closeBtn",
                    title: "Close",
                    onclick: move |_| win.close(),
                    svg { width: "16", height: "16", view_box: "0 0 16 16", fill: "none", stroke: "currentColor", stroke_width: "2",
                        line { x1: "4", y1: "4", x2: "12", y2: "12" }
                        line { x1: "12", y1: "4", x2: "4", y2: "12" }
                    }
                }
            }
        }
        div { class: "image-viewer-content", id: "imageContainer",
            match (&img, src) {
                (None, _) => rsx! { div { class: "image-viewer-loading", "No image data available" } },
                (Some(_), None) => rsx! { div { class: "image-viewer-loading", "Failed to load image" } },
                (Some(i), Some(src)) => rsx! { img { src, alt: "{i.name}" } },
            }
        }
        div {
            class: info_class,
            id: "imageInfo",
            "{info_text}"
        }
    }
}
