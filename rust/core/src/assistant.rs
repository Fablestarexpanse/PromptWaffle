//! The built-in assistant: a chat with a model behind an OpenAI-compatible
//! endpoint (Ollama, LM Studio, llama.cpp). Its settings, what is sent, and
//! how an answer is read. No network here; the app does that. The model
//! changes nothing itself: the app shows what it wrote and the user applies it.

use crate::store::Store;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Where Ollama listens, the usual local server.
pub const DEFAULT_ADDRESS: &str = "http://127.0.0.1:11434";

/// How many times a script the importer refuses is sent back to be fixed.
pub const SCRIPT_RETRIES: usize = 2;

/// The comic-script skill as an outside agent reads it; the same text is the
/// in-app task's instructions, so the format is described in one place.
const COMIC_SCRIPT_SKILL: &str = include_str!("../../../skills/promptwaffle-comic-script/SKILL.md");

/// The Assistant panel's saved choices (assistant/settings.json). No API key
/// is kept here: this slice talks to local servers that need none.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// LLM assist is on. Off, the app makes no request to any model.
    pub enabled: bool,
    pub address: String,
    pub model: String,
    /// A reasoning model may think before it writes. Off asks it not to
    /// (`reasoning_effort: none`), which is many times faster.
    pub think: bool,
    /// How freely the model writes, 0 to 2. None leaves it to the server.
    pub temperature: Option<f64>,
    /// Servers added by hand or that answered before, each with the model
    /// last chosen there.
    pub servers: Vec<Server>,
    /// Ask the server to unload the model when Generate is pressed, so
    /// ComfyUI has the graphics card to itself. The next request loads it again.
    pub unload: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { enabled: false, address: DEFAULT_ADDRESS.into(), model: String::new(), think: false, temperature: None, servers: Vec::new(), unload: false }
    }
}

/// A model server in the list: where it is, the model last chosen there,
/// and the name it was added under (empty: shown by its address).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Server {
    pub address: String,
    pub model: String,
    pub name: String,
}

/// The servers Settings always looks at, on this computer at their usual ports.
pub const KNOWN_SERVERS: [(&str, &str); 2] = [("LM Studio", "http://127.0.0.1:1234/v1"), ("Ollama", "http://127.0.0.1:11434/v1")];

/// A model a server offers, with what the server says about it. `None` is
/// "not said": an OpenAI-style list gives only names; LM Studio's own list
/// adds the rest.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ModelInfo {
    pub id: String,
    /// Trained to call tools.
    pub tools: Option<bool>,
    /// Takes pictures (needed for checking a render against its script).
    pub vision: Option<bool>,
    /// The longest conversation it can hold, in tokens.
    pub context: Option<u64>,
    /// In memory now, with room for this many tokens.
    pub loaded_context: Option<u64>,
    pub loaded: Option<bool>,
}

/// The models in an OpenAI-style `/v1/models` answer that can answer a chat,
/// with what `details` says about each: LM Studio's `/api/v1/models` (0.4 on)
/// or `/api/v0/models`, or `Value::Null` for any other server.
pub fn model_details(listed: &Value, details: &Value) -> Vec<ModelInfo> {
    let details = details["models"].as_array().or(details["data"].as_array()).cloned().unwrap_or_default();
    let mut models = Vec::new();
    for id in listed["data"].as_array().into_iter().flatten().filter_map(|m| m["id"].as_str()) {
        let d = details.iter().find(|d| d["key"] == id || d["id"] == id).cloned().unwrap_or(Value::Null);
        let kind = d["type"].as_str().unwrap_or_default();
        if kind.starts_with("embedding") {
            continue; // cannot chat
        }
        let caps = &d["capabilities"];
        models.push(ModelInfo {
            id: id.to_string(),
            tools: caps["trained_for_tool_use"].as_bool().or(caps.as_array().map(|list| list.iter().any(|c| c == "tool_use"))),
            vision: caps["vision"].as_bool().or((!kind.is_empty()).then_some(kind == "vlm")),
            context: d["max_context_length"].as_u64(),
            loaded_context: d["loaded_instances"][0]["config"]["context_length"].as_u64().or(d["loaded_context_length"].as_u64()),
            loaded: d["loaded_instances"].as_array().map(|l| !l.is_empty()).or(d["state"].as_str().map(|s| s == "loaded")),
        });
    }
    models
}

/// A token count as the badges show it: 32768 is "32k", 1048576 is "1M".
pub fn tokens(n: u64) -> String {
    if n >= 1 << 20 {
        format!("{}M", n >> 20)
    } else {
        format!("{}k", (n >> 10).max(1))
    }
}

/// A temperature as typed: a number from 0 to 2, else None.
pub fn temperature(typed: &str) -> Option<f64> {
    typed.trim().replace(',', ".").parse::<f64>().ok().filter(|t| (0.0..=2.0).contains(t))
}

/// Whether an API key may be sent to `address`: only over https, or to this
/// computer. Plain http to another machine would show the key to the network.
pub fn key_allowed(address: &str) -> bool {
    let at = url(address, "");
    let https = at.starts_with("https://");
    let rest = at.trim_start_matches("https://").trim_start_matches("http://");
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    // "localhost:x@other.host" is other.host, with a user name in front: an
    // address that hides where the key goes gets none, https or not.
    if host.contains(['@', '\\']) {
        return false;
    }
    if https {
        return true;
    }
    let host = match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => host.split(':').next().unwrap_or_default(),
    };
    host.eq_ignore_ascii_case("localhost") || host == "::1" || host.parse::<std::net::Ipv4Addr>().is_ok_and(|ip| ip.is_loopback())
}

fn file(data: &Path) -> PathBuf {
    data.join("assistant").join("settings.json")
}

impl Settings {
    pub fn load(data: &Path) -> Settings {
        let Ok(m) = Store::read_object(&file(data)) else {
            return Settings::default();
        };
        let text = |k: &str| m.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
        Settings {
            enabled: m.get("enabled") == Some(&json!(true)),
            address: text("address").unwrap_or(DEFAULT_ADDRESS).to_string(),
            model: text("model").unwrap_or_default().to_string(),
            think: m.get("think") == Some(&json!(true)),
            unload: m.get("unload") == Some(&json!(true)),
            temperature: m.get("temperature").and_then(Value::as_f64).filter(|t| (0.0..=2.0).contains(t)),
            servers: m
                .get("servers")
                .and_then(Value::as_array)
                .map(|list| {
                    let text = |s: &Value, k: &str| s[k].as_str().unwrap_or_default().to_string();
                    list.iter().filter(|s| s["address"].is_string()).map(|s| Server { address: text(s, "address"), model: text(s, "model"), name: text(s, "name") }).collect()
                })
                .unwrap_or_default(),
        }
    }

    /// Keep the current server and its model in the list; one entry per address.
    pub fn remember(&mut self) {
        let at = crate::comfy::base(&self.address);
        match self.servers.iter_mut().find(|s| crate::comfy::base(&s.address) == at) {
            Some(server) => (server.address, server.model) = (self.address.clone(), self.model.clone()),
            None => self.servers.push(Server { address: self.address.clone(), model: self.model.clone(), name: String::new() }),
        }
    }

    /// Add a server by hand under `name`. An address already listed keeps
    /// its model and takes the new name.
    pub fn add(&mut self, name: &str, address: &str) {
        let at = crate::comfy::base(address);
        match self.servers.iter_mut().find(|s| crate::comfy::base(&s.address) == at) {
            Some(server) => server.name = name.trim().to_string(),
            None => self.servers.push(Server { address: address.trim().to_string(), model: String::new(), name: name.trim().to_string() }),
        }
    }

