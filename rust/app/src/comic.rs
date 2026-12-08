//! The Comic view: a page's panels, laid out by hand. Panels move and
//! resize with the mouse and snap to the margin, each other's edges and the
//! gutter; a layout can be saved by name and put on a page again. The
//! geometry and the files are in pw_core::comic.

#![allow(non_snake_case)]

use crate::icons::Icon;
use crate::ui::Ui;
use dioxus::prelude::*;
use pw_core::comic::{self, Layout, Rect};

/// How near, in screen px, an edge is pulled onto a line.
const NEAR: f64 = 7.0;

/// A panel in the mouse's hand.
#[derive(Clone, Copy, PartialEq)]
struct Grab {
    panel: usize,
    /// The edges being dragged (left, top, right, bottom); None moves it.
    edges: Option<[bool; 4]>,
    mouse: (f64, f64),
    start: Rect,
    /// Page px per screen px.
    scale: f64,
}

/// The eight resize handles: class suffix and the edges each one drags.
const HANDLES: [(&str, [bool; 4]); 8] = [
    ("nw", [true, true, false, false]),
    ("n", [false, true, false, false]),
    ("ne", [false, true, true, false]),
    ("e", [false, false, true, false]),
    ("se", [false, false, true, true]),
    ("s", [false, false, false, true]),
    ("sw", [true, false, false, true]),
    ("w", [true, false, false, false]),
];

