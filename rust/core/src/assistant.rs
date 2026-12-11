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
}

impl Default for Settings {
    fn default() -> Self {
        Settings { enabled: false, address: DEFAULT_ADDRESS.into(), model: String::new() }
    }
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
        }
    }

    pub fn save(&self, data: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(data.join("assistant"))?;
        Store::write_json(
            &file(data),
            &json!({"enabled": self.enabled, "address": self.address, "model": self.model}),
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

/// One message of the conversation as the endpoint takes it.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    /// "system", "user" or "assistant".
    pub role: &'static str,
    pub content: String,
}

/// The body of `POST /v1/chat/completions`.
pub fn request(model: &str, messages: &[Message]) -> Value {
    json!({
        "model": model,
        "stream": false,
        "messages": messages.iter().map(|m| json!({"role": m.role, "content": m.content})).collect::<Vec<_>>(),
    })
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

/// The answer with a reasoning model's `<think>…</think>` notes removed.
fn without_thinking(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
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

/// What the model is told when the importer refuses its script.
pub fn refusal(problem: &str) -> String {
    format!("PromptWaffle refused that script: {problem}. Fix it by the rules and answer with the whole corrected script in one fenced text block.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_and_default_off() {
        let dir = std::env::temp_dir().join(format!("pw-assistant-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(Settings::load(&dir), Settings::default());
        assert!(!Settings::default().enabled);
        let s = Settings { enabled: true, address: "http://192.168.1.20:1234".into(), model: "qwen2.5:14b".into() };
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
    fn script_is_taken_from_its_fence() {
        assert_eq!(script_in("Sure.\n```text\nIssue: A\nPage 1\n```\nEnjoy."), "Issue: A\nPage 1");
        assert_eq!(script_in("```json\n{}\n```\n```\nIssue: B\n```"), "Issue: B");
        assert_eq!(script_in("Issue: C\nPage 1"), "Issue: C\nPage 1");
    }

    #[test]
    fn models_are_listed_by_id() {
        let answer = json!({"object": "list", "data": [{"id": "llama3.2"}, {"id": "qwen2.5:14b"}]});
        assert_eq!(models(&answer), ["llama3.2", "qwen2.5:14b"]);
        assert!(models(&json!({})).is_empty());
    }
}