    /// Every server Settings shows, as (name, address, added by hand or
    /// remembered): the known ones first, then the list, then the current
    /// address if it is in neither.
    pub fn server_list(&self) -> Vec<(String, String, bool)> {
        let same = |a: &str, b: &str| crate::comfy::base(a) == crate::comfy::base(b);
        let mut list: Vec<(String, String, bool)> = KNOWN_SERVERS.iter().map(|(name, address)| (name.to_string(), address.to_string(), false)).collect();
        for s in &self.servers {
            if !list.iter().any(|(_, address, _)| same(address, &s.address)) {
                let name = if s.name.is_empty() { crate::comfy::base(&s.address) } else { s.name.clone() };
                list.push((name, s.address.clone(), true));
            }
        }
        if !list.iter().any(|(_, address, _)| same(address, &self.address)) {
            list.push((crate::comfy::base(&self.address), self.address.clone(), false));
        }
        list
    }

    /// Drop a server from the list.
    pub fn forget(&mut self, address: &str) {
        let at = crate::comfy::base(address);
        self.servers.retain(|s| crate::comfy::base(&s.address) != at);
    }

    /// The model last used at a remembered server.
    pub fn model_at(&self, address: &str) -> Option<&str> {
        let at = crate::comfy::base(address);
        self.servers.iter().find(|s| crate::comfy::base(&s.address) == at).map(|s| s.model.as_str())
    }

    pub fn save(&self, data: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(data.join("assistant"))?;
        Store::write_json(
            &file(data),
            &json!({
                "enabled": self.enabled, "address": self.address, "model": self.model, "think": self.think,
                "temperature": self.temperature, "unload": self.unload,
                "servers": self.servers.iter().map(|s| json!({"address": s.address, "model": s.model, "name": s.name})).collect::<Vec<_>>(),
            }),
        )
    }
}

/// The URL of an OpenAI-style path ("/models", "/chat/completions") at
/// `address`. The address may be given with or without a scheme, a trailing
/// slash or the "/v1" the servers' own docs show.
pub fn url(address: &str, path: &str) -> String {
    let base = crate::comfy::base(address);
    format!("{}/v1{path}", base.strip_suffix("/v1").unwrap_or(&base))
}

/// A task the user can run on the board's prompt: a text file in
/// `assistant/tasks/`, theirs to edit, add to or delete.
#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    /// The file's name without ".md".
    pub id: String,
    /// The first line, shown in the Task list.
    pub title: String,
    /// Everything under it: what the model is told.
    pub instructions: String,
}

/// The file that, when present, replaces the built-in comic script rules.
pub const SCRIPT_RULES: &str = "comic-script";

/// The tasks written to a new library, as (file name, text).
const STARTER_TASKS: [(&str, &str); 4] = [
    ("improve-prompt.md", "# Improve the prompt\nYou improve prompts for image generation models. Rewrite the user's prompt so it is clearer and more vivid: name the subject first, then the setting, the light, the camera and the style. Keep every idea that is in it and add nothing that changes what the picture is of. Keep the form it is written in: comma-separated tags stay tags, sentences stay sentences. Answer with the new prompt only, on one line, with no quotation marks and no explanation.\n"),
    ("shorten-prompt.md", "# Shorten the prompt\nYou edit prompts for image generation models. Cut the user's prompt to about half its length. Keep the subject, the setting and the style; drop repeats, filler and anything a model would do anyway. Answer with the new prompt only, on one line, with no quotation marks and no explanation.\n"),
    ("tags-to-prose.md", "# Tags to sentences\nYou convert prompts for image generation models. The user's prompt is a list of tags. Write it as two or three plain sentences that describe the same picture, for a model that reads prose. Keep every detail and add none. Answer with the new prompt only, with no quotation marks and no explanation.\n"),
    ("README.txt", "Each .md file in this folder is a task in PromptWaffle's Assistant panel.\n\nThe first line is the task's name, after a # sign. Everything under it is what the model is told. The prompt on your board is sent along with it, and so is anything you type in the panel. The answer can be added to the board as a card.\n\nEdit these files, copy one to make your own, or delete the ones you do not use. Changes show the next time the panel is opened. If you delete them all, the starter tasks are not written again while this folder exists.\n\nA file named comic-script.md, if you add one, replaces the built-in rules for writing a comic script. The built-in rules are the file skills/promptwaffle-comic-script/SKILL.md in PromptWaffle's source; start from a copy of that, because the importer only reads the format it describes.\n"),
];

pub fn tasks_dir(data: &Path) -> PathBuf {
    data.join("assistant").join("tasks")
}

/// Write the starter tasks, once: only when the folder is not there yet, so
/// a task the user deleted stays deleted.
pub fn seed_tasks(data: &Path) -> std::io::Result<()> {
    let dir = tasks_dir(data);
    if dir.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(&dir)?;
    for (name, text) in STARTER_TASKS {
        std::fs::write(dir.join(name), text)?;
    }
    Ok(())
}

/// A task file's text as a task: the first line that says anything is the
/// title (a leading "#" dropped), the rest the instructions. None when
/// either is missing.
pub fn task(id: &str, text: &str) -> Option<Task> {
    let text = text.trim_start_matches('\u{feff}').trim();
    let (title, instructions) = text.split_once('\n').unwrap_or((text, ""));
    let title = title.trim().trim_start_matches('#').trim();
    let instructions = instructions.trim();
    (!title.is_empty() && !instructions.is_empty()).then(|| Task { id: id.into(), title: title.into(), instructions: instructions.into() })
}

/// The user's tasks, by title. A file that cannot be read as one is skipped.
pub fn tasks(data: &Path) -> Vec<Task> {
    let Ok(files) = std::fs::read_dir(tasks_dir(data)) else {
        return Vec::new();
    };
    let mut found: Vec<Task> = files
        .flatten()
        .filter_map(|file| {
            let path = file.path();
            let id = path.file_stem()?.to_str()?.to_string();
            if path.extension()?.to_str()?.to_ascii_lowercase() != "md" || id == SCRIPT_RULES {
                return None;
            }
            task(&id, &std::fs::read_to_string(&path).ok()?)
        })
        .collect();
    found.sort_by_key(|task| task.title.to_lowercase());
    found
}

/// The system prompt of a task on the board's prompt.
pub fn task_instructions(task: &Task, prompt: &str) -> String {
    let prompt = prompt.trim();
    if prompt.is_empty() {
        return format!("{}\n\nThe user has no prompt on the board yet; write one from what they ask for.", task.instructions);
    }
    format!("{}\n\nThe user's prompt:\n```\n{prompt}\n```", task.instructions)
}

/// A task's answer as text for a card: a fence or quotation marks around
/// the whole of it are dropped.
/// What the model wrote round its fenced blocks: what it found and why,
/// shown above the script. Empty when the answer is only the script.
pub fn notes_beside_script(answer: &str) -> String {
    let parts: Vec<&str> = answer.split("```").collect();
    if parts.len() < 3 {
        return String::new();
    }
    // Shown as plain text, so the markdown bold marks go.
    parts.iter().step_by(2).map(|part| part.trim()).filter(|part| !part.is_empty()).collect::<Vec<_>>().join("\n\n").replace("**", "")
}

pub fn answer_text(answer: &str) -> String {
    let text = answer.trim();
    let text = match text.strip_prefix("```").and_then(|rest| rest.strip_suffix("```")) {
        // The rest of the opening fence's line is its language tag.
        Some(inside) => inside.split_once('\n').map_or(inside, |(_, body)| body).trim(),
        None => text,
    };
    let quoted = [('"', '"'), ('“', '”')].iter().any(|(open, close)| text.len() > 1 && text.starts_with(*open) && text.ends_with(*close) && text.matches([*open, *close]).count() == 2);
    if quoted {
        let mut inner = text.chars();
        inner.next();
        inner.next_back();
        return inner.as_str().trim().to_string();
    }
    text.to_string()
}

