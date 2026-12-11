//! The Assistant panel: a chat with a local model that writes comic scripts.
//! The model changes nothing in the library; a script it writes is checked
//! by the importer and becomes a comic only when the user presses Import.

use crate::icons::Icon;
use crate::ui::Ui;
use dioxus::prelude::*;
use pw_core::assistant::{self, Message, Settings};
use pw_core::{comic_projects, comic_script};
use serde_json::Value;
use std::io::BufRead;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// One entry of the conversation as shown.
#[derive(Clone, PartialEq)]
pub enum Turn {
    User(String),
    Reply(Reply),
    /// A request that failed: the server could not be reached, or refused.
    Problem(String),
}

#[derive(Clone, PartialEq)]
pub struct Reply {
    /// Everything the model wrote, as sent back to it on the next turn.
    text: String,
    /// The script found in it.
    script: String,
    /// "2 pages · 7 panels", or the importer's "Line N — reason".
    check: Result<String, String>,
    /// How many times the importer's refusal was sent back first.
    retries: usize,
    /// Layout lines taken out because they did not match their panels.
    layouts_dropped: usize,
    /// The comic made from it, once imported; or the page revised with it.
    imported: bool,
    /// The id of the page this is a revision of; None for a new comic.
    page: Option<String>,
    /// The answer of a task on the board's prompt: text for a card, not a script.
    card: bool,
    /// The id of the card that answer was written for and can replace.
    target: Option<String>,
    /// A list of findings to read: nothing to import, apply or add.
    note: bool,
}

/// The `task` that checks the open page's render against its script.
const CHECK: &str = "check render";

/// The `task` that revises the open page.
const REVISE: &str = "revise page";

#[derive(Clone, Default)]
pub struct Assistant {
    pub open: bool,
    /// Whether the model server answered the last check; None when the
    /// Assistant is off or it has not been asked.
    pub online: Option<bool>,
    pub settings: Settings,
    /// The connection fields are showing.
    editing: bool,
    /// Model names the server listed at the last test.
    models: Vec<String>,
    status: String,
    failed: bool,
    busy: bool,
    /// Counts requests; a reply to an older one (stopped, cleared) is dropped.
    run: u64,
    turns: Vec<Turn>,
    /// Ids of the library characters the script is to be written for.
    cast: Vec<String>,
    /// The comic whose look the script is to keep; empty leaves it to the model.
    look: String,
    /// The turn whose script is open in the import dialog.
    reviewing: Option<usize>,
    /// A key is saved for the current address.
    has_key: bool,
    /// The card a prompt task works on and replaces, as (id, text); None
    /// for the whole prompt.
    card: Option<(String, String)>,
    /// The chosen task: "" writes a new comic, `REVISE` revises the Comic
    /// view's open page, anything else is the id of a task file.
    task: String,
    /// The answer so far, while it is being written.
    partial: String,
    /// Set to end the running request: its connection is closed, which is
    /// what makes the server stop writing.
    cancel: Option<Arc<AtomicBool>>,
}

impl Assistant {
    /// Give up the running request, if any.
    fn halt(&mut self) {
        if let Some(cancel) = self.cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        self.run += 1;
        self.busy = false;
        self.partial.clear();
    }

    pub fn load(data: &std::path::Path) -> Assistant {
        let settings = Settings::load(data);
        if settings.enabled {
            let _ = assistant::seed_tasks(data);
        }
        Assistant { editing: settings.model.is_empty(), has_key: settings.enabled && has_key(&settings.address), settings, ..Default::default() }
    }
}

/// Local models answer slowly, more so while ComfyUI holds the card.
fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(600)))
        .http_status_as_error(false)
        .build()
        .into()
}

fn read(address: &str, sent: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Value, String> {
    let at = pw_core::comfy::base(address);
    let text = sent
        .and_then(|mut r| r.body_mut().read_to_string())
        .map_err(|e| format!("Could not reach a model server at {at}: {e}"))?;
    serde_json::from_str(&text).map_err(|_| format!("{at} did not answer as a model server does."))
}

/// The system's credential store entry for a server's API key (Windows
/// Credential Manager, macOS Keychain). The key is never written to the
/// data folder.
fn key_entry(address: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new("PromptWaffle assistant", &pw_core::comfy::base(address)).map_err(|e| e.to_string())
}

/// The key to send to `address`: the one saved for it, and only where
/// `key_allowed`.
fn key_for(address: &str) -> Option<String> {
    if !assistant::key_allowed(address) {
        return None;
    }
    key_entry(address).ok()?.get_password().ok().filter(|key| !key.is_empty())
}

/// One round of the Assistant's status light (see
/// `generate::use_status_lights`). Off, no server is asked; a server on
/// another machine is asked only while the panel is open.
pub async fn check_online(mut ui: Ui) {
    let (enabled, open, address) = {
        let a = ui.assistant.peek();
        (a.settings.enabled, a.open, a.settings.address.clone())
    };
    let here = assistant::key_allowed(&address) && !assistant::url(&address, "").starts_with("https://");
    let online = if !enabled {
        None
    } else if here || open {
        let asked = address.clone();
        let answered = tokio::task::spawn_blocking(move || {
            let agent: ureq::Agent = ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(3)))
                .http_status_as_error(false)
                .build()
                .into();
            let mut ask = agent.get(&assistant::url(&asked, "/models"));
            if let Some(key) = key_for(&asked) {
                ask = ask.header("Authorization", format!("Bearer {key}"));
            }
            read(&asked, ask.call()).is_ok()
        })
        .await
        .unwrap_or(false);
        Some(answered)
    } else {
        return;
    };
    if ui.assistant.peek().settings.address == address && ui.assistant.peek().online != online {
        ui.assistant.write().online = online;
    }
}

fn list_models(address: &str) -> Result<Vec<String>, String> {
    let mut ask = agent().get(&assistant::url(address, "/models"));
    if let Some(key) = key_for(address) {
        ask = ask.header("Authorization", format!("Bearer {key}"));
    }
    let answer = read(address, ask.call())?;
    Ok(assistant::models(&answer))
}

/// What a running request reports as it goes.
enum Heard {
    /// More of the answer.
    Text(String),
    /// The model is thinking; roughly this many words so far.
    Thinking(usize),
}

