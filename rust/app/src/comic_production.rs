use crate::{icons::Icon, ui::Ui};
use dioxus::prelude::*;
use pw_core::{
    comic::Page,
    comic_projects,
    comic_script,
    comic_styles::{self, Preset},
};
use std::{io::Read, path::PathBuf};

/// Whether a script goes into the open comic unless the user says
/// otherwise: when it has Place lines, or when it was written for the comic
/// being worked on (it starts after Page 1). A script starting at Page 1
/// with no Place lines is a new comic, wherever it was written.
fn into_open_first(script: &comic_script::Script, in_comic: bool) -> bool {
    let placed = script.places.iter().any(|place| *place != comic_script::Place::End);
    let first = script.pages.first().map(|page| page.name.as_str()).unwrap_or_default();
    let starts_new = first == "Page 1" || first.starts_with("Page 1 ");
    placed || (in_comic && !starts_new)
}

#[component]
pub fn ImportScript(
    library: PathBuf,
    /// A script to open with (one the Assistant wrote); empty starts blank.
    #[props(default)]
    initial: String,
    cancel: EventHandler<()>,
    /// The comic's id, and whether the pages went into the open comic
    /// rather than a new one.
    imported: EventHandler<(String, bool)>,
) -> Element {
    // The open comic and its pages as they are now, so a script page can go
    // into it: onto a page it replaces, or as a new page.
    let open_comic = use_hook({
        let library = library.clone();
        move || {
            let id = comic_projects::active(&library);
            let data = comic_projects::data_for(&library, &id)?;
            let title = comic_projects::list(&library).into_iter().find(|(known, _)| *known == id).map_or_else(|| "this comic".into(), |(_, title)| title);
            let pages: Vec<(String, String)> = pw_core::comic::pages(&data).into_iter().map(|p| (p.id().to_string(), p.name)).collect();
            Some((id, data, title, pages))
        }
    });
    // None: into the open comic when the script has Place lines, or when
    // the Comic view is open (pages written for the comic being worked on).
    let mut into_open = use_signal(|| None::<bool>);
    let in_comic = *use_context::<crate::ui::Ui>().comic_view.peek();
    // Per script page, what the user picked: "end", "first", "after:<id>"
    // or "replace:<id>". A page not picked follows its Place line.
    let mut picked = use_signal(std::collections::HashMap::<usize, String>::new);
    let mut preview = use_signal(|| comic_script::parse(&initial).ok());
    let mut source = use_signal(|| initial);
    let mut selected = use_signal(|| 0usize);
    let mut error = use_signal(String::new);
    let mut reading = use_signal(|| false);
    // Runs on every change, so the preview follows the text.
    let mut inspect = move || {
        error.set(String::new());
        if source.peek().trim().is_empty() {
            return preview.set(None);
        }
        let result = comic_script::parse(&source.peek());
        match result {
            Ok(script) => preview.set(Some(script)),
            Err(problem) => {
                preview.set(None);
                error.set(problem.to_string());
            }
        }
    };
    let close = move || {
        let _ = document::eval("document.getElementById('comicImportDialog')?.close()");
        cancel.call(());
    };
    let active = preview.read();
    rsx! {
        dialog {
            id: "comicImportDialog", class: "comic-import-dialog",
            aria_labelledby: "comicImportTitle",
            onmounted: move |_| {
                let _ = document::eval("document.getElementById('comicImportDialog')?.showModal(); document.getElementById('comicScriptSource')?.focus()");
            },
            onkeydown: move |event| {
                if event.key() == Key::Escape {
                    event.prevent_default();
                    close();
                }
            },
            div { class: "dialog-header",
                h3 { id: "comicImportTitle", "Import comic script" }
                button { class: "dialog-close", aria_label: "Close import", onclick: move |_| close(), Icon { name: "x" } }
            }
            div { class: "comic-import-content",
                section { class: "comic-import-editor",
                    div { class: "comic-row",
                        label { r#for: "comicScriptSource", "Script" }
                        crate::comic::ComicTextActions {
                            label: "script", text: source.read().clone(),
                            clear: move |_| {
                                source.set(String::new());
                                preview.set(None);
                                error.set(String::new());
                            }
                        }
                        button {
                            class: "control-btn", disabled: reading(),
                            onclick: move |_| {
                                reading.set(true);
                                spawn(async move {
                                    let file = rfd::AsyncFileDialog::new()
                                        .set_title("Open comic script").add_filter("Text or Markdown", &["txt", "md"])
                                        .pick_file().await;
                                    if let Some(file) = file {
                                        let mut text = String::new();
                                        let result = std::fs::File::open(file.path()).and_then(|file|
                                            file.take(comic_script::MAX_BYTES as u64 + 1).read_to_string(&mut text)
                                        );
                                        match result {
                                            Ok(_) if text.len() <= comic_script::MAX_BYTES => {
                                                source.set(text);
                                                selected.set(0);
                                                inspect();
                                            }
                                            Ok(_) => error.set("The script exceeds 1 MiB.".into()),
                                            Err(problem) => error.set(format!("Could not open script: {problem}")),
                                        }
                                    }
                                    reading.set(false);
                                });
                            },
                            "Open file"
                        }
                        button { class: "control-btn",
                            disabled: reading() || !source.read().trim().is_empty(),
                            onclick: move |_| { source.set(comic_script::EXAMPLE.into()); inspect(); },
                            "Use example"
                        }
                    }
                    textarea {
                        id: "comicScriptSource", class: "comic-text", spellcheck: false,
                        placeholder: "Issue: My comic", value: "{source}", disabled: reading(),
                        oninput: move |event| {
                            source.set(event.value());
                            inspect();
                        }
                    }
                    p { class: "comic-note", "Start with Issue: and a title. An optional Format: line (page, strip, tall scroll, square, landscape) sets the page shape, and Reading: right to left numbers each tier from the right. A Chapter: line just before a Page starts a chapter there. Then Page 1 (or PAGE ONE) and Panel 1 headings, each panel’s shot on the heading line or the line below. Under a panel: Speaker: dialogue, Caption:, SFX:. Add [thought] or [radio] after a speaker’s name. The preview follows as you type." }
                    if !error.read().is_empty() {
                        p { class: "comic-import-error", role: "alert", "{error}" }
                    }
                }
                section { class: "comic-import-preview", aria_label: "Script preview",
                    if let Some(script) = active.as_ref() {
                      {
                        let pages = script.pages.len();
                        let panels = script.pages.iter().map(|page| page.layout.panels.len()).sum::<usize>();
                        let page = &script.pages[selected().min(pages - 1)];
                        let layout = &page.layout;
                        let order = layout.reading_order();
                        let script_pages: Vec<String> = script.pages.iter().map(|p| p.name.clone()).collect();
                        let into = into_open().unwrap_or(into_open_first(script, in_comic));
                        let spots: Vec<String> = open_comic.as_ref().map(|(_, _, _, existing)| spot_values(&script.places, existing, &picked.read())).unwrap_or_default();
                        let becomes = open_comic.as_ref().map(|(_, _, _, existing)| becomes(&script_pages, existing, &spots)).unwrap_or_default();
                        rsx! {
                        h4 { "{script.title}" }
                        p { class: "comic-note", "{pages} pages · {panels} panels" }
                        if let Some((_, _, title, existing)) = open_comic.clone() {
                            div { class: "comic-import-target",
                                label { r#for: "comicImportInto", "Put it in" }
                                select {
                                    id: "comicImportInto", class: "comic-select",
                                    onchange: move |event| into_open.set(Some(event.value() == "open")),
                                    option { value: "new", selected: !into, "A new comic" }
                                    option { value: "open", selected: into, "{title}" }
                                }
                                if into {
                                    p { class: "comic-note", "Choose where each page goes. Pages named Page N are renumbered by place afterwards." }
                                    for (i, name) in script_pages.iter().enumerate() {
                                        div { key: "{i}", class: "comic-import-place",
                                            span { title: "{name}", "{name}"
                                                if let Some(new) = becomes.get(i).filter(|new| *new != name) {
                                                    small { class: "comic-import-becomes", " → {new}" }
                                                }
                                            }
                                            select {
                                                class: "comic-select", aria_label: "Where {name} goes",
                                                "data-import-place": "{i}",
                                                onchange: move |event| { picked.write().insert(i, event.value()); },
                                                {
                                                    let chosen = spots.get(i).cloned().unwrap_or_default();
                                                    rsx! {
                                                        if let Some(name) = chosen.strip_prefix("missing:") {
                                                            option { value: "{chosen}", selected: true, disabled: true, "Choose: this comic has no “{name}”" }
                                                        }
                                                        option { value: "end", selected: chosen == "end", "New page at the end" }
                                                        option { value: "first", selected: chosen == "first", "New page first" }
                                                        optgroup { label: "New page after",
                                                            for (id, page) in existing.iter() {
                                                                option { key: "a{id}", value: "after:{id}", selected: chosen == format!("after:{id}"), "After {page}" }
                                                            }
                                                        }
                                                        optgroup { label: "Replace a page",
                                                            for (id, page) in existing.iter() {
                                                                option { key: "r{id}", value: "replace:{id}", selected: chosen == format!("replace:{id}"), "Replace {page}" }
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
                        div { class: "comic-row comic-import-pages",
                            select {
                                id: "comicScriptPreviewPage", class: "comic-select", aria_label: "Preview page",
                                onchange: move |event| { if let Ok(index) = event.value().parse() { selected.set(index); } },
                                for (index, candidate) in script.pages.iter().enumerate() {
                                    option { value: "{index}", selected: index == selected(), "{candidate.name}" }
                                }
                            }
                            // Another page at the end of the script, to fill in.
                            button {
                                id: "comicScriptAddPage", class: "control-btn", r#type: "button",
                                title: "Write an empty page at the end of this script, with one panel to describe. To put the script's pages into your comic, use Add to comic below.",
                                onclick: move |_| {
                                    let text = source.peek().trim_end().to_string();
                                    source.set(format!("{text}\n\nPage {}\nPanel 1: Describe the shot.\n", pages + 1));
                                    inspect();
                                    selected.set(pages);
                                },
                                Icon { name: "plus" }
                                " Blank page"
                            }
                        }
                        div { class: "comic-script-sheet", aria_hidden: "true",
                            for (number, &index) in order.iter().enumerate() {
                                {
                                    let panel = layout.panels[index];
                                    let left = 100.0 * panel.x / layout.width;
                                    let top = 100.0 * panel.y / layout.height;
                                    let width = 100.0 * panel.w / layout.width;
                                    let height = 100.0 * panel.h / layout.height;
                                    rsx! { span { style: "left:{left}%;top:{top}%;width:{width}%;height:{height}%", "{number + 1}" } }
                                }
                            }
                        }
                        ol { class: "comic-script-panels",
                            for &index in &order {
                                li {
                                    p { "{page.text(index)}" }
                                    for row in page.lettering(index) {
                                        div { class: "comic-script-line",
                                            strong {
                                                {
                                                    // A built-in look (Title, Subtitle, Credits) by its own name.
                                                    let kind = comic_styles::built_ins().into_iter().find(|preset| preset.kind == row.kind && preset.style == row.style)
                                                        .map_or_else(|| row.kind.label().to_string(), |preset| preset.name);
                                                    if row.speaker.is_empty() { kind } else { format!("{} · {kind}", row.speaker) }
                                                }
                                            }
                                            span { "{row.text}" }
                                        }
                                    }
                                }
                            }
                        }
                        }
                      }
                    } else {
                        p { class: "comic-note", "Preview the layout and lettering before creating the comic." }
                    }
                }
            }
            div { class: "comic-import-footer",
                button { class: "control-btn", onclick: move |_| close(), "Cancel" }
                button {
                    id: "comicCreateFromScript", class: "control-btn primary",
                    disabled: active.is_none() || reading(),
                    onclick: move |_| {
                        let result = {
                            let preview = preview.peek();
                            let Some(script) = preview.as_ref() else { return };
                            // A library character named on a page joins its cast,
                            // so the page prompt carries their look.
                            let known = pw_core::characters::load(&library);
                            let mut pages = script.pages.clone();
                            for page in &mut pages {
                                let mut said = String::new();
                                for panel in 0..page.layout.panels.len() {
                                    said.push_str(page.text(panel));
                                    for item in page.lettering(panel) {
                                        said.push_str(&format!("\n{}\n{}\n", item.speaker, item.text));
                                    }
                                    said.push('\n');
                                }
                                for character in known.iter() {
                                    if pw_core::assistant::named_in(&said, character.get("name")) {
                                        page.cast_add(character.id());
                                    }
                                }
                            }
                            match open_comic.as_ref().filter(|_| into_open.peek().unwrap_or(into_open_first(&script, in_comic))) {
                                Some((id, data, _, existing)) => {
                                    let values = spot_values(&script.places, existing, &picked.peek());
                                    if let Some((i, name)) = values.iter().enumerate().find_map(|(i, value)| value.strip_prefix("missing:").map(|name| (i, name))) {
                                        let page = &script.pages[i].name;
                                        error.set(format!("{page} names “{name}”, but this comic has no page by that name. Choose where it goes."));
                                        return;
                                    }
                                    let spots: Vec<pw_core::comic::Spot> = values
                                        .iter().map(|value| match value.split_once(':') {
                                            Some(("after", id)) => pw_core::comic::Spot::After(id.into()),
                                            Some(("replace", id)) => pw_core::comic::Spot::Replace(id.into()),
                                            _ if value == "first" => pw_core::comic::Spot::First,
                                            _ => pw_core::comic::Spot::End,
                                        }).collect();
                                    pw_core::comic::place_pages(data, &pages, &spots).map(|()| (id.clone(), true))
                                }
                                None => comic_projects::create_with_pages(&library, &script.title, &script.style, &pages, script.book.clone()).map(|id| (id, false)),
                            }
                        };
                        match result {
                            Ok(done) => imported.call(done),
                            Err(problem) => error.set(problem.to_string()),
                        }
                    },
                    {
                        let first = preview.read().as_ref().is_some_and(|script| into_open_first(script, in_comic));
                        if open_comic.is_some() && into_open().unwrap_or(first) { "Add to comic" } else { "Create comic" }
                    }
                }
            }
        }
    }
}

/// The name each script page will have in the comic, by the places chosen
/// (`spots` as from spot_values): the replaced page's name, or its own
/// name with the number of its place ("Page 1 — Kitchen" put after three
/// pages is "Page 4 — Kitchen").
fn becomes(names: &[String], existing: &[(String, String)], spots: &[String]) -> Vec<String> {
    let mut order: Vec<String> = existing.iter().map(|(id, _)| id.clone()).collect();
    let mut after: Vec<(String, String)> = Vec::new();
    for (i, spot) in spots.iter().enumerate().take(names.len()) {
        let me = format!("\u{0}{i}");
        let anchor = if spot == "first" { Some(String::new()) } else { spot.strip_prefix("after:").map(str::to_owned) };
        match anchor {
            _ if spot.starts_with("replace:") || spot.starts_with("missing:") => {}
            None => order.push(me),
            Some(anchor) => {
                let behind = after.iter().rev().find(|(a, _)| *a == anchor).map_or(anchor.clone(), |(_, last)| last.clone());
                let at = if behind.is_empty() { 0 } else { order.iter().position(|id| *id == behind).map_or(order.len(), |at| at + 1) };
                order.insert(at, me.clone());
                after.push((anchor, me));
            }
        }
    }
    names.iter().enumerate().map(|(i, name)| {
        let spot = spots.get(i).map_or("end", String::as_str);
        if let Some(id) = spot.strip_prefix("replace:") {
            return existing.iter().find(|(known, _)| known == id).map_or_else(|| name.clone(), |(_, old)| old.clone());
        }
        let me = format!("\u{0}{i}");
        order.iter().position(|id| *id == me)
            .and_then(|at| pw_core::comic::renumbered(name, at + 1))
            .unwrap_or_else(|| name.clone())
    }).collect()
}

/// Where each script page goes, as the import list's values: what the user
/// picked, else the page's Place line matched to the comic's pages (by
/// name, or by its "Page N" number), else "missing:<name>" when the line
/// names a page the comic does not have, else the end.
fn spot_values(places: &[comic_script::Place], existing: &[(String, String)], picked: &std::collections::HashMap<usize, String>) -> Vec<String> {
    use comic_script::Place;
    let number = |name: &str| {
        let name = name.trim();
        name.get(..5).filter(|w| w.eq_ignore_ascii_case("page "))?;
        name[5..].chars().take_while(char::is_ascii_digit).collect::<String>().parse::<usize>().ok()
    };
    let find = |wanted: &str| existing.iter()
        .find(|(_, name)| name.trim().eq_ignore_ascii_case(wanted.trim()))
        .or_else(|| number(wanted).and_then(|n| existing.iter().find(|(_, name)| number(name) == Some(n))))
        .map(|(id, _)| id.clone());
    places.iter().enumerate().map(|(i, place)| picked.get(&i).cloned().unwrap_or_else(|| match place {
        Place::First => "first".into(),
        // A page the comic does not have is asked about, never quietly
        // made a new page.
        Place::After(name) => find(name).map_or_else(|| format!("missing:{name}"), |id| format!("after:{id}")),
        Place::Replaces(name) => find(name).map_or_else(|| format!("missing:{name}"), |id| format!("replace:{id}")),
        Place::End => "end".into(),
    })).collect()
}

#[component]
pub fn LetteringPresets(
    mut page: Signal<Page>,
    panel: usize,
    number: usize,
    index: usize,
    scope: Memo<PathBuf>,
    mut custom: Signal<Vec<Preset>>,
    save: EventHandler<()>,
) -> Element {
    let mut ui = use_context::<Ui>();
    let mut selection = use_signal(String::new);
    let mut new_name = use_signal(String::new);
    let mut saving = use_signal(|| false);
    let mut matching = use_signal(|| false);
    let built_ins = comic_styles::built_ins();
    let chosen = selection();
    let is_custom = custom.read().iter().any(|item| item.name == chosen);
    rsx! {
        div { class: "comic-presets",
            div { class: "comic-row",
                select {
                    class: "comic-select", aria_label: "Panel {number}, lettering {index + 1} style preset",
                    value: "{chosen}",
                    onchange: move |event| selection.set(event.value()),
                    option { value: "", selected: chosen.is_empty(), "Choose style…" }
                    optgroup { label: "Built-in",
                        for preset in &built_ins {
                            option { value: "{preset.name}", selected: chosen == preset.name, "{preset.name}" }
                        }
                    }
                    if !custom.read().is_empty() {
                        optgroup { label: "This comic",
                            for preset in custom.read().iter() {
                                option { value: "{preset.name}", selected: chosen == preset.name, "{preset.name}" }
                            }
                        }
                    }
                }
                button {
                    class: "control-btn", disabled: chosen.is_empty(),
                    onclick: move |_| {
                        let name = selection.peek();
                        let custom = custom.peek();
                        if let Some(preset) = built_ins.iter().chain(custom.iter()).find(|item| item.name == *name) {
                            page.write().apply_lettering_style(panel, index, preset.kind, &preset.style, matching());
                            save.call(());
                        }
                    },
                    "Apply"
                }
            }
            label { class: "comic-preset-match",
                input { r#type: "checkbox", checked: matching(),
                    onchange: move |event| matching.set(event.checked()),
                    title: "Apply to every row on this page of the same type and look" }
                "All matching"
            }
            div { class: "comic-row",
                button { class: "control-btn", aria_expanded: "{saving()}",
                    onclick: move |_| { saving.toggle(); }, "Save as style" }
                if is_custom {
                    button {
                        class: "control-btn", title: "Remove this preset from the comic. Existing lettering keeps its appearance.",
                        onclick: move |_| {
                            let mut presets = custom.peek().clone();
                            presets.retain(|item| item.name != *selection.peek());
                            match comic_styles::save(&scope.peek(), &presets) {
                                Ok(()) => { custom.set(presets); selection.set(String::new()); }
                                Err(problem) => ui.toast("error", format!("Could not remove style: {problem}")),
                            }
                        },
                        "Remove preset"
                    }
                }
            }
            if saving() {
                form {
                    class: "comic-row",
                    onsubmit: move |event| {
                        event.prevent_default();
                        let row = page.peek().lettering(panel).get(index).cloned();
                        let Some(row) = row else { return };
                        let name = new_name.peek().trim().to_owned();
                        match comic_styles::add(&scope.peek(), &name, row.kind, row.style) {
                            Ok(presets) => {
                                custom.set(presets);
                                selection.set(name);
                                new_name.set(String::new());
                                saving.set(false);
                            }
                            Err(problem) => ui.toast("error", format!("Could not save style: {problem}")),
                        }
                    },
                    input { class: "comic-input", aria_label: "New lettering style name",
                        placeholder: "Style name", maxlength: 40, value: "{new_name}",
                        oninput: move |event| new_name.set(event.value()) }
                    button { r#type: "submit", class: "control-btn", disabled: new_name.read().trim().is_empty(), "Save" }
                }
            }
        }
    }
}
