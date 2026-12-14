//! Saved Style Lab styles, shared by every comic: a test prompt and the
//! workflow it ran with (models, LoRAs, settings), with a cover picture.
//! A style travels as a PNG: the cover with the style in a `tEXt` chunk.
//! A picture ComfyUI saved can be imported too, from its `prompt` chunk.

use crate::{
    comfy::{SeedMode, StyleSetup},
    comic::{self, TrashKind},
    store::Store,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// The `tEXt` keyword a style is kept under in an exported PNG.
const CHUNK: &str = "promptwaffle-style";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Style {
    #[serde(skip)]
    pub id: String,
    pub name: String,
    pub prompt: String,
    pub setup: StyleSetup,
    /// Seconds since 1970, UTC.
    #[serde(default)]
    pub saved: u64,
}

/// The library's own folder, laid out as a comic's (`comics/...`) so the
/// comic trash keeps deleted styles.
fn root(data: &Path) -> PathBuf {
    data.join("style-library")
}

fn folder(data: &Path, id: &str) -> Option<PathBuf> {
    (!id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
        .then(|| root(data).join("comics/styles").join(id))
}

/// Every saved style, newest first.
pub fn styles(data: &Path) -> Vec<Style> {
    let mut all: Vec<Style> = fs::read_dir(root(data).join("comics/styles")).into_iter().flatten().flatten()
        .filter_map(|entry| {
            let mut style: Style = serde_json::from_slice(&fs::read(entry.path().join("style.json")).ok()?).ok()?;
            style.id = entry.file_name().into_string().ok()?;
            Some(style)
        })
        .collect();
    all.sort_by(|a, b| b.saved.cmp(&a.saved).then(b.id.cmp(&a.id)));
    all
}

/// The style's cover picture, if it has one.
pub fn cover(data: &Path, id: &str) -> Option<PathBuf> {
    folder(data, id).map(|f| f.join("cover.png")).filter(|f| f.is_file())
}

/// Save a style with an optional cover (PNG bytes); its new id.
pub fn save(data: &Path, name: &str, prompt: &str, setup: &StyleSetup, cover: Option<&[u8]>) -> io::Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(io::Error::other("Give the style a name"));
    }
    let saved = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let styles = root(data).join("comics/styles");
    let id = (0..).map(|n| format!("{saved:010}-{n}")).find(|id| !styles.join(id).exists()).expect("a free name exists");
    let dir = styles.join(&id);
    fs::create_dir_all(&dir)?;
    let style = Style { id: id.clone(), name: name.into(), prompt: prompt.into(), setup: setup.clone(), saved };
    Store::write_json(&dir.join("style.json"), &serde_json::to_value(&style)?)?;
    if let Some(bytes) = cover {
        fs::write(dir.join("cover.png"), bytes)?;
    }
    Ok(id)
}

/// Give a saved style a new name.
pub fn rename(data: &Path, id: &str, name: &str) -> io::Result<()> {
    let name = name.trim();
    if name.is_empty() {
        return Err(io::Error::other("Give the style a name"));
    }
    let file = folder(data, id).ok_or_else(|| io::Error::other("Not a saved style"))?.join("style.json");
    let mut style: Style = serde_json::from_slice(&fs::read(&file)?)?;
    style.name = name.into();
    Store::write_json(&file, &serde_json::to_value(&style)?)
}

/// Move a style to the library's trash.
pub fn delete(data: &Path, id: &str, name: &str) -> io::Result<()> {
    folder(data, id).ok_or_else(|| io::Error::other("Not a saved style"))?;
    comic::bin(&root(data), TrashKind::Style, name, &[format!("comics/styles/{id}")])
}

/// Styles deleted and not yet emptied, newest first.
pub fn deleted(data: &Path) -> Vec<comic::Trashed> {
    comic::trash(&root(data))
}

pub fn restore(data: &Path, trash_id: &str) -> io::Result<()> {
    comic::restore(&root(data), trash_id).map(|_| ())
}

/// Write the style as a PNG at `to`: its cover (or a blank tile) with the
/// style in a text chunk, so the one file carries both.
pub fn export(data: &Path, id: &str, to: &Path) -> io::Result<()> {
    let style = styles(data).into_iter().find(|s| s.id == id).ok_or_else(|| io::Error::other("Not a saved style"))?;
    let png = match cover(data, id) {
        Some(file) => fs::read(file)?,
        None => {
            let mut bytes = io::Cursor::new(Vec::new());
            image::RgbImage::from_pixel(64, 64, image::Rgb([40, 40, 48]))
                .write_to(&mut bytes, image::ImageFormat::Png).map_err(io::Error::other)?;
            bytes.into_inner()
        }
    };
    let text = serde_json::to_string(&style)?;
    fs::write(to, with_text(&png, CHUNK, &text).ok_or_else(|| io::Error::other("The cover is not a PNG"))?)
}

