//! Board reference images: the strip under the board, upload, remove, the
//! image-limit warning, and the sidebar's image indicator and hover
//! preview (src/bootstrap/images/reference-images.js, utils/ui.js,
//! components/Sidebar/Board.js). Markup and inline styles as Electron's.
//!
//! Electron never shows these images: `load-image` returns a Buffer, the
//! renderer only accepts an Array, and its `file:///<relative path>`
//! fallback fails, so every thumbnail reads "Missing Image"; its sidebar
//! preview only knows the old `imagePath`/`thumbnail` fields. Here they
//! show.

use crate::icons::Icon;
use crate::ui::Ui;
use base64::Engine;
use dioxus::prelude::*;
use pw_core::images::{self as img, MAX_IMAGES};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

/// Image files are never rewritten in place (each has its own id), so a
/// data URL read once stays good.
static CACHE: LazyLock<Mutex<HashMap<PathBuf, String>>> = LazyLock::new(Default::default);

/// The image as a data: URL, or None if it cannot be read.
pub fn data_url(ui: Ui, image: &Map<String, Value>) -> Option<String> {
    let path = image.get("path").and_then(|p| p.as_str())?;
    let file = img::image_file(&ui.data.peek(), path)?;
    if let Some(url) = CACHE.lock().ok()?.get(&file) {
        return Some(url.clone());
    }
    let name = image.get("filename").and_then(|f| f.as_str()).unwrap_or("");
    let url = file_data_url(&file, name)?;
    CACHE.lock().ok()?.insert(file, url.clone());
    Some(url)
}

/// A character's picture (`imagePathN`, relative to the data folder) as a
/// data: URL. The file can be replaced under the same name, so the cache
/// also goes by its modified time.
pub fn portrait_url(data: &std::path::Path, rel: &str) -> Option<String> {
    static PORTRAITS: LazyLock<Mutex<HashMap<PathBuf, (std::time::SystemTime, String)>>> =
        LazyLock::new(Default::default);
    let file = pw_core::characters::image_file(data, rel).filter(|_| !rel.is_empty())?;
    let modified = std::fs::metadata(&file).and_then(|m| m.modified()).ok()?;
    let mut cache = PORTRAITS.lock().ok()?;
    if let Some((at, url)) = cache.get(&file) {
        if *at == modified {
            return Some(url.clone());
        }
    }
    let url = file_data_url(&file, rel)?;
    cache.insert(file, (modified, url.clone()));
    Some(url)
}

