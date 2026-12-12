//! The Comic view's Edit tab: select part of a take and change it.
//! This first step holds the selection tools; the canvas work is in
//! `assets/comic_edit.js`, as the lettering layer's is in its own script.

use crate::icons::Icon;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

const START_EDIT: &str = concat!(
    include_str!("../assets/comic_edit.js"),
    r#"
const plan = await dioxus.recv();
const layer = document.getElementById("comicEditLayer");
if (layer) startComicEdit(layer, plan);
"#
);

/// A panel of the layout, in layout units; the script scales it to the picture.
#[derive(Clone, PartialEq, Serialize)]
pub struct EditPanel {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// What the canvas needs to know besides the picture.
#[derive(Clone, PartialEq, Serialize)]
pub struct EditPlan {
    pub width: f64,
    pub height: f64,
    pub panels: Vec<EditPanel>,
}

/// What the canvas tells the app after each change to the selection.
#[derive(Clone, Default, PartialEq, Deserialize)]
pub struct Selection {
    pub pixels: u64,
    pub box_: Option<[u32; 4]>,
    pub undo: usize,
    pub redo: usize,
}

#[derive(Deserialize)]
struct Report {
    pixels: u64,
    #[serde(rename = "box")]
    bounds: Option<[u32; 4]>,
    #[serde(default)]
    undo: usize,
    #[serde(default)]
    redo: usize,
}

/// Every selection tool, grouped as in the tool box: (group, tool, icon, name, how).
const TOOLS: &[(&str, &[(&str, &str, &str, &str)])] = &[
    ("Shape", &[
        ("rect", "square", "Rectangle", "Drag. Hold Shift while dragging for a square."),
        ("ellipse", "circle", "Ellipse", "Drag. Hold Shift while dragging for a circle."),
        ("polygon", "triangle", "Polygon", "Click each corner. Click the first point, double-click or press Enter to close; Esc cancels."),
        ("lasso", "edit-3", "Lasso", "Draw round the area; letting go closes it."),
    ]),
    ("By colour", &[
        ("wand", "zap", "Magic wand", "Click a colour: selects the touching area within the threshold."),
        ("similar", "droplet", "Similar colour", "Click a colour: selects it everywhere on the page."),
    ]),
    ("Paint", &[
        ("brush", "edit-2", "Selection brush", "Paint the selection on."),
        ("erase", "delete", "Selection eraser", "Paint the selection off."),
    ]),
    ("Comic", &[
        ("panel", "columns", "Panel", "Click a panel: selects it inside its drawn frame."),
    ]),
];

/// The tool box beside the picture.
#[component]
pub fn EditTools() -> Element {
    rsx! {
        div { class: "comic-edit-tools", role: "toolbar", aria_label: "Selection tools",
            for (group, tools) in TOOLS.iter() {
                span { key: "{group}", class: "comic-edit-group", "{group}" }
                div { class: "comic-edit-grid",
                    for (tool, icon, name, how) in tools.iter() {
                        button {
                            key: "{tool}", r#type: "button", class: "comic-edit-tool",
                            "data-edit-tool": *tool, aria_pressed: "false",
                            title: "{name}: {how}", aria_label: "{name}",
                            Icon { name: icon }
                        }
                    }
                }
            }
        }
    }
}

/// The canvas over the picture: it draws the selection and takes the clicks.
#[component]
pub fn EditCanvas(plan: ReadSignal<EditPlan>, mut selection: Signal<Selection>) -> Element {
    use_effect(move || {
        let start = document::eval(START_EDIT);
        let _ = start.send(&*plan.read());
    });
    rsx! {
        div { id: "comicEditLayer",
            textarea {
                hidden: true,
                oninput: move |event: FormEvent| {
                    if let Ok(report) = serde_json::from_str::<Report>(&event.value()) {
                        selection.set(Selection { pixels: report.pixels, box_: report.bounds, undo: report.undo, redo: report.redo });
                    }
                },
            }
        }
    }
}

/// The row above the picture: the selection mode, the active tool's settings,
/// selection undo and the Select menu.
#[component]
pub fn EditOptions(selection: ReadSignal<Selection>) -> Element {
    let modes = [
        ("replace", "Replace", "A new selection replaces the old one"),
        ("add", "Add", "Add to the selection (or hold Shift)"),
        ("subtract", "Subtract", "Take away from the selection (or hold Alt)"),
        ("intersect", "Intersect", "Keep only where both overlap (or hold Shift+Alt)"),
        ("either", "Either", "Keep where one or the other is, not both"),
    ];
    let menu: &[(&str, &str, &str)] = &[
        ("all", "Select all", "Ctrl+A"),
        ("none", "Deselect", "Ctrl+Shift+A"),
        ("reselect", "Reselect", "Ctrl+Shift+D"),
        ("invert", "Invert", "Ctrl+I"),
        ("grow", "Grow", "by Amount"),
        ("shrink", "Shrink", "by Amount"),
        ("border", "Border", "Amount wide"),
        ("feather", "Feather", "by Amount"),
        ("smooth", "Smooth", ""),
        ("overlay", "Show as mask", "Ctrl+H"),
    ];
    let s = selection();
    let readout = match s.box_ {
        Some([x0, y0, x1, y1]) => format!("{} × {} px selected", x1 - x0, y1 - y0),
        None => "Nothing selected".to_string(),
    };
    rsx! {
        div { class: "comic-edit-options",
            div { class: "comic-edit-modes", role: "group", aria_label: "Selection mode",
                for (mode, name, how) in modes {
                    button { key: "{mode}", r#type: "button", class: "control-btn", "data-edit-mode": mode,
                        aria_pressed: if mode == "replace" { "true" } else { "false" }, title: how, "{name}" }
                }
            }
            label { title: "Soft edge given to each new shape, in pixels", "Feather"
                input { id: "editFeather", class: "comic-input", r#type: "number", min: "0", max: "200", value: "0" }
            }
            label { title: "How far a colour may be from the clicked one (0-255), for the colour tools", "Threshold"
                input { id: "editThreshold", class: "comic-input", r#type: "number", min: "0", max: "255", value: "40" }
            }
            label { title: "Selection brush size, in pixels", "Brush"
                input { id: "editBrush", class: "comic-input", r#type: "number", min: "2", max: "600", value: "40" }
            }
            label { class: "comic-edit-check", title: "Smooth (anti-aliased) edges on shapes",
                input { id: "editSmooth", r#type: "checkbox", checked: true }
                "Smooth edges"
            }
            span { class: "comic-edit-spacer" }
            button { r#type: "button", class: "control-btn comic-icon-btn", "data-edit-cmd": "undo",
                title: "Undo the last selection change", aria_label: "Undo selection", disabled: s.undo == 0,
                Icon { name: "rotate-ccw" } }
            button { r#type: "button", class: "control-btn comic-icon-btn", "data-edit-cmd": "redo",
                title: "Redo the selection change", aria_label: "Redo selection", disabled: s.redo == 0,
                Icon { name: "rotate-cw" } }
            details { class: "comic-edit-menu",
                summary { class: "control-btn", "Select" }
                div { class: "comic-edit-menu-list", role: "menu",
                    label { class: "comic-edit-amount", "Amount (px)"
                        input { id: "editAmount", class: "comic-input", r#type: "number", min: "1", max: "400", value: "10" }
                    }
                    for (cmd, name, key) in menu.iter() {
                        button { key: "{cmd}", r#type: "button", role: "menuitem", "data-edit-cmd": *cmd,
                            span { "{name}" } span { class: "comic-edit-key", "{key}" } }
                    }
                }
            }
            p { class: "comic-readout", role: "status", "{readout}" }
        }
    }
}