/// The comic script rules: the user's `comic-script.md` when there is one,
/// else the built-in.
pub fn script_rules(data: &Path) -> String {
    std::fs::read_to_string(tasks_dir(data).join(format!("{SCRIPT_RULES}.md")))
        .ok()
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
        .unwrap_or_else(comic_script_instructions)
}

/// The system prompt of the "write a comic script" task.
pub fn comic_script_instructions() -> String {
    // Drop the skill's front matter (name, description): it is for the
    // agent runner that picks skills, not for the model.
    let body = COMIC_SCRIPT_SKILL
        .strip_prefix("---")
        .and_then(|rest| rest.split_once("\n---"))
        .map_or(COMIC_SCRIPT_SKILL, |(_, body)| body)
        .trim();
    format!("You are the script writer inside PromptWaffle. The user gives an idea for a comic or asks for changes to the script you wrote. Answer every time with the whole script in one fenced text block, followed by at most one short sentence.\n\n{body}")
}

/// What the script task is told about the user's library, added after the
/// instructions: the chosen characters as (name, look) and the look of a
/// comic they already have. Empty when there is neither.
pub fn library_note(cast: &[(String, String)], look: &str) -> String {
    let mut note = String::new();
    if !cast.is_empty() {
        note.push_str("\n\nThe user's characters. When one of them is in the story, write the name exactly as given here, in shots and as the speaker. Do not describe how they look in the shots: the app adds each one's appearance. Invent other characters only if the story needs them.\n");
        for (name, look) in cast {
            note.push_str(&if look.is_empty() { format!("- {name}\n") } else { format!("- {name}: {look}\n") });
        }
    }
    let look = look.trim();
    if !look.is_empty() {
        note.push_str(&format!("\n\nThe look of the comic the user is working in, set in its Style Lab. When they ask for pages of that comic, write shots that suit it and use it as the Style line, word for word. When they ask for a new story of another genre, setting or mood, do not use it: write a Style line that fits their story, and take no places, subjects or colours from this look:\n{look}\n"));
    }
    note
}

/// What the user wrote for characters in a page's Cast (outfit, look for
/// that scene), as (page name, [(character name, note)]): the Assistant
/// takes it as the character's description on that page. Empty with none.
pub fn page_cast_note(pages: &[(String, Vec<(String, String)>)]) -> String {
    let mut lines = String::new();
    for (page, cast) in pages {
        for (name, note) in cast.iter().filter(|(name, note)| !name.trim().is_empty() && !note.trim().is_empty()) {
            lines.push_str(&format!("- {page}, {}: {}\n", name.trim(), note.trim()));
        }
    }
    if lines.is_empty() {
        return lines;
    }
    format!("\n\nWhat the user set for characters on the comic's pages (each page's Cast). On that page this is the character's description: how they look and what they wear there. Use it in place of their usual look when you write that page, and keep to it.\n{lines}")
}

/// What the script task is told about the comic open in the app, so a
/// request to add or replace its pages comes back with Place lines naming
/// them. `pages` are its page names in reading order.
pub fn open_comic_note(title: &str, pages: &[String]) -> String {
    if pages.is_empty() {
        return String::new();
    }
    let list: String = pages.iter().map(|name| format!("- {name}\n")).collect();
    let next = pages.len() + 1;
    format!("\n\nThe comic open in the app is “{title}”. Its pages, in order:\n{list}If the user asks to add, insert or replace pages in this comic (a cover, a new page 3, a redo of a page), write only those pages, never the pages listed here or ones you wrote earlier in this chat, numbered as they will stand in the comic (the page after its last is Page {next}), with Issue: {title}, and give each a Place line as the rules say (Place: replaces Page 3, Place: first, Place: after Page 2, or Place: end), naming the pages as listed here. If they ask for a new comic, leave out Place lines.\n")
}

/// What the model is told when the task is to revise one page: the page as
/// it is now, as a script, and the shape the answer must keep.
pub fn revision_note(page_script: &str, panels: usize) -> String {
    format!("\n\nThis time the user is not asking for a new comic. They are changing one page of a comic they already have. The page as it is now:\n```text\n{}\n```\nAnswer with that page as a one-page script: the Issue line, the Style line if there is one, Page 1, and exactly {panels} panel{}, no Layout line. Change only what the user asks for and copy every other line as it is.", page_script.trim(), if panels == 1 { "" } else { "s" })
}

/// `name` stands in `text` as a word of its own, whatever its case: "Lan"
/// is named in "Lan [left]: Hi" and "LAN!", not in "Landing". A script
/// calls people by one part of their name, so "Rosa Quintero" is named by
/// "Rosa" or "Quintero" too; never by "The" of "The Choir" or a title.
pub fn named_in(text: &str, name: &str) -> bool {
    const NOT_A_NAME: &[&str] = &["the", "and", "of", "von", "van", "der", "de", "la", "le", "dr", "mr", "mrs", "ms", "miss", "sir", "lady", "lord", "captain", "doctor", "agent", "officer"];
    if word_in(text, name) {
        return true;
    }
    let parts: Vec<&str> = name.split_whitespace().collect();
    parts.len() > 1
        && parts.iter().any(|part| {
            let part = part.trim_matches(|c: char| !c.is_alphanumeric());
            part.chars().count() >= 3 && !NOT_A_NAME.contains(&part.to_lowercase().as_str()) && word_in(text, part)
        })
}

fn word_in(text: &str, name: &str) -> bool {
    let (text, name) = (text.to_lowercase(), name.trim().to_lowercase());
    if name.is_empty() {
        return false;
    }
    let mut from = 0;
    while let Some(at) = text[from..].find(&name) {
        let (start, end) = (from + at, from + at + name.len());
        let before = text[..start].chars().next_back().is_some_and(char::is_alphanumeric);
        let after = text[end..].chars().next().is_some_and(char::is_alphanumeric);
        if !before && !after {
            return true;
        }
        from = start + text[start..].chars().next().map_or(1, char::len_utf8);
    }
    false
}

/// One message of the conversation as the endpoint takes it.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    /// "system", "user" or "assistant".
    pub role: &'static str,
    pub content: String,
    /// A picture sent with the words, as a `data:` URL, for a vision model.
    pub image: Option<String>,
}

/// The body of `POST /v1/chat/completions`, asking for the answer piece by
/// piece as it is written. Unless `think`, a reasoning model is asked to
/// answer at once; a server that does not know the field ignores it.
pub fn request(model: &str, messages: &[Message], think: bool, temperature: Option<f64>) -> Value {
    let mut body = json!({
        "model": model,
        "stream": true,
        "messages": messages
            .iter()
            .map(|m| match &m.image {
                Some(image) => json!({"role": m.role, "content": [{"type": "text", "text": m.content}, {"type": "image_url", "image_url": {"url": image}}]}),
                None => json!({"role": m.role, "content": m.content}),
            })
            .collect::<Vec<_>>(),
    });
    if !think {
        body["reasoning_effort"] = json!("none");
    }
    if let Some(t) = temperature {
        body["temperature"] = json!(t);
    }
    body
}

/// The model names in the answer to `GET /v1/models`.
pub fn models(answer: &Value) -> Vec<String> {
    answer["data"]
        .as_array()
        .map(|list| list.iter().filter_map(|m| m["id"].as_str()).map(str::to_owned).collect())
        .unwrap_or_default()
}

/// What the model wrote, or the server's own reason for refusing.
pub fn reply(answer: &Value) -> Result<String, String> {
    if let Some(text) = answer["choices"][0]["message"]["content"].as_str() {
        let text = without_thinking(text);
        if !text.is_empty() {
            return Ok(text);
        }
        return Err("The model answered with nothing.".into());
    }
    let reason = answer["error"]["message"].as_str().or_else(|| answer["error"].as_str());
    Err(reason.map_or_else(|| "The server did not answer as a chat endpoint does.".into(), str::to_owned))
}