/// Ask for an answer and hand each piece to `heard` as it arrives. Ends
/// early, closing the connection, once `cancel` is set. A server that
/// answers in one piece all the same is read as such.
fn chat(address: &str, model: &str, think: bool, temperature: Option<f64>, messages: &[Message], cancel: &AtomicBool, heard: impl Fn(Heard)) -> Result<String, String> {
    let at = pw_core::comfy::base(address);
    let mut ask = agent().post(&assistant::url(address, "/chat/completions")).header("Content-Type", "application/json");
    if let Some(key) = key_for(address) {
        ask = ask.header("Authorization", format!("Bearer {key}"));
    }
    let mut response = ask
        .send(assistant::request(model, messages, think, temperature).to_string())
        .map_err(|e| format!("Could not reach a model server at {at}: {e}"))?;
    let (mut text, mut plain, mut streamed, mut thought) = (String::new(), String::new(), false, 0);
    for line in std::io::BufReader::new(response.body_mut().as_reader()).lines() {
        if cancel.load(Ordering::Relaxed) {
            return Err("Stopped.".into());
        }
        let line = line.map_err(|e| format!("The answer from {at} broke off: {e}"))?;
        match assistant::piece(&line) {
            Some(assistant::Piece::Text(more)) => {
                streamed = true;
                text.push_str(&more);
                heard(Heard::Text(more));
            }
            Some(assistant::Piece::Thinking(more)) => {
                streamed = true;
                thought += more.split_whitespace().count().max(1);
                heard(Heard::Thinking(thought));
            }
            Some(assistant::Piece::Done) => break,
            Some(assistant::Piece::Problem(reason)) => return Err(reason),
            None if !streamed => plain.push_str(&line),
            None => {}
        }
    }
    if streamed {
        let text = assistant::without_thinking(&text);
        return if text.is_empty() { Err("The model answered with nothing.".into()) } else { Ok(text) };
    }
    assistant::reply(&serde_json::from_str(&plain).map_err(|_| format!("{at} did not answer as a model server does."))?)
}

fn say(mut ui: Ui, status: impl Into<String>, failed: bool) {
    let mut a = ui.assistant.write();
    a.status = status.into();
    a.failed = failed;
}

fn save_settings(mut ui: Ui) {
    let saved = ui.assistant.peek().settings.save(&ui.data.peek());
    if let Err(e) = saved {
        ui.toast("error", format!("Could not save the Assistant settings: {e}"));
    }
}

/// Save `key` for the current server in the system's credential store.
fn save_key(mut ui: Ui, key: &str) -> bool {
    let address = ui.assistant.peek().settings.address.clone();
    match key_entry(&address).and_then(|entry| entry.set_password(key.trim()).map_err(|e| e.to_string())) {
        Ok(()) => {
            ui.assistant.write().has_key = true;
            say(ui, "Key saved in this computer's credential store, for this address only.", false);
            true
        }
        Err(e) => {
            say(ui, format!("The key could not be saved: {e}"), true);
            false
        }
    }
}

fn remove_key(mut ui: Ui) {
    let address = ui.assistant.peek().settings.address.clone();
    match key_entry(&address).and_then(|entry| entry.delete_credential().map_err(|e| e.to_string())) {
        Ok(()) => {
            ui.assistant.write().has_key = false;
            say(ui, "Key removed.", false);
        }
        Err(e) => say(ui, format!("The key could not be removed: {e}"), true),
    }
}

/// Whether a key is saved for `address`.
fn has_key(address: &str) -> bool {
    key_entry(address).is_ok_and(|entry| entry.get_password().is_ok())
}

/// Ask the server which models it has; the first is chosen when none is.
fn test_connection(mut ui: Ui) {
    let address = ui.assistant.peek().settings.address.clone();
    say(ui, "Asking the server for its models…", false);
    spawn(async move {
        let asked = address.clone();
        let listed = tokio::task::spawn_blocking(move || list_models(&asked)).await;
        // The address was edited meanwhile: this answer is about another server.
        if ui.assistant.peek().settings.address != address {
            return;
        }
        match listed {
            Ok(Ok(models)) if models.is_empty() => say(ui, "Connected, but the server lists no models. Load one there first.", true),
            Ok(Ok(models)) => {
                let count = models.len();
                {
                    let mut a = ui.assistant.write();
                    if !models.contains(&a.settings.model) {
                        a.settings.model = models[0].clone();
                    }
                    a.models = models;
                    a.settings.remember();
                    // Connected with a model chosen: make room for the chat.
                    a.editing = false;
                }
                save_settings(ui);
                say(ui, format!("Connected: {count} model{}.", if count == 1 { "" } else { "s" }), false);
            }
            Ok(Err(e)) => say(ui, e, true),
            Err(e) => say(ui, e.to_string(), true),
        }
    });
}

/// The Comic view's open page as the model is to see it: its id, its panel
/// count, and the page written as a script.
fn open_page(library: &std::path::Path) -> Option<(String, usize, String)> {
    let id = comic_projects::active(library);
    let data = comic_projects::data_for(library, &id)?;
    let page = pw_core::comic::load_page(&data);
    let title = comic_projects::list(library).into_iter().find(|(known, _)| *known == id).map_or_else(String::new, |(_, title)| title);
    let script = comic_script::write_page(&title, &pw_core::comic::load_comic(&data).style, &page);
    Some((page.id().to_string(), page.layout.panels.len(), script))
}

/// The render the open page shows (the chosen one, else the newest), as a
/// `data:` URL for a vision model, and whether it is lettered.
fn open_render(library: &std::path::Path) -> Option<(String, bool)> {
    use base64::Engine;
    let data = comic_projects::data_for(library, &comic_projects::active(library))?;
    let page = pw_core::comic::load_page(&data);
    let renders = pw_core::comic::renders(&data, page.id());
    let id = page.preferred_render.clone().or_else(|| renders.first().map(|render| render.id.clone()))?;
    use pw_core::comic::Output;
    let lettered = !renders.iter().any(|render| render.id == id && matches!(render.output, Output::Art | Output::CleanArt));
    let (file, mime) = pw_core::comic::render_image(&data, page.id(), &id)?;
    Some((format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(std::fs::read(file).ok()?)), lettered))
}

