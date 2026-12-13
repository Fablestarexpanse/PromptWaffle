use crate::{icons::Icon, ui::Ui};
use dioxus::prelude::*;
use pw_core::{
    comic::Page,
    comic_projects,
    comic_script,
    comic_styles::{self, Preset},
};
use std::{io::Read, path::PathBuf};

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
    let mut into_open = use_signal(|| false);
    // Per script page: the id of the page it replaces, or None for a new page.
    let mut places = use_signal(Vec::<Option<String>>::new);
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
                        rsx! {
                        h4 { "{script.title}" }
                        p { class: "comic-note", "{pages} pages · {panels} panels" }
                        if let Some((_, _, title, existing)) = open_comic.clone() {
                            div { class: "comic-import-target",
                                label { r#for: "comicImportInto", "Put it in" }
                                select {
                                    id: "comicImportInto", class: "comic-select",
                                    onchange: move |event| into_open.set(event.value() == "open"),
                                    option { value: "new", selected: !into_open(), "A new comic" }
                                    option { value: "open", selected: into_open(), "{title}" }
                                }
                                if into_open() {
                                    p { class: "comic-note", "Choose where each page goes. New pages go at the end; pages named Page N are renumbered by place." }
                                    for (i, name) in script_pages.iter().enumerate() {
                                        div { key: "{i}", class: "comic-import-place",
                                            span { "{name}" }
                                            select {
                                                class: "comic-select", aria_label: "Where {name} goes",
                                                "data-import-place": "{i}",
                                                onchange: move |event| {
                                                    let value = event.value();
                                                    places.with_mut(|places| {
                                                        if places.len() <= i { places.resize(i + 1, None); }
                                                        places[i] = (value != "new").then_some(value);
                                                    });
                                                },
                                                option { value: "new", selected: places.read().get(i).cloned().flatten().is_none(), "New page" }
                                                for (id, page) in existing.iter() {
                                                    option { key: "{id}", value: "{id}",
                                                        selected: places.read().get(i).cloned().flatten().as_deref() == Some(id.as_str()),
                                                        "Replace {page}" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        select {
                            id: "comicScriptPreviewPage", class: "comic-select", aria_label: "Preview page",
                            onchange: move |event| { if let Ok(index) = event.value().parse() { selected.set(index); } },
                            for (index, candidate) in script.pages.iter().enumerate() {
                                option { value: "{index}", selected: index == selected(), "{candidate.name}" }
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
                                                if row.speaker.is_empty() { "{row.kind.label()}" } else { "{row.speaker} · {row.kind.label()}" }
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
                            match open_comic.as_ref().filter(|_| into_open()) {
                                Some((id, data, _, _)) => {
                                    let mut chosen = places.peek().clone();
                                    chosen.resize(pages.len(), None);
                                    // Two script pages onto one page: the second would undo the first.
                                    let mut seen = std::collections::HashSet::new();
                                    if chosen.iter().flatten().any(|id| !seen.insert(id)) {
                                        Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "Two script pages are set to replace the same page"))
                                    } else {
                                        pw_core::comic::put_pages(data, &pages, &chosen).map(|()| (id.clone(), true))
                                    }
                                }
                                None => comic_projects::create_with_pages(&library, &script.title, &script.style, &pages).map(|id| (id, false)),
                            }
                        };
                        match result {
                            Ok(done) => imported.call(done),
                            Err(problem) => error.set(problem.to_string()),
                        }
                    },
                    if into_open() { "Add to comic" } else { "Create comic" }
                }
            }
        }
    }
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
                    title: "Match the original lettering type and appearance" }
                "Apply to matching rows on this page"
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