/// One line of a streamed answer.
#[derive(Debug, PartialEq)]
pub enum Piece {
    /// More of the answer's text.
    Text(String),
    /// More of a reasoning model's notes to itself, which are not shown.
    Thinking(String),
    /// The answer is complete.
    Done,
    /// The server's own reason for stopping.
    Problem(String),
}

/// Read one line of the event stream; None for a line that carries nothing
/// (a blank, a comment, a role or reasoning-only chunk) or is not an event.
pub fn piece(line: &str) -> Option<Piece> {
    let data = line.trim().strip_prefix("data:")?.trim();
    if data == "[DONE]" {
        return Some(Piece::Done);
    }
    let event: Value = serde_json::from_str(data).ok()?;
    if let Some(reason) = event["error"]["message"].as_str().or_else(|| event["error"].as_str()) {
        return Some(Piece::Problem(reason.to_string()));
    }
    let delta = &event["choices"][0]["delta"];
    let part = |key: &str| delta[key].as_str().filter(|text| !text.is_empty()).map(str::to_owned);
    part("content").map(Piece::Text).or_else(|| part("reasoning_content").or_else(|| part("reasoning")).map(Piece::Thinking))
}

/// The answer with a reasoning model's `<think>…</think>` notes removed;
/// notes still being written (no closing tag yet) are hidden too.
pub fn without_thinking(text: &str) -> String {
    let mut out = String::new();
    // Some servers open the thinking in the chat template and send only
    // its end: all before a lone </think> is thinking.
    let mut rest = match (text.find("<think>"), text.find("</think>")) {
        (open, Some(end)) if open.is_none_or(|open| open > end) => &text[end + "</think>".len()..],
        _ => text,
    };
    while let Some(start) = rest.find("<think>") {
        out.push_str(&rest[..start]);
        match rest[start..].find("</think>") {
            Some(end) => rest = &rest[start + end + "</think>".len()..],
            None => rest = "",
        }
    }
    out.push_str(rest);
    out.trim().to_string()
}

/// The script inside an answer: the fenced block that holds an `Issue:`
/// line, else the first fenced block, else the answer itself.
pub fn script_in(answer: &str) -> String {
    let blocks: Vec<&str> = answer
        .split("```")
        .skip(1)
        .step_by(2)
        // The rest of the opening fence's line is its language tag.
        .map(|block| block.split_once('\n').map_or("", |(_, body)| body))
        .collect();
    let has_issue = |block: &str| block.lines().any(|l| l.trim_start().to_ascii_lowercase().starts_with("issue:"));
    blocks
        .iter()
        .find(|block| has_issue(block))
        .or(blocks.first())
        .map_or(answer, |block| block)
        .trim()
        .to_string()
}

/// The script with every `Layout:` line dropped that the importer refuses
/// (slots that do not match the page's panels, a shape it cannot read, one
/// in the wrong place), and how many were dropped. The line is optional (the
/// app picks a layout for the panel count), and a small model miscounts it
/// more than anything else; refusing the whole script for it helps no one.
pub fn without_bad_layouts(script: &str) -> (String, usize) {
    let mut lines: Vec<&str> = script.lines().collect();
    let mut dropped = 0;
    // Each pass removes one line, so this ends.
    while let Err(problem) = crate::comic_script::parse(&lines.join("\n")) {
        let at = problem.line.wrapping_sub(1);
        let is_layout = lines.get(at).is_some_and(|l| l.trim().trim_start_matches('#').trim_start().to_ascii_lowercase().starts_with("layout"));
        if !is_layout {
            break;
        }
        lines.remove(at);
        dropped += 1;
    }
    (if dropped == 0 { script.to_string() } else { lines.join("\n") }, dropped)
}

/// The server's own address, without the "/v1" of the OpenAI paths: where
/// LM Studio's and Ollama's own endpoints live.
pub fn server_root(address: &str) -> String {
    let at = url(address, "");
    at.strip_suffix("/v1").unwrap_or(&at).to_string()
}

/// Whether Ollama's `GET /api/ps` lists `model` as loaded. A name given
/// without a tag means its "latest".
pub fn ollama_has_loaded(running: &Value, model: &str) -> bool {
    let tagged = format!("{model}:latest");
    running["models"].as_array().into_iter().flatten().any(|m| [&m["name"], &m["model"]].iter().any(|name| name.as_str().is_some_and(|name| name == model || name == tagged)))
}

/// The loaded instances of `model` in LM Studio's `GET /api/v1/models`.
pub fn loaded_instances(listed: &Value, model: &str) -> Vec<String> {
    listed["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["key"] == model)
        .flat_map(|m| m["loaded_instances"].as_array().into_iter().flatten())
        .filter_map(|instance| instance["id"].as_str().map(str::to_owned))
        .collect()
}

/// The system prompt of "check the page's render": the page's script, and
/// what to look for in the picture sent with it. The model must describe
/// each panel before it judges: asked only for problems, a real vision
/// model answered "No problems found" on a page with two (2026-12-10).
/// `lettered` is false for an art render, whose lettering is added later.
/// The answer is a list for the user to read; nothing is changed.
pub fn render_check_instructions(page_script: &str, lettered: bool) -> String {
    let lettering = if lettered {
        "The page is lettered: every caption, balloon and sound effect of the script should be in its panel, spelled as written and given to the right character."
    } else {
        "This is the art before lettering: the script's captions, balloons and sound effects are added later, so their absence is not a problem. Words drawn into the picture are a problem unless a shot asks for them (a sign, a logo, a screen)."
    };
    format!("You check a comic page against its script. The picture is the page; the script is below. {lettering}\n\nWrite one line for each panel of the picture, top to bottom, in this form:\nPanel N: shows <what is in the picture>; words: <every word written in it, or none>; <matches, or problem: what differs from the script>\n\nThen one last line: either the panels that are missing or extra compared with the script, or \"Panel count matches.\" Report only what you can see. Do not rewrite the script.\n\nThe script:\n```\n{}\n```", page_script.trim())
}

/// The page numbers the user's words name: "page 2", "Page two", "p. 3"
/// is not read. Revise changes only the open page, and asked about page 2
/// with page 4 open it rewrote page 4's panel 3 (2026-12-15).
pub fn named_pages(text: &str) -> Vec<usize> {
    const WORDS: [&str; 12] = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    words.windows(2).filter(|pair| pair[0] == "page")
        .filter_map(|pair| pair[1].parse().ok().or_else(|| WORDS.iter().position(|w| *w == pair[1]).map(|i| i + 1)))
        .collect()
}

/// The first look of "check the page's render": the picture alone, before
/// the script. Shown the script with the picture, a vision model repeated
/// the shot back ("jaw dropped wide open; matches") over a face whose
/// mouth was closed; asked with the picture alone, it saw it was closed.
pub fn blind_look_instructions() -> &'static str {
    "Describe this comic page panel by panel: top to bottom, and left to right within a row. For each panel write one line starting \"Panel N:\" with who is in it (how many people, what they wear), each one's pose and facial expression (mouth open or closed, where the eyes look), what they hold, the setting and light, and every word written in it, exactly as written, or \"no words\". Describe only what you can see; do not guess a story or what anyone is thinking."
}

/// Added to the check's instructions in place of the picture: what the
/// first look saw, which the check judges from.
pub fn described_note(description: &str) -> String {
    format!("\n\nThe picture is not sent with this message. Below is what it shows, panel by panel, written by someone who looked at it before reading the script. Judge only from this description: where it does not show what a shot asks for (who, how many, pose, expression, what is held, the words), that is a problem, even if the script says otherwise.\n\nWhat the picture shows:\n```\n{}\n```", description.trim())
}

