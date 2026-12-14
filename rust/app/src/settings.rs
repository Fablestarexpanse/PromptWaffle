//! The Settings dialog (app menu): the choices that are otherwise spread
//! over the Generate and Assistant panels and the app menu, in one place,
//! with the one that lives only here (the page format a new comic starts
//! on). The panels keep their own controls;
//! both write the same settings through the same functions.

use crate::generate::light;
use crate::icons::Icon;
use crate::ui::{Modal, Ui};
use dioxus::prelude::*;
use pw_core::assistant::{tokens, ModelInfo};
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

/// A model's badges: what its server says it can do, and whether it is loaded.
fn badges(m: &ModelInfo) -> Element {
    let size = |n: u64| tokens(n);
    rsx! {
        span { class: "llm-badges",
            match m.tools {
                Some(true) => rsx! { span { class: "llm-badge ok", title: "Trained to call tools", "tools" } },
                Some(false) => rsx! { span { class: "llm-badge warn", title: "Not trained to call tools", "no tools" } },
                None => rsx! {},
            }
            if m.vision == Some(true) {
                span { class: "llm-badge", title: "Takes pictures: can check a render against its script", "sees pictures" }
            }
            if let Some(n) = m.loaded_context {
                span { class: "llm-badge ok", title: "In memory now, with room for {n} tokens", "loaded, {size(n)}" }
            } else if m.loaded == Some(true) {
                span { class: "llm-badge ok", title: "In memory now", "loaded" }
            } else if let Some(n) = m.context {
                span { class: "llm-badge", title: "Can hold a conversation of up to {n} tokens", "up to {size(n)}" }
            }
        }
    }
}

