//! Legacy `.txt` snippets: an optional `key: value` header, a `---` line, then
//! the text. Port of `parseSnippetTextFile` in electron/ipc/files.js.

use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn parse_snippet_text_file(content: &str) -> Value {
    let parts: Vec<&str> = content.split("---\n").collect();
    if parts.len() < 2 {
        return json!({ "text": content.trim(), "tags": [], "created": now_ms() });
    }
    let body = parts[1..].join("---\n");
    let mut tags: Vec<String> = Vec::new();
    let mut created: Option<i64> = None;
    let mut title = String::new();
    for line in parts[0].trim().lines() {
        let Some(colon) = line.find(':').filter(|&i| i > 0) else {
            continue;
        };
        let key = line[..colon].trim();
        let value = line[colon + 1..].trim();
        match key {
            "tags" => {
                tags = value
                    .split(',')
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                    .map(String::from)
                    .collect()
            }
            // JS parseInt: leading digits; 0 or garbage falls back to now.
            "created" => {
                let digits: String = value.chars().take_while(|c| c.is_ascii_digit()).collect();
                created = digits.parse().ok().filter(|&n: &i64| n != 0);
            }
            "title" => title = value.to_string(),
            _ => {}
        }
    }
    json!({
        "text": body.trim(),
        "tags": tags,
        "created": created.unwrap_or_else(now_ms),
        "title": title,
    })
}