/// Import a style from a PNG: one PromptWaffle exported, or a picture
/// ComfyUI saved (its workflow and prompt text). Its new id.
pub fn import(data: &Path, file: &Path) -> Result<String, String> {
    let bytes = fs::read(file).map_err(|e| format!("Could not read the file: {e}"))?;
    let chunks = texts(&bytes).ok_or("This is not a PNG picture.")?;
    let found = |key: &str| chunks.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
    let fallback = file.file_stem().and_then(|s| s.to_str()).unwrap_or("Imported style");
    let (name, prompt, setup) = if let Some(text) = found(CHUNK) {
        let style: Style = serde_json::from_str(text).map_err(|_| "The style in this picture is damaged.")?;
        (style.name, style.prompt, style.setup)
    } else if let Some(text) = found("prompt") {
        let nodes: Map<String, Value> = serde_json::from_str(text).map_err(|_| "The ComfyUI workflow in this picture is damaged.")?;
        let (target, prompt) = prompt_of(&nodes).ok_or("This picture's workflow has no prompt text to use.")?;
        let seed = nodes.values().find_map(|n| ["seed", "noise_seed"].iter().find_map(|k| n["inputs"][k].as_u64())).unwrap_or(0);
        (fallback.to_string(), prompt, StyleSetup { nodes, target: Some(target), name: Some(fallback.into()), seed, seed_mode: SeedMode::Hold })
    } else {
        return Err("This picture has no style or ComfyUI workflow in it.".into());
    };
    save(data, &name, &prompt, &setup, Some(&bytes)).map_err(|e| format!("Could not save the style: {e}"))
}

/// Where a ComfyUI graph takes its prompt, and the text there: a "Prompt"
/// text node first, else the longest text typed into a text encoder.
fn prompt_of(nodes: &Map<String, Value>) -> Option<((String, String), String)> {
    let titled = nodes.iter().find(|(_, n)| n["_meta"]["title"] == "Prompt" && n["inputs"]["value"].is_string())
        .map(|(id, n)| ((id.clone(), "value".to_string()), n["inputs"]["value"].as_str().unwrap_or_default().to_string()));
    titled.or_else(|| {
        nodes.iter()
            .filter_map(|(id, n)| {
                let class = n["class_type"].as_str()?;
                if !class.contains("TextEncode") {
                    return None;
                }
                let (input, text) = ["text", "prompt"].iter().find_map(|k| Some((*k, n["inputs"][k].as_str()?)))?;
                Some(((id.clone(), input.to_string()), text.to_string()))
            })
            .max_by_key(|(_, text)| text.len())
    })
}

const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// The PNG's chunks as (type, data), or None when it is not a PNG.
fn chunks(png: &[u8]) -> Option<Vec<([u8; 4], &[u8])>> {
    let mut rest = png.strip_prefix(SIGNATURE)?;
    let mut out = Vec::new();
    while rest.len() >= 12 {
        let len = u32::from_be_bytes(rest[..4].try_into().ok()?) as usize;
        let kind: [u8; 4] = rest[4..8].try_into().ok()?;
        let body = rest.get(8..8 + len)?;
        out.push((kind, body));
        rest = rest.get(12 + len..)?;
        if &kind == b"IEND" {
            break;
        }
    }
    Some(out)
}

/// The `tEXt` and uncompressed `iTXt` entries of a PNG (UTF-8, as ComfyUI
/// writes them).
fn texts(png: &[u8]) -> Option<Vec<(String, String)>> {
    Some(chunks(png)?.into_iter().filter_map(|(kind, body)| {
        let nul = body.iter().position(|&b| b == 0)?;
        let key = String::from_utf8_lossy(&body[..nul]).into_owned();
        let text = match &kind {
            b"tEXt" => &body[nul + 1..],
            // iTXt: compression flag, method, language\0, translated key\0, text.
            b"iTXt" if body.get(nul + 1) == Some(&0) => {
                let after = body.get(nul + 3..)?;
                let lang = after.iter().position(|&b| b == 0)?;
                let after = &after[lang + 1..];
                let translated = after.iter().position(|&b| b == 0)?;
                &after[translated + 1..]
            }
            _ => return None,
        };
        Some((key, String::from_utf8_lossy(text).into_owned()))
    }).collect())
}

/// The PNG with a `tEXt` chunk added before its end; an earlier chunk of
/// the same key is dropped.
fn with_text(png: &[u8], key: &str, text: &str) -> Option<Vec<u8>> {
    let mut out = SIGNATURE.to_vec();
    let mut body = key.as_bytes().to_vec();
    body.push(0);
    body.extend_from_slice(text.as_bytes());
    let mut put = |kind: &[u8; 4], body: &[u8]| {
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(body);
        let mut crc = crc32fast::Hasher::new();
        crc.update(kind);
        crc.update(body);
        out.extend_from_slice(&crc.finalize().to_be_bytes());
    };
    for (kind, old) in chunks(png)? {
        if &kind == b"tEXt" && old.starts_with(key.as_bytes()) && old.get(key.len()) == Some(&0) {
            continue;
        }
        if &kind == b"IEND" {
            put(b"tEXt", &body);
        }
        put(&kind, old);
    }
    Some(out)
}