/// Told with the picture of the page as drawn, when the user shows the
/// model the page: it compares and rewrites the shots the render missed.
pub fn look_note() -> &'static str {
    "\n\nThe picture sent with the user's message is this page as it is drawn now. Look at it panel by panel against the page's script. Where the picture misses or contradicts what a shot asks for (who is there, how many, pose, expression, clothing, colours, what is held, the setting), say so first in a few short lines, then rewrite those shots so the next render gets them right: plain, concrete words for what must be seen, and leave the shots it got right as they are. Do what the user asks; if they only ask what is wrong, list it and still give the page with the fixes."
}

/// What the model is told when the importer refuses its script.
pub fn refusal(problem: &str) -> String {
    format!("PromptWaffle refused that script: {problem}. Fix it by the rules and answer with the whole corrected script in one fenced text block.")
}

/// One step of "work on the comic, step by step": what the model asks the
/// app to do next. Pages and panels count from 1, panels in reading order.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Step {
    Open { page: usize },
    /// Give a panel a new shot (what the art shows).
    Revise { page: usize, panel: usize, shot: String },
    Generate { page: usize },
    /// Draw one panel again, from its shot, and put it on the page.
    Redraw { page: usize, panel: usize },
    Letter { page: usize, model: bool },
    Check { page: usize },
    Approve { page: usize },
    Done,
}

impl Step {
    /// The card's title: "Redraw page 2 · panel 3".
    pub fn title(&self) -> String {
        match self {
            Step::Open { page } => format!("Open page {page}"),
            Step::Revise { page, panel, .. } => format!("Revise page {page} · panel {panel}"),
            Step::Generate { page } => format!("Generate page {page}"),
            Step::Redraw { page, panel } => format!("Redraw page {page} · panel {panel}"),
            Step::Letter { page, model: false } => format!("Letter page {page} · by hand"),
            Step::Letter { page, model: true } => format!("Letter page {page} · with the model"),
            Step::Check { page } => format!("Check page {page}"),
            Step::Approve { page } => format!("Approve page {page}"),
            Step::Done => "Done".into(),
        }
    }

    /// What the step does, under its title.
    pub fn what(&self) -> String {
        match self {
            Step::Open { .. } => "Opens the page in the Comic view.".into(),
            Step::Revise { shot, .. } => format!("New shot: \u{201c}{shot}\u{201d} The other panels stay as they are. Undo puts it back."),
            Step::Generate { .. } => "Draws the page with the comic's Style Lab settings. The result is a new render; the ones before stay.".into(),
            Step::Redraw { .. } => "Draws only this panel again, from its shot, and puts it over the page's art. The result is a new render; the one before stays.".into(),
            Step::Letter { model: false, .. } => "Draws the page's lettering as placed on its newest art. A new lettered take.".into(),
            Step::Letter { model: true, .. } => "Draws the lettering as placed, then the lettering model redraws it as comic lettering. A new lettered take.".into(),
            Step::Check { .. } => "Looks at the page first, then reads its script, and says what does not match.".into(),
            Step::Approve { .. } => "Marks the page's newest render approved, for Final proof.".into(),
            Step::Done => String::new(),
        }
    }

    pub fn page(&self) -> Option<usize> {
        match self {
            Step::Open { page } | Step::Revise { page, .. } | Step::Generate { page } | Step::Redraw { page, .. }
            | Step::Letter { page, .. } | Step::Check { page } | Step::Approve { page } => Some(*page),
            Step::Done => None,
        }
    }
}

/// The step an answer ends with: its last line starting "Step:" (bold or
/// not). None when it has none; Err when it has one that cannot be read.
pub fn step_in(text: &str) -> Option<Result<Step, String>> {
    let answer = without_thinking(text);
    let line = answer.lines().rev().map(|l| l.trim().trim_matches(|c| c == '*' || c == '`' || c == '>').trim())
        .find(|l| l.len() > 5 && l[..5].eq_ignore_ascii_case("step:"))?;
    Some(read_step(line[5..].trim()))
}

fn read_step(rest: &str) -> Result<Step, String> {
    let (head, words) = match rest.split_once(':') {
        Some((head, words)) => (head, words.trim().trim_matches(|c| c == '"' || c == '\u{201c}' || c == '\u{201d}').trim()),
        None => (rest, ""),
    };
    let lower = head.to_lowercase();
    let tokens: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let number_after = |word: &str| tokens.windows(2).find(|pair| pair[0] == word).and_then(|pair| pair[1].parse::<usize>().ok()).filter(|n| *n > 0);
    let verb = tokens.first().copied().unwrap_or_default();
    if verb == "done" {
        return Ok(Step::Done);
    }
    let page = number_after("page").ok_or_else(|| format!("\u{201c}{rest}\u{201d} names no page: write \u{201c}page\u{201d} and its number"))?;
    let panel = || number_after("panel").ok_or_else(|| format!("\u{201c}{rest}\u{201d} names no panel: write \u{201c}panel\u{201d} and its number"));
    Ok(match verb {
        "open" => Step::Open { page },
        "revise" => {
            let panel = panel()?;
            if words.is_empty() {
                return Err(format!("\u{201c}{rest}\u{201d} gives no new shot: put it after a colon"));
            }
            Step::Revise { page, panel, shot: words.to_string() }
        }
        "generate" => Step::Generate { page },
        "redraw" => Step::Redraw { page, panel: panel()? },
        "letter" => Step::Letter { page, model: tokens.contains(&"model") },
        "check" => Step::Check { page },
        "approve" => Step::Approve { page },
        other => return Err(format!("\u{201c}{other}\u{201d} is not a step: use open, revise, generate, redraw, letter, check, approve or done")),
    })
}

/// One page as the step-by-step model is told about it.
pub struct PageState {
    pub name: String,
    /// Each panel's shot, in reading order.
    pub shots: Vec<String>,
    pub renders: usize,
    /// The newest render has lettering on it.
    pub lettered: bool,
    /// Lettering pieces placed on the page (balloons, captions, sound effects).
    pub words: usize,
    pub approved: bool,
    pub panel_by_panel: bool,
}

/// What the model is told in "work on the comic, step by step".
/// `cast`: (@ name without the @, full name, look) of everyone on the comic's pages.
pub fn step_instructions(title: &str, style: &str, cast: &[(String, String, String)], pages: &[PageState], open: Option<usize>) -> String {
    let mut out = String::from("You work in PromptWaffle's Comic view with the user, one step at a time. You cannot press buttons yourself: you propose one step, the user presses Go, and you are told what happened. Then you propose the next step, until the user's request is done.\n\nEnd every answer with exactly one step line, the last line of the answer, in one of these forms:\nStep: open page N\nStep: revise page N panel M: <the panel's new shot>\nStep: generate page N\nStep: redraw page N panel M\nStep: letter page N\nStep: letter page N with model\nStep: check page N\nStep: approve page N\nStep: done\n\nWhat the steps do:\n- revise: replaces one panel's shot (what its art shows). Write the whole new shot in plain, concrete words for what must be seen: who, pose, facial expression, what is held, the setting. It changes words only; nothing is drawn.\n- generate: draws the whole page from its shots. Use it for a page with no render, or when most panels are wrong.\n- redraw: draws one panel again from its shot and puts it on the page; the rest of the page stays. When the user asks to change a panel, revise its shot first, then redraw it.\n- check: looks at the newest render and compares it with the shots. Check after every generate or redraw.\n- letter: puts the page's lettering (balloons, captions, sound effects) on its newest art. \"with model\" then has the lettering model redraw it as comic lettering. Letter only when the art is right.\n- approve: marks the newest render approved for the finished book. Only when the user is happy with the page.\n- done: nothing more to do; say what was done.\n\nPages and panels count from 1; panels in reading order, as listed below. Before the step line, say in one or two short sentences what you will do and why. If a step fails, say so plainly and propose a fix or ask the user. Do only what the user asked; never redraw or approve a page the user did not ask about.\n\n");
    if !cast.is_empty() {
        out.push_str("Write the people in a shot by @ name: @name means that person is drawn in the panel, and the image model is sent their description. A plain name is only words: \"Dex's hand reaches in\" draws a hand, not Dex. Use only these @ names:\n");
        for (handle, name, look) in cast {
            out.push_str(&format!("@{handle} = {name}{}\n", if look.trim().is_empty() { String::new() } else { format!(": {}", look.trim()) }));
        }
        out.push('\n');
    }
    out.push_str(&format!("The comic: \u{201c}{title}\u{201d}."));
    if !style.trim().is_empty() {
        out.push_str(&format!(" Its look: {}.", style.trim()));
    }
    out.push('\n');
    for (at, page) in pages.iter().enumerate() {
        let n = at + 1;
        let state = match (page.renders, page.approved) {
            (0, _) => "no render yet".to_string(),
            (count, approved) => format!("{count} render{}, the newest {}{}", if count == 1 { "" } else { "s" },
                if page.lettered { "lettered" } else { "not lettered" }, if approved { ", approved" } else { "" }),
        };
        out.push_str(&format!("\nPage {n} ({}){}: {state}; {} lettering piece{}{}.\n", page.name,
            if open == Some(n) { ", open now" } else { "" }, page.words, if page.words == 1 { "" } else { "s" },
            if page.panel_by_panel { "; drawn panel by panel" } else { "" }));
        for (p, shot) in page.shots.iter().enumerate() {
            out.push_str(&format!("  Panel {}: {}\n", p + 1, if shot.trim().is_empty() { "(no shot)" } else { shot.trim() }));
        }
    }
    out
}

