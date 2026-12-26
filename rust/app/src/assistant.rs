//! The Assistant panel: a chat with a local model that works on the board's
//! prompt with a task. The model changes nothing in the library; its answer
//! reaches the board only when the user presses Add as card or Replace card
//! text.

use crate::icons::Icon;
use crate::ui::Ui;
use dioxus::prelude::*;
use pw_core::assistant::{self, Message, Settings};
use serde_json::Value;
use std::io::BufRead;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// One entry of the conversation as shown.
#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Turn {
    User(String),
    Reply(Reply),
    /// A request that failed: the server could not be reached, or refused.
    Problem(String),
}

#[derive(Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Reply {
    /// Everything the model wrote, as sent back to it on the next turn.
    text: String,
    /// The answer without the model's thinking: the text for a card.
    script: String,
    /// Put on the board (added as a card, or in place of one).
    imported: bool,
    /// The id of the card that answer was written for and can replace.
    target: Option<String>,
}

#[derive(Clone, Default)]
pub struct Assistant {
    pub open: bool,
    /// Whether the model server answered the last check; None when the
    /// Assistant is off or it has not been asked.
    pub online: Option<bool>,
    pub settings: Settings,
    /// What each server in Settings answered when last asked, by its base
    /// address: its models, or why it could not be asked. Missing: being asked.
    pub looked: std::collections::HashMap<String, Result<Vec<assistant::ModelInfo>, String>>,
    status: String,
    failed: bool,
    busy: bool,
    /// Counts requests; a reply to an older one (stopped, cleared) is dropped.
    run: u64,
    turns: Vec<Turn>,
    /// A key is saved for the current address.
    pub has_key: bool,
    /// The card a prompt task works on and replaces, as (id, text); None
    /// for the whole prompt.
    card: Option<(String, String)>,
    /// The id of the chosen task file.
    task: String,
    /// The answer so far, while it is being written.
    partial: String,
    /// Set to end the running request: its connection is closed, which is
    /// what makes the server stop writing.
    cancel: Option<Arc<AtomicBool>>,
}

/// Start afresh: the conversation shown is forgotten.
fn new_chat(mut ui: Ui) {
    let mut a = ui.assistant.write();
    a.halt();
    a.turns.clear();
    a.status = String::new();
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
        Assistant { has_key: settings.enabled && has_key(&settings.address), settings, ..Default::default() }
    }
}

/// How long a model may be silent: before it starts to answer, and between
/// one piece of its answer and the next. Local models answer slowly, more
/// so while ComfyUI holds the card; a long answer has no limit in total.
const SILENCE: Duration = Duration::from_secs(600);

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_recv_response(Some(SILENCE))
        .http_status_as_error(false)
        .build()
        .into()
}

fn read(address: &str, sent: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Value, String> {
    let at = pw_core::comfy::base(address);
    let text = sent
        .and_then(|mut r| r.body_mut().read_to_string())
        .map_err(|e| crate::ui::plain_error(format!("Could not reach a model server at {at}: {e}")))?;
    serde_json::from_str(&text).map_err(|_| format!("{at} did not answer as a model server does."))
}

/// The system's credential store entry for a server's API key (Windows
/// Credential Manager, macOS Keychain). The key is never written to the
/// data folder. Kept under the address the requests go to (with "/v1"),
/// so a server written with or without it has one key.
fn key_entry(address: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new("PromptWaffle assistant", &assistant::url(address, "")).map_err(|e| e.to_string())
}

/// Where earlier versions kept the key of an address written without "/v1".
fn old_key_entry(address: &str) -> Option<keyring::Entry> {
    let old = pw_core::comfy::base(address);
    (old != assistant::url(address, "")).then(|| keyring::Entry::new("PromptWaffle assistant", &old).ok()).flatten()
}

/// The key saved for `address`, wherever it was saved.
fn saved_key(address: &str) -> Option<String> {
    let read = |entry: keyring::Entry| entry.get_password().ok().filter(|key| !key.is_empty());
    key_entry(address).ok().and_then(read).or_else(|| old_key_entry(address).and_then(read))
}

/// The key to send to `address`: the one saved for it, and only where
/// `key_allowed`.
fn key_for(address: &str) -> Option<String> {
    if !assistant::key_allowed(address) {
        return None;
    }
    saved_key(address)
}

/// One round of the Assistant's status light (see
/// `generate::use_status_lights`). Off, no server is asked; a server on
/// another machine is asked only while the panel is open; while it is
/// closed its light is grey, not a stale answer.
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
        None
    };
    if ui.assistant.peek().settings.address == address && ui.assistant.peek().online != online {
        ui.assistant.write().online = online;
    }
}

