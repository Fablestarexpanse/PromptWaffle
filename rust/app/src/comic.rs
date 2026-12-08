//! The Comic view: pages of panels. The panels are laid out by hand (move,
//! resize, snap, split; layouts saved by name), each has its own text, and
//! the comic's style is written once for every page. The page's prompt is
//! put together from those. The geometry, the prompt and the files are in
//! pw_core::comic.

#![allow(non_snake_case)]

use crate::icons::Icon;
use crate::ui::Ui;
use dioxus::prelude::*;
use pw_core::comic::{self, Lettering, LetteringKind, Output, Page, Rect};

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
    let mut output = use_signal(Output::default);
    let mut shared = use_signal(|| comic::load_comic(&ui.data.peek()));
    let page_names = move || -> Vec<String> { comic::pages(&ui.data.peek()).into_iter().map(|p| p.name).collect() };
    let mut names = use_signal(page_names);
    let mut page_name = use_signal(|| page.peek().name.clone());
    let mut layouts = use_signal(|| comic::layouts(&ui.data.peek()));
    // The library's characters, read again whenever the library changes
    // (the Character Builder reloads the tree when it saves).
    let people = use_memo(move || {
        ui.tree.read();
        pw_core::characters::load(&ui.data.read())
    });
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
    // A change to the page: `f` gets it and says whether it changed.
    let mut change = move |f: &dyn Fn(&mut Page) -> bool| {
        let changed = f(&mut page.write());
        if changed {
            save_page();
        }
        changed
    };
    let mut save_shared = move || {
        let result = comic::save_comic(&ui.data.peek(), &shared.peek());
        if let Err(e) = result {
            ui.toast("error", format!("The comic's settings could not be saved: {e}"));
        }
    };
    // Another page on screen; it is the one that opens next time.
    let mut open = move |p: Page| {
        shared.write().page = p.name.clone();
        save_shared();
        page_name.set(p.name.clone());
        name.set(p.layout.name.clone());
        selected.set(None);
        page.set(p);
        names.set(page_names());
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
    let places = layout.places();
    let panel_texts: Vec<(usize, usize, String, String)> = order
        .iter()
        .enumerate()
        .map(|(n, &i)| (i, n + 1, places[i].clone(), page.read().text(i).to_string()))
        .collect();
    let mode = output();
    let (art_text, art_sfx) = (page.read().art_text, page.read().art_sfx);
    let prompt = page.read().prompt(mode, &shared.read().style, &people.read());
    let can_output = prompt.as_ref().is_ok_and(|text| !text.is_empty());
    let generating = ui.gen.read().busy();
    let words = prompt.as_ref().map_or(0, |text| text.split_whitespace().count());
    let empty = panel_texts.iter().filter(|p| p.3.trim().is_empty()).count();
    let prompt_meta = match (mode, empty) {
        (Output::Moss, _) => format!("{} × {} px", layout.width, layout.height),
        (Output::LetteringEdit, _) | (_, 0) => format!("{words} words"),
        (_, 1) => format!("{words} words · 1 panel has no text"),
        (_, n) => format!("{words} words · {n} panels have no text"),
    };
    // The page's characters: id, name, look, portrait, note; None for the
    // look when the character is no longer in the library.
    let cast: Vec<(String, String, Option<String>, Option<String>, String)> = page
        .read()
        .cast
        .iter()
        .map(|c| match people.read().iter().find(|p| p.id() == c.id) {
            Some(p) => (
                c.id.clone(),
                p.get("name").to_string(),
                Some(comic::look(p)),
                Some(p.get("imagePath1")).filter(|i| !i.is_empty()).and_then(|i| crate::images::portrait_url(&ui.data.peek(), i)),
                c.note.clone(),
            ),
            None => (c.id.clone(), "Deleted character".to_string(), None, None, c.note.clone()),
        })
        .collect();
    let offered: Vec<(String, String)> = people
        .read()
        .iter()
        .filter(|p| page.read().cast.iter().all(|c| c.id != p.id()))
        .map(|p| (p.id().to_string(), p.get("name").to_string()))
        .collect();
    let no_people = people.read().is_empty();
    let relation = page.read().relation.clone();
    let current = page.read().name.clone();
    let unsaved_page = !names.read().contains(&current);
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
              div { class: "comic-col",
                section { class: "comic-card",
                    h3 { "Page" }
                    div { class: "comic-row",
                        select {
                            id: "comicPageSelect",
                            class: "comic-select",
                            aria_label: "Page",
                            onchange: move |e: FormEvent| {
                                let found = comic::pages(&ui.data.peek()).into_iter().find(|p| p.name == e.value());
                                if let Some(p) = found {
                                    open(p);
                                }
                            },
                            if unsaved_page {
                                option { value: "{current}", selected: true, "{current}" }
                            }
                            for n in names.read().iter() {
                                option { key: "{n}", value: "{n}", selected: *n == current, "{n}" }
                            }
                        }
                        button {
                            id: "comicNewPageBtn",
                            class: "control-btn",
                            title: "A new page with this page's layout and characters, and empty panels",
                            onclick: move |_| {
                                // This page is written first, so it is in the list.
                                save_page();
                                let made = comic::new_page(&ui.data.peek(), &page.peek());
                                match made {
                                    Ok(p) => open(p),
                                    Err(e) => ui.toast("error", format!("The page was not made: {e}")),
                                }
                            },
                            Icon { name: "plus" }
                            " "
                            span { "New page" }
                        }
                        button {
                            id: "comicDeletePageBtn",
                            class: "control-btn comic-icon-btn",
                            title: "Delete this page",
                            aria_label: "Delete this page",
                            disabled: unsaved_page,
                            onclick: move |_| {
                                let gone = page.peek().name.clone();
                                let result = comic::delete_page(&ui.data.peek(), &gone);
                                match result {
                                    Ok(()) => {
                                        ui.toast("success", format!("{gone} deleted"));
                                        open(comic::load_page(&ui.data.peek()));
                                    }
                                    Err(e) => ui.toast("error", format!("The page was not deleted: {e}")),
                                }
                            },
                            Icon { name: "trash-2" }
                        }
                    }
                    div { class: "comic-row",
                        input {
                            id: "comicPageName",
                            class: "comic-input",
                            r#type: "text",
                            aria_label: "Page name",
                            placeholder: "Page 1: the kitchen",
                            value: "{page_name}",
                            oninput: move |e: FormEvent| page_name.set(e.value()),
                            // Enter or leaving the field renames the page.
                            onchange: move |_| {
                                let wanted = page_name.peek().trim().to_string();
                                if wanted == page.peek().name {
                                    return;
                                }
                                let result = comic::rename_page(&ui.data.peek(), &mut page.write(), &wanted);
                                match result {
                                    Ok(()) => {
                                        shared.write().page = wanted;
                                        save_shared();
                                        names.set(page_names());
                                    }
                                    Err(e) => {
                                        ui.toast("error", format!("The page was not renamed: {e}"));
                                        page_name.set(page.peek().name.clone());
                                    }
                                }
                            },
                        }
                    }
                }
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
                                    change(&|p| {
                                        p.set_layout(l.clone());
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
                                        change(&|p| {
                                            p.layout.name = l.name.clone();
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
                                let i = page.write().add();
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
                                    if !change(&|p| p.split(i, true)) {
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
                                    if !change(&|p| p.split(i, false)) {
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
                                    change(&|p| {
                                        p.remove(i);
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
                section { class: "comic-card",
                    h3 { "Comic style" }
                    textarea {
                        id: "comicStyle",
                        class: "comic-text",
                        rows: "6",
                        aria_label: "Comic style",
                        placeholder: "Full-color comic page, clean soft lineart, bright even lighting, cream gutters between panels.",
                        value: "{shared.read().style}",
                        oninput: move |e: FormEvent| {
                            shared.write().style = e.value();
                            save_shared();
                        },
                    }
                    p { class: "comic-hint", "The look and anything else that holds for the whole comic. It starts the prompt of every page." }
                }
                section { class: "comic-card",
                    h3 { "Characters on this page" }
                    for (id, who, look, portrait, note) in cast {
                        div { key: "{id}", class: "comic-cast",
                            if let Some(src) = portrait {
                                img { class: "comic-cast-portrait", src: "{src}", alt: "" }
                            } else {
                                span { class: "comic-cast-portrait none", Icon { name: "user" } }
                            }
                            div { class: "comic-cast-body",
                                div { class: "comic-cast-head",
                                    span { class: "comic-cast-name", "{who}" }
                                    button {
                                        class: "action-button",
                                        title: "Take {who} off this page",
                                        aria_label: "Take {who} off this page",
                                        onclick: {
                                            let id = id.clone();
                                            move |_| {
                                                change(&|p| {
                                                    p.cast.retain(|c| c.id != id);
                                                    true
                                                });
                                            }
                                        },
                                        Icon { name: "x" }
                                    }
                                }
                                match look {
                                    Some(l) if l.is_empty() => rsx! { p { class: "comic-cast-look", "No details set in the Character Builder." } },
                                    Some(l) => rsx! { p { class: "comic-cast-look", "{l}" } },
                                    None => rsx! { p { class: "comic-cast-look", "Not in the library any more; left out of the prompt." } },
                                }
                                input {
                                    class: "comic-input",
                                    r#type: "text",
                                    aria_label: "{who} on this page",
                                    placeholder: "On this page: short black skirt, ears forced upright",
                                    value: "{note}",
                                    oninput: {
                                        let id = id.clone();
                                        move |e: FormEvent| {
                                            if let Some(c) = page.write().cast.iter_mut().find(|c| c.id == id) {
                                                c.note = e.value();
                                            }
                                            save_page();
                                        }
                                    },
                                }
                            }
                        }
                    }
                    if no_people {
                        p { class: "comic-hint", "No characters in your library yet. Make them in the Character Builder, then add them here." }
                    } else if !offered.is_empty() {
                        div { class: "comic-row",
                            select {
                                id: "comicAddCharacter",
                                class: "comic-select",
                                aria_label: "Add a character",
                                onchange: move |e: FormEvent| {
                                    let id = e.value();
                                    change(&|p| p.cast_add(&id));
                                },
                                option { value: "", selected: true, "Add a character…" }
                                for (id, who) in offered {
                                    option { key: "{id}", value: "{id}", "{who}" }
                                }
                            }
                        }
                    }
                    input {
                        id: "comicRelation",
                        class: "comic-input wide",
                        r#type: "text",
                        aria_label: "How the characters compare",
                        placeholder: "When they stand, the top of her head reaches his chest.",
                        value: "{relation}",
                        oninput: move |e: FormEvent| {
                            page.write().relation = e.value();
                            save_page();
                        },
                    }
                    p { class: "comic-hint", "Each character's look comes from the Character Builder and goes into the prompt after the style. The line under a name holds for this page only; the last field says how they compare." }
                }
              }
              div { class: "comic-col",
                section { class: "comic-card",
                    h3 { "Panels" }
                    for (i, number, place, text) in panel_texts {
                        div {
                            key: "{i}",
                            class: if sel == Some(i) { "comic-panel-text selected" } else { "comic-panel-text" },
                            label {
                                span { class: "comic-panel-label", "Panel {number}, {place}" }
                                textarea {
                                    class: "comic-text",
                                    rows: "3",
                                    placeholder: "What this panel shows: the shot, who is where, what happens.",
                                    value: "{text}",
                                    onfocus: move |_| selected.set(Some(i)),
                                    oninput: move |e: FormEvent| {
                                        page.write().set_text(i, e.value());
                                        save_page();
                                    },
                                }
                            }
                            ComicLettering {
                                page,
                                panel: i,
                                number,
                                save: move |_| save_page(),
                            }
                        }
                    }
                }
                section { class: "comic-card",
                    div { class: "comic-prompt-head",
                        h3 { "Page prompt" }
                        span { class: "comic-note quiet", "{prompt_meta}" }
                        button {
                            id: "comicCopyBtn",
                            class: "control-btn comic-copy",
                            title: "Copy the selected output",
                            disabled: !can_output,
                            onclick: {
                                let prompt = prompt.clone();
                                move |_| {
                                    if let Ok(text) = &prompt {
                                        crate::board::write_clipboard(text);
                                        ui.toast("success", "Page prompt copied to clipboard");
                                    }
                                }
                            },
                            Icon { name: "copy" }
                            " "
                            span { "Copy" }
                        }
                    }
                    div { class: "comic-row",
                        select {
                            id: "comicOutput",
                            class: "comic-select",
                            aria_label: "Prompt output",
                            onchange: move |e: FormEvent| output.set(match e.value().as_str() {
                                "art" => Output::Art,
                                "edit" => Output::LetteringEdit,
                                "moss" => Output::Moss,
                                _ => Output::Full,
                            }),
                            option { value: "full", selected: mode == Output::Full, "Full prompt" }
                            option { value: "art", selected: mode == Output::Art, "Art pass" }
                            option { value: "edit", selected: mode == Output::LetteringEdit, "Lettering edit" }
                            option { value: "moss", selected: mode == Output::Moss, "Moss layout" }
                        }
                        button {
                            id: "comicGenerateBtn",
                            class: "control-btn",
                            title: "Send the selected output to ComfyUI",
                            disabled: !can_output || generating,
                            onclick: {
                                let prompt = prompt.clone();
                                move |_| {
                                    if let Ok(text) = &prompt {
                                        crate::generate::generate_comic(ui, text.clone());
                                    }
                                }
                            },
                            Icon { name: "play" }
                            " Generate"
                        }
                    }
                    fieldset { class: "comic-art-options",
                        legend { "Include in art pass" }
                        label {
                            input {
                                id: "comicArtText",
                                r#type: "checkbox",
                                checked: art_text,
                                onchange: move |e: FormEvent| {
                                    page.write().art_text = e.checked();
                                    save_page();
                                },
                            }
                            "Text"
                        }
                        label {
                            input {
                                id: "comicArtSfx",
                                r#type: "checkbox",
                                checked: art_sfx,
                                onchange: move |e: FormEvent| {
                                    page.write().art_sfx = e.checked();
                                    save_page();
                                },
                            }
                            "SFX"
                        }
                    }
                    if mode == Output::Moss {
                        p { class: "comic-hint", "Use these canvas dimensions in the ComfyUI workflow." }
                    }
                    match &prompt {
                        Ok(text) if text.is_empty() => rsx! {
                            p { class: "comic-hint", "No lettering to add in the edit pass." }
                        },
                        Ok(text) => rsx! {
                            pre {
                                id: "comicPrompt",
                                class: if mode == Output::Moss { "comic-prompt moss" } else { "comic-prompt" },
                                "{text}"
                            }
                        },
                        Err(error) => rsx! { p { class: "comic-note", role: "alert", "{error}" } },
                    }
                }
              }
            }
        }
    }
}

#[component]
fn ComicLettering(mut page: Signal<Page>, panel: usize, number: usize, save: EventHandler<()>) -> Element {
    let rows = page.read().lettering(panel).to_vec();
    let count = rows.len();
    rsx! {
        details { class: "comic-lettering",
            summary { aria_label: "Panel {number} lettering", "Lettering ({count})" }
            for (index, row) in rows.into_iter().enumerate() {
                div { key: "{index}", class: "comic-lettering-row",
                    div { class: "comic-row",
                        select {
                            class: "comic-select",
                            aria_label: "Panel {number}, lettering {index + 1} type",
                            onchange: move |e: FormEvent| {
                                let kind = match e.value().as_str() {
                                    "caption" => LetteringKind::Caption,
                                    "sfx" => LetteringKind::Sfx,
                                    _ => LetteringKind::Balloon,
                                };
                                page.write().edit_lettering(panel, |rows| {
                                    if let Some(row) = rows.get_mut(index) { row.kind = kind; }
                                });
                                save.call(());
                            },
                            option { value: "balloon", selected: row.kind == LetteringKind::Balloon, "Speech balloon" }
                            option { value: "caption", selected: row.kind == LetteringKind::Caption, "Caption" }
                            option { value: "sfx", selected: row.kind == LetteringKind::Sfx, "SFX" }
                        }
                        button {
                            class: "action-button",
                            aria_label: "Remove lettering {index + 1} from panel {number}",
                            title: "Remove this lettering",
                            onclick: move |_| {
                                page.write().edit_lettering(panel, |rows| {
                                    if index < rows.len() { rows.remove(index); }
                                });
                                save.call(());
                            },
                            Icon { name: "x" }
                        }
                    }
                    textarea {
                        class: "comic-text",
                        rows: "2",
                        value: "{row.text}",
                        aria_label: "Panel {number}, lettering {index + 1} text",
                        placeholder: "Exact words to draw",
                        oninput: move |e: FormEvent| {
                            page.write().edit_lettering(panel, |rows| {
                                if let Some(row) = rows.get_mut(index) { row.text = e.value(); }
                            });
                            save.call(());
                        },
                    }
                    input {
                        class: "comic-input",
                        r#type: "text",
                        value: "{row.placement}",
                        aria_label: "Panel {number}, lettering {index + 1} placement",
                        placeholder: "Placement (optional)",
                        oninput: move |e: FormEvent| {
                            page.write().edit_lettering(panel, |rows| {
                                if let Some(row) = rows.get_mut(index) { row.placement = e.value(); }
                            });
                            save.call(());
                        },
                    }
                }
            }
            button {
                class: "control-btn comic-add-lettering",
                aria_label: "Add lettering to panel {number}",
                onclick: move |_| {
                    page.write().edit_lettering(panel, |rows| rows.push(Lettering::default()));
                    save.call(());
                },
                "Add lettering"
            }
        }
    }
}