/// What the model is told after a step: what happened.
pub fn step_result(step: &Step, outcome: &Result<String, String>) -> String {
    match outcome {
        Ok(done) => format!("Step done: {}. {done}\nPropose the next step.", step.title()),
        Err(why) => format!("Step failed: {}. {why}\nSay so to the user and propose what to do.", step.title()),
    }
}

/// What the model is told when its step line could not be read.
pub fn step_refusal(problem: &str) -> String {
    format!("PromptWaffle could not read your step line: {problem}. Answer again and end with one step line in one of the forms given.")
}

#[cfg(test)]
mod tests {
    #[test]
    fn step_lines_are_read() {
        let step = |t: &str| super::step_in(t).unwrap();
        assert_eq!(step("I'll redraw it.\nStep: redraw page 2 panel 3"), Ok(super::Step::Redraw { page: 2, panel: 3 }));
        assert_eq!(step("**Step:** generate page 1"), Ok(super::Step::Generate { page: 1 }));
        assert_eq!(step("Step: revise page 2, panel 3: \"Close-up, mouth wide open: a scream\""),
            Ok(super::Step::Revise { page: 2, panel: 3, shot: "Close-up, mouth wide open: a scream".into() }));
        assert_eq!(step("Step: letter page 4 with model"), Ok(super::Step::Letter { page: 4, model: true }));
        assert_eq!(step("Step: letter page 4"), Ok(super::Step::Letter { page: 4, model: false }));
        assert_eq!(step("All done.\nStep: done"), Ok(super::Step::Done));
        // The last step line counts; thinking is not read.
        assert_eq!(step("<think>Step: approve page 9</think>Step: check page 1\nmore\nStep: check page 2"), Ok(super::Step::Check { page: 2 }));
        assert!(super::step_in("Nothing to do.").is_none());
        assert!(step("Step: redraw page 2").is_err());
        assert!(step("Step: revise page 2 panel 1").is_err());
        assert!(step("Step: paint page 2").is_err());
        assert!(step("Step: generate the page").is_err());
    }

    #[test]
    fn the_pages_a_request_names_are_read() {
        assert_eq!(super::named_pages("On page 2 panel 3, redo the face"), vec![2]);
        assert_eq!(super::named_pages("Page two: shorter words"), vec![2]);
        assert_eq!(super::named_pages("make panel 3 darker"), Vec::<usize>::new());
        assert_eq!(super::named_pages("the front page is fine"), Vec::<usize>::new());
    }

    use super::*;

