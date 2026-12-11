//! The Settings dialog (app menu): the choices that are otherwise spread
//! over the Generate and Assistant panels and the app menu, in one place,
//! with the two that live only here (the update check at start, and the
//! page format a new comic starts on). The panels keep their own controls;
//! both write the same settings through the same functions.

use crate::generate::light;
use crate::icons::Icon;
use crate::ui::{Modal, Ui};
use dioxus::prelude::*;
use pw_core::comic::FORMATS;
use pw_core::state::{load_app_settings, save_app_settings};

/// "Running" / "Not answering" beside a light.
fn state(online: Option<bool>, off: bool) -> Element {
    let text = match online {
        _ if off => "Off",
        Some(true) => "Running",
        Some(false) => "Not answering",
        None => "Checking…",
    };
    rsx! {
        span { class: "settings-state",
            if !off { {light(online)} }
            " {text}"
        }
    }
}

#[component]
pub fn SettingsModal() -> Element {
    let mut ui = use_context::<Ui>();
    let data = ui.data.read().clone();
    let mut app = use_signal(|| load_app_settings(&ui.data.peek()));
    let mut keep = move |change: &dyn Fn(&mut pw_core::state::AppSettings)| {
        change(&mut app.write());
        let saved = save_app_settings(&ui.data.peek(), &app.peek());
        if let Err(e) = saved {
            ui.toast("error", format!("The setting could not be saved: {e}"));
        }
    };
    let g = ui.gen.read().clone();
    let a = ui.assistant.read().clone();
    let on = a.settings.enabled;
    let (said, failed) = a.status();
    let checking = ui.updater.read().checking;
    let folder = data.display().to_string();
    let format = app.read().page_format.clone();
    let mut close = move || ui.modal.set(Modal::None);
    rsx! {
        div {
            id: "settingsModal",
            class: "modal", role: "dialog", aria_modal: "true", aria_labelledby: "settingsTitle",
            style: "display: flex;",
            tabindex: "-1",
            onclick: move |_| close(),
            div { class: "modal-content settings-dialog", onclick: move |e| e.stop_propagation(),
                div { class: "dialog-header",
                    h3 { id: "settingsTitle", "Settings" }
                    button { class: "dialog-close", title: "Close (Esc)", aria_label: "Close Settings", onclick: move |_| close(),
                        Icon { name: "x" }
                    }
                }
                div { class: "settings-scroll",
                    section {
                        h4 { "ComfyUI" }
                        label { class: "settings-row",
                            span { "Address" }
                            input {
                                id: "settingsComfyAddress", r#type: "text", spellcheck: "false",
                                value: "{g.settings.address}",
                                placeholder: pw_core::comfy::DEFAULT_ADDRESS,
                                onchange: move |e| crate::generate::set_address(ui, &e.value()),
                            }
                            {state(g.online, false)}
                        }
                        p { class: "settings-note", "Workflow, prompt target, seed and size stay in the Generate panel." }
                    }
                    section {
                        h4 { "Assistant" }
                        label { class: "settings-row",
                            span { "Use a language model" }
                            input {
                                id: "settingsAssistantEnabled", r#type: "checkbox", checked: on,
                                onchange: move |e| crate::assistant::set_enabled(ui, e.checked()),
                            }
                            if !on {
                                span { class: "settings-hint", "Off: no language model is contacted." }
                            }
                        }
                        if on {
                            label { class: "settings-row",
                                span { "Model server" }
                                input {
                                    id: "settingsAssistantAddress", r#type: "text", spellcheck: "false",
                                    value: "{a.settings.address}",
                                    placeholder: pw_core::assistant::DEFAULT_ADDRESS,
                                    onchange: move |e| crate::assistant::set_address(ui, &e.value()),
                                }
                                {state(a.online, false)}
                            }
                            label { class: "settings-row",
                                span { "Model" }
                                if a.models().is_empty() {
                                    input {
                                        id: "settingsAssistantModel", r#type: "text", spellcheck: "false",
                                        value: "{a.settings.model}",
                                        placeholder: "Press Test to list the server's models",
                                        onchange: move |e| crate::assistant::set_model(ui, &e.value()),
                                    }
                                } else {
                                    select {
                                        id: "settingsAssistantModel",
                                        onchange: move |e| crate::assistant::set_model(ui, &e.value()),
                                        for name in a.models().iter() {
                                            option { value: "{name}", selected: *name == a.settings.model, "{name}" }
                                        }
                                    }
                                }
                                button { id: "settingsAssistantTest", class: "generate-btn", onclick: move |_| crate::assistant::test_connection(ui), "Test" }
                            }
                            if !said.is_empty() {
                                p { class: if failed { "settings-note failed" } else { "settings-note" }, role: "status", "{said}" }
                            }
                            label { class: "settings-row",
                                span { "Free the graphics card" }
                                input {
                                    id: "settingsAssistantUnload", r#type: "checkbox", checked: a.settings.unload,
                                    onchange: move |e| crate::assistant::set_unload(ui, e.checked()),
                                }
                                span { class: "settings-hint", "Unload the model when Generate is pressed (LM Studio and Ollama)" }
                            }
                            p { class: "settings-note", "The API key, thinking and temperature are behind the gear in the Assistant panel." }
                        }
                    }
                    section {
                        h4 { "Comic" }
                        label { class: "settings-row",
                            span { "A new comic starts on" }
                            select {
                                id: "settingsPageFormat",
                                onchange: move |e| keep(&|s| s.page_format = e.value()),
                                for (i, (name, width, height)) in FORMATS.into_iter().enumerate() {
                                    option { value: "{name}", selected: name == format || (i == 0 && FORMATS.iter().all(|f| f.0 != format)),
                                        "{name} · {width} × {height}"
                                    }
                                }
                            }
                        }
                        p { class: "settings-note", "A page added to a comic takes the format of the page before it. Any page can be changed in its Page tab." }
                    }
                    section {
                        h4 { "Library" }
                        div { class: "settings-row",
                            span { "Data folder" }
                            input { id: "settingsDataFolder", r#type: "text", readonly: true, value: "{folder}", title: "{folder}" }
                            button {
                                id: "settingsOpenFolder", class: "generate-btn",
                                onclick: move |_| {
                                    let program = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
                                    let opened = std::process::Command::new(program).arg(&*ui.data.peek()).spawn();
                                    if let Err(e) = opened {
                                        ui.toast("error", format!("The folder could not be opened: {e}"));
                                    }
                                },
                                "Open folder"
                            }
                        }
                        div { class: "settings-row",
                            span { "Backup" }
                            div { class: "settings-buttons",
                                button { id: "settingsBackUp", class: "generate-btn", onclick: move |_| { close(); crate::backup::export(ui); }, "Back up…" }
                                button { id: "settingsRestore", class: "generate-btn", onclick: move |_| { close(); crate::backup::import(ui); }, "Restore…" }
                                button { id: "settingsVerify", class: "generate-btn", onclick: move |_| { close(); crate::backup::verify(ui); }, "Verify…" }
                            }
                        }
                    }
                    section {
                        h4 { "Updates" }
                        label { class: "settings-row",
                            span { "Check at start" }
                            input {
                                id: "settingsCheckUpdates", r#type: "checkbox", checked: app.read().check_updates,
                                onchange: move |e| keep(&|s| s.check_updates = e.checked()),
                            }
                        }
                        div { class: "settings-row",
                            span { "This version" }
                            span { class: "settings-value", {env!("CARGO_PKG_VERSION")} }
                            button {
                                id: "settingsCheckNow", class: "generate-btn", disabled: checking,
                                onclick: move |_| crate::update::check(ui, false),
                                if checking { "Checking…" } else { "Check now" }
                            }
                        }
                    }
                    section {
                        h4 { "Help" }
                        div { class: "settings-buttons",
                            button { id: "settingsTour", class: "generate-btn", onclick: move |_| { close(); ui.comic_view.set(false); ui.workflow_view.set(false); crate::tutorial::start(ui); }, "Take the tour" }
                            button { id: "settingsComicTour", class: "generate-btn", onclick: move |_| { close(); ui.workflow_view.set(false); ui.comic_view.set(true); crate::tutorial::start_comic(ui); }, "Comic tour" }
                            button { id: "settingsShortcuts", class: "generate-btn", onclick: move |_| ui.modal.set(Modal::Shortcuts), "Keyboard shortcuts" }
                        }
                    }
                }
                div { class: "modal-buttons",
                    button { id: "settingsDone", class: "character-builder-btn character-builder-btn-primary", onclick: move |_| close(), "Done" }
                }
            }
        }
    }
}