#[component]
pub fn ComicView() -> Element {
    let mut ui = use_context::<Ui>();
    let showing = *ui.comic_view.read();
    let mut page = use_signal(|| comic::load_page(&ui.data.peek()));
    let mut layouts = use_signal(|| comic::layouts(&ui.data.peek()));
    let mut selected = use_signal(|| None::<usize>);
    let mut grab = use_signal(|| None::<Grab>);
    let mut name = use_signal(|| page.peek().layout.name.clone());
    let mut sheet: Signal<Option<std::rc::Rc<MountedData>>> = use_signal(|| None);

    if !showing {
        return rsx! {};
    }

    let mut save_page = move || {
        let result = comic::save_page(&ui.data.peek(), &page.peek());
        if let Err(e) = result {
            ui.toast("error", format!("The page could not be saved: {e}"));
        }
    };
    // A change to the panels: `f` gets the layout and says whether it changed.
    let mut change = move |f: &dyn Fn(&mut Layout) -> bool| {
        let changed = f(&mut page.write().layout);
        if changed {
            save_page();
        }
        changed
    };
    let mut start = move |e: MouseEvent, panel: usize, edges: Option<[bool; 4]>| {
        e.stop_propagation();
        selected.set(Some(panel));
        let at = e.client_coordinates();
        let rect = page.peek().layout.panels[panel];
        // Held at once, so letting go always ends it; it moves nothing until
        // the sheet's size on screen is known (scale 0 till then).
        let held = Grab { panel, edges, mouse: (at.x, at.y), start: rect, scale: 0.0 };
        grab.set(Some(held));
        let Some(el) = sheet.peek().clone() else { return };
        spawn(async move {
            if let Ok(r) = el.get_client_rect().await {
                if r.width() > 0.0 && *grab.peek() == Some(held) {
                    let scale = page.peek().layout.width / r.width();
                    grab.set(Some(Grab { scale, ..held }));
                }
            }
        });
    };

    let layout = page.read().layout.clone();
    let order = layout.reading_order();
    let number = |i: usize| order.iter().position(|&o| o == i).map_or(0, |n| n + 1);
    let sel = selected().filter(|&i| i < layout.panels.len());
    let listed = layouts.read().iter().find(|l| l.name == layout.name).cloned();
    let edited = listed.as_ref().is_some_and(|l| l.panels != layout.panels);
    let typed = name.read().trim().to_string();
    let can_delete = comic::is_saved(&ui.data.peek(), &typed);
    let readout = match sel {
        Some(i) => {
            let p = layout.panels[i];
            format!("Panel {}: {} × {} at {}, {}", number(i), p.w, p.h, p.x, p.y)
        }
        None => format!("{} panels on a {} × {} page", layout.panels.len(), layout.width, layout.height),
    };

    rsx! {
        div {
            class: if grab().is_some() { "comic-pane dragging" } else { "comic-pane" },
            onmousemove: move |e: MouseEvent| {
                let Some(g) = grab().filter(|g| g.scale > 0.0) else { return };
                let at = e.client_coordinates();
                let (dx, dy) = ((at.x - g.mouse.0) * g.scale, (at.y - g.mouse.1) * g.scale);
                // Alt: no snapping.
                let near = if e.modifiers().alt() { 0.0 } else { NEAR * g.scale };
                let mut p = page.write();
                if g.panel >= p.layout.panels.len() {
                    return;
                }
                let rect = match g.edges {
                    None => p.layout.moved(g.panel, g.start.x + dx, g.start.y + dy, near),
                    Some(edges) => p.layout.resized(g.panel, g.start, edges, dx, dy, near),
                };
                p.layout.panels[g.panel] = rect;
            },
            onmouseup: move |_| {
                if grab.take().is_some() {
                    save_page();
                }
            },
            onmouseleave: move |_| {
                if grab.take().is_some() {
                    save_page();
                }
            },
            div { class: "comic-sheet-wrap",
                div {
                    class: "comic-sheet",
                    style: "aspect-ratio: {layout.width} / {layout.height};",
                    onmounted: move |e| sheet.set(Some(e.data())),
                    onmousedown: move |_| selected.set(None),
                    for (i, p) in layout.panels.iter().copied().enumerate() {
                        div {
                            key: "{i}",
                            class: if sel == Some(i) { "comic-panel selected" } else { "comic-panel" },
                            style: "left: {p.x / layout.width * 100.0}%; top: {p.y / layout.height * 100.0}%; width: {p.w / layout.width * 100.0}%; height: {p.h / layout.height * 100.0}%;",
                            onmousedown: move |e| start(e, i, None),
                            span { class: "comic-panel-number", "{number(i)}" }
                            if sel == Some(i) {
                                for (dir, edges) in HANDLES {
                                    span {
                                        key: "{dir}",
                                        class: "comic-handle {dir}",
                                        onmousedown: move |e| start(e, i, Some(edges)),
                                    }
                                }
                            }
                        }
                    }
                }
            }
            div { class: "comic-side",
                section { class: "comic-card",
                    h3 { "Layout" }
                    div { class: "comic-row",
                        select {
                            id: "comicLayoutSelect",
                            class: "comic-select",
                            aria_label: "Layout",
                            onchange: move |e: FormEvent| {
                                let chosen = layouts.peek().iter().find(|l| l.name == e.value()).cloned();
                                if let Some(l) = chosen {
                                    name.set(l.name.clone());
                                    selected.set(None);
                                    change(&|layout| {
                                        *layout = l.clone();
                                        true
                                    });
                                }
                            },
                            if listed.is_none() {
                                option { value: "", selected: true, "{layout.name} (not saved)" }
                            }
                            for l in layouts.read().iter() {
                                option {
                                    key: "{l.name}",
                                    value: "{l.name}",
                                    selected: l.name == layout.name,
                                    "{l.name}"
                                }
                            }
                        }
                        if edited {
                            span { class: "comic-note", "changed" }
                        }
                    }
                    div { class: "comic-row",
                        input {
                            id: "comicLayoutName",
                            class: "comic-input",
                            r#type: "text",
                            aria_label: "Layout name",
                            placeholder: "Six panels, wide middle",
                            value: "{name}",
                            oninput: move |e: FormEvent| name.set(e.value()),
                        }
                        button {
                            id: "comicSaveLayoutBtn",
                            class: "control-btn",
                            title: "Save these panels as a layout under this name",
                            onclick: move |_| {
                                let mut l = page.peek().layout.clone();
                                l.name = name.peek().trim().to_string();
                                let result = comic::save_layout(&ui.data.peek(), &l);
                                match result {
                                    Ok(()) => {
                                        ui.toast("success", format!("Layout saved as {}", l.name));
                                        layouts.set(comic::layouts(&ui.data.peek()));
                                        change(&|layout| {
                                            layout.name = l.name.clone();
                                            true
                                        });
                                    }
                                    Err(e) => ui.toast("error", format!("The layout was not saved: {e}")),
                                }
                            },
                            Icon { name: "save" }
                            " "
                            span { "Save layout" }
                        }
                        button {
                            id: "comicDeleteLayoutBtn",
                            class: "control-btn comic-icon-btn",
                            title: "Delete the saved layout with this name",
                            aria_label: "Delete saved layout",
                            disabled: !can_delete,
                            onclick: move |_| {
                                let n = name.peek().trim().to_string();
                                let result = comic::delete_layout(&ui.data.peek(), &n);
                                match result {
                                    Ok(()) => {
                                        ui.toast("success", format!("Layout {n} deleted"));
                                        layouts.set(comic::layouts(&ui.data.peek()));
                                    }
                                    Err(e) => ui.toast("error", format!("The layout was not deleted: {e}")),
                                }
                            },
                            Icon { name: "trash-2" }
                        }
                    }
                }
                section { class: "comic-card",
                    h3 { "Panels" }
                    div { class: "comic-row",
                        button {
                            id: "comicAddPanelBtn",
                            class: "control-btn",
                            title: "Add a panel in the middle of the page",
                            onclick: move |_| {
                                let i = page.write().layout.add();
                                selected.set(Some(i));
                                save_page();
                            },
                            Icon { name: "plus" }
                            " "
                            span { "Add panel" }
                        }
                        button {
                            id: "comicSplitAcrossBtn",
                            class: "control-btn",
                            title: "Split the selected panel into two side by side",
                            disabled: sel.is_none(),
                            onclick: move |_| {
                                if let Some(i) = sel {
                                    if !change(&|l| l.split(i, true)) {
                                        ui.toast("error", "That panel is too narrow to split");
                                    }
                                }
                            },
                            Icon { name: "columns" }
                            " "
                            span { "Split left/right" }
                        }
                        button {
                            id: "comicSplitDownBtn",
                            class: "control-btn",
                            title: "Split the selected panel into two, one over the other",
                            disabled: sel.is_none(),
                            onclick: move |_| {
                                if let Some(i) = sel {
                                    if !change(&|l| l.split(i, false)) {
                                        ui.toast("error", "That panel is too short to split");
                                    }
                                }
                            },
                            Icon { name: "server" }
                            " "
                            span { "Split top/bottom" }
                        }
                        button {
                            id: "comicRemovePanelBtn",
                            class: "control-btn",
                            title: "Remove the selected panel",
                            disabled: sel.is_none(),
                            onclick: move |_| {
                                if let Some(i) = sel {
                                    selected.set(None);
                                    change(&|l| {
                                        l.panels.remove(i);
                                        true
                                    });
                                }
                            },
                            Icon { name: "trash-2" }
                            " "
                            span { "Remove" }
                        }
                    }
                    p { class: "comic-readout", role: "status", "{readout}" }
                    p { class: "comic-hint",
                        "Drag a panel to move it, or its edges and corners to resize. Edges snap to the margin, to other panels and to the gutter; hold Alt to place freely."
                    }
                }
            }
        }
    }
}