    #[test]
    fn settings_round_trip_and_default_off() {
        let dir = std::env::temp_dir().join(format!("pw-assistant-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(Settings::load(&dir), Settings::default());
        assert!(!Settings::default().enabled);
        let s = Settings { enabled: true, address: "http://192.168.1.20:1234".into(), model: "qwen2.5:14b".into(), think: true, temperature: Some(0.7), servers: vec![Server { address: "http://127.0.0.1:1234".into(), model: "small".into(), name: "Desk".into() }], unload: true };
        s.save(&dir).unwrap();
        assert_eq!(Settings::load(&dir), s);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn url_takes_the_address_however_it_is_written() {
        for address in ["127.0.0.1:11434", "http://127.0.0.1:11434/", "http://127.0.0.1:11434/v1", "http://127.0.0.1:11434/v1/"] {
            assert_eq!(url(address, "/models"), "http://127.0.0.1:11434/v1/models", "{address}");
        }
    }

    #[test]
    fn instructions_carry_the_format_without_front_matter() {
        let text = comic_script_instructions();
        assert!(text.contains("Issue: <title>"));
        assert!(!text.contains("name: promptwaffle-comic-script"));
    }

    #[test]
    fn the_skills_own_example_is_what_the_importer_reads() {
        // The instructions and the parser must not drift apart.
        let script = script_in(&comic_script_instructions());
        assert!(crate::comic_script::parse(&script).is_ok(), "{script}");
    }

    #[test]
    fn reply_reads_the_text_and_drops_thinking() {
        let answer = json!({"choices": [{"message": {"content": "<think>pages…</think>\nHere:\n```text\nIssue: A\n```"}}]});
        assert_eq!(reply(&answer).unwrap(), "Here:\n```text\nIssue: A\n```");
        assert_eq!(reply(&json!({"error": {"message": "model 'x' not found"}})).unwrap_err(), "model 'x' not found");
        assert!(reply(&json!({"choices": [{"message": {"content": "<think>never closed"}}]})).is_err());
    }

    #[test]
    fn the_words_round_a_script_are_its_notes() {
        assert_eq!(notes_beside_script("Off: the hair.\n```text\nIssue: A\n```\nFixed the hair."), "Off: the hair.\n\nFixed the hair.");
        assert_eq!(notes_beside_script("```text\nIssue: A\n```"), "");
        assert_eq!(notes_beside_script("No script here."), "");
    }

    #[test]
    fn thinking_sent_without_its_opening_tag_is_dropped() {
        // The chat template opened it; only the end came in the answer.
        assert_eq!(without_thinking("Let me look at panel 1...\n</think>\nPanel 1 is fine."), "Panel 1 is fine.");
        assert_eq!(without_thinking("A <think>x</think> B"), "A  B");
    }

    #[test]
    fn script_is_taken_from_its_fence() {
        assert_eq!(script_in("Sure.\n```text\nIssue: A\nPage 1\n```\nEnjoy."), "Issue: A\nPage 1");
        assert_eq!(script_in("```json\n{}\n```\n```\nIssue: B\n```"), "Issue: B");
        assert_eq!(script_in("Issue: C\nPage 1"), "Issue: C\nPage 1");
    }

    #[test]
    fn page_cast_note_keeps_only_notes() {
        assert_eq!(page_cast_note(&[("Page 1".into(), vec![("Daisy".into(), " ".into())])]), "");
        let note = page_cast_note(&[
            ("Page 1".into(), vec![("Daisy".into(), "".into())]),
            ("Page 3".into(), vec![("Daisy".into(), "winter coat, red scarf".into()), ("Cat".into(), "".into())]),
        ]);
        assert!(note.contains("- Page 3, Daisy: winter coat, red scarf\n"), "{note}");
        assert!(!note.contains("Page 1") && !note.contains("Cat"), "{note}");
    }

    #[test]
    fn library_note_names_the_cast_and_the_look() {
        assert_eq!(library_note(&[], "  "), "");
        let note = library_note(&[("Lan".into(), "male, 30s, short black hair".into()), ("Vexa".into(), String::new())], "Black ink, muted colours");
        assert!(note.contains("- Lan: male, 30s, short black hair\n- Vexa\n"));
        assert!(note.contains("take no places, subjects or colours from this look:\nBlack ink, muted colours"));
    }

    #[test]
    fn a_name_is_found_only_as_a_word() {
        assert!(named_in("Lan [left]: Are you hearing this?", "Lan"));
        assert!(named_in("Close on LAN!", "lan"));
        assert!(named_in("Wide shot of Mara Vey's desk", "Mara Vey"));
        assert!(!named_in("Landing on the plan", "Lan"));
        assert!(!named_in("anything", " "));
        // A script calls people by one part of their name.
        assert!(named_in("Rosa [left]: Don't touch it.", "Rosa Quintero"));
        assert!(named_in("Quintero steps through", "Rosa Quintero"));
        assert!(named_in("The Choir rises", "The Choir"));
        assert!(!named_in("The door opens", "The Choir"));
        assert!(!named_in("Captain's log", "Captain Rosa"));
    }

    #[test]
    fn a_page_written_as_a_script_reads_back_the_same() {
        let script = crate::comic_script::parse(crate::comic_script::EXAMPLE).unwrap();
        for page in &script.pages {
            let written = crate::comic_script::write_page(&script.title, &script.style, page);
            let back = crate::comic_script::parse(&written).unwrap_or_else(|e| panic!("{e}\n{written}"));
            let mut copy = page.clone();
            crate::comic_script::revise(&mut copy, &back.pages[0]).unwrap();
            assert_eq!(&copy, page, "{written}");
        }
    }

    #[test]
    fn a_revision_changes_words_and_keeps_the_placement() {
        use crate::comic::LetteringPoint;
        let mut page = crate::comic_script::parse("Issue: A\nPage 1\nPanel 1: Lan at the console.\nLan [left]: Hello?\nSFX: KZZT").unwrap().pages.remove(0);
        let place = LetteringPoint { x: 0.25, y: 0.5 };
        page.edit_lettering(0, |rows| rows[0].position = Some(place));
        let revised = crate::comic_script::parse("Issue: A\nPage 1\nPanel 1: Lan leans over the console, lit from below.\nLan: Is anyone there?\nCaption: No one was.").unwrap().pages.remove(0);
        let layout = page.layout.clone();
        crate::comic_script::revise(&mut page, &revised).unwrap();
        assert_eq!(page.layout, layout);
        assert_eq!(page.text(0), "Lan leans over the console, lit from below.");
        let rows = page.lettering(0);
        assert_eq!((rows[0].text.as_str(), rows[0].position, rows[0].tail), ("Is anyone there?", Some(place), crate::comic::TailSide::Left));
        // The second row changed kind: it comes in as written, unplaced.
        assert_eq!((rows[1].kind, rows[1].text.as_str(), rows[1].position), (crate::comic::LetteringKind::Caption, "No one was.", None));
    }

    #[test]
    fn a_revision_with_another_panel_count_is_refused() {
        let mut page = crate::comic_script::parse("Issue: A\nPage 1\nPanel 1: One.").unwrap().pages.remove(0);
        let before = page.clone();
        let revised = crate::comic_script::parse("Issue: A\nPage 1\nPanel 1: One.\nPanel 2: Two.").unwrap().pages.remove(0);
        assert!(crate::comic_script::revise(&mut page, &revised).unwrap_err().contains("2 panels and the page has 1"));
        assert_eq!(page, before);
    }

    #[test]
    fn a_stream_is_read_line_by_line() {
        assert_eq!(piece(r#"data: {"choices":[{"delta":{"content":"Issue: A"}}]}"#), Some(Piece::Text("Issue: A".into())));
        assert_eq!(piece("data: [DONE]"), Some(Piece::Done));
        assert_eq!(piece(r#"data: {"error":{"message":"context too long"}}"#), Some(Piece::Problem("context too long".into())));
        assert_eq!(piece(r#"data: {"choices":[{"delta":{"role":"assistant","reasoning_content":"hm"}}]}"#), Some(Piece::Thinking("hm".into())));
        // Nothing to show: the role chunk, a comment, a blank, plain JSON.
        for line in [r#"data: {"choices":[{"delta":{"role":"assistant"}}]}"#, ": keep-alive", "", r#"{"choices":[]}"#] {
            assert_eq!(piece(line), None, "{line}");
        }
        assert_eq!(request("m", &[], true, None)["stream"], true);
        assert_eq!(request("m", &[], true, None).get("reasoning_effort"), None);
        assert_eq!(request("m", &[], false, None)["reasoning_effort"], "none");
        assert_eq!(request("m", &[], false, None).get("temperature"), None);
        assert_eq!(request("m", &[], false, Some(0.4))["temperature"], 0.4);
        // Words alone go as a string; with a picture, as parts.
        let seen = request("m", &[Message { role: "user", content: "Check it.".into(), image: Some("data:image/png;base64,AAAA".into()) }, Message { role: "user", content: "x".into(), image: None }], false, None);
        assert_eq!(seen["messages"][0]["content"][0]["text"], "Check it.");
        assert_eq!(seen["messages"][0]["content"][1]["image_url"]["url"], "data:image/png;base64,AAAA");
        assert_eq!(seen["messages"][1]["content"], "x");
        assert_eq!(without_thinking("<think>still thinking"), "");
    }

    #[test]
    fn a_miscounted_layout_line_is_dropped_not_refused() {
        let script = "Issue: A\nPage 1\nLayout: 1 / 2\nPanel 1: One.\nPanel 2: Two.\nPage 2\nLayout: 2\nPanel 1: One.\nPanel 2: Two.";
        assert!(crate::comic_script::parse(script).is_err());
        let (fixed, dropped) = without_bad_layouts(script);
        assert_eq!(dropped, 1);
        assert_eq!(fixed, "Issue: A\nPage 1\nPanel 1: One.\nPanel 2: Two.\nPage 2\nLayout: 2\nPanel 1: One.\nPanel 2: Two.");
        assert!(crate::comic_script::parse(&fixed).is_ok());
        // A good script, and one refused for another reason, are left as they are.
        assert_eq!(without_bad_layouts("Issue: A\nPage 1\nPanel 1: One."), ("Issue: A\nPage 1\nPanel 1: One.".to_string(), 0));
        assert_eq!(without_bad_layouts("Page 1\nPanel 1: One.").1, 0);
        // A layout the importer cannot read at all goes the same way.
        let (fixed, dropped) = without_bad_layouts("Issue: A\nPage 1\nLayout: one wide, then two\nPanel 1: One.");
        assert_eq!((dropped, crate::comic_script::parse(&fixed).is_ok()), (1, true));
    }

    #[test]
    fn tasks_are_seeded_once_and_read_from_their_files() {
        let dir = std::env::temp_dir().join(format!("pw-assistant-tasks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(tasks(&dir).is_empty());
        seed_tasks(&dir).unwrap();
        let titles: Vec<String> = tasks(&dir).into_iter().map(|t| t.title).collect();
        assert_eq!(titles, ["Improve the prompt", "Shorten the prompt", "Tags to sentences"]);
        // A deleted task stays deleted; the user's own is listed; a file with no instructions is not.
        std::fs::remove_file(tasks_dir(&dir).join("shorten-prompt.md")).unwrap();
        std::fs::write(tasks_dir(&dir).join("mine.md"), "# A haiku\nTurn the prompt into a haiku.").unwrap();
        std::fs::write(tasks_dir(&dir).join("empty.md"), "# Nothing").unwrap();
        seed_tasks(&dir).unwrap();
        let titles: Vec<String> = tasks(&dir).into_iter().map(|t| t.title).collect();
        assert_eq!(titles, ["A haiku", "Improve the prompt", "Tags to sentences"]);
        // The script rules are the built-in until the user writes their own.
        assert_eq!(script_rules(&dir), comic_script_instructions());
        std::fs::write(tasks_dir(&dir).join("comic-script.md"), "My rules.\n").unwrap();
        assert_eq!(script_rules(&dir), "My rules.");
        assert_eq!(tasks(&dir).len(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_task_sends_the_prompt_and_its_answer_is_cleaned() {
        let t = task("x", "# Shorten\n\nCut it.\n").unwrap();
        assert_eq!((t.title.as_str(), t.instructions.as_str()), ("Shorten", "Cut it."));
        assert_eq!(task_instructions(&t, " a fox, snow "), "Cut it.\n\nThe user's prompt:\n```\na fox, snow\n```");
        assert!(task_instructions(&t, " ").contains("no prompt on the board yet"));
        assert_eq!(answer_text("```\na fox in snow\n```"), "a fox in snow");
        assert_eq!(answer_text("\"a fox in snow\""), "a fox in snow");
        assert_eq!(answer_text("a \"red\" fox"), "a \"red\" fox");
        assert_eq!(answer_text("\"red\" fox, \"blue\" sky"), "\"red\" fox, \"blue\" sky");
    }

    #[test]
    fn servers_are_remembered_once_and_a_key_stays_off_plain_http() {
        let mut s = Settings { address: "127.0.0.1:1234/".into(), model: "a".into(), ..Default::default() };
        s.remember();
        s.model = "b".into();
        s.address = "http://127.0.0.1:1234".into();
        s.remember();
        assert_eq!(s.servers, [Server { address: "http://127.0.0.1:1234".into(), model: "b".into(), name: String::new() }]);
        assert_eq!(s.model_at("127.0.0.1:1234"), Some("b"));
        s.forget("127.0.0.1:1234");
        assert!(s.servers.is_empty());

        assert_eq!(temperature(" 0,7 "), Some(0.7));
        for bad in ["", "hot", "-1", "2.5"] {
            assert_eq!(temperature(bad), None, "{bad}");
        }

        // An @ after the host (a path or query) is no user name.
        assert!(key_allowed("https://api.example.com/v1?from=me@home"));
        assert!(!key_allowed("https://localhost@other.host"), "https does not excuse a hidden host");
        assert!(!key_allowed("https://user:pass@api.example.com/v1"));
        for ok in ["https://api.example.com/v1", "127.0.0.1:11434", "http://localhost:1234/v1", "http://[::1]:8080"] {
            assert!(key_allowed(ok), "{ok}");
        }
        for no in ["http://192.168.1.20:1234", "http://api.example.com", "example.com", "http://localhost.evil.com", "http://localhost:x@other.host", "http://127.0.0.1@other.host/v1", "http://localhost\\@other.host"] {
            assert!(!key_allowed(no), "{no}");
        }
    }

    #[test]
    fn a_loaded_model_is_found_for_unloading() {
        assert_eq!(server_root("127.0.0.1:1234/v1/"), "http://127.0.0.1:1234");
        assert_eq!(server_root("http://localhost:11434"), "http://localhost:11434");
        let listed = json!({"models": [
            {"key": "a", "loaded_instances": [{"id": "a"}, {"id": "a:2"}]},
            {"key": "b", "loaded_instances": []},
        ]});
        assert_eq!(loaded_instances(&listed, "a"), ["a", "a:2"]);
        assert!(loaded_instances(&listed, "b").is_empty());
        assert!(loaded_instances(&json!({"data": []}), "a").is_empty());
        let running = json!({"models": [{"name": "smollm2:135m", "model": "smollm2:135m"}, {"name": "qwen:latest"}]});
        assert!(ollama_has_loaded(&running, "smollm2:135m"));
        assert!(ollama_has_loaded(&running, "qwen"));
        assert!(!ollama_has_loaded(&running, "smollm2"));
        assert!(!ollama_has_loaded(&json!({"models": []}), "qwen"));
        assert!(render_check_instructions(" Page 1 ", true).contains("```\nPage 1\n```"));
        assert!(render_check_instructions("", true).contains("The page is lettered"));
        assert!(render_check_instructions("", false).contains("absence is not a problem"));
    }

    #[test]
    fn servers_list_the_known_ones_first_and_keep_their_names() {
        let mut s = Settings { address: "http://127.0.0.1:1234/v1".into(), ..Default::default() };
        s.add("Desk PC", "http://192.168.1.20:1234/v1");
        s.model = "qwen".into();
        s.remember();
        let names: Vec<(String, bool)> = s.server_list().into_iter().map(|(name, _, added)| (name, added)).collect();
        assert_eq!(names, [("LM Studio".to_string(), false), ("Ollama".to_string(), false), ("Desk PC".to_string(), true)], "LM Studio is remembered but shown once, as itself");
        s.add("Study", "192.168.1.20:1234");
        assert_eq!(s.servers.iter().filter(|x| x.name == "Study").count(), 1, "the same address is renamed, not added twice");
        let path = std::env::temp_dir().join(format!("pw-servers-{}", std::process::id()));
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path).servers, s.servers);
        let _ = std::fs::remove_dir_all(&path);

        s.address = "http://10.0.0.5:8080".into();
        assert_eq!(s.server_list().last().map(|x| x.1.clone()), Some("http://10.0.0.5:8080".into()), "the current address is shown even if not listed");
    }

    #[test]
    fn models_carry_what_lm_studio_says_about_them() {
        let listed = json!({"data": [{"id": "qwen/qwen3-4b"}, {"id": "google/gemma-3-12b"}, {"id": "text-embedding-nomic"}, {"id": "mystery"}]});
        let native = json!({"models": [
            {"type": "llm", "key": "qwen/qwen3-4b", "max_context_length": 32768, "loaded_instances": [{"config": {"context_length": 8192}}], "capabilities": {"vision": false, "trained_for_tool_use": true}},
            {"type": "llm", "key": "google/gemma-3-12b", "max_context_length": 131072, "loaded_instances": [], "capabilities": {"vision": true, "trained_for_tool_use": false}},
            {"type": "embedding", "key": "text-embedding-nomic", "loaded_instances": []},
        ]});
        let got = model_details(&listed, &native);
        assert_eq!(got.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["qwen/qwen3-4b", "google/gemma-3-12b", "mystery"], "an embedding model cannot chat");
        assert_eq!(got[0], ModelInfo { id: "qwen/qwen3-4b".into(), tools: Some(true), vision: Some(false), context: Some(32768), loaded_context: Some(8192), loaded: Some(true) });
        assert_eq!((got[1].vision, got[1].loaded), (Some(true), Some(false)));
        assert_eq!(got[2], ModelInfo { id: "mystery".into(), ..Default::default() });

        let older = json!({"data": [
            {"id": "qwen/qwen3-4b", "type": "llm", "state": "not-loaded", "max_context_length": 32768, "capabilities": ["tool_use"]},
            {"id": "google/gemma-3-12b", "type": "vlm", "state": "loaded", "loaded_context_length": 4096},
        ]});
        let got = model_details(&listed, &older);
        assert_eq!((got[0].tools, got[0].loaded), (Some(true), Some(false)));
        assert_eq!((got[1].vision, got[1].loaded_context), (Some(true), Some(4096)));
        assert_eq!(model_details(&listed, &Value::Null).len(), 4, "another server gives names only");
        assert_eq!([tokens(32768), tokens(262144), tokens(1 << 20)], ["32k", "256k", "1M"]);
    }

    #[test]
    fn models_are_listed_by_id() {
        let answer = json!({"object": "list", "data": [{"id": "llama3.2"}, {"id": "qwen2.5:14b"}]});
        assert_eq!(models(&answer), ["llama3.2", "qwen2.5:14b"]);
        assert!(models(&json!({})).is_empty());
    }
}
