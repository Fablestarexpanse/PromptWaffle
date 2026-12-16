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
#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Turn {
    User(String),
    Reply(Reply),
    /// A request that failed: the server could not be reached, or refused.
    Problem(String),
    /// A step of "step by step" that ran, failed or was skipped: its title,
    /// what came of it, and what the model was told.
    Step { title: String, outcome: Result<String, String>, told: String },
}

#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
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
    /// The step this answer of "step by step" ends with.
    step: Option<assistant::Step>,
    /// Its card waits for Go, Skip or Stop.
    step_open: bool,
}

/// The `task` that checks the open page's render against its script.
const CHECK: &str = "check render";

/// The `task` that revises the open page.
const REVISE: &str = "revise page";

/// The `task` that works on the open comic one step at a time.
const STEPS: &str = "step by step";

#[derive(Clone, Default)]
pub struct Assistant {
    pub open: bool,
    comic_open: Option<bool>,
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
    /// Ids of the library characters the script is to be written for.
    cast: Vec<String>,
    /// The turn whose script is open in the import dialog.
    reviewing: Option<usize>,
    /// A key is saved for the current address.
    pub has_key: bool,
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
    /// The comic whose chat `turns` is, saved in that comic's folder; None
    /// outside the Comic view.
    chat_comic: Option<String>,
    /// The chat of the Prompts board, kept while a comic's chat is shown.
    board_turns: Vec<Turn>,
    /// The page and render the Comic view shows now, for the model to see.
    pub shown: Option<(String, String)>,
    /// Send the shown page's picture with the next message.
    show_page: bool,
    /// The turn whose step is running now.
    running: Option<usize>,
}

impl Default for Reply {
    fn default() -> Reply {
        Reply { text: String::new(), script: String::new(), check: Ok(String::new()), retries: 0, layouts_dropped: 0,
            imported: false, page: None, card: false, target: None, note: false, step: None, step_open: false }
    }
}

/// The chat as shown, for saving.
pub(crate) fn turns(a: &Assistant) -> Vec<Turn> {
    a.turns.clone()
}

/// Work in the comic `id` (opens it in the Comic view, where its chat and
/// pages are), or with "" on the Prompts board.
fn work_in(mut ui: Ui, id: String) {
    // The panel stays in view wherever the work moves.
    ui.assistant.write().set_panel_open(!id.is_empty(), true);
    if id.is_empty() {
        // On the board the Assistant and Generate share the side.
        ui.gen.write().open = false;
        ui.comic_view.set(false);
        return;
    }
    let library = ui.data.peek().clone();
    if let Err(e) = comic_projects::set_active(&library, &id) {
        return say(ui, format!("That comic could not be opened: {e}"), true);
    }
    ui.open_comic.set(Some(id));
    ui.workflow_view.set(false);
    ui.comic_view.set(true);
}

/// Where a comic keeps its Assistant chat.
fn chat_file(library: &std::path::Path, comic: &str) -> Option<std::path::PathBuf> {
    comic_projects::data_for(library, comic).map(|data| data.join("comics/assistant-chat.json"))
}

/// Where a comic keeps the chats set aside by New chat, one file each,
/// named by when they were set aside.
fn chats_dir(library: &std::path::Path, comic: &str) -> Option<std::path::PathBuf> {
    comic_projects::data_for(library, comic).map(|data| data.join("comics/assistant-chats"))
}

/// Start afresh. In a comic the chat shown is kept as an earlier chat,
/// to open again from the list; elsewhere it is forgotten.
fn new_chat(mut ui: Ui) {
    let library = ui.data.peek().clone();
    let mut a = ui.assistant.write();
    a.halt();
    if let (Some(dir), false) = (a.chat_comic.as_deref().and_then(|id| chats_dir(&library, id)), a.turns.is_empty()) {
        let name = format!("{}.json", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis());
        let kept = serde_json::to_vec_pretty(&a.turns).map_err(std::io::Error::other)
            .and_then(|bytes| pw_core::store::Store::write_file(&dir.join(name), &bytes));
        if let Err(e) = kept {
            a.status = format!("The chat was not set aside, so it stays: {e}");
            a.failed = true;
            return;
        }
    }
    a.turns.clear();
    a.reviewing = None;
    a.status = String::new();
}

/// The open comic's earlier chats, newest first: (file, its first words,
/// how many messages).
fn earlier_chats(library: &std::path::Path, comic: &str) -> Vec<(std::path::PathBuf, String, usize)> {
    let Some(dir) = chats_dir(library, comic) else { return Vec::new() };
    let mut files: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
    files.sort();
    files.reverse();
    files.into_iter().filter_map(|file| {
        let turns: Vec<Turn> = serde_json::from_str(&std::fs::read_to_string(&file).ok()?).ok()?;
        let first = turns.iter().find_map(|t| match t { Turn::User(text) => Some(text.clone()), _ => None }).unwrap_or_default();
        let first: String = first.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(70).collect();
        Some((file, first, turns.len()))
    }).collect()
}

