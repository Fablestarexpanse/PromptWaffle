//! File shapes. Only the fields the app reads are typed; everything else is
//! kept in `extra`, so writing a file back never drops data another version
//! of the app put there.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// A snippet file (`snippets/**/*.json`). Character snippets are snippets
/// with `type: "character"` and a `characterData` object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snippet {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tags: Option<Tags>,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Tags are a list in snippets and boards, but older files hold a plain string.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Tags {
    List(Vec<String>),
    Text(String),
}

impl Snippet {
    pub fn is_character(&self) -> bool {
        self.kind.as_deref() == Some("character")
    }

    /// Tags as the sidebar shows them: list joined with ", ", or the string.
    pub fn tags_display(&self) -> String {
        match &self.tags {
            Some(Tags::List(list)) => list.join(", "),
            Some(Tags::Text(text)) => text.clone(),
            None => String::new(),
        }
    }
}

/// A board file. `cards` and `images` stay untyped until the board UI is
/// ported (M2/M3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Board {
    pub id: String,
    pub name: String,
    pub tags: Vec<Value>,
    pub cards: Vec<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub images: Option<Vec<Value>>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Board {
    /// The Electron app's test for "this JSON file is a board": truthy `id`
    /// and `name`, array `cards` and `tags`.
    pub fn looks_like_board(v: &Value) -> bool {
        let truthy = |k: &str| match v.get(k) {
            Some(Value::String(s)) => !s.is_empty(),
            Some(Value::Null) | Some(Value::Bool(false)) | None => false,
            Some(Value::Number(n)) => n.as_f64() != Some(0.0),
            Some(_) => true,
        };
        truthy("id") && truthy("name") && v["cards"].is_array() && v["tags"].is_array()
    }

    pub fn image_count(&self) -> usize {
        self.images.as_ref().map_or(0, Vec::len)
    }
}
