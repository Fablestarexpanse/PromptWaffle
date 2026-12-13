//! Named lettering appearances scoped to a comic.

use crate::{
    comic::{LetteringKind, LetteringStyle},
    store::Store,
};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    pub kind: LetteringKind,
    pub style: LetteringStyle,
}

pub fn built_ins() -> Vec<Preset> {
    use LetteringKind::*;
    [
        ("Speech", Balloon, LetteringStyle::default()),
        ("Thought", Thought, LetteringStyle::default()),
        ("Caption", Caption, LetteringStyle::default()),
        (
            "Radio",
            Caption,
            LetteringStyle {
                shape: "box".into(),
                fill: "#153b4c".into(),
                ink: "#edfaff".into(),
                treatment: "bold".into(),
                ..Default::default()
            },
        ),
        (
            "Title",
            Caption,
            LetteringStyle {
                shape: "plain".into(),
                treatment: "bold".into(),
                align: "center".into(),
                ink: "#fff3d4".into(),
                font_size: Some(55),
                outline_width: Some(3),
                outline_color: "#14151c".into(),
                ..Default::default()
            },
        ),
        // A cover's issue line or tagline, under the title.
        (
            "Subtitle",
            Caption,
            LetteringStyle {
                shape: "plain".into(),
                treatment: "bold".into(),
                align: "center".into(),
                ink: "#fff3d4".into(),
                font_size: Some(30),
                outline_width: Some(2),
                outline_color: "#14151c".into(),
                ..Default::default()
            },
        ),
        // A cover's writer and artist names, small at the foot.
        (
            "Credits",
            Caption,
            LetteringStyle {
                shape: "plain".into(),
                align: "center".into(),
                ink: "#fff3d4".into(),
                font_size: Some(20),
                outline_width: Some(2),
                outline_color: "#14151c".into(),
                ..Default::default()
            },
        ),
        ("SFX", Sfx, LetteringStyle::default()),
    ]
    .into_iter()
    .map(|(name, kind, style)| Preset {
        name: name.into(),
        kind,
        style,
    })
    .collect()
}

pub fn custom(data: &Path) -> io::Result<Vec<Preset>> {
    match fs::read_to_string(data.join("comics/lettering-styles.json")) {
        Ok(content) => serde_json::from_str(&content).map_err(Into::into),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

pub fn save(data: &Path, presets: &[Preset]) -> io::Result<()> {
    let folder = data.join("comics");
    fs::create_dir_all(&folder)?;
    Store::write_json(
        &folder.join("lettering-styles.json"),
        &serde_json::to_value(presets)?,
    )
}

pub fn add(
    data: &Path,
    name: &str,
    kind: LetteringKind,
    style: LetteringStyle,
) -> io::Result<Vec<Preset>> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 40 || name.chars().any(char::is_control) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Enter a style name from 1 to 40 characters",
        ));
    }
    let mut presets = custom(data)?;
    if built_ins()
        .iter()
        .chain(&presets)
        .any(|item| item.name.eq_ignore_ascii_case(name))
    {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "A lettering style already has that name",
        ));
    }
    presets.push(Preset {
        name: name.to_owned(),
        kind,
        style,
    });
    presets.sort_by_key(|item| item.name.to_lowercase());
    save(data, &presets)?;
    Ok(presets)
}