/// Ask the server to unload `model`, freeing its memory. LM Studio and
/// Ollama each have their own way; other servers have none.
pub(crate) fn unload(address: &str, model: &str) -> Result<&'static str, String> {
    let root = assistant::server_root(address);
    let key = key_for(address);
    let json_of = |sent: Result<ureq::http::Response<ureq::Body>, ureq::Error>| sent.ok().and_then(|mut r| r.body_mut().read_to_string().ok()).and_then(|text| serde_json::from_str::<Value>(&text).ok());
    let get = |path: &str| {
        let ask = agent().get(&format!("{root}{path}"));
        json_of(match &key { Some(key) => ask.header("Authorization", format!("Bearer {key}")).call(), None => ask.call() })
    };
    let post = |path: &str, body: Value| {
        let ask = agent().post(&format!("{root}{path}")).header("Content-Type", "application/json");
        json_of(match &key { Some(key) => ask.header("Authorization", format!("Bearer {key}")).send(body.to_string()), None => ask.send(body.to_string()) })
    };
    // LM Studio lists what is loaded and unloads by instance.
    if let Some(listed) = get("/api/v1/models").filter(|listed| listed["models"].is_array()) {
        let instances = assistant::loaded_instances(&listed, model);
        if instances.is_empty() {
            return Ok("The model was not loaded.");
        }
        for instance in instances {
            let answer = post("/api/v1/models/unload", serde_json::json!({"instance_id": instance})).ok_or("The server did not answer the request to unload.")?;
            if let Some(problem) = answer["error"]["message"].as_str() {
                return Err(problem.to_string());
            }
        }
        return Ok("Model unloaded. The next request loads it again.");
    }
    // Ollama lists what is loaded, and unloads a model asked to stay
    // loaded for no time.
    let Some(running) = get("/api/ps").filter(|running| running["models"].is_array()) else {
        return Err("This server has no way to unload a model that PromptWaffle knows; LM Studio and Ollama do.".into());
    };
    if !assistant::ollama_has_loaded(&running, model) {
        return Ok("The model was not loaded.");
    }
    let answer = post("/api/generate", serde_json::json!({"model": model, "keep_alive": 0})).ok_or("The server did not answer the request to unload.")?;
    match answer["error"].as_str() {
        Some(problem) => Err(problem.to_string()),
        None => Ok("Model unloaded. The next request loads it again."),
    }
}

/// For Generate: the server and model to unload first, when the user asked
/// for that and no answer is being written.
pub(crate) fn unload_before_generate(ui: Ui) -> Option<(String, String)> {
    let a = ui.assistant.peek();
    (a.settings.enabled && a.settings.unload && !a.busy && !a.settings.model.is_empty()).then(|| (a.settings.address.clone(), a.settings.model.clone()))
}

fn unload_now(ui: Ui) {
    // A server keeps a model loaded while it is answering, so an answer on
    // its way is stopped first.
    if ui.assistant.peek().busy {
        stop(ui);
    }
    let (address, model) = { let a = ui.assistant.peek(); (a.settings.address.clone(), a.settings.model.clone()) };
    say(ui, "Asking the server to unload the model…", false);
    spawn(async move {
        match tokio::task::spawn_blocking(move || unload(&address, &model)).await {
            Ok(Ok(done)) => say(ui, done, false),
            Ok(Err(e)) => say(ui, e, true),
            Err(e) => say(ui, e.to_string(), true),
        }
    });
}

/// "2 pages · 7 panels" for a script the importer reads, else its refusal.
/// A revision must also be one page with `revising` panels.
fn check(script: &str, revising: Option<usize>) -> Result<String, String> {
    let parsed = comic_script::parse(script).map_err(|e| e.to_string())?;
    let pages = parsed.pages.len();
    let panels: usize = parsed.pages.iter().map(|page| page.layout.panels.len()).sum();
    if let Some(wanted) = revising {
        if pages != 1 || panels != wanted {
            return Err(format!("A revision of this page must be one page with {wanted} panel{}; this has {pages} page{} and {panels} panel{}", if wanted == 1 { "" } else { "s" }, if pages == 1 { "" } else { "s" }, if panels == 1 { "" } else { "s" }));
        }
        return Ok(format!("{panels} panel{}, same as the page", if panels == 1 { "" } else { "s" }));
    }
    Ok(format!(
        "{pages} page{} · {panels} panel{}",
        if pages == 1 { "" } else { "s" },
        if panels == 1 { "" } else { "s" }
    ))
}

/// The chosen characters as (id, name, look), in the library's order.
fn chosen_cast(ui: Ui) -> Vec<(String, String, String)> {
    let chosen = ui.assistant.peek().cast.clone();
    if chosen.is_empty() {
        return Vec::new();
    }
    pw_core::characters::load(&ui.data.peek())
        .iter()
        .filter(|c| chosen.iter().any(|id| id == c.id()) && !c.get("name").trim().is_empty())
        .map(|c| (c.id().to_string(), c.get("name").trim().to_string(), pw_core::comic::look(c)))
        .collect()
}

/// The comics that have a look written, as (id, title, look).
fn looks(library: &std::path::Path) -> Vec<(String, String, String)> {
    comic_projects::list(library)
        .into_iter()
        .filter_map(|(id, title)| {
            let look = pw_core::comic::load_comic(&comic_projects::data_for(library, &id)?).style;
            (!look.trim().is_empty()).then_some((id, title, look))
        })
        .collect()
}