/// Open an earlier chat; the one shown is set aside in its place.
fn open_earlier(mut ui: Ui, file: std::path::PathBuf) {
    let Some(turns) = std::fs::read_to_string(&file).ok().and_then(|text| serde_json::from_str::<Vec<Turn>>(&text).ok()) else {
        return say(ui, "That chat could not be read.", true);
    };
    new_chat(ui);
    // Not set aside (an error is shown): the chat shown stays.
    if !ui.assistant.peek().turns.is_empty() { return }
    let _ = std::fs::remove_file(&file);
    let mut a = ui.assistant.write();
    a.turns = turns;
    stay_on_steps(&mut a);
}

/// Move an earlier chat to the comic's trash (Start ▸ Trash puts it back).
fn delete_earlier(ui: Ui, comic: &str, file: &std::path::Path, first: &str) {
    let library = ui.data.peek().clone();
    let (Some(data), Some(name)) = (comic_projects::data_for(&library, comic), file.file_name().and_then(|n| n.to_str())) else { return };
    let label = if first.is_empty() { "Assistant chat".to_string() } else { format!("Chat: {first}") };
    match pw_core::comic::delete_assistant_chat(&data, name, &label) {
        Ok(()) => say(ui, "Chat moved to the trash. Start ▸ Trash puts it back.", false),
        Err(e) => say(ui, format!("The chat was not deleted: {e}"), true),
    }
}

/// Show the chat of `comic` (None: the Prompts board's). Each comic keeps
/// its own, so closing the app, or the model server stopping, does not
/// lose what was said; it is sent again with the next question. A request
/// still running for the chat being left is stopped.
pub(crate) fn follow_comic(mut ui: Ui, comic: Option<String>) {
    let library = ui.data.peek().clone();
    let mut a = ui.assistant.write();
    if a.chat_comic == comic { return }
    if a.busy { a.halt(); a.status = String::new(); }
    a.reviewing = None;
    let leaving = std::mem::take(&mut a.turns);
    if a.chat_comic.is_none() { a.board_turns = leaving; }
    a.turns = match &comic {
        Some(id) => chat_file(&library, id)
            .and_then(|file| std::fs::read_to_string(file).ok())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default(),
        None => std::mem::take(&mut a.board_turns),
    };
    a.chat_comic = comic;
    stay_on_steps(&mut a);
}

/// A chat with steps in it goes on step by step: the task list starts
/// afresh with the app, and words typed then went to Write a new comic.
fn stay_on_steps(a: &mut Assistant) {
    if a.turns.iter().any(|turn| matches!(turn, Turn::Step { .. } | Turn::Reply(Reply { step: Some(_), .. }))) {
        a.task = STEPS.into();
    }
}

/// Save the shown chat in its comic's folder (nothing outside a comic).
pub(crate) fn save_chat(ui: Ui, turns: &[Turn]) {
    let library = ui.data.peek().clone();
    let Some(file) = ui.assistant.peek().chat_comic.clone().and_then(|id| chat_file(&library, &id)) else { return };
    let saved = if turns.is_empty() {
        match std::fs::remove_file(&file) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e), _ => Ok(()) }
    } else {
        serde_json::to_vec_pretty(turns).map_err(std::io::Error::other)
            .and_then(|bytes| pw_core::store::Store::write_file(&file, &bytes))
    };
    if let Err(e) = saved {
        say(ui, format!("The chat could not be saved with the comic: {e}"), true);
    }
}

impl Assistant {
    fn panel_open(&self, comic: bool) -> bool {
        if comic {
            self.comic_open.unwrap_or(self.open || self.settings.enabled)
        } else {
            self.open
        }
    }

