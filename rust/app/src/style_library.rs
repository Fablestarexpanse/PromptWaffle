//! Saved styles, shared by every comic: cards to browse and pick from,
//! import from a picture, export as one, delete to the library's trash.

use crate::icons::Icon;
use crate::ui::{Modal, Pending, Ui};
use dioxus::prelude::*;
use pw_core::style_library::{self as lib, Style};

/// The library grid, shown in Style Lab's picture area. `rev` changes when
/// a style is saved elsewhere, so the cards are read again.
#[component]
pub fn StyleLibrary(rev: Signal<u32>, busy: bool, on_use: EventHandler<Style>, on_close: EventHandler<()>) -> Element {
    let mut ui = use_context::<Ui>();
    let mut rev = rev;
    let _ = rev.read();
    let data = ui.data.read().clone();
    let styles = lib::styles(&data);
    let deleted = lib::deleted(&data);
    let mut search = use_signal(String::new);
    // The style being renamed and the name typed so far.
    let mut renaming = use_signal(|| None::<(String, String)>);
    let mut finish = move |_: ()| {
        let Some((id, name)) = renaming.take() else { return };
        let done = lib::rename(&ui.data.peek(), &id, &name);
        match done {
            Ok(()) => rev += 1,
            Err(e) => ui.toast("error", format!("The style was not renamed: {e}")),
        }
    };
    let wanted = search.read().trim().to_lowercase();
    let shown: Vec<&Style> = styles.iter()
        .filter(|s| wanted.is_empty() || s.name.to_lowercase().contains(&wanted) || s.prompt.to_lowercase().contains(&wanted))
        .collect();
    let import = move |_| {
        spawn(async move {
            let Some(file) = rfd::AsyncFileDialog::new().set_title("Import a style")
                .add_filter("PNG pictures", &["png"]).pick_file().await else { return };
            let data = ui.data.peek().clone();
            let path = file.path().to_path_buf();
            match tokio::task::spawn_blocking(move || lib::import(&data, &path)).await {
                Ok(Ok(_)) => { ui.toast("success", "Style imported."); rev += 1; }
                Ok(Err(error)) => ui.toast("error", error),
                Err(_) => ui.toast("error", "Could not import the style."),
            }
        });
    };
    rsx! {
        section { id: "styleLibrary", class: "style-library", aria_label: "Saved styles",
            div { class: "style-library-tools",
                h3 { "Saved styles" }
                input { id: "styleLibrarySearch", class: "comic-input", r#type: "search", aria_label: "Find a style", placeholder: "Find a style",
                    value: "{search}", oninput: move |e| search.set(e.value()) }
                button { id: "styleLibraryImport", class: "control-btn", disabled: busy,
                    title: "A style exported from PromptWaffle, or any picture ComfyUI saved (its workflow and prompt come along)",
                    onclick: import, Icon { name: "download" } " Import…" }
                button { id: "styleLibraryClose", class: "control-btn", onclick: move |_| on_close.call(()), "Back to tests" }
            }
            if styles.is_empty() {
                p { class: "comic-hint", "No saved styles yet. Make a test you like, then Save style on the right. Import… takes a style picture or any picture ComfyUI saved." }
            } else if shown.is_empty() {
                p { class: "comic-hint", "No style matches." }
            }
            div { class: "style-library-grid",
                for style in shown {
                    article { key: "{style.id}", class: "style-card",
                        if lib::cover(&data, &style.id).is_some() {
                            img { src: "/comic-render/style-library/{style.id}", alt: "", loading: "lazy" }
                        } else {
                            div { class: "style-card-blank", aria_hidden: "true", "Style" }
                        }
                        div { class: "style-card-text",
                            if renaming.read().as_ref().is_some_and(|(id, _)| *id == style.id) {
                                input { class: "comic-input style-rename", aria_label: "New name for {style.name}",
                                    value: "{renaming.read().as_ref().map(|r| r.1.clone()).unwrap_or_default()}",
                                    onmounted: move |e| async move { let _ = e.set_focus(true).await; },
                                    oninput: move |e| if let Some(r) = renaming.write().as_mut() { r.1 = e.value() },
                                    onkeydown: move |e| match e.key() {
                                        Key::Enter => finish(()),
                                        Key::Escape => renaming.set(None),
                                        _ => {}
                                    },
                                    onblur: move |_| finish(()),
                                }
                            } else {
                                strong { title: "Double-click to rename",
                                    ondoubleclick: { let (id, name) = (style.id.clone(), style.name.clone()); move |_| renaming.set(Some((id.clone(), name.clone()))) },
                                    "{style.name}" }
                            }
                            small { title: "{style.prompt}",
                                if let Some(name) = &style.setup.name { "{name} · " }
                                match lora_count(style) { 0 => "no LoRAs".to_string(), 1 => "1 LoRA".to_string(), n => format!("{n} LoRAs") }
                            }
                        }
                        div { class: "style-card-actions",
                            button { class: "control-btn primary", disabled: busy,
                                title: "Load this style's workflow, settings and prompt into Style Lab",
                                onclick: { let style = style.clone(); move |_| on_use.call(style.clone()) }, "Use" }
                            button { class: "control-btn", title: "Save as a picture that carries the style",
                                onclick: {
                                    let (id, name) = (style.id.clone(), style.name.clone());
                                    move |_| {
                                        let (id, name) = (id.clone(), name.clone());
                                        spawn(async move {
                                            let Some(file) = rfd::AsyncFileDialog::new().set_title("Export style")
                                                .set_file_name(format!("{name}.png")).add_filter("PNG picture", &["png"]).save_file().await else { return };
                                            let done = lib::export(&ui.data.peek(), &id, file.path()); match done {
                                                Ok(()) => ui.toast("success", "Style exported."),
                                                Err(e) => ui.toast("error", format!("Could not export the style: {e}")),
                                            }
                                        });
                                    }
                                },
                                "Export…"
                            }
                            button { class: "icon-btn", title: "Rename this style", aria_label: "Rename {style.name}",
                                onclick: { let (id, name) = (style.id.clone(), style.name.clone()); move |_| renaming.set(Some((id.clone(), name.clone()))) },
                                Icon { name: "edit-2" }
                            }
                            button { class: "icon-btn comic-start-delete", title: "Delete this style (it goes to the trash)",
                                aria_label: "Delete {style.name}",
                                onclick: {
                                    let (id, name) = (style.id.clone(), style.name.clone());
                                    move |_| {
                                        let (id, name) = (id.clone(), name.clone());
                                        ui.modal.set(Modal::Confirm {
                                            title: "Delete style".into(),
                                            message: format!("Delete the style “{name}”? It goes to the trash below the styles; Put back returns it."),
                                            confirm: "Delete style".into(),
                                            action: Pending::DeleteComicPage(EventHandler::new(move |_| {
                                                let done = lib::delete(&ui.data.peek(), &id, &name); match done {
                                                    Ok(()) => rev += 1,
                                                    Err(e) => ui.toast("error", format!("The style was not deleted: {e}")),
                                                }
                                            })),
                                        });
                                    }
                                },
                                Icon { name: "trash-2" }
                            }
                        }
                    }
                }
            }
            if !deleted.is_empty() {
                details { class: "style-library-trash",
                    summary { "Deleted styles ({deleted.len()})" }
                    for item in deleted {
                        div { key: "{item.id}", class: "comic-row",
                            span { "{item.name}" }
                            button { class: "control-btn",
                                onclick: {
                                    let id = item.id.clone();
                                    move |_| { let done = lib::restore(&ui.data.peek(), &id); match done {
                                        Ok(()) => rev += 1,
                                        Err(e) => ui.toast("error", format!("Could not put the style back: {e}")),
                                    } }
                                },
                                "Put back"
                            }
                        }
                    }
                }
            }
        }
    }
}

fn lora_count(style: &Style) -> usize {
    style.setup.nodes.values().filter(|n| matches!(n["class_type"].as_str(), Some("LoraLoader" | "LoraLoaderModelOnly"))).count()
}