/// Send the conversation with `text` added, and show what comes back. A
/// script the importer refuses goes back to the model with the reason.
fn send(mut ui: Ui, text: String) {
    let chosen = ui.assistant.peek().task.clone();
    let on_prompt = assistant::tasks(&ui.data.peek()).into_iter().find(|task| task.id == chosen);
    let card = if on_prompt.is_some() { ui.assistant.peek().card.clone() } else { None };
    let prompt = if let Some((_, text)) = &card {
        text.clone()
    } else {
        let boards = ui.boards.peek();
        boards.get(&ui.active_board_id.peek()).map(|b| pw_core::board::compiled_text(&boards.compiled(b))).unwrap_or_default()
    };
    let target = card.map(|(id, _)| id);
    // A task on the prompt needs no words of the user's own.
    let checking = chosen == CHECK && *ui.comic_view.peek();
    let (picture, lettered) = match if checking { open_render(&ui.data.peek()) } else { None } {
        Some((picture, lettered)) => (Some(picture), lettered),
        None => (None, true),
    };
    if checking && picture.is_none() {
        return say(ui, "This page has no render to check. Generate or import one first.", true);
    }
    let text = match text.trim() {
        "" if on_prompt.is_some() => "Go ahead.".to_string(),
        "" if checking => "Check the page.".to_string(),
        text => text.to_string(),
    };
    let rules = assistant::script_rules(&ui.data.peek());
    let cast: Vec<(String, String)> = chosen_cast(ui).into_iter().map(|(_, name, look)| (name, look)).collect();
    let look = {
        let id = ui.assistant.peek().look.clone();
        looks(&ui.data.peek()).into_iter().find(|(known, ..)| *known == id).map_or_else(String::new, |(.., look)| look)
    };
    let revising = (chosen == REVISE && *ui.comic_view.peek()).then(|| open_page(&ui.data.peek())).flatten();
    let page_script = if checking { open_page(&ui.data.peek()).map(|(.., script)| script).unwrap_or_default() } else { String::new() };
    let (address, model, mut messages, run) = {
        let mut a = ui.assistant.write();
        if text.is_empty() || a.busy || !a.settings.enabled {
            return;
        }
        if a.settings.model.is_empty() {
            a.editing = true;
            a.status = "Choose a model first.".into();
            a.failed = true;
            return;
        }
        a.turns.push(Turn::User(text));
        a.busy = true;
        a.run += 1;
        a.partial.clear();
        a.status = "Writing…".into();
        a.failed = false;
        let mut instructions = match &on_prompt {
            _ if checking => assistant::render_check_instructions(&page_script, lettered),
            Some(task) => assistant::task_instructions(task, &prompt),
            None => rules + &assistant::library_note(&cast, &look),
        };
        if let Some((_, panels, script)) = &revising {
            instructions.push_str(&assistant::revision_note(script, *panels));
        }
        let mut messages = vec![Message { role: "system", content: instructions, image: None }];
        messages.extend(a.turns.iter().filter_map(|turn| match turn {
            Turn::User(text) => Some(Message { role: "user", content: text.clone(), image: None }),
            Turn::Reply(reply) => Some(Message { role: "assistant", content: reply.text.clone(), image: None }),
            Turn::Problem(_) => None,
        }));
        // The picture goes with the newest words only.
        if let Some(last) = messages.iter_mut().rev().find(|m| m.role == "user") {
            last.image = picture;
        }
        (a.settings.address.clone(), a.settings.model.clone(), messages, a.run)
    };
    // Run for the lifetime of the app state, even if the panel closes.
    dioxus::core::Runtime::current().spawn(ui.assistant.origin_scope(), async move {
        let mut retries = 0;
        let turn = loop {
            let (a, m, sent) = (address.clone(), model.clone(), messages.clone());
            let cancel = Arc::new(AtomicBool::new(false));
            let (heard, mut pieces) = tokio::sync::mpsc::unbounded_channel::<Heard>();
            let (think, temperature) = (ui.assistant.peek().settings.think, ui.assistant.peek().settings.temperature);
            {
                let mut state = ui.assistant.write();
                if state.run != run {
                    return;
                }
                state.cancel = Some(cancel.clone());
                state.partial.clear();
            }
            let asked = tokio::task::spawn_blocking(move || chat(&a, &m, think, temperature, &sent, &cancel, |piece| { let _ = heard.send(piece); }));
            // Ends when the request does: its sender is dropped with it.
            let mut so_far = String::new();
            while let Some(piece) = pieces.recv().await {
                if ui.assistant.peek().run != run {
                    continue;
                }
                match piece {
                    Heard::Text(more) => {
                        so_far.push_str(&more);
                        let mut state = ui.assistant.write();
                        state.partial = assistant::without_thinking(&so_far);
                        if state.status.starts_with("Thinking") {
                            state.status = "Writing…".into();
                        }
                    }
                    // Every 25th word is often enough for a counter.
                    Heard::Thinking(words) if words % 25 == 0 => say(ui, format!("Thinking… {words} words so far."), false),
                    Heard::Thinking(_) => {}
                }
            }
            let answer = asked.await;
            if ui.assistant.peek().run != run {
                return;
            }
            ui.assistant.write().partial.clear();
            let text = match answer {
                Ok(Ok(text)) => text,
                Ok(Err(e)) => break Turn::Problem(e),
                Err(e) => break Turn::Problem(e.to_string()),
            };
            if checking {
                let script = assistant::without_thinking(&text).trim().to_string();
                break Turn::Reply(Reply { text, script, check: Ok(String::new()), retries: 0, layouts_dropped: 0, imported: false, page: None, card: false, target: None, note: true });
            }
            if on_prompt.is_some() {
                let script = assistant::answer_text(&text);
                break Turn::Reply(Reply { text, script, check: Ok(String::new()), retries: 0, layouts_dropped: 0, imported: false, page: None, card: true, target: target.clone(), note: false });
            }
            let (script, layouts_dropped) = assistant::without_bad_layouts(&assistant::script_in(&text));
            let check = check(&script, revising.as_ref().map(|(_, panels, _)| *panels));
            if let (Err(problem), true) = (&check, retries < assistant::SCRIPT_RETRIES) {
                retries += 1;
                messages.push(Message { role: "assistant", content: text, image: None });
                messages.push(Message { role: "user", content: assistant::refusal(problem), image: None });
                say(ui, format!("The importer refused the script ({problem}). Asking for a fix, try {retries} of {}…", assistant::SCRIPT_RETRIES), false);
                continue;
            }
            break Turn::Reply(Reply { text, script, check, retries, layouts_dropped, imported: false, page: revising.as_ref().map(|(id, ..)| id.clone()), card: false, target: None, note: false });
        };
        let mut a = ui.assistant.write();
        a.failed = matches!(turn, Turn::Problem(_));
        a.status = String::new();
        a.turns.push(turn);
        a.busy = false;
        a.cancel = None;
    });
}

/// End the running request: its connection is closed, so the server stops
/// writing, and nothing of its answer is kept.
fn stop(mut ui: Ui) {
    let mut a = ui.assistant.write();
    a.halt();
    a.status = "Stopped.".into();
    a.failed = false;
}

