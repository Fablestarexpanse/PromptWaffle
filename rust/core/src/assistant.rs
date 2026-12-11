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
}

impl Default for Settings {
    fn default() -> Self {
        Settings { enabled: false, address: DEFAULT_ADDRESS.into(), model: String::new(), think: false }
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
            think: m.get("think") == Some(&json!(true)),
        }
    }

    pub fn save(&self, data: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(data.join("assistant"))?;
        Store::write_json(
            &file(data),
            &json!({"enabled": self.enabled, "address": self.address, "model": self.model, "think": self.think}),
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
        note.push_str(&format!("\n\nThe user's comics have this look. Use it as the Style line, word for word, unless they ask for another:\n{look}\n"));
    }
    note
}

/// What the model is told when the task is to revise one page: the page as
/// it is now, as a script, and the shape the answer must keep.
pub fn revision_note(page_script: &str, panels: usize) -> String {
    format!("\n\nThis time the user is not asking for a new comic. They are changing one page of a comic they already have. The page as it is now:\n```text\n{}\n```\nAnswer with that page as a one-page script: the Issue line, the Style line if there is one, Page 1, and exactly {panels} panel{}, no Layout line. Change only what the user asks for and copy every other line as it is.", page_script.trim(), if panels == 1 { "" } else { "s" })
}

/// `name` stands in `text` as a word of its own, whatever its case: "Lan"
/// is named in "Lan [left]: Hi" and "LAN!", not in "Landing".
pub fn named_in(text: &str, name: &str) -> bool {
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
}

/// The body of `POST /v1/chat/completions`, asking for the answer piece by
/// piece as it is written. Unless `think`, a reasoning model is asked to
/// answer at once; a server that does not know the field ignores it.
pub fn request(model: &str, messages: &[Message], think: bool) -> Value {
    let mut body = json!({
        "model": model,
        "stream": true,
        "messages": messages.iter().map(|m| json!({"role": m.role, "content": m.content})).collect::<Vec<_>>(),
    });
    if !think {
        body["reasoning_effort"] = json!("none");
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
        let s = Settings { enabled: true, address: "http://192.168.1.20:1234".into(), model: "qwen2.5:14b".into(), think: true };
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
    fn library_note_names_the_cast_and_the_look() {
        assert_eq!(library_note(&[], "  "), "");
        let note = library_note(&[("Lan".into(), "male, 30s, short black hair".into()), ("Vexa".into(), String::new())], "Black ink, muted colours");
        assert!(note.contains("- Lan: male, 30s, short black hair\n- Vexa\n"));
        assert!(note.contains("Style line, word for word, unless they ask for another:\nBlack ink, muted colours"));
    }

    #[test]
    fn a_name_is_found_only_as_a_word() {
        assert!(named_in("Lan [left]: Are you hearing this?", "Lan"));
        assert!(named_in("Close on LAN!", "lan"));
        assert!(named_in("Wide shot of Mara Vey's desk", "Mara Vey"));
        assert!(!named_in("Landing on the plan", "Lan"));
        assert!(!named_in("anything", " "));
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
        assert_eq!(request("m", &[], true)["stream"], true);
        assert_eq!(request("m", &[], true).get("reasoning_effort"), None);
        assert_eq!(request("m", &[], false)["reasoning_effort"], "none");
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
    fn models_are_listed_by_id() {
        let answer = json!({"object": "list", "data": [{"id": "llama3.2"}, {"id": "qwen2.5:14b"}]});
        assert_eq!(models(&answer), ["llama3.2", "qwen2.5:14b"]);
        assert!(models(&json!({})).is_empty());
    }
}