/// One server in the Assistant section: its state and, while it answers,
/// its models, each with Use or "chosen".
fn server_block(ui: Ui, a: &crate::assistant::Assistant, name: String, address: String, added: bool) -> Element {
    let at = pw_core::comfy::base(&address);
    let here = pw_core::comfy::base(&a.settings.address) == at;
    let looked = a.looked.get(&at).cloned();
    let chosen_model = a.settings.model.clone();
    let shown = pw_core::assistant::url(&address, "");
    let forget = address.clone();
    rsx! {
        div { class: "llm-server",
            div { class: "llm-server-head",
                strong { "{name}" }
                code { "{shown}" }
                match &looked {
                    None => rsx! { span { class: "llm-badge", "looking…" } },
                    Some(Ok(_)) => rsx! { span { class: "llm-badge ok", "running" } },
                    Some(Err(_)) => rsx! { span { class: "llm-badge", "not running" } },
                }
                if added {
                    button { class: "generate-btn llm-forget", title: "Take this server off the list", onclick: move |_| crate::assistant::forget_server(ui, &forget), "Remove" }
                }
            }
            match looked {
                None => rsx! {},
                Some(Err(e)) => rsx! {
                    p { class: "settings-note", title: "{e}", "Nothing is answering at this address. Start {name}'s server, then look again." }
                },
                Some(Ok(models)) if models.is_empty() => rsx! {
                    p { class: "settings-note", "Running, but it offers no model. Download or load one there, then look again." }
                },
                Some(Ok(models)) => rsx! {
                    div { class: "llm-models",
                        for m in models {
                            div { class: if here && m.id == chosen_model { "llm-model chosen" } else { "llm-model" },
                                if here && m.id == chosen_model {
                                    span { class: "llm-badge ok llm-use", "chosen" }
                                } else {
                                    button {
                                        class: "generate-btn llm-use",
                                        onclick: {
                                            let (address, id) = (address.clone(), m.id.clone());
                                            move |_| crate::assistant::choose(ui, &address, &id)
                                        },
                                        "Use"
                                    }
                                }
                                span { class: "llm-name", title: "{m.id}", "{m.id}" }
                                {badges(&m)}
                            }
                        }
                    }
                },
            }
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
    let folder = data.display().to_string();
    let format = app.read().page_format.clone();
    let mut close = move || ui.modal.set(Modal::None);
    // Each server is asked for its models when the dialog opens.
    use_hook(move || crate::assistant::look_at_servers(ui));
    let mut new_name = use_signal(String::new);
    let mut new_address = use_signal(String::new);
    // A key being typed; it leaves this field only for the credential store.
    let mut key_draft = use_signal(String::new);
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
                                onchange: move |e| {
                                    crate::assistant::set_enabled(ui, e.checked());
                                    crate::assistant::look_at_servers(ui);
                                },
                            }
                            if !on {
                                span { class: "settings-hint", "Off: no language model is contacted." }
                            }
                        }
                        if on {
                            p { class: "settings-note", "The Assistant talks to a model server that is already running, such as LM Studio or Ollama. PromptWaffle does not start one. Your words and the page or prompt you work on go only to the server you choose." }
                            for (name, address, added) in a.settings.server_list() {
                                {server_block(ui, &a, name, address, added)}
                            }
                            div { class: "settings-buttons",
                                button { id: "settingsAssistantLook", class: "generate-btn", onclick: move |_| crate::assistant::look_at_servers(ui), "Look again" }
                            }
                            h5 { class: "settings-sub", "Add a server" }
                            div { class: "settings-row llm-add",
                                input { id: "settingsServerName", r#type: "text", placeholder: "Name", value: "{new_name}", oninput: move |e| new_name.set(e.value()) }
                                input {
                                    id: "settingsServerAddress", r#type: "text", spellcheck: "false", placeholder: "http://192.168.1.20:1234/v1",
                                    value: "{new_address}", oninput: move |e| new_address.set(e.value()),
                                }
                                button {
                                    id: "settingsServerAdd", class: "generate-btn",
                                    disabled: new_address.read().trim().is_empty(),
                                    onclick: move |_| {
                                        crate::assistant::add_server(ui, &new_name.peek(), &new_address.peek());
                                        new_name.set(String::new());
                                        new_address.set(String::new());
                                    },
                                    "Add"
                                }
                            }
                            p { class: "settings-note", "Any server with an OpenAI-style API, on this computer or another one on your network." }
                            h5 { class: "settings-sub", "How the model answers" }
                            label { class: "settings-row",
                                span { "Let the model think first" }
                                input { id: "settingsAssistantThink", r#type: "checkbox", checked: a.settings.think, onchange: move |e| crate::assistant::set_think(ui, e.checked()) }
                                span { class: "settings-hint", "For a reasoning model. Off asks it to answer at once, which is much faster." }
                            }
                            label { class: "settings-row",
                                span { "Temperature" }
                                input {
                                    id: "settingsAssistantTemperature", r#type: "text", inputmode: "decimal", placeholder: "Server's own (0 to 2)",
                                    value: a.settings.temperature.map(|t| t.to_string()).unwrap_or_default(),
                                    onchange: move |e| crate::assistant::set_temperature(ui, &e.value()),
                                }
                            }
                            if !pw_core::assistant::key_allowed(&a.settings.address) {
                                p { class: "settings-note", "No API key is sent to the chosen server: a key goes only over https, or to this computer." }
                            } else if a.has_key {
                                div { class: "settings-row",
                                    span { "API key" }
                                    span { class: "settings-value", "Saved for this server" }
                                    button { id: "settingsAssistantKeyRemove", class: "generate-btn", onclick: move |_| crate::assistant::remove_key(ui), "Remove key" }
                                }
                            } else {
                                label { class: "settings-row",
                                    span { "API key" }
                                    input { id: "settingsAssistantKey", r#type: "password", autocomplete: "off", placeholder: "Only if the server asks for one", value: "{key_draft}", oninput: move |e| key_draft.set(e.value()) }
                                    button {
                                        id: "settingsAssistantKeySave", class: "generate-btn",
                                        disabled: key_draft.read().trim().is_empty(),
                                        title: "Kept in this computer's credential store, not in PromptWaffle's data folder, and sent to this server only",
                                        onclick: move |_| {
                                            let key = key_draft.peek().clone();
                                            if crate::assistant::save_key(ui, &key) {
                                                key_draft.set(String::new());
                                            }
                                        },
                                        "Save key"
                                    }
                                }
                            }
                            label { class: "settings-row",
                                span { "Free the graphics card" }
                                input {
                                    id: "settingsAssistantUnload", r#type: "checkbox", checked: a.settings.unload,
                                    onchange: move |e| crate::assistant::set_unload(ui, e.checked()),
                                }
                                span { class: "settings-hint", "Unload the model when it has finished writing and when Generate is pressed, so ComfyUI has the card (LM Studio and Ollama); the next message loads it again" }
                                button { id: "settingsAssistantUnloadNow", class: "generate-btn", onclick: move |_| crate::assistant::unload_now(ui), "Unload now" }
                            }
                            div { class: "settings-row",
                                span { "Tasks" }
                                button { id: "settingsAssistantTasks", class: "generate-btn", title: "Each text file in this folder is a task: edit them or add your own", onclick: move |_| crate::assistant::open_tasks_folder(ui), "Open tasks folder" }
                            }
                            if !said.is_empty() {
                                p { class: if failed { "settings-note failed" } else { "settings-note" }, role: "status", "{said}" }
                            }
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
                        h4 { "Version" }
                        div { class: "settings-row",
                            span { "This version" }
                            span { class: "settings-value", {crate::ui::VERSION} }
                            button {
                                id: "settingsReleases", class: "generate-btn",
                                title: "Open the releases page in your browser",
                                onclick: move |_| crate::ui::open_releases(ui),
                                "Releases page"
                            }
                        }
                        p { class: "settings-note", "PromptWaffle does not look for updates or install them. To update, close it and run update.bat in its folder. The releases page says what is new. Your library is kept." }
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