/// A card's Assistant button: open the panel on a task for that card alone.
pub(crate) fn ask_about_card(mut ui: Ui, id: &str, text: &str) {
    let tasks = assistant::tasks(&ui.data.peek());
    let Some(first) = tasks.first() else {
        return ui.toast("info", "There are no tasks. Add one with “Open tasks folder” in the Assistant's settings.");
    };
    ui.gen.write().open = false;
    let mut a = ui.assistant.write();
    a.halt();
    a.open = true;
    a.card = Some((id.to_string(), text.to_string()));
    if !tasks.iter().any(|task| task.id == a.task) {
        a.task = first.id.clone();
    }
    a.turns.clear();
    a.status = String::new();
}

/// Put the answer of turn `index` in place of the card it was written for.
fn replace_card(mut ui: Ui, index: usize) {
    let Some(Turn::Reply(reply)) = ui.assistant.peek().turns.get(index).cloned() else { return };
    let Some(id) = reply.target else { return };
    if crate::board::set_card_text(ui, &id, &reply.script) {
        let mut a = ui.assistant.write();
        if let Some(Turn::Reply(reply)) = a.turns.get_mut(index) {
            reply.imported = true;
        }
        // The next answer starts from the card as it now reads.
        if let Some(card) = a.card.as_mut().filter(|(card, _)| *card == id) {
            card.1 = reply.script.clone();
        }
        drop(a);
        ui.toast("success", "Card text replaced. Press Ctrl+Z to undo.");
    }
}

/// Put the answer of turn `index` on the board: a new snippet in the
/// "Assistant" folder, added as a card. The cards it was made from stay.
fn add_card(mut ui: Ui, index: usize) {
    let Some(Turn::Reply(reply)) = ui.assistant.peek().turns.get(index).cloned() else { return };
    if let Some(snippet) = ui.try_write(|store| store.create_snippet("Assistant", &reply.script, "assistant")) {
        crate::board::add_to_board(ui, &snippet);
        if let Some(Turn::Reply(reply)) = ui.assistant.write().turns.get_mut(index) {
            reply.imported = true;
        }
        ui.toast("success", "Added to the board as a card. Undo takes it off again.");
    }
}

/// Show the tasks folder in the system's file manager.
fn open_tasks_folder(mut ui: Ui) {
    let data = ui.data.peek().clone();
    if let Err(e) = assistant::seed_tasks(&data) {
        return ui.toast("error", format!("The tasks folder could not be made: {e}"));
    }
    let program = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    if let Err(e) = std::process::Command::new(program).arg(assistant::tasks_dir(&data)).spawn() {
        ui.toast("error", format!("The tasks folder could not be opened: {e}"));
    }
}

/// Hand the revision of turn `index` to the Comic view, which puts it on its
/// open page if that is still the page it was written for.
fn apply(mut ui: Ui, index: usize) {
    let Some(Turn::Reply(reply)) = ui.assistant.peek().turns.get(index).cloned() else { return };
    let Some(page) = reply.page else { return };
    if !*ui.comic_view.peek() {
        return ui.toast("error", "Open the Comic view on the page this revision was written for, then apply it.");
    }
    match comic_script::parse(&reply.script) {
        Ok(mut script) if !script.pages.is_empty() => ui.page_revision.set(Some((page, script.pages.remove(0), index))),
        Ok(_) => {}
        Err(e) => ui.toast("error", e.to_string()),
    }
}

/// The Comic view put the revision of turn `index` on its page.
pub(crate) fn applied(mut ui: Ui, index: usize) {
    if let Some(Turn::Reply(reply)) = ui.assistant.write().turns.get_mut(index) {
        reply.imported = true;
    }
}

/// A comic was made in the import dialog from the script of turn `index`:
/// give its pages their cast, and open it.
fn imported(mut ui: Ui, index: usize, id: String) {
    let library = ui.data.peek().clone();
    let cast = chosen_cast(ui);
    // A chosen character named on a page joins that page's cast, so the
    // page's prompt carries their appearance without more clicks.
    let mut linked = std::collections::BTreeSet::new();
    if let Some(data) = comic_projects::data_for(&library, &id).filter(|_| !cast.is_empty()) {
        for mut page in pw_core::comic::pages(&data) {
            let mut said = String::new();
            for panel in 0..page.layout.panels.len() {
                said.push_str(page.text(panel));
                for item in page.lettering(panel) {
                    said.push_str(&format!("\n{}\n{}\n", item.speaker, item.text));
                }
                said.push('\n');
            }
            let mut changed = false;
            for (id, name, _) in &cast {
                if assistant::named_in(&said, name) && page.cast_add(id) {
                    linked.insert(name.clone());
                    changed = true;
                }
            }
            if changed {
                if let Err(e) = pw_core::comic::save_page(&data, &page) {
                    ui.toast("error", format!("The cast of {} could not be saved: {e}", page.name));
                }
            }
        }
    }
    if let Err(e) = comic_projects::set_active(&library, &id) {
        ui.toast("error", e.to_string());
    }
    let title = comic_projects::list(&library).into_iter().find(|(known, _)| *known == id).map_or_else(String::new, |(_, title)| title);
    {
        let mut a = ui.assistant.write();
        a.reviewing = None;
        if let Some(Turn::Reply(reply)) = a.turns.get_mut(index) {
            reply.imported = true;
        }
    }
    let linked = if linked.is_empty() {
        String::new()
    } else {
        format!(" In its cast: {}.", linked.into_iter().collect::<Vec<_>>().join(", "))
    };
    ui.open_comic.set(Some(id));
    ui.workflow_view.set(false);
    ui.comic_view.set(true);
    ui.toast("success", format!("Comic “{title}” created.{linked} Delete it from the Comic menu if you do not want it."));
}

/// The toolbar button that shows or hides the panel.
#[component]
pub fn AssistantButton() -> Element {
    let mut ui = use_context::<Ui>();
    let open = ui.assistant.read().open && !ui.gen.read().open;
    let enabled = ui.assistant.read().settings.enabled;
    let online = ui.assistant.read().online;
    let at = pw_core::comfy::base(&ui.assistant.read().settings.address);
    let title = match online {
        Some(true) => format!("Write a comic script with a language model. The model server is answering at {at}."),
        Some(false) => format!("Write a comic script with a language model. Nothing is answering at {at}: start the model server, or change the address in this panel."),
        None => "Write a comic script with a local language model".to_string(),
    };
    rsx! {
        button {
            id: "assistantToggleBtn",
            class: if open { "control-btn active" } else { "control-btn" },
            title,
            aria_pressed: "{open}",
            onclick: move |_| {
                ui.assistant.write().open = !open;
                // The two panels share one place.
                if !open {
                    ui.gen.write().open = false;
                }
            },
            Icon { name: "message-square" }
            " "
            span { "Assistant" }
            // Off, the Assistant asks no server, so it has no light.
            if enabled {
                {crate::generate::light(online)}
            }
        }
    }
}

