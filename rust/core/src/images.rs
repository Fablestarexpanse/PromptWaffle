//! Board reference images (src/bootstrap/images/reference-images.js and
//! electron/ipc/images.js): files under
//! `snippets/boards/images/<board id>/`, listed in the board's `images` as
//! `{id, filename, path, addedAt}` with `path` relative to the data folder.

use crate::board::Boards;
use crate::store::iso_time;
use serde_json::{json, Map, Value};
use std::path::{Component, Path, PathBuf};

/// A board holds at most this many images.
pub const MAX_IMAGES: usize = 6;

/// The open dialog's filter (open-image-dialog).
pub const EXTENSIONS: [&str; 6] = ["jpg", "jpeg", "png", "gif", "bmp", "webp"];

/// Where an image's `path` points: an absolute path as is, a relative one
/// under the data folder. None for a relative path that climbs out of it.
pub fn image_file(data: &Path, path: &str) -> Option<PathBuf> {
    let p = Path::new(path);
    if p.is_absolute() {
        return Some(p.to_path_buf());
    }
    if path.is_empty() || p.components().any(|c| !matches!(c, Component::Normal(_))) {
        return None;
    }
    Some(data.join(p))
}

/// renderBoardImages' MIME type: from the original file name's extension.
pub fn mime_for(filename: &str) -> &'static str {
    let ext = filename.rsplit('.').next().unwrap_or("").to_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        _ => "image/png",
    }
}

fn images_mut<'a>(boards: &'a mut Boards, board_id: &str) -> Option<&'a mut Vec<Value>> {
    let board = boards.boards.iter_mut().find(|b| b["id"] == board_id)?;
    let images = board.entry("images").or_insert_with(|| json!([]));
    if !images.is_array() {
        *images = json!([]);
    }
    images.as_array_mut()
}

/// The board's images, as listed.
pub fn images(boards: &Boards, board_id: &str) -> Vec<Map<String, Value>> {
    boards
        .get(board_id)
        .and_then(|b| b["images"].as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|v| match v {
            Value::Object(m) => Some(m),
            _ => None,
        })
        .collect()
}

/// validateAndCleanupImages: images whose `path` is not a file are taken
/// off the board. Returns how many were removed.
pub fn drop_missing(boards: &mut Boards, data: &Path, board_id: &str) -> usize {
    let Some(list) = images_mut(boards, board_id) else {
        return 0;
    };
    let before = list.len();
    list.retain(|img| {
        img["path"]
            .as_str()
            .and_then(|p| image_file(data, p))
            .is_some_and(|f| f.exists())
    });
    before - list.len()
}

/// handleReferenceImageUpload for one file: copy it to
/// `snippets/boards/images/<board id>/<image id>.<ext>` and list it.
pub fn add_image(
    boards: &mut Boards,
    data: &Path,
    board_id: &str,
    source: &Path,
    image_id: &str,
    ms: i64,
) -> std::io::Result<Value> {
    let bad = |m: &str| std::io::Error::new(std::io::ErrorKind::InvalidInput, m.to_string());
    if board_id.is_empty() || board_id.contains(['/', char::from(92)]) || board_id.starts_with('.')
    {
        return Err(bad("Bad board id"));
    }
    let filename = source
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| bad("Bad file name"))?
        .to_string();
    let ext = filename
        .rsplit('.')
        .next()
        .filter(|e| !e.is_empty())
        .unwrap_or("png");
    if images_mut(boards, board_id).is_none() {
        return Err(bad("Please select a board first"));
    }
    let new_name = format!("{image_id}.{ext}");
    let dir = data
        .join("snippets")
        .join("boards")
        .join("images")
        .join(board_id);
    std::fs::create_dir_all(&dir)?;
    std::fs::copy(source, dir.join(&new_name))?;
    let image = json!({
        "id": image_id,
        "filename": filename,
        "path": format!("snippets/boards/images/{board_id}/{new_name}"),
        "addedAt": iso_time(ms),
    });
    images_mut(boards, board_id)
        .ok_or_else(|| bad("Please select a board first"))?
        .push(image.clone());
    Ok(image)
}

/// removeReferenceImage: delete its file (and the folder if now empty)
/// and take it off the board. Returns the removed image.
pub fn remove_image(
    boards: &mut Boards,
    data: &Path,
    board_id: &str,
    image_id: &str,
) -> Option<Map<String, Value>> {
    let list = images_mut(boards, board_id)?;
    let i = list.iter().position(|img| img["id"] == image_id)?;
    let Value::Object(image) = list.remove(i) else {
        return None;
    };
    let path = image
        .get("path")
        .and_then(|p| p.as_str())
        .filter(|p| p.starts_with("snippets/"))
        .or_else(|| image.get("imagePath").and_then(|p| p.as_str()));
    if let Some(file) = path.and_then(|p| image_file(data, p)) {
        if std::fs::remove_file(&file).is_ok() {
            if let Some(dir) = file.parent() {
                // Only succeeds when empty.
                let _ = std::fs::remove_dir(dir);
            }
        }
    }
    Some(image)
}