/// A file as a data: URL, typed by `name`'s extension; None if unreadable.
pub fn file_data_url(file: &std::path::Path, name: &str) -> Option<String> {
    let bytes = std::fs::read(file).ok()?;
    Some(format!(
        "data:{};base64,{}",
        img::mime_for(name),
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

/// What the full-size viewer shows.
#[derive(Clone, PartialEq)]
pub struct Viewer {
    pub title: String,
    /// The picture's alt text, and the name under "Image not found".
    pub alt: String,
    pub path: String,
    pub src: Option<String>,
}

impl Viewer {
    /// viewFullImage for a board image.
    fn of(ui: Ui, image: &Map<String, Value>) -> Self {
        let name = text(image, "filename");
        Viewer {
            title: name.clone(),
            alt: name,
            path: text(image, "path"),
            src: data_url(ui, image),
        }
    }
}

fn text(m: &Map<String, Value>, k: &str) -> String {
    m.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string()
}

fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

/// validateAndCleanupImages for the active board; returns the images left.
fn clean_up(mut ui: Ui) -> usize {
    let active = ui.active_board_id.peek().clone();
    let data = ui.data.peek().clone();
    let removed = img::drop_missing(&mut ui.boards.write(), &data, &active);
    if removed > 0 {
        crate::board::save(ui);
        ui.toast(
            "info",
            format!(
                "Removed {removed} missing image{}",
                if removed == 1 { "" } else { "s" }
            ),
        );
    }
    img::images(&ui.boards.peek(), &active).len()
}

/// #referenceImagesContainer (renderBoardImages): up to six thumbnails.
#[component]
pub fn ReferenceImages() -> Element {
    let ui = use_context::<Ui>();
    // On startup and on every board switch, as renderBoardImages runs.
    use_effect(move || {
        let _ = ui.active_board_id.read();
        clean_up(ui);
    });
    let images: Vec<_> = img::images(&ui.boards.read(), &ui.active_board_id.read())
        .into_iter()
        .take(MAX_IMAGES)
        .collect();
    rsx! {
        div { id: "referenceImagesContainer", class: "reference-images-container",
            if !images.is_empty() {
                div { class: "reference-images-grid",
                    for image in images {
                        Thumb { key: "{text(&image, \"id\")}", image }
                    }
                }
            }
        }
    }
}

#[component]
fn Thumb(image: Map<String, Value>) -> Element {
    let ui = use_context::<Ui>();
    let (id, name) = (text(&image, "id"), text(&image, "filename"));
    let src = data_url(ui, &image);
    rsx! {
        div {
            class: "reference-image-thumb",
            title: "{name}",
            style: "width: 120px; height: 120px; min-width: 120px; min-height: 120px; max-width: 120px; max-height: 120px; overflow: hidden; border-radius: 8px;",
            if let Some(src) = src {
                img {
                    style: "width: 100%; height: 100%; object-fit: cover; display: block;",
                    src,
                    alt: "{name}",
                }
                div { class: "controls-overlay",
                    button {
                        title: "Expand image",
                        onclick: {
                            let image = image.clone();
                            move |e: MouseEvent| {
                                e.stop_propagation();
                                let mut ui = ui;
                                ui.viewer.set(Some(Viewer::of(ui, &image)));
                            }
                        },
                        Icon { name: "maximize-2" }
                    }
                    button {
                        title: "Remove image",
                        class: "remove-btn",
                        onclick: move |e: MouseEvent| {
                            e.stop_propagation();
                            remove(ui, &id);
                        },
                        Icon { name: "trash-2" }
                    }
                }
            } else {
                // img.onerror: the thumbnail becomes this. A picture on a
                // drive that is not plugged in stays listed; Remove takes it
                // off the board (its file is never deleted from there).
                div {
                    style: "width: 100%; height: 100%; display: flex; align-items: center; justify-content: center; color: rgb(136, 136, 136); font-size: 12px; background: rgb(238, 238, 238);",
                    "Missing image"
                }
                div { class: "controls-overlay",
                    button {
                        title: "Remove image",
                        class: "remove-btn",
                        onclick: {
                            let id = id.clone();
                            move |e: MouseEvent| {
                                e.stop_propagation();
                                remove(ui, &id);
                            }
                        },
                        Icon { name: "trash-2" }
                    }
                }
            }
        }
    }
}

/// removeReferenceImage. Electron toasts "Removed image: …" twice (the
/// button and the function both do); once here.
fn remove(mut ui: Ui, image_id: &str) {
    let active = ui.active_board_id.peek().clone();
    let data = ui.data.peek().clone();
    let removed = img::remove_image(&mut ui.boards.write(), &data, &active, image_id);
    if let Some(image) = removed {
        crate::board::save(ui);
        ui.toast(
            "success",
            format!("Removed image: {}", text(&image, "filename")),
        );
    }
}

/// handleReferenceImageUpload.
pub fn upload(ui: Ui) {
    // The board's right-click menu calls this and then unmounts, which
    // would drop a task spawned in its scope.
    dioxus::core::spawn_forever(async move {
        let Some(files) = pick_images().await else {
            return;
        };
        add_files(ui, files);
    });
}

/// Add these image files to the open board as reference images (the
/// board's limit and a missing board are refused with a message).
pub fn add_files(ui: Ui, files: Vec<std::path::PathBuf>) {
    {
        if files.is_empty() {
            return;
        }
        let mut ui = ui;
        let active = ui.active_board_id.peek().clone();
        if ui.boards.peek().get(&active).is_none() {
            ui.toast("error", "Please select a board first");
            return;
        }
        let have = clean_up(ui);
        if have >= MAX_IMAGES {
            ui.warning.set(Some(format!(
                "This board already has the maximum of {MAX_IMAGES} images. Please remove one before adding more."
            )));
            return;
        }
        if have + files.len() > MAX_IMAGES {
            let left = MAX_IMAGES - have;
            ui.warning.set(Some(format!(
                "You can only add {left} more image{} to this board (max {MAX_IMAGES} total). Please select fewer images or remove some existing ones first.",
                if left == 1 { "" } else { "s" }
            )));
            return;
        }
        let data = ui.data.peek().clone();
        for source in files {
            let name = source
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            ui.toast("info", format!("Processing image: {name}…"));
            ui.toast("info", format!("Saving image: {name}…"));
            let ms = pw_core::store::now_ms();
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.subsec_nanos());
            let id = format!(
                "img-{ms}-{}",
                crate::board::base36(nanos as u64 ^ ms as u64)
            );
            let added = img::add_image(&mut ui.boards.write(), &data, &active, &source, &id, ms);
            match added {
                Ok(_) => ui.toast("success", format!("Added reference image: {name}")),
                Err(e) => ui.toast("error", format!("Error adding image: {e}")),
            }
        }
        crate::board::save(ui);
    }
}

/// The image file dialog's answer (None: cancelled). With
/// `PW_TEST_DIALOG_FILE` set, its lines are the answer (empty: cancelled),
/// as for the backup dialogs.
async fn pick_images() -> Option<Vec<std::path::PathBuf>> {
    if let Some(answer) = std::env::var_os("PW_TEST_DIALOG_FILE") {
        let text = std::fs::read_to_string(answer).unwrap_or_default();
        let files: Vec<_> = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(std::path::PathBuf::from)
            .collect();
        return (!files.is_empty()).then_some(files);
    }
    let files = rfd::AsyncFileDialog::new()
        .add_filter("Images", &img::EXTENSIONS)
        .pick_files()
        .await?;
    Some(files.into_iter().map(|f| f.path().to_path_buf()).collect())
}

/// showCenteredWarning ("Image Limit Reached"): OK, a click outside the
/// box, or Escape closes it.
#[component]
pub fn CenteredWarning() -> Element {
    let mut ui = use_context::<Ui>();
    let Some(message) = ui.warning.read().clone() else {
        return rsx! {};
    };
    rsx! {
        div {
            id: "centeredWarning",
            tabindex: "-1",
            style: "position: fixed; inset: 0px; background: rgba(0, 0, 0, 0.5); display: flex; align-items: center; justify-content: center; z-index: 999999; opacity: 1; transition: opacity 0.3s;",
            onmounted: move |e| async move {
                let _ = e.set_focus(true).await;
            },
            onclick: move |_| ui.warning.set(None),
            onkeydown: move |e| {
                if e.key() == Key::Escape {
                    ui.warning.set(None);
                }
            },
            div {
                style: "background: rgb(255, 255, 255); border: 2px solid rgb(243, 156, 18); border-radius: 8px; padding: 20px 30px; max-width: 500px; min-width: 300px; box-shadow: rgba(0, 0, 0, 0.3) 0px 4px 20px; text-align: center; transform: scale(1); transition: transform 0.3s;",
                onclick: move |e: MouseEvent| e.stop_propagation(),
                div { style: "color: rgb(230, 126, 34); font-size: 24px; margin-bottom: 15px;", "⚠️" }
                h3 { style: "color: rgb(44, 62, 80); margin: 0px 0px 15px; font-size: 18px;", "Image limit reached" }
                p { style: "color: rgb(85, 85, 85); margin: 0px 0px 20px; line-height: 1.4;", "{message}" }
                button {
                    id: "warningOkBtn",
                    style: "background: rgb(243, 156, 18); color: white; border: none; padding: 10px 25px; border-radius: 5px; font-size: 14px; cursor: pointer; transition: background 0.2s;",
                    onclick: move |_| ui.warning.set(None),
                    "OK"
                }
            }
        }
    }
}

/// Sidebar `.board-image-indicator` for a board with images.
#[component]
pub fn BoardImageIndicator(count: usize) -> Element {
    rsx! {
        div { class: "board-image-indicator", title: "{plural(count, \"image\")}",
            svg {
                fill: "none",
                stroke: "currentColor",
                view_box: "0 0 24 24",
                xmlns: "http://www.w3.org/2000/svg",
                path {
                    stroke_linecap: "round",
                    stroke_linejoin: "round",
                    stroke_width: "2",
                    d: "M4 16l4.586-4.586a2 2 0 012.828 0L16 16m-2-2l1.586-1.586a2 2 0 012.828 0L20 14m-6-6h.01M6 20h12a2 2 0 002-2V6a2 2 0 00-2-2H6a2 2 0 00-2 2v12a2 2 0 002 2z",
                }
            }
        }
    }
}

/// What the hover preview shows: the images and where (client px).
#[derive(Clone, PartialEq, Debug)]
pub struct Preview {
    pub images: Vec<Map<String, Value>>,
    pub left: f64,
    pub top: f64,
}

/// #imagePreviewTooltip (showImagePreview), right of the board item.
#[component]
pub fn ImagePreview() -> Element {
    let mut ui = use_context::<Ui>();
    let Some(p) = ui.image_preview.read().clone() else {
        return rsx! {};
    };
    let n = p.images.len();
    rsx! {
        div {
            class: "image-preview-tooltip",
            id: "imagePreviewTooltip",
            style: "left: {p.left}px; top: {p.top}px;",
            div { class: "preview-images horizontal-preview",
                for image in p.images {
                    div { class: "preview-image-wrapper",
                        img {
                            class: "preview-thumbnail",
                            alt: "{text(&image, \"filename\")}",
                            title: "{text(&image, \"filename\")} - Click to view full size",
                            style: "cursor: pointer;",
                            src: data_url(ui, &image).unwrap_or_else(|| NOT_FOUND.to_string()),
                            onclick: {
                                let image = image.clone();
                                move |e: MouseEvent| {
                                    e.stop_propagation();
                                    ui.image_preview.set(None);
                                    ui.viewer.set(Some(Viewer::of(ui, &image)));
                                }
                            },
                        }
                    }
                }
            }
            div { class: "preview-image-info horizontal-info",
                div { class: "preview-count-info", "{plural(n, \"image\")}" }
            }
        }
    }
}

/// viewFullImage: the picture over the whole window; closes on its X or a
/// click outside the box. Electron's always shows "Image not found" (the
/// same Buffer/Array mismatch as the thumbnails) and puts the file name in
/// as HTML; here the picture shows and the name is text.
#[component]
pub fn ImageViewer() -> Element {
    let mut ui = use_context::<Ui>();
    let Some(Viewer {
        title,
        alt,
        path,
        src,
    }) = ui.viewer.read().clone()
    else {
        return rsx! {};
    };
    rsx! {
        div {
            class: "image-viewer-overlay",
            onclick: move |_| ui.viewer.set(None),
            div {
                class: "image-viewer-content",
                onclick: move |e: MouseEvent| e.stop_propagation(),
                div { class: "image-viewer-header",
                    h3 { "{title}" }
                    button {
                        "data-action": "close",
                        title: "Close",
                        onclick: move |_| ui.viewer.set(None),
                        Icon { name: "x" }
                    }
                }
                div { class: "image-viewer-loading",
                    if let Some(src) = src {
                        img {
                            src,
                            alt: "{alt}",
                            style: "max-width: 100%; max-height: 70vh; object-fit: contain;",
                        }
                    } else {
                        div { style: "display: flex; align-items: center; justify-content: center; height: 200px; color: rgb(136, 136, 136); font-size: 16px;",
                            div { style: "text-align: center;",
                                div { style: "margin-bottom: 10px;", "⚠️" }
                                div { "Image not found" }
                                div { style: "font-size: 12px; margin-top: 5px;", "{alt}" }
                            }
                        }
                    }
                }
                div { class: "image-viewer-info", "Path: {path}" }
            }
        }
    }
}

/// showImagePreview's "Image Not Found" placeholder.
const NOT_FOUND: &str = "data:image/svg+xml;base64,PHN2ZyB3aWR0aD0iMjUwIiBoZWlnaHQ9IjI1MCIgeG1sbnM9Imh0dHA6Ly93d3cudzMub3JnLzIwMDAvc3ZnIj48cmVjdCB3aWR0aD0iMjUwIiBoZWlnaHQ9IjI1MCIgZmlsbD0iI2Y4ZjlmYSIgc3Ryb2tlPSIjZGVlMmU2IiBzdHJva2Utd2lkdGg9IjIiLz48dGV4dCB4PSIxMjUiIHk9IjEwNSIgZm9udC1mYW1pbHk9IkFyaWFsIiBmb250LXNpemU9IjE4IiBmaWxsPSIjOTk5IiB0ZXh0LWFuY2hvcj0ibWlkZGxlIj5JbWFnZTwvdGV4dD48dGV4dCB4PSIxMjUiIHk9IjEzMCIgZm9udC1mYW1pbHk9IkFyaWFsIiBmb250LXNpemU9IjE4IiBmaWxsPSIjOTk5IiB0ZXh0LWFuY2hvcj0ibWlkZGxlIj5Ob3QgRm91bmQ8L3RleHQ+PC9zdmc+";

/// Show the preview for a board item (its mounted element) with images.
pub fn show_preview(mut ui: Ui, el: std::rc::Rc<MountedData>, images: Vec<Map<String, Value>>) {
    spawn(async move {
        if let Ok(r) = el.get_client_rect().await {
            ui.image_preview.set(Some(Preview {
                images,
                left: r.max_x() + 10.0,
                top: r.min_y(),
            }));
        }
    });
}