    fn set_panel_open(&mut self, comic: bool, open: bool) {
        if comic {
            self.comic_open = Some(open);
        } else {
            self.open = open;
        }
    }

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
/// another machine is asked only while the panel is open (in the Prompt or
/// the Comic view); while it is closed its light is grey, not a stale answer.
pub async fn check_online(mut ui: Ui) {
    let comic = *ui.comic_view.peek();
    let (enabled, open, address) = {
        let a = ui.assistant.peek();
        (a.settings.enabled, a.panel_open(comic), a.settings.address.clone())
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
fn open_render(library: &std::path::Path, shown: Option<(String, String)>) -> Option<(String, bool)> {
    use base64::Engine;
    let data = comic_projects::data_for(library, &comic_projects::active(library))?;
    let page = pw_core::comic::load_page(&data);
    let renders = pw_core::comic::renders(&data, page.id());
    // The render on screen when it is of this page; else the preferred, else the newest.
    let on_screen = shown.filter(|(page_id, render)| page_id == page.id() && renders.iter().any(|r| &r.id == render)).map(|(_, render)| render);
    let id = on_screen.or_else(|| page.preferred_render.clone()).or_else(|| renders.first().map(|render| render.id.clone()))?;
    use pw_core::comic::Output;
    let lettered = !renders.iter().any(|render| render.id == id && matches!(render.output, Output::Art | Output::CleanArt));
    let (file, mime) = pw_core::comic::render_image(&data, page.id(), &id)?;
    Some((format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(std::fs::read(file).ok()?)), lettered))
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

/// Send the conversation with `text` added, and show what comes back. A
/// script the importer refuses goes back to the model with the reason.
/// Send a message; false when it was refused before it went (no picture,
/// no model), so the box can keep the words.
fn send(mut ui: Ui, text: String) -> bool {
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
    // Step by step: the model proposes one step at a time; after a step ran
    // it is asked again with no words of the user's.
    // A step that ran is answered in step by step whatever task is chosen
    // (the task list starts afresh when the app does; the chat does not).
    let follow_up = *ui.comic_view.peek() && text.trim().is_empty() && matches!(ui.assistant.peek().turns.last(), Some(Turn::Step { .. }));
    let stepping = (chosen == STEPS && *ui.comic_view.peek()) || follow_up;
    // Shown the page: the model sees the picture on screen and revises the page.
    let looking = !checking && !stepping && on_prompt.is_none() && *ui.comic_view.peek() && ui.assistant.peek().show_page;
    let shown = ui.assistant.peek().shown.clone();
    let (picture, lettered) = match if checking || looking { open_render(&ui.data.peek(), shown) } else { None } {
        Some((picture, lettered)) => (Some(picture), lettered),
        None => (None, true),
    };
    if (checking || looking) && picture.is_none() {
        say(ui, "This page has no picture to show the model. Generate or import one first.", true);
        return false;
    }
    let text = match text.trim() {
        "" if on_prompt.is_some() => "Go ahead.".to_string(),
        "" if checking => "Check the page.".to_string(),
        text => text.to_string(),
    };
    let rules = assistant::script_rules(&ui.data.peek());
    let cast: Vec<(String, String)> = chosen_cast(ui).into_iter().map(|(_, name, look)| (name, look)).collect();
    // The look set in Style Lab for the comic the Assistant works in; on the
    // Prompts board the model chooses, and Style Lab sets it afterwards.
    let look = ui.assistant.peek().chat_comic.clone()
        .and_then(|id| comic_projects::data_for(&ui.data.peek(), &id))
        .map_or_else(String::new, |data| pw_core::comic::load_comic(&data).style);
    let revising = ((chosen == REVISE || looking) && *ui.comic_view.peek()).then(|| open_page(&ui.data.peek())).flatten();
    // Revise changes the open page only: words about another page stop here.
    if let Some((id, ..)) = &revising {
        let named = assistant::named_pages(&text);
        let library = ui.data.peek().clone();
        let open = comic_projects::data_for(&library, &comic_projects::active(&library))
            .and_then(|data| pw_core::comic::pages(&data).iter().position(|page| page.id() == id.as_str()))
            .map(|at| at + 1);
        if let (Some(open), Some(&other)) = (open, named.first()) {
            if !named.contains(&open) {
                say(ui, format!("You named page {other}, but page {open} is open, and Revise changes the open page. Open page {other}, then send again."), true);
                return false;
            }
        }
    }
    // In the Comic view, the open comic's pages, so "replace page 3" or "add
    // a cover" comes back with Place lines the import follows.
    let open_comic = if *ui.comic_view.peek() && revising.is_none() {
        let library = ui.data.peek().clone();
        let id = comic_projects::active(&library);
        comic_projects::data_for(&library, &id).map_or_else(String::new, |data| {
            let title = comic_projects::list(&library).into_iter().find(|(known, _)| *known == id).map_or_else(String::new, |(_, title)| title);
            let names: Vec<String> = pw_core::comic::pages(&data).into_iter().map(|page| page.name).collect();
            assistant::open_comic_note(&title, &names)
        })
    } else {
        String::new()
    };
    // A note written for a character in a page's Cast is its description on
    // that page (an outfit for that scene); the Assistant is told so.
    let page_casts = if *ui.comic_view.peek() {
        let library = ui.data.peek().clone();
        let people = pw_core::characters::load(&library);
        let name = |id: &str| people.iter().find(|c| c.id() == id).map(|c| c.get("name").to_string()).unwrap_or_default();
        comic_projects::data_for(&library, &comic_projects::active(&library)).map_or_else(String::new, |data| {
            let pages: Vec<(String, Vec<(String, String)>)> = pw_core::comic::pages(&data).into_iter()
                .map(|page| (page.name.clone(), page.cast.iter().map(|c| (name(&c.id), c.note.clone())).collect()))
                .collect();
            assistant::page_cast_note(&pages)
        })
    } else {
        String::new()
    };
    let page_script = if checking { open_page(&ui.data.peek()).map(|(.., script)| script).unwrap_or_default() } else { String::new() };
    let (address, model, mut messages, run) = {
        let mut a = ui.assistant.write();
        if (text.is_empty() && !follow_up) || a.busy || !a.settings.enabled {
            return false;
        }
        if a.settings.model.is_empty() {
            a.status = "Choose a model first, in Settings.".into();
            a.failed = true;
            return false;
        }
        if !follow_up {
            // Words of the user's answer an open step card in its place.
            for turn in a.turns.iter_mut() {
                if let Turn::Reply(reply) = turn {
                    reply.step_open = false;
                }
            }
            a.turns.push(Turn::User(text));
        }
        a.busy = true;
        a.run += 1;
        a.partial.clear();
        a.status = "Writing…".into();
        a.failed = false;
        let mut instructions = match &on_prompt {
            _ if checking => assistant::render_check_instructions(&page_script, lettered),
            _ if stepping => steps_note(&ui.data.peek()),
            Some(task) => assistant::task_instructions(task, &prompt),
            None => rules + &assistant::library_note(&cast, &look) + &open_comic + &page_casts,
        };
        if let Some((_, panels, script)) = &revising {
            instructions.push_str(&assistant::revision_note(script, *panels));
            if looking {
                instructions.push_str(assistant::look_note());
            }
        }
        let mut messages = vec![Message { role: "system", content: instructions, image: None }];
        messages.extend(a.turns.iter().filter_map(|turn| match turn {
            Turn::User(text) => Some(Message { role: "user", content: text.clone(), image: None }),
            Turn::Reply(reply) => Some(Message { role: "assistant", content: reply.text.clone(), image: None }),
            Turn::Step { told, .. } => Some(Message { role: "user", content: told.clone(), image: None }),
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
        // A check looks at the picture first, without the script, and then
        // judges from what it saw: see assistant::blind_look_instructions.
        let picture = messages.iter().rev().find(|m| m.role == "user").and_then(|m| m.image.clone());
        if let (true, Some(image)) = (checking, picture) {
            say(ui, "Looking at the page before reading the script…", false);
            let look = vec![
                Message { role: "system", content: assistant::blind_look_instructions().into(), image: None },
                Message { role: "user", content: "Describe this page.".into(), image: Some(image) },
            ];
            let (a, m) = (address.clone(), model.clone());
            let (think, temperature) = (ui.assistant.peek().settings.think, ui.assistant.peek().settings.temperature);
            let cancel = Arc::new(AtomicBool::new(false));
            ui.assistant.write().cancel = Some(cancel.clone());
            let seen = tokio::task::spawn_blocking(move || chat(&a, &m, think, temperature, &look, &cancel, |_| {})).await;
            if ui.assistant.peek().run != run {
                return;
            }
            // If the first look fails, the check goes on in one pass, as before.
            if let Ok(Ok(text)) = seen {
                messages[0].content.push_str(&assistant::described_note(&assistant::without_thinking(&text)));
                messages.iter_mut().for_each(|m| m.image = None);
            }
            say(ui, "Comparing what it saw with the script…", false);
        }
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
                break Turn::Reply(Reply { text, script, check: Ok(String::new()), retries: 0, layouts_dropped: 0, imported: false, page: None, card: false, target: None, note: true, step: None, step_open: false });
            }
            if stepping {
                // A shot with an @ name nobody has is sent back like a bad line.
                let step = assistant::step_in(&text).map(|read| read.and_then(|step| match &step {
                    assistant::Step::Revise { shot, .. } => {
                        let unknown = pw_core::characters::mentioned(shot, &pw_core::characters::load(&ui.data.peek())).1;
                        if unknown.is_empty() { Ok(step) } else {
                            Err(format!("no character has the @ name {}; use only the @ names given", unknown.iter().map(|n| format!("@{n}")).collect::<Vec<_>>().join(", ")))
                        }
                    }
                    _ => Ok(step),
                }));
                let step = match step {
                    Some(Err(problem)) if retries < 1 => {
                        retries += 1;
                        messages.push(Message { role: "assistant", content: text, image: None });
                        messages.push(Message { role: "user", content: assistant::step_refusal(&problem), image: None });
                        say(ui, format!("The step line could not be read ({problem}). Asking again…"), false);
                        continue;
                    }
                    Some(Ok(step)) => Some(step),
                    _ => None,
                };
                let said = assistant::without_thinking(&text).lines()
                    .filter(|line| !line.trim().trim_matches(|c| c == '*' || c == '`').trim().to_lowercase().starts_with("step:"))
                    .collect::<Vec<_>>().join("\n").trim().to_string();
                let step_open = step.as_ref().is_some_and(|step| *step != assistant::Step::Done);
                break Turn::Reply(Reply { text, script: said, note: true, step, step_open, ..Reply::default() });
            }
            if on_prompt.is_some() {
                let script = assistant::answer_text(&text);
                break Turn::Reply(Reply { text, script, check: Ok(String::new()), retries: 0, layouts_dropped: 0, imported: false, page: None, card: true, target: target.clone(), note: false, step: None, step_open: false });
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
            break Turn::Reply(Reply { text, script, check, retries, layouts_dropped, imported: false, page: revising.as_ref().map(|(id, ..)| id.clone()), card: false, target: None, note: false, step: None, step_open: false });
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
    true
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
    // Refused (no picture now): the message stays in the chat.
    if !send(ui, text.clone()) {
        ui.assistant.write().turns.push(Turn::User(text));
    }
}

/// End the running request: its connection is closed, so the server stops
/// writing, and nothing of its answer is kept.
fn stop(mut ui: Ui) {
    if ui.assistant.peek().running.is_some() && ui.gen.peek().busy() {
        crate::generate::cancel(ui);
    }
    let mut a = ui.assistant.write();
    a.running = None;
    a.halt();
    a.status = "Stopped.".into();
    a.failed = false;
}

/// What the model of "step by step" is told: how to write a step, and the
/// open comic page by page.
fn steps_note(library: &std::path::Path) -> String {
    use pw_core::comic::{self, Output};
    let id = comic_projects::active(library);
    let Some(data) = comic_projects::data_for(library, &id) else { return String::new() };
    let title = comic_projects::list(library).into_iter().find(|(known, _)| *known == id).map_or_else(String::new, |(_, title)| title);
    let open = comic::load_page(&data);
    let pages = comic::pages(&data);
    let states: Vec<assistant::PageState> = pages.iter().map(|page| {
        let renders = comic::renders(&data, page.id());
        assistant::PageState {
            name: page.name.clone(),
            shots: page.layout.reading_order().into_iter().map(|i| page.text(i).to_string()).collect(),
            renders: renders.len(),
            lettered: renders.first().is_some_and(|render| matches!(render.output, Output::LetteringEdit | Output::LetteringOverlay)),
            words: (0..page.layout.panels.len()).map(|i| page.lettering(i).iter().filter(|row| !row.text.trim().is_empty()).count()).sum(),
            approved: page.approved_render().is_some(),
            panel_by_panel: page.panel_by_panel,
        }
    }).collect();
    let at = pages.iter().position(|page| page.id() == open.id()).map(|i| i + 1);
    let people = pw_core::characters::load(library);
    let mut cast: Vec<(String, String, String)> = Vec::new();
    for c in pages.iter().flat_map(|page| page.cast.iter()).filter_map(|k| people.iter().find(|c| c.id() == k.id)) {
        let handle = pw_core::characters::handle(c);
        if !handle.is_empty() && !cast.iter().any(|(h, ..)| *h == handle) {
            cast.push((handle, c.get("name").trim().to_string(), comic::look(c)));
        }
    }
    assistant::step_instructions(&title, &comic::load_comic(&data).style, &cast, &states, at)
}

/// Go on a step card: the Comic view runs it; a check then looks at the
/// page; what came of it goes to the model, which proposes the next step.
fn go(mut ui: Ui, index: usize) {
    let (step, run) = {
        let mut a = ui.assistant.write();
        if a.busy {
            return;
        }
        let Some(Turn::Reply(reply)) = a.turns.get_mut(index) else { return };
        if !reply.step_open {
            return;
        }
        reply.step_open = false;
        let Some(step) = reply.step.clone() else { return };
        a.busy = true;
        a.run += 1;
        a.running = Some(index);
        a.status = format!("Running: {}…", step.title());
        a.failed = false;
        (step, a.run)
    };
    dioxus::core::Runtime::current().spawn(ui.assistant.origin_scope(), async move {
        let outcome = if *ui.comic_view.peek() {
            ui.agent_done.set(None);
            ui.agent_step.set(Some((run, step.clone())));
            loop {
                tokio::time::sleep(Duration::from_millis(300)).await;
                if ui.assistant.peek().run != run {
                    return;
                }
                let done = ui.agent_done.peek().clone();
                if let Some((r, outcome)) = done.filter(|(r, _)| *r == run) {
                    let _ = r;
                    break outcome;
                }
            }
        } else {
            Err("The Comic view is closed. Open it on the comic, then press Go again.".into())
        };
        let outcome = match (&step, outcome) {
            (assistant::Step::Check { .. }, Ok(_)) => check_open_page(ui, run).await,
            (_, outcome) => outcome,
        };
        if ui.assistant.peek().run != run {
            return;
        }
        let told = assistant::step_result(&step, &outcome);
        {
            let mut a = ui.assistant.write();
            a.busy = false;
            a.running = None;
            a.cancel = None;
            a.failed = outcome.is_err();
            a.status = String::new();
            a.turns.push(Turn::Step { title: step.title(), outcome, told });
        }
        send(ui, String::new());
    });
}

/// Skip on a step card: the model is told, and proposes another.
fn skip(mut ui: Ui, index: usize) {
    let title = {
        let mut a = ui.assistant.write();
        if a.busy {
            return;
        }
        let Some(Turn::Reply(reply)) = a.turns.get_mut(index) else { return };
        if !reply.step_open {
            return;
        }
        reply.step_open = false;
        let Some(step) = reply.step.clone() else { return };
        let title = step.title();
        a.turns.push(Turn::Step { title: title.clone(), outcome: Err("Skipped.".into()), told: format!("The user skipped the step: {title}. They do not want it: do not propose it again. Propose a different step, or end with Step: done and ask what they want instead.") });
        title
    };
    let _ = title;
    send(ui, String::new());
}

/// Stop on a waiting step card: nothing runs; the user says what next.
fn stop_steps(mut ui: Ui, index: usize) {
    let mut a = ui.assistant.write();
    if let Some(Turn::Reply(reply)) = a.turns.get_mut(index) {
        reply.step_open = false;
    }
    a.status = "Stopped. Say what to do next.".into();
    a.failed = false;
}

/// The check step: the open page's newest render, looked at first, then
/// compared with its script (see `assistant::blind_look_instructions`).
async fn check_open_page(ui: Ui, run: u64) -> Result<String, String> {
    let library = ui.data.peek().clone();
    let (id, _, script) = open_page(&library).ok_or("No page is open.")?;
    let data = comic_projects::data_for(&library, &comic_projects::active(&library)).ok_or("No comic is open.")?;
    let newest = pw_core::comic::renders(&data, &id).first().map(|render| (id.clone(), render.id.clone()));
    let (picture, lettered) = open_render(&library, newest).ok_or("This page has no picture to check.")?;
    let settings = ui.assistant.peek().settings.clone();
    let ask = move |messages: Vec<Message>| {
        let (address, model, think, temperature) = (settings.address.clone(), settings.model.clone(), settings.think, settings.temperature);
        let cancel = Arc::new(AtomicBool::new(false));
        let mut ui = ui;
        ui.assistant.write().cancel = Some(cancel.clone());
        tokio::task::spawn_blocking(move || chat(&address, &model, think, temperature, &messages, &cancel, |_| {}))
    };
    say(ui, "Checking: looking at the page before reading the script…", false);
    let seen = ask(vec![
        Message { role: "system", content: assistant::blind_look_instructions().into(), image: None },
        Message { role: "user", content: "Describe this page.".into(), image: Some(picture) },
    ]).await.map_err(|e| e.to_string())??;
    if ui.assistant.peek().run != run {
        return Err("Stopped.".into());
    }
    say(ui, "Checking: comparing what it saw with the script…", false);
    let found = ask(vec![
        Message { role: "system", content: assistant::render_check_instructions(&script, lettered) + &assistant::described_note(&assistant::without_thinking(&seen)), image: None },
        Message { role: "user", content: "Check the page.".into(), image: None },
    ]).await.map_err(|e| e.to_string())??;
    Ok(assistant::without_thinking(&found).trim().to_string())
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
fn imported(mut ui: Ui, index: usize, id: String, added: bool) {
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
    // The chat that wrote a new comic is that comic's chat: it goes with it,
    // so opening the comic does not show an empty chat.
    if !added && ui.assistant.peek().chat_comic.as_deref() != Some(id.as_str()) {
        let turns = ui.assistant.peek().turns.clone();
        let moved = chat_file(&library, &id).map(|file| {
            serde_json::to_vec_pretty(&turns).map_err(std::io::Error::other)
                .and_then(|bytes| pw_core::store::Store::write_file(&file, &bytes))
        });
        match moved {
            Some(Ok(())) => {
                save_chat(ui, &[]);
                ui.assistant.write().chat_comic = Some(id.clone());
            }
            Some(Err(e)) => ui.toast("error", format!("The chat stays with the comic it was written in: {e}")),
            None => {}
        }
    }
    ui.open_comic.set(Some(id));
    ui.workflow_view.set(false);
    ui.comic_view.set(true);
    if added {
        ui.toast("success", format!("The pages were put into “{title}”.{linked}"));
    } else {
        ui.toast("success", format!("Comic “{title}” created.{linked} Delete it in Start if you do not want it."));
    }
}

/// The card of a proposed step: what it will do, and Go, Skip, Stop; while
/// it runs, the run's progress and Stop.
fn step_card(ui: Ui, index: usize, step: &assistant::Step, open: bool, busy: bool) -> Element {
    let (title, what) = (step.title(), step.what());
    let progress = if open { String::new() } else { ui.gen.read().status.clone() };
    rsx! {
        div { class: if open { "assistant-step" } else { "assistant-step running" }, role: "group", aria_label: "{title}",
            p { class: "assistant-step-top", if open { "Waiting for Go" } else { "Running" } }
            b { class: "assistant-step-title", "{title}" }
            if !what.is_empty() {
                p { class: "assistant-step-what", "{what}" }
            }
            if !progress.is_empty() {
                p { class: "assistant-step-what", "{progress}" }
            }
            div { class: "assistant-step-btns",
                if open {
                    button { class: "generate-btn primary assistant-step-go", disabled: busy, title: "Run this step", onclick: move |_| go(ui, index), "Go" }
                    button { class: "generate-btn", disabled: busy, title: "Do not run it; the Assistant proposes another step", onclick: move |_| skip(ui, index), "Skip" }
                    button { class: "generate-btn assistant-step-stop", title: "Do not run it, and stop here", onclick: move |_| stop_steps(ui, index), "Stop" }
                } else {
                    button { class: "generate-btn assistant-step-stop", title: "Stop the step that is running", onclick: move |_| stop(ui), "Stop" }
                }
            }
        }
    }
}

/// The toolbar button that shows or hides the panel.
#[component]
pub fn AssistantButton() -> Element {
    let mut ui = use_context::<Ui>();
    let in_comic = *ui.comic_view.read();
    let open = ui.assistant.read().panel_open(in_comic) && (in_comic || !ui.gen.read().open);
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
                ui.assistant.write().set_panel_open(in_comic, !open);
                if !open && !in_comic {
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
    let comic = *ui.comic_view.read();
    let shown = a.panel_open(comic) && (comic || !ui.gen.read().open);
    let count = a.turns.len() + a.partial.len();
    // The library's lists are read when the panel opens, not on every word
    // of an answer.
    let open = use_memo(move || ui.assistant.read().panel_open(*ui.comic_view.read()));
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
    // Every comic, for the picker that says which one the Assistant works in.
    // Read again when another comic opens (one made, imported or deleted
    // switches to it) and when the list is clicked (a rename keeps the comic).
    let working = use_memo(move || ui.assistant.read().chat_comic.clone());
    let mut relist = use_signal(|| 0u32);
    let projects = use_memo(move || {
        working.read();
        relist.read();
        if open() { comic_projects::list(&ui.data.read()) } else { Vec::new() }
    });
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
    let stepping = a.task == STEPS && in_comic;
    let mut submit = move || {
        let text = draft.peek().clone();
        let wordless = ui.assistant.peek().task == CHECK || tasks.peek().iter().any(|task| task.id == ui.assistant.peek().task);
        if (wordless || !text.trim().is_empty()) && !ui.assistant.peek().busy {
            draft.set(String::new());
            if !send(ui, text.clone()) {
                draft.set(text);
            }
        }
    };
    let connection_title = format!(
        "{} at {}. Choose the server and model in Settings.",
        if a.settings.model.is_empty() { "No model chosen" } else { a.settings.model.as_str() },
        pw_core::comfy::base(&a.settings.address),
    );
    rsx! {
        aside { id: "assistantPanel", class: "generate-panel assistant-panel", aria_label: "Assistant",
            if let Some((index, script)) = a.reviewing.and_then(|i| match a.turns.get(i) { Some(Turn::Reply(reply)) => Some((i, reply.script.clone())), _ => None }) {
                crate::comic_production::ImportScript {
                    library: ui.data.peek().clone(),
                    initial: script,
                    cancel: move |_| ui.assistant.write().reviewing = None,
                    imported: move |(id, added)| imported(ui, index, id, added),
                }
            }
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
                        onclick: move |_| ui.assistant.write().set_panel_open(comic, false),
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
                    "Off: PromptWaffle contacts no language model. Turn it on to write comic scripts with a model running on this computer or another one on your network (Ollama, LM Studio, llama.cpp)."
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
                    span { "Comic" }
                    select {
                        id: "assistantComic",
                        title: "The comic the Assistant works in: it sees that comic's pages, puts new pages there, and keeps its chat with it",
                        disabled: a.busy,
                        onfocus: move |_| relist.with_mut(|n| *n = n.wrapping_add(1)),
                        onmousedown: move |_| relist.with_mut(|n| *n = n.wrapping_add(1)),
                        onchange: move |e| work_in(ui, e.value()),
                        option { value: "", selected: !in_comic, "None (Prompts board)" }
                        for (id, title) in projects.read().iter().cloned() {
                            option { value: "{id}", selected: in_comic && a.chat_comic.as_deref() == Some(id.as_str()), "{title}" }
                        }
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
                            drop(a);
                            new_chat(ui);
                        },
                        option { value: "", selected: !revising && !checking && !stepping && !on_prompt, "Write a new comic" }
                        if in_comic {
                            option { value: REVISE, selected: revising, "Revise the open page" }
                            option { value: CHECK, selected: checking, "Check the page's render (vision model)" }
                            option { value: STEPS, selected: stepping, "Work on the comic, step by step" }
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
                if let Some(id) = a.chat_comic.clone().filter(|_| !a.busy) {
                    {
                    let earlier = earlier_chats(&ui.data.peek(), &id);
                    rsx! {
                    if !earlier.is_empty() {
                        details { id: "assistantEarlier", class: "assistant-earlier",
                            summary { "Earlier chats ({earlier.len()})" }
                            for (file, first, count) in earlier {
                                div { key: "{file.display()}", class: "assistant-earlier-row",
                                    button { r#type: "button", class: "assistant-earlier-chat",
                                        title: "Open this chat; the one shown now is kept here",
                                        onclick: { let file = file.clone(); move |_| open_earlier(ui, file.clone()) },
                                        span { if first.is_empty() { "(no question)" } else { "{first}" } }
                                        small { "{count} messages" }
                                    }
                                    button { r#type: "button", class: "icon-btn assistant-earlier-delete",
                                        title: "Delete this chat (it goes to the trash: Start ▸ Trash puts it back)",
                                        aria_label: "Delete chat",
                                        onclick: { let (file, first, id) = (file.clone(), first.clone(), id.clone()); move |_| delete_earlier(ui, &id, &file, &first) },
                                        Icon { name: "trash-2" }
                                    }
                                }
                            }
                        }
                    }
                    }
                    }
                }
                div { id: "assistantTurns", class: "assistant-turns", aria_live: "polite",
                    if a.turns.is_empty() {
                        p { class: "generate-note",
                            if stepping {
                                "Say what you want done in this comic: \u{201c}on page 2 panel 3, make the face scream\u{201d}, or a whole run. The Assistant proposes one step at a time (revise a shot, generate, redraw a panel, letter, check, approve) and nothing runs until you press Go. It cannot delete anything; every step leaves the earlier renders, and Undo works as usual."
                            } else if checking {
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
                            Turn::Step { title, outcome, .. } => {
                                let (ok, said) = match outcome { Ok(said) => (true, said.clone()), Err(why) => (false, why.clone()) };
                                rsx! {
                                    div { key: "{index}", class: if ok { "assistant-step-done" } else { "assistant-step-done failed" },
                                        span { class: "assistant-step-mark", if ok { "\u{2713}" } else { "\u{2715}" } }
                                        div {
                                            b { "{title}" }
                                            if !said.is_empty() {
                                                p { class: "assistant-step-said", "{said}" }
                                            }
                                        }
                                    }
                                }
                            },
                            Turn::Reply(reply) => {
                                let script = reply.script.clone();
                                let notes = if reply.card || reply.note { String::new() } else { assistant::notes_beside_script(&reply.text) };
                                rsx! {
                                    div { key: "{index}", class: "assistant-reply",
                                        if !notes.is_empty() {
                                            p { class: "assistant-notes", "{notes}" }
                                        }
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
                                        if let Some(step) = reply.step.clone().filter(|_| reply.step_open || a.running == Some(index)) {
                                            {step_card(ui, index, &step, reply.step_open, a.busy)}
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
                        placeholder: if stepping { "On page 2 panel 3, make the frozen face scream." } else if checking { "Optional: look only at the lettering." } else if on_prompt { "Optional: keep it under 40 words." } else if revising { "Make the dialogue in panel 2 shorter." } else { "Two witches lose their cat in a flooded library. 2 pages." },
                        rows: "2",
                        value: "{draft}",
                        oninput: move |e| {
                            let value = e.value();
                            // "look at the page", "what's wrong in the picture": show it.
                            let lower = value.to_lowercase();
                            if in_comic && !checking && !on_prompt && !ui.assistant.peek().show_page
                                && ["look", "see ", "picture", "image", "render", "drawn", "art "].iter().any(|w| lower.contains(w)) {
                                ui.assistant.write().show_page = true;
                            }
                            draft.set(value)
                        },
                        onkeydown: move |e| {
                            if e.key() == Key::Enter && !e.modifiers().shift() {
                                e.prevent_default();
                                submit();
                            }
                        },
                    }
                    div { class: "assistant-compose-actions",
                        if in_comic && !checking && !on_prompt {
                            label { class: "assistant-show-page",
                                title: "Send the picture shown in the Comic view with your message, so a vision model can look at the page; its answer is the page with the shots fixed, to apply. Ticks itself when you write look, picture, image…",
                                input { id: "assistantShowPage", r#type: "checkbox", checked: a.show_page,
                                    onchange: move |e| ui.assistant.write().show_page = e.checked() }
                                Icon { name: "eye" }
                                "Show it the page"
                            }
                        }
                        if !a.turns.is_empty() && !a.busy {
                            button {
                                class: "generate-btn",
                                title: if comic { "Start afresh; this chat is kept under Earlier chats" } else { "Forget this conversation" },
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