/// The models a server offers, with LM Studio's details where it gives them.
fn model_list(address: &str) -> Result<Vec<assistant::ModelInfo>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(5)))
        .http_status_as_error(false)
        .build()
        .into();
    let key = key_for(address);
    let get = |path: String| {
        let mut ask = agent.get(&path);
        if let Some(key) = &key {
            ask = ask.header("Authorization", format!("Bearer {key}"));
        }
        read(address, ask.call())
    };
    let listed = get(assistant::url(address, "/models"))?;
    // LM Studio's own list (0.4 on, then the older one); other servers answer 404.
    let root = assistant::server_root(address);
    let details = ["/api/v1/models", "/api/v0/models"]
        .iter()
        .filter_map(|path| get(format!("{root}{path}")).ok())
        .find(|v| v["models"].is_array() || v["data"].is_array())
        .unwrap_or(Value::Null);
    Ok(assistant::model_details(&listed, &details))
}

/// Tells the thread reading an answer, when dropped, to stop and close the
/// connection after the piece it is waiting for.
struct HangUp(Arc<AtomicBool>);

impl Drop for HangUp {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// What a running request reports as it goes.
enum Heard {
    /// More of the answer.
    Text(String),
    /// The model is thinking; roughly this many words so far.
    Thinking(usize),
}

/// Ask for an answer and hand each piece to `heard` as it arrives. Ends
/// early once `cancel` is set, at once, without waiting for the next
/// piece; the connection is closed when that piece comes, which is what
/// makes the server stop writing. A server that answers in one piece all
/// the same is read as such.
fn chat(address: &str, model: &str, think: bool, temperature: Option<f64>, messages: &[Message], cancel: &AtomicBool, heard: impl Fn(Heard)) -> Result<String, String> {
    let at = pw_core::comfy::base(address);
    let mut ask = agent().post(&assistant::url(address, "/chat/completions")).header("Content-Type", "application/json");
    if let Some(key) = key_for(address) {
        ask = ask.header("Authorization", format!("Bearer {key}"));
    }
    let response = ask
        .send(assistant::request(model, messages, think, temperature).to_string())
        .map_err(|e| crate::ui::plain_error(format!("Could not reach a model server at {at}: {e}")))?;
    // The answer is read on a thread of its own, so a Stop, or a model gone
    // silent, is seen while a read is still waiting.
    let (lines, read) = std::sync::mpsc::channel();
    let gone = Arc::new(AtomicBool::new(false));
    let _hang_up = HangUp(gone.clone());
    let reader = response.into_body().into_reader();
    std::thread::spawn(move || {
        for line in std::io::BufReader::new(reader).lines() {
            if gone.load(Ordering::Relaxed) || lines.send(line).is_err() {
                return;
            }
        }
    });
    let (mut text, mut plain, mut streamed, mut thought) = (String::new(), String::new(), false, 0);
    let mut heard_last = std::time::Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Stopped.".into());
        }
        let line = match read.recv_timeout(Duration::from_millis(200)) {
            Ok(line) => line,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) if heard_last.elapsed() < SILENCE => continue,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                return Err(format!("The model server at {at} stopped answering: nothing came for {} minutes.", SILENCE.as_secs() / 60));
            }
        };
        heard_last = std::time::Instant::now();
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