#[component]
pub fn AssistantPanel() -> Element {
    let mut ui = use_context::<Ui>();
    let mut draft = use_signal(String::new);
    // A key being typed; it leaves this field only for the credential store.
    let mut key_draft = use_signal(String::new);
    let a = ui.assistant.read().clone();
    let shown = a.open && !ui.gen.read().open;
    let count = a.turns.len() + a.partial.len();
    // The library's lists are read when the panel opens, not on every word
    // of an answer.
    let open = use_memo(move || ui.assistant.read().open);
    let tasks = use_memo(move || if open() { assistant::tasks(&ui.data.read()) } else { Vec::new() });
    let people = use_memo(move || {
        if !open() {
            return Vec::new();
        }
        pw_core::characters::load(&ui.data.read())
            .iter()
            .filter(|c| !c.get("name").trim().is_empty())
            .map(|c| (c.id().to_string(), c.get("name").trim().to_string()))
            .collect::<Vec<_>>()
    });
    let comics = use_memo(move || if open() { looks(&ui.data.read()) } else { Vec::new() });
    use_effect(use_reactive!(|(count, shown)| {
        if shown && count > 0 {
            let _ = document::eval("requestAnimationFrame(() => { for (const id of ['assistantPartial', 'assistantTurns']) { const l = document.getElementById(id); if (l) l.scrollTop = l.scrollHeight; } })");
        }
    }));
    if !shown {
        return rsx! {};
    }
    let on = a.settings.enabled;
    let in_comic = *ui.comic_view.read();
    let revising = a.task == REVISE && in_comic;
    let on_prompt = tasks.read().iter().any(|task| task.id == a.task);
    let checking = a.task == CHECK && in_comic;
    let mut submit = move || {
        let text = draft.peek().clone();
        let wordless = ui.assistant.peek().task == CHECK || tasks.peek().iter().any(|task| task.id == ui.assistant.peek().task);
        if (wordless || !text.trim().is_empty()) && !ui.assistant.peek().busy {
            draft.set(String::new());
            send(ui, text);
        }
    };
    rsx! {
        aside { id: "assistantPanel", class: "generate-panel assistant-panel", aria_label: "Assistant",
            if let Some((index, script)) = a.reviewing.and_then(|i| match a.turns.get(i) { Some(Turn::Reply(reply)) => Some((i, reply.script.clone())), _ => None }) {
                crate::comic_production::ImportScript {
                    library: ui.data.peek().clone(),
                    initial: script,
                    cancel: move |_| ui.assistant.write().reviewing = None,
                    imported: move |id| imported(ui, index, id),
                }
            }
            div { class: "generate-head",
                h3 { "Assistant" }
                div { class: "assistant-head-actions",
                    if on {
                        button {
                            id: "assistantSettingsBtn",
                            class: "generate-close",
                            title: "Connection settings",
                            aria_label: "Connection settings",
                            aria_expanded: "{a.editing}",
                            onclick: move |_| { let mut a = ui.assistant.write(); a.editing = !a.editing; },
                            Icon { name: "settings" }
                        }
                    }
                    button {
                        class: "generate-close",
                        title: "Hide the Assistant panel",
                        aria_label: "Hide the Assistant panel",
                        onclick: move |_| ui.assistant.write().open = false,
                        Icon { name: "x" }
                    }
                }
            }
            label { class: "generate-check",
                input {
                    id: "assistantEnabled",
                    r#type: "checkbox",
                    checked: on,
                    onchange: move |e| {
                        {
                            let mut a = ui.assistant.write();
                            a.settings.enabled = e.checked();
                            // Off ends a request on its way.
                            if !a.settings.enabled {
                                a.halt();
                                a.status = String::new();
                            }
                        }
                        if e.checked() {
                            let known = has_key(&ui.assistant.peek().settings.address);
                            ui.assistant.write().has_key = known;
                            let _ = assistant::seed_tasks(&ui.data.peek());
                        }
                        save_settings(ui);
                    },
                }
                span { "LLM assist" }
            }
            if !on {
                p { class: "generate-note",
                    "Off: PromptWaffle contacts no language model. Turn it on to write comic scripts with a model running on this computer or another one on your network (Ollama, LM Studio, llama.cpp)."
                }
            } else {
                if a.editing {
                    label { class: "generate-field",
                        span { "Model server address" }
                        input {
                            id: "assistantAddress",
                            r#type: "text",
                            value: "{a.settings.address}",
                            placeholder: assistant::DEFAULT_ADDRESS,
                            spellcheck: "false",
                            // Servers that answered before are offered as you type.
                            list: "assistantServers",
                            onchange: move |e| {
                                let v = e.value();
                                {
                                    let mut a = ui.assistant.write();
                                    a.settings.address = if v.trim().is_empty() { assistant::DEFAULT_ADDRESS.into() } else { v.trim().to_string() };
                                    a.models.clear();
                                    // A remembered server comes back with its model.
                                    if let Some(model) = a.settings.model_at(&a.settings.address).map(str::to_owned) {
                                        a.settings.model = model;
                                    }
                                    a.has_key = has_key(&a.settings.address);
                                }
                                key_draft.set(String::new());
                                save_settings(ui);
                            },
                        }
                        datalist { id: "assistantServers",
                            for (address, model) in a.settings.servers.iter() {
                                option { value: "{address}", "{model}" }
                            }
                        }
                    }
                    if a.settings.model_at(&a.settings.address).is_some() && a.settings.servers.len() > 1 {
                        button {
                            class: "generate-btn",
                            title: "Stop offering this address in the list",
                            onclick: move |_| {
                                {
                                    let mut a = ui.assistant.write();
                                    let address = a.settings.address.clone();
                                    a.settings.forget(&address);
                                }
                                save_settings(ui);
                            },
                            "Forget this server"
                        }
                    }
                    label { class: "generate-field",
                        span { "Model" }
                        if a.models.is_empty() {
                            input {
                                id: "assistantModel",
                                r#type: "text",
                                value: "{a.settings.model}",
                                placeholder: "qwen2.5:14b",
                                spellcheck: "false",
                                onchange: move |e| {
                                    ui.assistant.write().settings.model = e.value().trim().to_string();
                                    save_settings(ui);
                                },
                            }
                        } else {
                            select {
                                id: "assistantModel",
                                onchange: move |e| {
                                    ui.assistant.write().settings.model = e.value();
                                    save_settings(ui);
                                },
                                for name in a.models.iter() {
                                    option { value: "{name}", selected: *name == a.settings.model, "{name}" }
                                }
                            }
                        }
                    }
                    label { class: "generate-check",
                        input {
                            id: "assistantThink",
                            r#type: "checkbox",
                            checked: a.settings.think,
                            onchange: move |e| {
                                ui.assistant.write().settings.think = e.checked();
                                save_settings(ui);
                            },
                        }
                        span { "Let the model think first" }
                    }
                    p { class: "generate-note", "Only matters for a reasoning model, which can think for half a minute before it writes. Off asks it to answer at once." }
                    label { class: "generate-field",
                        span { "Temperature (0 to 2; empty leaves it to the server)" }
                        input {
                            id: "assistantTemperature",
                            r#type: "text",
                            inputmode: "decimal",
                            value: a.settings.temperature.map(|t| t.to_string()).unwrap_or_default(),
                            placeholder: "Server's own",
                            onchange: move |e| {
                                let typed = e.value();
                                let read = assistant::temperature(&typed);
                                ui.assistant.write().settings.temperature = read;
                                save_settings(ui);
                                if read.is_none() && !typed.trim().is_empty() {
                                    say(ui, "Temperature is a number from 0 to 2. Left to the server.", true);
                                }
                            },
                        }
                    }
                    if !assistant::key_allowed(&a.settings.address) {
                        p { class: "generate-note", "No API key is sent to this address: a key goes only over https, or to this computer." }
                    } else if a.has_key {
                        p { class: "assistant-card",
                            span { "An API key is saved for this address." }
                            button { id: "assistantKeyRemove", class: "generate-btn", onclick: move |_| remove_key(ui), "Remove key" }
                        }
                    } else {
                        label { class: "generate-field",
                            span { "API key (only if the server asks for one)" }
                            input {
                                id: "assistantKey",
                                r#type: "password",
                                autocomplete: "off",
                                value: "{key_draft}",
                                oninput: move |e| key_draft.set(e.value()),
                            }
                        }
                        if !key_draft.read().trim().is_empty() {
                            button {
                                id: "assistantKeySave",
                                class: "generate-btn",
                                title: "Kept in this computer's credential store, not in PromptWaffle's data folder, and sent to this address only",
                                onclick: move |_| {
                                    let key = key_draft.peek().clone();
                                    if save_key(ui, &key) {
                                        key_draft.set(String::new());
                                    }
                                },
                                "Save key"
                            }
                        }
                    }
                    label { class: "generate-check",
                        input {
                            id: "assistantUnload",
                            r#type: "checkbox",
                            checked: a.settings.unload,
                            onchange: move |e| {
                                ui.assistant.write().settings.unload = e.checked();
                                save_settings(ui);
                            },
                        }
                        span { "Unload the model when I press Generate" }
                    }
                    p { class: "assistant-card",
                        span { "Frees the graphics card for ComfyUI. LM Studio and Ollama only." }
                        button { id: "assistantUnloadNow", class: "generate-btn", onclick: move |_| unload_now(ui), "Unload now" }
                    }
                    button { id: "assistantTasksBtn", class: "generate-btn", title: "Each text file in this folder is a task: edit them or add your own", onclick: move |_| open_tasks_folder(ui),
                        "Open tasks folder"
                    }
                    button { id: "assistantTestBtn", class: "generate-btn", onclick: move |_| test_connection(ui),
                        "Test connection"
                    }
                    p { class: "generate-note",
                        "Any server that speaks the OpenAI chat format. Your words, the prompt or page you work on and the answer go only to this address."
                    }
                } else {
                    p { id: "assistantConnection", class: "generate-note",
                        {crate::generate::light(a.online)}
                        " "
                        if a.settings.model.is_empty() { "No model chosen" } else { "{a.settings.model}" }
                        " at {pw_core::comfy::base(&a.settings.address)}"
                        if a.online == Some(false) { ": not answering. Start the model server." }
                    }
                }
                label { class: "generate-field",
                    span { "Task" }
                    select {
                        id: "assistantTask",
                        onchange: move |e| {
                            // Another task is another conversation.
                            let mut a = ui.assistant.write();
                            a.halt();
                            a.task = e.value();
                            if !tasks.peek().iter().any(|task| task.id == a.task) {
                                a.card = None;
                            }
                            a.turns.clear();
                            a.status = String::new();
                        },
                        option { value: "", selected: !revising && !checking && !on_prompt, "Write a new comic" }
                        if in_comic {
                            option { value: REVISE, selected: revising, "Revise the open page" }
                            option { value: CHECK, selected: checking, "Check the page's render (vision model)" }
                        }
                        for task in tasks.read().iter() {
                            option { value: "{task.id}", selected: task.id == a.task, "{task.title}" }
                        }
                    }
                }
                if let Some((_, text)) = a.card.as_ref().filter(|_| on_prompt) {
                    p { id: "assistantCard", class: "assistant-card",
                        span { "On one card: “{text}”" }
                        button {
                            class: "generate-btn",
                            title: "Work on the board's whole prompt instead",
                            onclick: move |_| { let mut a = ui.assistant.write(); a.card = None; a.turns.clear(); },
                            "Whole prompt"
                        }
                    }
                }
                if !on_prompt && !checking && !people.read().is_empty() {
                    details { id: "assistantCast", class: "assistant-cast",
                        summary {
                            if a.cast.is_empty() { "Cast: none chosen" } else { "Cast: {a.cast.len()} chosen" }
                        }
                        p { class: "generate-note", "The script uses the names you tick, and each joins the cast of the pages that name them." }
                        div { class: "assistant-cast-list",
                            for (id, name) in people.read().iter().cloned() {
                                label { key: "{id}", class: "generate-check",
                                    input {
                                        r#type: "checkbox",
                                        checked: a.cast.contains(&id),
                                        onchange: move |e| {
                                            let mut a = ui.assistant.write();
                                            a.cast.retain(|c| *c != id);
                                            if e.checked() {
                                                a.cast.push(id.clone());
                                            }
                                        },
                                    }
                                    span { "{name}" }
                                }
                            }
                        }
                    }
                }
                if !on_prompt && !revising && !checking && !comics.read().is_empty() {
                    label { class: "generate-field",
                        span { "Look" }
                        select {
                            id: "assistantLook",
                            onchange: move |e| ui.assistant.write().look = e.value(),
                            option { value: "", selected: a.look.is_empty(), "The model's choice" }
                            for (id, title, _) in comics.read().iter() {
                                option { value: "{id}", selected: *id == a.look, "Same as {title}" }
                            }
                        }
                    }
                }
                div { id: "assistantTurns", class: "assistant-turns", aria_live: "polite",
                    if a.turns.is_empty() {
                        p { class: "generate-note",
                            if checking {
                                "Sends the open page's render and its script to the model, which lists what does not match: a missing panel or character, wrong lettering. It needs a model that can see pictures. Nothing is changed."
                            } else if on_prompt && a.card.is_some() {
                                "This task works on the one card named above. Press Send, or first say what you want from it. The card changes only when you press Replace card text, and Ctrl+Z puts it back."
                            } else if on_prompt {
                                "This task works on the prompt of the board that is open. Press Send, or first say what you want from it. The answer changes nothing until you press Add as card."
                            } else if revising {
                                "Say what should change on the open page. Its layout and the lettering you placed stay; the new words reach the page when you press Apply to page."
                            } else {
                                "Describe a comic: who, where, what happens, how many pages. The script is checked by the importer; nothing is added to your library until you review it and press Create comic."
                            }
                        }
                    }
                    for (index, turn) in a.turns.iter().enumerate() {
                        match turn {
                            Turn::User(text) => rsx! {
                                p { key: "{index}", class: "assistant-user", "{text}" }
                            },
                            Turn::Problem(text) => rsx! {
                                p { key: "{index}", class: "generate-status failed", role: "alert", "{text}" }
                            },
                            Turn::Reply(reply) => {
                                let script = reply.script.clone();
                                rsx! {
                                    div { key: "{index}", class: "assistant-reply",
                                        pre { class: "assistant-script", tabindex: "0", "{reply.script}" }
                                        match &reply.check {
                                            Ok(_) if reply.card || reply.note => rsx! {},
                                            Ok(size) => rsx! {
                                                p { class: "assistant-check",
                                                    if reply.page.is_some() { "Reads as a revision: {size}" } else { "Reads as a script: {size}" }
                                                    if reply.retries > 0 { " (after {reply.retries} fix)" }
                                                    if reply.layouts_dropped > 0 { ". A Layout line the importer could not use was left out; the app picks the layout." }
                                                }
                                            },
                                            Err(problem) => rsx! {
                                                p { class: "assistant-check failed", "Not importable: {problem}" }
                                            },
                                        }
                                        div { class: "assistant-reply-actions",
                                            if reply.card && reply.target.is_some() {
                                                button {
                                                    class: "generate-btn primary",
                                                    disabled: reply.imported,
                                                    title: "Put this text in the card; its snippet file stays as it is, and Ctrl+Z puts the old text back",
                                                    onclick: move |_| replace_card(ui, index),
                                                    if reply.imported { "Replaced" } else { "Replace card text" }
                                                }
                                            } else if reply.card {
                                                button {
                                                    class: "generate-btn primary",
                                                    disabled: reply.imported,
                                                    title: "Make a new card on the open board from this text; your other cards stay",
                                                    onclick: move |_| add_card(ui, index),
                                                    if reply.imported { "Added" } else { "Add as card" }
                                                }
                                            } else if reply.note {
                                            } else if reply.check.is_ok() && reply.page.is_some() {
                                                button {
                                                    class: "generate-btn primary",
                                                    disabled: reply.imported,
                                                    title: "Put these shots and lettering on the open page; its layout and placed lettering stay",
                                                    onclick: move |_| apply(ui, index),
                                                    if reply.imported { "Applied" } else { "Apply to page" }
                                                }
                                            } else if reply.check.is_ok() {
                                                button {
                                                    class: "generate-btn primary",
                                                    disabled: reply.imported,
                                                    title: "See the pages, change the script if you like, then create the comic",
                                                    onclick: move |_| ui.assistant.write().reviewing = Some(index),
                                                    if reply.imported { "Imported" } else { "Review and import" }
                                                }
                                            }
                                            button {
                                                class: "generate-btn",
                                                onclick: move |_| {
                                                    crate::board::write_clipboard(&script);
                                                    ui.toast("success", "Copied to clipboard");
                                                },
                                                "Copy"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if a.busy && !a.partial.is_empty() {
                        div { class: "assistant-reply",
                            pre { id: "assistantPartial", class: "assistant-script", "{a.partial}" }
                        }
                    }
                }
                p {
                    id: "assistantStatus",
                    class: if a.failed { "generate-status failed" } else { "generate-status" },
                    role: "status",
                    "{a.status}"
                }
                div { class: "assistant-compose",
                    textarea {
                        id: "assistantDraft",
                        aria_label: "Message to the assistant",
                        placeholder: if checking { "Optional: look only at the lettering." } else if on_prompt { "Optional: keep it under 40 words." } else if revising { "Make the dialogue in panel 2 shorter." } else { "Two witches lose their cat in a flooded library. 2 pages." },
                        rows: "3",
                        value: "{draft}",
                        oninput: move |e| draft.set(e.value()),
                        onkeydown: move |e| {
                            if e.key() == Key::Enter && !e.modifiers().shift() {
                                e.prevent_default();
                                submit();
                            }
                        },
                    }
                    div { class: "assistant-compose-actions",
                        if !a.turns.is_empty() && !a.busy {
                            button {
                                class: "generate-btn",
                                title: "Forget this conversation",
                                onclick: move |_| { let mut a = ui.assistant.write(); a.turns.clear(); a.status = String::new(); },
                                "New chat"
                            }
                        }
                        if a.busy {
                            button { id: "assistantStopBtn", class: "generate-btn", onclick: move |_| stop(ui), "Stop" }
                        } else {
                            button { id: "assistantSendBtn", class: "generate-btn primary", onclick: move |_| submit(),
                                Icon { name: "send" }
                                "Send"
                            }
                        }
                    }
                }
            }
        }
    }
}