impl Assistant {
    /// The status line and whether it is an error.
    pub fn status(&self) -> (&str, bool) {
        (&self.status, self.failed)
    }
}

/// Turn the Assistant on or off (its panel and Settings). Off ends a
/// request on its way; from then on no model server is contacted.
pub fn set_enabled(mut ui: Ui, on: bool) {
    {
        let mut a = ui.assistant.write();
        a.settings.enabled = on;
        if !on {
            a.halt();
            a.status = String::new();
            a.online = None;
        }
    }
    if on {
        let known = has_key(&ui.assistant.peek().settings.address);
        ui.assistant.write().has_key = known;
        let _ = assistant::seed_tasks(&ui.data.peek());
    }
    save_settings(ui);
}

pub fn set_unload(mut ui: Ui, on: bool) {
    ui.assistant.write().settings.unload = on;
    save_settings(ui);
}

fn save_settings(mut ui: Ui) {
    let saved = ui.assistant.peek().settings.save(&ui.data.peek());
    if let Err(e) = saved {
        ui.toast("error", format!("Could not save the Assistant settings: {e}"));
    }
}

/// Save `key` for the current server in the system's credential store.
pub(crate) fn save_key(mut ui: Ui, key: &str) -> bool {
    let address = ui.assistant.peek().settings.address.clone();
    match key_entry(&address).and_then(|entry| entry.set_password(key.trim()).map_err(|e| e.to_string())) {
        Ok(()) => {
            if let Some(old) = old_key_entry(&address) {
                let _ = old.delete_credential();
            }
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

pub(crate) fn remove_key(mut ui: Ui) {
    let address = ui.assistant.peek().settings.address.clone();
    let old = old_key_entry(&address).is_some_and(|old| old.delete_credential().is_ok());
    match key_entry(&address).and_then(|entry| entry.delete_credential().map_err(|e| e.to_string())) {
        Err(_) if old => {
            ui.assistant.write().has_key = false;
            say(ui, "Key removed.", false);
        }
        Ok(()) => {
            ui.assistant.write().has_key = false;
            say(ui, "Key removed.", false);
        }
        Err(e) => say(ui, format!("The key could not be removed: {e}"), true),
    }
}

/// Whether a key is saved for `address`.
fn has_key(address: &str) -> bool {
    saved_key(address).is_some()
}

/// Ask every server Settings lists for its models. Off, none is asked.
pub fn look_at_servers(mut ui: Ui) {
    let a = ui.assistant.peek().clone();
    if !a.settings.enabled {
        return;
    }
    for (_, address, _) in a.settings.server_list() {
        look_at(ui, address);
    }
    ui.assistant.write().status = String::new();
}

fn look_at(mut ui: Ui, address: String) {
    let at = pw_core::comfy::base(&address);
    ui.assistant.write().looked.remove(&at);
    spawn(async move {
        let asked = address.clone();
        let answer = tokio::task::spawn_blocking(move || model_list(&asked)).await.unwrap_or_else(|e| Err(e.to_string()));
        let mut a = ui.assistant.write();
        if pw_core::comfy::base(&a.settings.address) == at {
            a.online = Some(answer.is_ok());
        }
        a.looked.insert(at, answer);
    });
}

/// Talk to `model` at `address` from now on.
pub fn choose(mut ui: Ui, address: &str, model: &str) {
    {
        let mut a = ui.assistant.write();
        a.settings.address = address.to_string();
        a.settings.model = model.to_string();
        a.settings.remember();
        a.online = Some(true);
        a.has_key = has_key(address);
        a.status = String::new();
    }
    save_settings(ui);
}

/// Add a server by hand and ask it for its models.
pub fn add_server(mut ui: Ui, name: &str, address: &str) {
    if address.trim().is_empty() {
        return;
    }
    let address = assistant::url(address, "");
    ui.assistant.write().settings.add(name, &address);
    save_settings(ui);
    look_at(ui, address);
}

/// Take a server added by hand off the list.
pub fn forget_server(mut ui: Ui, address: &str) {
    {
        let mut a = ui.assistant.write();
        a.settings.forget(address);
        a.looked.remove(&pw_core::comfy::base(address));
    }
    save_settings(ui);
}

/// Set and save whether the model may think first.
pub fn set_think(mut ui: Ui, on: bool) {
    ui.assistant.write().settings.think = on;
    save_settings(ui);
}

/// Set and save the temperature as typed; anything but 0 to 2 leaves it to the server.
pub fn set_temperature(mut ui: Ui, typed: &str) {
    let read = assistant::temperature(typed);
    ui.assistant.write().settings.temperature = read;
    save_settings(ui);
    if read.is_none() && !typed.trim().is_empty() {
        say(ui, "Temperature is a number from 0 to 2. Left to the server.", true);
    }
}

/// Ask the server to unload `model`, freeing its memory. LM Studio and
/// Ollama each have their own way; other servers have none. Each request
/// has `limit`: a few seconds for Generate, which waits on this before it
/// sends its run; longer for Settings' Unload now, as a big model can take
/// a while to leave the graphics card.
pub(crate) fn unload(address: &str, model: &str, limit: Duration) -> Result<&'static str, String> {
    let root = assistant::server_root(address);
    let key = key_for(address);
    let agent = || -> ureq::Agent {
        ureq::Agent::config_builder()
            .timeout_global(Some(limit))
            .http_status_as_error(false)
            .build()
            .into()
    };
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

pub(crate) fn unload_now(ui: Ui) {
    // A server keeps a model loaded while it is answering, so an answer on
    // its way is stopped first.
    if ui.assistant.peek().busy {
        stop(ui);
    }
    let (address, model) = { let a = ui.assistant.peek(); (a.settings.address.clone(), a.settings.model.clone()) };
    say(ui, "Asking the server to unload the model…", false);
    spawn(async move {
        match tokio::task::spawn_blocking(move || unload(&address, &model, Duration::from_secs(60))).await {
            Ok(Ok(done)) => say(ui, done, false),
            Ok(Err(e)) => say(ui, e, true),
            Err(e) => say(ui, e.to_string(), true),
        }
    });
}

/// Send the conversation with `text` added, and show what comes back.
fn send(mut ui: Ui, text: String) {
    let chosen = ui.assistant.peek().task.clone();
    let Some(task) = assistant::tasks(&ui.data.peek()).into_iter().find(|task| task.id == chosen) else {
        return say(ui, "Choose a task first.", true);
    };
    let card = ui.assistant.peek().card.clone();
    let prompt = if let Some((_, text)) = &card {
        text.clone()
    } else {
        let boards = ui.boards.peek();
        boards.get(&ui.active_board_id.peek()).map(|b| pw_core::board::compiled_text(&boards.compiled(b))).unwrap_or_default()
    };
    let target = card.map(|(id, _)| id);
    // A task on the prompt needs no words of the user's own.
    let text = match text.trim() {
        "" => "Go ahead.".to_string(),
        text => text.to_string(),
    };
    let (address, model, messages, run) = {
        let mut a = ui.assistant.write();
        if a.busy || !a.settings.enabled {
            return;
        }
        if a.settings.model.is_empty() {
            a.status = "Choose a model first, in Settings.".into();
            a.failed = true;
            return;
        }
        a.turns.push(Turn::User(text));
        a.busy = true;
        a.run += 1;
        a.partial.clear();
        a.status = "Writing…".into();
        a.failed = false;
        let mut messages = vec![Message { role: "system", content: assistant::task_instructions(&task, &prompt), image: None }];
        messages.extend(a.turns.iter().filter_map(|turn| match turn {
            Turn::User(text) => Some(Message { role: "user", content: text.clone(), image: None }),
            Turn::Reply(reply) => Some(Message { role: "assistant", content: reply.text.clone(), image: None }),
            Turn::Problem(_) => None,
        }));
        (a.settings.address.clone(), a.settings.model.clone(), messages, a.run)
    };
    // Run for the lifetime of the app state, even if the panel closes.
    dioxus::core::Runtime::current().spawn(ui.assistant.origin_scope(), async move {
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
        let (a, m) = (address.clone(), model.clone());
        let asked = tokio::task::spawn_blocking(move || chat(&a, &m, think, temperature, &messages, &cancel, |piece| { let _ = heard.send(piece); }));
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
        let turn = match answer {
            Ok(Ok(text)) => {
                let script = assistant::answer_text(&text);
                Turn::Reply(Reply { text, script, imported: false, target })
            }
            Ok(Err(e)) => Turn::Problem(e),
            Err(e) => Turn::Problem(e.to_string()),
        };
        let mut a = ui.assistant.write();
        a.failed = matches!(turn, Turn::Problem(_));
        a.status = String::new();
        a.turns.push(turn);
        a.busy = false;
        a.cancel = None;
        // Free the graphics card for ComfyUI until the next message.
        let unload_after = a.settings.unload.then(|| (a.settings.address.clone(), a.settings.model.clone()));
        drop(a);
        if let Some((address, model)) = unload_after {
            let _ = tokio::task::spawn_blocking(move || unload(&address, &model, Duration::from_secs(30))).await;
        }
    });
}

/// Send the newest message again: it and everything after it (the answer,
/// or what went wrong) are taken off, then it goes out as if just written.
fn resend(mut ui: Ui) {
    let last = {
        let a = ui.assistant.peek();
        if a.busy { return }
        a.turns.iter().rposition(|t| matches!(t, Turn::User(_)))
    };
    let Some(at) = last else { return };
    let text = match ui.assistant.write().turns.drain(at..).next() {
        Some(Turn::User(text)) => text,
        _ => return,
    };
    send(ui, text);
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
pub(crate) fn open_tasks_folder(mut ui: Ui) {
    let data = ui.data.peek().clone();
    if let Err(e) = assistant::seed_tasks(&data) {
        return ui.toast("error", format!("The tasks folder could not be made: {e}"));
    }
    let program = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    if let Err(e) = std::process::Command::new(program).arg(assistant::tasks_dir(&data)).spawn() {
        ui.toast("error", format!("The tasks folder could not be opened: {e}"));
    }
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
        Some(true) => format!("Work on the board's prompt with a language model. The model server is answering at {at}."),
        Some(false) => format!("Work on the board's prompt with a language model. Nothing is answering at {at}: start the model server, or change the address in this panel."),
        None => "Work on the board's prompt with a local language model".to_string(),
    };
    rsx! {
        button {
            id: "assistantToggleBtn",
            class: if open { "control-btn active" } else { "control-btn" },
            title,
            aria_pressed: "{open}",
            onclick: move |_| {
                ui.assistant.write().open = !open;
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
    let a = ui.assistant.read().clone();
    let shown = a.open && !ui.gen.read().open;
    let count = a.turns.len() + a.partial.len();
    // The tasks are read when the panel opens, not on every word of an answer.
    let open = use_memo(move || ui.assistant.read().open);
    let tasks = use_memo(move || if open() { assistant::tasks(&ui.data.read()) } else { Vec::new() });
    use_effect(use_reactive!(|(count, shown)| {
        if shown && count > 0 {
            let _ = document::eval("requestAnimationFrame(() => { for (const id of ['assistantPartial', 'assistantTurns']) { const l = document.getElementById(id); if (l) l.scrollTop = l.scrollHeight; } })");
        }
    }));
    if !shown {
        return rsx! {};
    }
    let on = a.settings.enabled;
    let mut submit = move || {
        let text = draft.peek().clone();
        if !ui.assistant.peek().busy {
            draft.set(String::new());
            send(ui, text);
        }
    };
    let connection_title = format!(
        "{} at {}. Choose the server and model in Settings.",
        if a.settings.model.is_empty() { "No model chosen" } else { a.settings.model.as_str() },
        pw_core::comfy::base(&a.settings.address),
    );
    rsx! {
        aside { id: "assistantPanel", class: "generate-panel assistant-panel", aria_label: "Assistant",
            div { class: "generate-head",
                h3 { "Assistant" }
                div { class: "assistant-head-actions",
                    if on {
                        button {
                            id: "assistantSettingsBtn",
                            class: "generate-close",
                            title: "Assistant settings: server, model, key, temperature",
                            aria_label: "Assistant settings",
                            onclick: move |_| { ui.modal.set(crate::ui::Modal::Settings); look_at_servers(ui); },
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
                    onchange: move |e| set_enabled(ui, e.checked()),
                }
                span { "LLM assist" }
            }
            if !on {
                p { class: "generate-note",
                    "Off: PromptWaffle contacts no language model. Turn it on to work on your prompts with a model running on this computer or another one on your network (Ollama, LM Studio, llama.cpp)."
                }
            } else {
                button {
                    id: "assistantConnection", class: "assistant-connection",
                    // One line, cut short in style.css; the whole of it here.
                    title: "{connection_title}",
                    onclick: move |_| { ui.modal.set(crate::ui::Modal::Settings); look_at_servers(ui); },
                    {crate::generate::light(a.online)}
                    " "
                    if a.settings.model.is_empty() { "No model chosen" } else { "{a.settings.model}" }
                    " at {pw_core::comfy::base(&a.settings.address)}"
                    if a.online == Some(false) { ": not answering. Start the model server." }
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
                            drop(a);
                            new_chat(ui);
                        },
                        if !tasks.read().iter().any(|task| task.id == a.task) {
                            option { value: "", selected: true, disabled: true, "Choose a task" }
                        }
                        for task in tasks.read().iter() {
                            option { value: "{task.id}", selected: task.id == a.task, "{task.title}" }
                        }
                    }
                }
                if let Some((_, text)) = a.card.as_ref() {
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
                div { id: "assistantTurns", class: "assistant-turns", aria_live: "polite",
                    if a.turns.is_empty() {
                        p { class: "generate-note",
                            if tasks.read().is_empty() {
                                "There are no tasks. Add one with Open tasks folder in the Assistant's settings."
                            } else if a.card.is_some() {
                                "This task works on the one card named above. Press Send, or first say what you want from it. The card changes only when you press Replace card text, and Ctrl+Z puts it back."
                            } else {
                                "This task works on the prompt of the board that is open. Press Send, or first say what you want from it. The answer changes nothing until you press Add as card."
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
                                        div { class: "assistant-reply-actions",
                                            if reply.target.is_some() {
                                                button {
                                                    class: "generate-btn primary",
                                                    disabled: reply.imported,
                                                    title: "Put this text in the card; its snippet file stays as it is, and Ctrl+Z puts the old text back",
                                                    onclick: move |_| replace_card(ui, index),
                                                    if reply.imported { "Replaced" } else { "Replace card text" }
                                                }
                                            } else {
                                                button {
                                                    class: "generate-btn primary",
                                                    disabled: reply.imported,
                                                    title: "Make a new card on the open board from this text; your other cards stay",
                                                    onclick: move |_| add_card(ui, index),
                                                    if reply.imported { "Added" } else { "Add as card" }
                                                }
                                            }
                                            button {
                                                class: "generate-btn",
                                                onclick: move |_| {
                                                    if crate::board::write_clipboard(&script) {
                                                        ui.toast("success", "Copied to clipboard");
                                                    }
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
                        placeholder: "Optional: keep it under 40 words.",
                        rows: "2",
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
                                onclick: move |_| new_chat(ui),
                                "New chat"
                            }
                        }
                        if !a.busy && a.turns.iter().any(|t| matches!(t, Turn::User(_))) {
                            button {
                                id: "assistantResendBtn",
                                class: "generate-btn",
                                title: "Send your last message again, in place of its answer",
                                onclick: move |_| resend(ui),
                                Icon { name: "refresh-cw" }
                                "Resend"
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
