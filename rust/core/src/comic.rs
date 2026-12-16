//! Comic pages: a page is a sheet with panels on it. This is the geometry
//! (presets, split, snap, reading order) and where layouts and the working
//! page are kept: `comics/layouts/<name>.json` and `comics/pages/<name>.json`
//! in the data folder. Coordinates are page pixels from the top-left, the
//! same ones a Moss layout's boxes use.

use crate::characters::Character;
use crate::store::Store;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{fs, io, path::{Path, PathBuf}, sync::Mutex};

/// A 2:3 page at the size Moss draws it.
pub const WIDTH: f64 = 1024.0;
pub const HEIGHT: f64 = 1536.0;
/// Page edge to the outer panels, and panel to panel.
pub const MARGIN: f64 = 16.0;
pub const GUTTER: f64 = 12.0;
/// No panel gets smaller than this on either side.
pub const MIN: f64 = 64.0;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn right(&self) -> f64 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Layout {
    pub name: String,
    pub width: f64,
    pub height: f64,
    pub panels: Vec<Rect>,
    /// The panels of a tier are read from the right, as in manga. Panel
    /// numbers, the script and the prompts follow it; the boxes do not move.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rtl: bool,
}

/// A page: its panels and what each one shows. `texts` runs beside
/// `layout.panels`, index for index; a missing entry is an empty panel.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Page {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    id: String,
    pub layout: Layout,
    #[serde(default)]
    pub texts: Vec<String>,
    /// Shared scene notes for the panels on this page.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub scene: String,
    /// An optional alternative to the comic's visual style for this page.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub style_override: String,
    /// The characters on this page, in the order they are described.
    #[serde(default)]
    pub cast: Vec<Cast>,
    /// How the characters compare: "her head reaches his chest".
    #[serde(default)]
    pub relation: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    lettering: Vec<Vec<Lettering>>,
    #[serde(default)]
    pub art_text: bool,
    #[serde(default)]
    pub art_sfx: bool,
    /// This page's override of the generation workflow's negative prompt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub negative_prompt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_render: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    approval: Option<PageApproval>,
    /// A proofing note to oneself. It is never drawn or exported.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// The prompt Letter with model sends, as the user wrote it. Empty
    /// sends the one made from the page's lettering.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lettering_prompt: String,
    /// The prompt Generate page sends, as the user wrote it. Empty sends
    /// the one made from the panels.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub art_prompt: String,
    /// The title of the chapter that starts on this page; empty when none
    /// does. It moves with the page.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub chapter: String,
    /// Art is made panel by panel (Page tab, Art), not as one picture.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub panel_by_panel: bool,
    /// Each panel's own art: its tries, the one used, how it sits in its frame.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub panel_art: Vec<PanelArt>,
    /// The frames as the layout first gave them, for Reset panels.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub original_panels: Vec<Rect>,
    /// The long side every panel is drawn at (the larger of the two), the
    /// other side following its frame's shape; None draws each at about a
    /// megapixel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel_size: Option<(u32, u32)>,
    /// The panels go on a blank page, not on the page render (whose frames
    /// may not line up with the layout's).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub panel_blank: bool,
    /// The page last made from the panels (its render) and what it was made
    /// from (`panels_key`), so Approve and Edit can tell it is still current.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panels_made: Option<(String, String)>,
}

/// How a panel's picture fills its frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PanelFit {
    /// Covers the frame; what sticks out is cut off.
    #[default]
    Fill,
    /// All of it shows, with white bars where it does not reach.
    Whole,
}

fn full_zoom() -> f64 {
    1.0
}

/// A panel's own art (Page tab, Art, Panel by panel).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PanelArt {
    /// The panel, as an index into the layout's panels.
    pub panel: usize,
    /// Its tries, oldest first (see `panel_try_file`).
    #[serde(default)]
    pub tries: Vec<String>,
    /// The try in the frame, with its size in pixels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen: Option<(String, u32, u32)>,
    #[serde(default)]
    pub fit: PanelFit,
    /// 1 is just filling (or just fitting) the frame.
    #[serde(default = "full_zoom")]
    pub zoom: f64,
    /// How far the picture is moved, as a share of the frame's width and height.
    #[serde(default)]
    pub dx: f64,
    #[serde(default)]
    pub dy: f64,
}

impl PanelArt {
    pub fn new(panel: usize) -> Self {
        Self { panel, tries: Vec::new(), chosen: None, fit: PanelFit::Fill, zoom: 1.0, dx: 0.0, dy: 0.0 }
    }

    /// Where the chosen picture sits in a frame `fw` × `fh`: left, top,
    /// width and height, in the frame's units.
    pub fn place(&self, fw: f64, fh: f64) -> Option<(f64, f64, f64, f64)> {
        let (_, iw, ih) = self.chosen.as_ref()?;
        let (iw, ih) = (f64::from((*iw).max(1)), f64::from((*ih).max(1)));
        let fit = match self.fit {
            PanelFit::Fill => (fw / iw).max(fh / ih),
            PanelFit::Whole => (fw / iw).min(fh / ih),
        };
        let scale = fit * self.zoom.clamp(0.2, 5.0);
        let (w, h) = (iw * scale, ih * scale);
        Some(((fw - w) / 2.0 + self.dx * fw, (fh - h) / 2.0 + self.dy * fh, w, h))
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
struct PageApproval {
    render: String,
    revision: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Lettering {
    pub kind: LetteringKind,
    pub text: String,
    #[serde(default)]
    pub placement: String,
    #[serde(default)]
    pub tail: TailSide,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub speaker: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<LetteringPoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tip: Option<LetteringPoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tail_origin: Option<LetteringPoint>,
    #[serde(default, skip_serializing_if = "LetteringStyle::is_auto")]
    pub style: LetteringStyle,
    /// Degrees clockwise, for a piece with no tail (a sound effect, a caption).
    #[serde(default, skip_serializing_if = "is_level")]
    pub rotation: f64,
}

fn is_level(degrees: &f64) -> bool {
    *degrees == 0.0
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LetteringStyle {
    /// A font family installed on the computer; empty is the app's own.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub font: String,
    pub shape: String,
    pub font_size: Option<u16>,
    pub width: Option<u16>,
    pub height: Option<u16>,
    /// Resize handles fit the type inside the box; a chosen type size is its ceiling.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fit_to_box: bool,
    pub align: String,
    pub treatment: String,
    pub ink: String,
    pub fill: String,
    pub tail_style: String,
    pub tail_width: Option<u16>,
    pub outline_width: Option<u16>,
    pub outline_color: String,
    /// How much of the piece shows, in percent; None is all of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opacity: Option<u8>,
    /// How the piece mixes with the art under it, as a canvas blend mode
    /// ("multiply", "screen"…); empty is normal.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub blend: String,
}

/// The blend modes a lettering piece can take, as (canvas name, label).
pub const LETTERING_BLENDS: &[(&str, &str)] = &[
    ("", "Normal"),
    ("multiply", "Multiply"),
    ("screen", "Screen"),
    ("overlay", "Overlay"),
    ("darken", "Darken"),
    ("lighten", "Lighten"),
    ("color-dodge", "Color dodge"),
    ("color-burn", "Color burn"),
    ("hard-light", "Hard light"),
    ("soft-light", "Soft light"),
    ("difference", "Difference"),
    ("luminosity", "Luminosity"),
];

impl LetteringStyle {
    fn is_auto(&self) -> bool {
        *self == Self::default()
    }
}

/// A point within the panel, expressed as fractions of its width and height.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LetteringPoint {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TailSide {
    #[default]
    Auto,
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LetteringKind {
    #[default]
    Balloon,
    Thought,
    Caption,
    Sfx,
}

impl LetteringKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Balloon => "Speech balloon",
            Self::Thought => "Thought bubble",
            Self::Caption => "Caption",
            Self::Sfx => "SFX",
        }
    }

    pub fn has_tail(self) -> bool {
        matches!(self, Self::Balloon | Self::Thought)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Output {
    #[default]
    Full,
    Art,
    LetteringEdit,
    LetteringOverlay,
    CleanArt,
    CharacterSwap,
    Moss,
    /// A finished picture brought in from a file.
    Imported,
    /// A take changed in the Edit tab, flattened with its layers.
    ImageEdit,
}

const OMIT_TEXT: &str = "Draw no speech balloons, captions, or dialogue text.";
/// What OMIT_TEXT said before: closed mouths made every talking page read
/// stiff. Renders made with it are still read as made without text.
const OMIT_TEXT_BEFORE: &str = "Draw no speech balloons, captions, or dialogue text. Keep speaking characters' mouths closed.";
const OMIT_SFX: &str = "Draw no lettered sound effects.";
const OMIT_THOUGHTS: &str = "Draw no thought bubbles.";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArtPass {
    text: bool,
    sfx: bool,
    layout: Layout,
    skipped: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rows: Option<Vec<Vec<Lettering>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cast: Option<Vec<Cast>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    replacements: Vec<CharacterReplacement>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    partial_replacement: bool,
}

impl ArtPass {
    /// The width and height of the page this pass was drawn for.
    pub fn size(&self) -> (f64, f64) {
        (self.layout.width, self.layout.height)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LetteringPlan {
    pub width: f64,
    pub height: f64,
    pub panels: Vec<LetteringPanel>,
    pub editable: bool,
    /// Every panel's bounds, by panel index: where new lettering can land,
    /// including panels that have none yet.
    pub frames: Vec<Rect>,
    /// The art was rendered with its dialogue (or its sound effects) drawn
    /// in, so lettering of that kind is not drawn over it.
    pub text_in_art: bool,
    pub sfx_in_art: bool,
    /// Heads in the picture, in page units: automatic lettering keeps off them.
    pub faces: Vec<Face>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LetteringPanel {
    pub number: usize,
    pub panel: usize,
    pub bounds: Rect,
    pub rows: Vec<LetteringPlanRow>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LetteringPlanRow {
    pub index: usize,
    #[serde(flatten)]
    pub row: Lettering,
    /// The speaker is not named in the panel's shot: they talk from out of
    /// the picture, so the tail points out of the panel, not at someone.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off_panel: bool,
}

impl std::ops::Deref for LetteringPlanRow {
    type Target = Lettering;

    fn deref(&self) -> &Self::Target {
        &self.row
    }
}

/// A character from the library on a page.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Cast {
    /// The character's id (characterData.id); the description is read from
    /// the library each time, so an edit there reaches every page.
    pub id: String,
    /// What holds on this page only: outfit, mood, what they carry.
    #[serde(default)]
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterReplacement {
    pub from: String,
    pub to: String,
    pub cue: String,
    /// Which of `to`'s reference pictures (slot 2-5); 0, as older saved
    /// swaps have it, is its first one.
    #[serde(default)]
    pub picture: u8,
}

#[derive(Clone, Copy)]
pub struct EditRegion {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

pub fn swapped_cast(cast: &[Cast], replacements: &[CharacterReplacement]) -> Result<Vec<Cast>, String> {
    if !(1..=2).contains(&replacements.len()) {
        return Err("Choose one or two character replacements.".into());
    }
    let mut sources = std::collections::HashSet::new();
    let mut targets = std::collections::HashSet::new();
    for swap in replacements {
        if swap.to.is_empty() || !cast.iter().any(|member| member.id == swap.from) {
            return Err("Choose a character from the source render and a replacement with a reference sheet.".into());
        }
        if !sources.insert(swap.from.as_str()) || !targets.insert(swap.to.as_str()) {
            return Err("Choose a different original and reference for each replacement.".into());
        }
        if cast.iter().any(|member| member.id == swap.to) {
            return Err("Choose replacements who are not already in the source cast.".into());
        }
    }
    let mut updated = cast.to_vec();
    for member in &mut updated {
        if let Some(swap) = replacements.iter().find(|swap| swap.from == member.id) {
            member.id.clone_from(&swap.to);
        }
    }
    Ok(updated)
}

pub fn character_swap_prompt(replacements: &[CharacterReplacement], people: &[Character]) -> Result<String, String> {
    let mut text = String::from(
        "Edit image 1, the original comic page. Replace only the people listed below, in every panel where they appear. Preserve the original panel borders, exact framing, backgrounds, props, lighting, ink style, poses, expressions, gaze, and hand positions. Leave all other people and any existing lettering unchanged. The reference images are identity and outfit guides only. Do not reproduce their backgrounds, layout, poses or any writing, and do not insert any new people or words.",
    );
    for (i, swap) in replacements.iter().enumerate() {
        let from = people.iter().find(|person| person.id() == swap.from).ok_or("The original character is missing from the library.")?;
        let to = people.iter().find(|person| person.id() == swap.to).ok_or("The replacement character is missing from the library.")?;
        let cue = swap.cue.trim();
        text.push_str(&format!(
            "\n\nReplace {} ({}){} with {} ({}), using image {} as the only reference for this person. Preserve the original person's role, location and action in each panel.",
            from.get("name"), look(from), if cue.is_empty() { String::new() } else { format!(" — {cue}") },
            to.get("name"), look(to), i + 2,
        ));
    }
    Ok(text)
}

/// How a character looks, for a page prompt: the Character Builder's
/// fields that can be drawn. Its style, personality and tags are left out
/// (the comic has one style; the rest is not visible).
pub fn look(c: &Character) -> String {
    let parts: Vec<&str> = ["gender", "age", "body", "hair", "eyes", "ears", "tail", "clothing", "genitals"]
        .iter()
        .map(|k| c.get(k).trim())
        .filter(|v| !crate::characters::says_nothing(v))
        .collect();
    parts.join(", ")
}

/// What every page of the comic shares, kept in `comics/comic.json`.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Comic {
    /// The look of the comic, written once: medium, line, colour, gutters.
    #[serde(default)]
    pub style: String,
    /// How the lettering looks on every page, in words a lettering model
    /// reads (weight, shape and mood of the letters, not a font name).
    /// Empty: the app's own.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub lettering_style: String,
    /// The page that was open last.
    #[serde(default)]
    pub page: String,
    /// Page ids in reading order, once the user has moved a page. Pages not
    /// listed follow, by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<String>,
    /// What a reader's library shows for the exported book.
    #[serde(default, skip_serializing_if = "Book::is_empty")]
    pub book: Book,
}

/// Details written into an exported book. Every one is optional; the
/// comic's own title stands in for an empty `title`.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    pub title: String,
    pub author: String,
    pub series: String,
    pub issue: String,
    pub summary: String,
    /// Pages turn right to left, as in manga.
    pub rtl: bool,
    /// The language the book is written in, as a tag such as `en`, `ja` or
    /// `pt-BR`. Empty means English.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub language: String,
    /// Who drew it (the writer is `author`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub artist: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub letterer: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub publisher: String,
    /// The year it came out; written to exports only as four digits.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub year: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub genre: String,
    /// Comma-separated words a reader app can sort by.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tags: String,
    /// One of `AGE_RATINGS`, or empty.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub age_rating: String,
    /// The copyright or licence line.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub rights: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub website: String,
}

/// Age ratings a comic reader understands (ComicInfo's own values).
pub const AGE_RATINGS: [&str; 5] = ["Everyone", "Everyone 10+", "Teen", "Mature 17+", "Adults Only 18+"];

impl Book {
    /// The year when it is four digits, else nothing.
    pub fn year_number(&self) -> Option<&str> {
        let year = self.year.trim();
        (year.len() == 4 && year.bytes().all(|b| b.is_ascii_digit())).then_some(year)
    }

    /// The tags, one by one, trimmed, empty ones left out.
    pub fn tag_list(&self) -> Vec<&str> {
        self.tags.split(',').map(str::trim).filter(|t| !t.is_empty()).collect()
    }

    /// The language tag an export writes: the book's own when it has the
    /// shape of one (letters, then optional `-part`s), `en` otherwise.
    pub fn language_tag(&self) -> &str {
        let tag = self.language.trim();
        let mut parts = tag.split('-');
        let primary = parts.next().unwrap_or("");
        let well_formed = (2..=3).contains(&primary.len())
            && primary.chars().all(|c| c.is_ascii_alphabetic())
            && parts.all(|part| (1..=8).contains(&part.len()) && part.chars().all(|c| c.is_ascii_alphanumeric()));
        if well_formed { tag } else { "en" }
    }

    fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

impl Page {
    pub fn new(name: &str, layout: Layout) -> Page {
        let original_panels = layout.panels.clone();
        Page {
            name: name.into(),
            id: page_id(),
            layout,
            texts: Vec::new(),
            scene: String::new(),
            style_override: String::new(),
            cast: Vec::new(),
            relation: String::new(),
            lettering: Vec::new(),
            art_text: false,
            art_sfx: false,
            negative_prompt: None,
            preferred_render: None,
            approval: None,
            note: String::new(),
            lettering_prompt: String::new(),
            art_prompt: String::new(),
            chapter: String::new(),
            panel_by_panel: false,
            panel_art: Vec::new(),
            original_panels,
            panel_size: None,
            panel_blank: false,
            panels_made: None,
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    /// Compare the editable page with the one that was last reviewed.
    fn approval_revision(&self) -> String {
        let content = serde_json::to_vec(&(
            &self.layout, &self.texts, &self.cast, &self.relation, &self.lettering,
            self.art_text, self.art_sfx,
        )).expect("page content is serializable");
        let direction = (self.scene.trim(), self.style_override.trim());
        let mut digest = Sha256::new();
        digest.update(content);
        // Keep the original revision for saved pages without any art direction.
        if direction != ("", "") {
            digest.update([0]);
            digest.update(serde_json::to_vec(&direction).expect("art direction is serializable"));
        }
        if let Some(negative) = &self.negative_prompt {
            digest.update([1]);
            digest.update(negative.as_bytes());
        }
        URL_SAFE_NO_PAD.encode(digest.finalize())
    }

    pub fn approved_render(&self) -> Option<&str> {
        let approval = self.approval.as_ref()?;
        (self.preferred_render.as_deref() == Some(approval.render.as_str())
            && approval.revision == self.approval_revision()).then_some(&approval.render)
    }

    pub fn approve_render(&mut self, data: &Path, render: &str) -> io::Result<()> {
        if !renders(data, self.id()).iter().any(|entry| entry.id == render)
            || render_image(data, self.id(), render).is_none()
        {
            return Err(io::Error::new(io::ErrorKind::NotFound, "This render is missing"));
        }
        self.preferred_render = Some(render.to_owned());
        self.approval = Some(PageApproval {
            render: render.to_owned(),
            revision: self.approval_revision(),
        });
        Ok(())
    }

    pub fn clear_approval(&mut self) {
        self.approval = None;
    }

    pub fn has_review(&self) -> bool {
        self.approval.is_some()
    }

    /// Older pages receive an identity before their first render is sent.
    pub fn ensure_id(&mut self) {
        if !valid_page_id(&self.id) {
            self.id = page_id();
        }
    }

    pub fn text(&self, i: usize) -> &str {
        self.texts.get(i).map_or("", String::as_str)
    }

    pub fn set_text(&mut self, i: usize, text: String) {
        if i < self.layout.panels.len() {
            self.texts.resize(self.layout.panels.len(), String::new());
            self.texts[i] = text;
        }
    }

    pub fn lettering(&self, panel: usize) -> &[Lettering] {
        self.lettering.get(panel).map_or(&[], Vec::as_slice)
    }

    pub fn edit_lettering(&mut self, panel: usize, edit: impl FnOnce(&mut Vec<Lettering>)) {
        if panel < self.layout.panels.len() {
            self.lettering.resize_with(self.layout.panels.len(), Vec::new);
            edit(&mut self.lettering[panel]);
        }
    }

    /// Apply typography without touching the words, speaker, or any coordinates.
    pub fn apply_lettering_style(
        &mut self, panel: usize, index: usize, kind: LetteringKind,
        style: &LetteringStyle, matching_on_page: bool,
    ) {
        if matching_on_page {
            let Some(source) = self.lettering(panel).get(index) else { return };
            let original = (source.kind, source.style.clone());
            for row in self.lettering.iter_mut().flatten() {
                if row.kind == original.0 && row.style == original.1 {
                    row.kind = kind;
                    row.style = style.clone();
                }
            }
        } else if let Some(row) = self.lettering.get_mut(panel).and_then(|rows| rows.get_mut(index)) {
            row.kind = kind;
            row.style = style.clone();
        }
    }

    /// `Layout::split`; the first half keeps the shot text and lettering.
    pub fn split(&mut self, i: usize, across: bool) -> bool {
        self.texts.resize(self.layout.panels.len(), String::new());
        let done = self.layout.split(i, across);
        if done {
            self.texts.insert(i + 1, String::new());
            self.panel_art.iter_mut().filter(|a| a.panel > i).for_each(|a| a.panel += 1);
            if i < self.lettering.len() {
                self.lettering.insert(i + 1, Vec::new());
            }
        }
        done
    }

    pub fn add(&mut self) -> usize {
        self.texts.resize(self.layout.panels.len(), String::new());
        self.texts.push(String::new());
        self.layout.add()
    }

    /// Takes panel `i`, its shot text, and its lettering off the page.
    pub fn remove(&mut self, i: usize) {
        if i < self.layout.panels.len() {
            self.texts.resize(self.layout.panels.len(), String::new());
            self.layout.panels.remove(i);
            self.texts.remove(i);
            self.panel_art.retain(|a| a.panel != i);
            self.panel_art.iter_mut().filter(|a| a.panel > i).for_each(|a| a.panel -= 1);
            if i < self.lettering.len() {
                self.lettering.remove(i);
            }
        }
    }

    /// Shot text and lettering follow reading order into the new layout.
    /// When it has fewer panels, its last panel receives the extra content.
    pub fn set_layout(&mut self, mut layout: Layout) {
        // A layout with no panels would leave the words nowhere to go.
        if layout.panels.is_empty() {
            return;
        }
        // The reading direction belongs to the page, not to the layout picked.
        layout.rtl = self.layout.rtl;
        let order = layout.reading_order();
        let mut texts = vec![String::new(); layout.panels.len()];
        let mut lettering = vec![Vec::new(); layout.panels.len()];
        for (n, from) in self.layout.reading_order().into_iter().enumerate() {
            let Some(&to) = order.get(n).or(order.last()) else { break };
            let text = self.text(from);
            if !text.is_empty() {
                if !texts[to].is_empty() {
                    texts[to].push('\n');
                }
                texts[to].push_str(text);
            }
            lettering[to].extend_from_slice(self.lettering(from));
        }
        self.original_panels = layout.panels.clone();
        self.layout = layout;
        self.texts = texts;
        self.lettering = lettering;
        // Other frames: the panels' own art no longer has a place.
        self.panel_art.clear();
    }

    /// Puts the page on a page of another size: its frames, and the ones
    /// Reset panels goes back to, stretch to fit the same way.
    pub fn put_on_page(&mut self, width: f64, height: f64) {
        if !self.original_panels.is_empty() {
            let first = Layout { panels: std::mem::take(&mut self.original_panels), ..self.layout.clone() };
            self.original_panels = first.on_page(width, height).panels;
        }
        self.layout = self.layout.on_page(width, height);
    }

    /// The frames this page's layout first had, when as many as now and
    /// not where they are now: as kept when the layout was chosen, else as
    /// the page's oldest render was drawn with, else the preset of the same
    /// name. None when there is nothing to go back to.
    pub fn original_panels(&self, data: &Path) -> Option<Vec<Rect>> {
        let n = self.layout.panels.len();
        let kept = (self.original_panels.len() == n).then(|| self.original_panels.clone());
        let drawn = || renders(data, self.id()).into_iter().rev()
            .filter_map(|r| r.art_pass.map(|pass| pass.layout))
            .find(|l| l.panels.len() == n && l.width == self.layout.width && l.height == self.layout.height)
            .map(|l| l.panels);
        let preset = || presets_for(self.layout.width, self.layout.height).into_iter()
            .find(|l| l.name == self.layout.name && l.panels.len() == n).map(|l| l.panels);
        kept.or_else(drawn).or_else(preset).filter(|panels| *panels != self.layout.panels)
    }

    /// How many frames the page's layout first had, when that is not how
    /// many it has now (a panel was split, added or deleted since).
    pub fn original_count(&self) -> Option<usize> {
        let first = self.original_panels.len();
        (first > 0 && first != self.layout.panels.len()).then_some(first)
    }

    /// Adds the character to the page; false when it is already on it.
    pub fn cast_add(&mut self, id: &str) -> bool {
        let new = !id.is_empty() && self.cast.iter().all(|c| c.id != id);
        if new {
            self.cast.push(Cast { id: id.into(), note: String::new() });
        }
        new
    }

    /// One paragraph per character on the page that `people` still has:
    /// "Name: look. This page's note". A character deleted from the library
    /// has no paragraph.
    pub fn cast_lines(&self, people: &[Character]) -> Vec<String> {
        self.cast.iter().filter_map(|cast| self.cast_line(cast, people)).collect()
    }

    fn cast_line(&self, cast: &Cast, people: &[Character]) -> Option<String> {
        let c = people.iter().find(|c| c.id() == cast.id)?;
        let said: Vec<String> = [look(c), cast.note.trim().to_string()].into_iter().filter(|p| !p.is_empty()).collect();
        Some(format!("{}: {}", c.get("name"), said.join(". ")).trim_end_matches(": ").to_string())
    }

    /// The whole page as one prompt, with blank lines between: the comic's
    /// style, the characters, how they compare, the panels in a sentence,
    /// then each panel that has text as "Panel 2, middle-left: …".
    pub fn full_prompt(&self, style: &str, people: &[Character]) -> String {
        self.prose_prompt(Output::Full, style, people)
    }

    /// The prompt the page's art is made with: the user's own words when
    /// they wrote some (for art, not lettering), else the made one.
    pub fn prompt(&self, output: Output, style: &str, people: &[Character]) -> Result<String, String> {
        let own = self.art_prompt.trim();
        if !own.is_empty() && !matches!(output, Output::LetteringOverlay | Output::LetteringEdit) {
            return Ok(own.to_string());
        }
        self.made_prompt(output, style, people)
    }

    /// The prompt made from the page's panels, cast and style.
    pub fn made_prompt(&self, output: Output, style: &str, people: &[Character]) -> Result<String, String> {
        match output {
            Output::Moss => self.moss_prompt(style, people),
            Output::LetteringOverlay => Ok(self.prose_prompt(Output::LetteringEdit, "", &[])),
            _ => Ok(self.prose_prompt(output, style, people)),
        }
    }

    fn in_art(&self, kind: LetteringKind) -> bool {
        if kind == LetteringKind::Sfx { self.art_sfx } else { self.art_text }
    }

    fn art_instructions(&self) -> impl Iterator<Item = &'static str> {
        [
            (!self.art_text).then_some(OMIT_TEXT),
            (!self.art_text).then_some(OMIT_THOUGHTS),
            (!self.art_sfx).then_some(OMIT_SFX),
        ].into_iter().flatten()
    }

    /// The inputs to lettering that are tied to an individual art render.
    pub fn art_pass(&self) -> ArtPass {
        ArtPass {
            text: self.art_text,
            sfx: self.art_sfx,
            layout: self.layout.clone(),
            skipped: self.prose_prompt(Output::LetteringEdit, "", &[]),
            rows: Some(self.lettering.clone()),
            cast: Some(self.cast.clone()),
            replacements: Vec::new(),
            partial_replacement: false,
        }
    }

    pub fn swap_art_pass(&self, source: &Render, replacements: &[CharacterReplacement], complete: bool) -> Result<ArtPass, String> {
        let mut pass = source.art_pass.clone().unwrap_or_else(|| self.art_pass());
        let cast = pass.cast.as_deref().unwrap_or(&self.cast);
        let mut next = swapped_cast(cast, replacements)?;
        if !complete {
            next.extend(cast.iter().filter(|member| replacements.iter().any(|swap| swap.from == member.id)).cloned());
        }
        pass.cast = Some(next);
        pass.replacements = replacements.to_vec();
        pass.partial_replacement = !complete;
        if matches!(source.output, Output::LetteringEdit | Output::LetteringOverlay) {
            pass.text = true;
            pass.sfx = true;
            pass.skipped.clear();
        }
        Ok(pass)
    }

    /// Use the selected image's switches. Revised lettering can go on that
    /// image while its geometry still matches. If the layout was replaced,
    /// use the lettering written for that render's original panel order.
    pub fn lettering_for_render(&self, render: &Render) -> Option<String> {
        if let Some(pass) = &render.art_pass {
            if !self.same_art_geometry(pass) && pass.rows.is_none() {
                return Some(pass.skipped.clone());
            }
        }
        Some(self.lettering_source(render)?.prose_prompt(Output::LetteringEdit, "", &[]))
    }

    /// The words placed on `render` that are not drawn on it yet: the
    /// lettering prompt and plan Draw as placed uses. None for a lettered
    /// take, for a take not on the page's layout, and when nothing waits.
    pub fn words_to_draw(&self, render: &Render) -> Option<(String, LetteringPlan)> {
        if matches!(render.output, Output::LetteringEdit | Output::LetteringOverlay) {
            return None;
        }
        let prompt = self.lettering_for_render(render).filter(|prompt| !prompt.is_empty())?;
        let plan = self.lettering_plan(render).filter(|plan| plan.editable && !plan.panels.is_empty())?;
        Some((prompt, plan))
    }

    pub fn lettering_plan(&self, render: &Render) -> Option<LetteringPlan> {
        let page = self.lettering_source(render)?;
        let panels = page.layout.reading_order().into_iter().enumerate().filter_map(|(n, i)| {
            let rows: Vec<_> = page.lettering(i).iter()
                .enumerate()
                .filter(|(_, row)| !row.text.trim().is_empty() && !page.in_art(row.kind))
                .map(|(index, row)| {
                    let speaker = row.speaker.trim();
                    let off_panel = !speaker.is_empty() && !crate::assistant::named_in(page.text(i), speaker);
                    LetteringPlanRow { index, row: row.clone(), off_panel }
                })
                .collect();
            (!rows.is_empty()).then_some(LetteringPanel { number: n + 1, panel: i, bounds: page.layout.panels[i], rows })
        }).collect();
        let editable = render.art_pass.as_ref().is_none_or(|pass| self.same_art_geometry(pass));
        Some(LetteringPlan {
            width: page.layout.width, height: page.layout.height, panels, editable,
            frames: page.layout.panels.clone(), text_in_art: page.art_text, sfx_in_art: page.art_sfx,
            faces: render.faces.iter().flatten().map(|f| f.on_page(page.layout.width, page.layout.height)).collect(),
        })
    }

    fn same_art_geometry(&self, pass: &ArtPass) -> bool {
        pass.layout.panels == self.layout.panels && pass.layout.width == self.layout.width
            && pass.layout.height == self.layout.height
    }

    fn lettering_source(&self, render: &Render) -> Option<Page> {
        let mut page = self.clone();
        let (text, sfx) = match &render.art_pass {
            Some(pass) => {
                if !self.same_art_geometry(pass) {
                    page.layout = pass.layout.clone();
                    page.lettering = pass.rows.as_ref()?.clone();
                }
                (pass.text, pass.sfx)
            }
            // Older art outputs recorded the exclusions in the sent prompt.
            None if render.output == Output::Art => sent_switches(&render.prompt),
            None if render.output == Output::Moss => {
                let json: serde_json::Value = serde_json::from_str(&render.prompt).ok()?;
                sent_switches(json["summary"]["caption"].as_str()?)
            }
            None => return None,
        };
        page.art_text = text;
        page.art_sfx = sfx;
        Some(page)
    }

    /// Panel `i`'s own art, if it has any.
    pub fn panel_art(&self, i: usize) -> Option<&PanelArt> {
        self.panel_art.iter().find(|a| a.panel == i)
    }

    /// Panel `i`'s own art, made when it has none.
    pub fn panel_art_mut(&mut self, i: usize) -> &mut PanelArt {
        if let Some(at) = self.panel_art.iter().position(|a| a.panel == i) {
            return &mut self.panel_art[at];
        }
        self.panel_art.push(PanelArt::new(i));
        self.panel_art.last_mut().expect("just pushed")
    }

    /// The size panel `i` is drawn at, always in its frame's shape (so a
    /// resized frame is drawn at its new shape), in multiples of 16: with
    /// the long side the page's panel size sets, else at about a megapixel
    /// (models draw badly at small or odd sizes).
    pub fn panel_draw_size(&self, i: usize) -> Option<(u32, u32)> {
        let r = self.layout.panels.get(i)?;
        if !(r.w > 0.0 && r.h > 0.0) {
            return None;
        }
        let scale = match self.panel_size {
            Some((w, h)) => f64::from(w.max(h).clamp(256, 2048)) / r.w.max(r.h),
            None => (1024.0 * 1024.0 / (r.w * r.h)).sqrt(),
        };
        let side = |v: f64| (((v * scale) / 16.0).round() * 16.0).clamp(256.0, 2048.0) as u32;
        Some((side(r.w), side(r.h)))
    }

    /// The prompt for panel `i` drawn on its own: the look, scene and cast,
    /// that it is one panel, its shot, and the lettering drawn in the art.
    /// Whether this page's shots name their people with @ names.
    pub fn uses_mentions(&self) -> bool {
        self.texts.iter().any(|t| !crate::characters::mentions(t).is_empty())
    }

    pub fn panel_prompt(&self, i: usize, style: &str, people: &[Character]) -> String {
        let mut parts = Vec::new();
        let style = self.effective_style(style);
        if !style.is_empty() {
            parts.push(style.to_string());
        }
        parts.extend(self.scene_direction());
        // Only the people its shot names: given the page's whole cast, a
        // close-up of one face came back as the cast in a row over the face,
        // two pictures in one panel (2026-12-15).
        let shot = self.text(i);
        let named: Vec<String> = if self.uses_mentions() {
            // A page written with @ names: @dex is drawn, a plain "Dex's
            // hand" is only words (his description drew his face, 2026-12-15).
            crate::characters::mentioned(shot, people).0.into_iter().filter_map(|c| {
                let cast = self.cast.iter().find(|k| k.id == c.id()).cloned()
                    .unwrap_or_else(|| Cast { id: c.id().to_string(), note: String::new() });
                self.cast_line(&cast, people)
            }).collect()
        } else {
            // A shot naming nobody keeps them all.
            let by_name: Vec<String> = self.cast.iter()
                .filter(|cast| people.iter().any(|c| c.id() == cast.id && crate::assistant::named_in(shot, c.get("name").trim())))
                .filter_map(|cast| self.cast_line(cast, people))
                .collect();
            if by_name.is_empty() { self.cast_lines(people) } else { by_name }
        };
        let alone = named.len() <= 1;
        parts.extend(named);
        // How the cast compare names the others: not for one person alone.
        if !self.relation.trim().is_empty() && !alone {
            parts.push(self.relation.trim().to_string());
        }
        parts.push("A single comic panel filling the whole picture: no panel borders, no other panels, no page.".into());
        let shot = crate::characters::spoken(self.text(i).trim(), people);
        let mut panel = if shot.is_empty() { Vec::new() } else { vec![shot] };
        for row in self.lettering(i).iter().filter(|row| !row.text.trim().is_empty()) {
            if self.in_art(row.kind) {
                panel.push(format!("{}: \"{}\"", row.kind.label(), row.text.trim()));
            } else if row.kind.has_tail() {
                let space = "Leave some simple, low-detail background in the upper third.".to_string();
                if !panel.contains(&space) {
                    panel.push(space);
                }
            }
        }
        if !panel.is_empty() {
            parts.push(panel.join("\n"));
        }
        parts.extend(self.art_instructions().map(str::to_string));
        parts.join("\n\n")
    }

    fn effective_style<'a>(&'a self, comic_style: &'a str) -> &'a str {
        let style = self.style_override.trim();
        if style.is_empty() { comic_style.trim() } else { style }
    }

    fn scene_direction(&self) -> Option<String> {
        let scene = self.scene.trim();
        (!scene.is_empty()).then(|| format!("Scene direction: {scene}"))
    }

    fn prose_prompt(&self, output: Output, style: &str, people: &[Character]) -> String {
        let places = self.layout.places();
        let mut parts = Vec::new();
        if output != Output::LetteringEdit {
            let style = self.effective_style(style);
            if !style.is_empty() {
                parts.push(style.to_string());
            }
            parts.extend(self.scene_direction());
            parts.extend(self.cast_lines(people));
            if !self.relation.trim().is_empty() {
                parts.push(self.relation.trim().to_string());
            }
            if !self.layout.panels.is_empty() {
                parts.push(self.layout.sentence());
                if self.layout.rtl && self.layout.rows().iter().any(|row| row.len() > 1) {
                    parts.push("The page reads right to left, as in manga: in each tier the rightmost panel comes first.".into());
                }
            }
            if output == Output::Art {
                parts.extend(self.art_instructions().map(str::to_string));
            }
        }
        for (n, &i) in self.layout.reading_order().iter().enumerate() {
            let heading = format!("Panel {}, {}:", n + 1, places[i]);
            let shot = crate::characters::spoken(self.text(i).trim(), people);
            let shot = shot.as_str();
            let mut panel = if output != Output::LetteringEdit && !shot.is_empty() {
                vec![format!("{heading} {shot}")]
            } else {
                vec![heading]
            };
            for row in self.lettering(i).iter().filter(|row| !row.text.trim().is_empty()) {
                let in_art = self.in_art(row.kind);
                let placement = match row.placement.trim() {
                    "" if row.kind.has_tail() => "top third",
                    placement => placement,
                };
                if output == Output::Art && !in_art && row.kind.has_tail() {
                    let space = "Leave some simple, low-detail background in the upper third.".to_string();
                    if !panel.contains(&space) {
                        panel.push(space);
                    }
                }
                if output == Output::Full || (output == Output::Art && in_art) || (output == Output::LetteringEdit && !in_art) {
                    // "Caption" alone, under a style of oval balloons, came
                    // back from Ideogram as a balloon.
                    let label = if row.kind == LetteringKind::Caption { "Caption box (rectangular, no tail)" } else { row.kind.label() };
                    let label = if placement.is_empty() { label.to_string() } else { format!("{label} ({placement})") };
                    let label = if row.kind.has_tail() && !row.speaker.trim().is_empty() {
                        format!("{label} for {}", row.speaker.trim())
                    } else {
                        label
                    };
                    panel.push(format!("{label}: \"{}\"", row.text.trim()));
                }
            }
            if panel.len() > 1 || (output != Output::LetteringEdit && !shot.is_empty()) {
                parts.push(panel.join("\n"));
            }
        }
        if output == Output::LetteringEdit && !parts.is_empty() {
            parts.insert(0, "Add the following lettering to the existing comic page. Keep the artwork, characters, panel layout, and any existing lettering intact.".into());
        }
        parts.join("\n\n")
    }

    /// A compact OpenMOSS layout. The page and its lettering use one
    /// coordinate system, with zero at the centre of the image.
    pub fn moss_prompt(&self, style: &str, people: &[Character]) -> Result<String, String> {
        let Layout { width, height, panels, .. } = &self.layout;
        let (width, height) = (*width, *height);
        if ![width, height].into_iter().all(|size| size.is_finite() && size > 0.0 && size % 16.0 == 0.0 && size <= i32::MAX as f64) {
            return Err("Moss needs page dimensions that are positive multiples of 16.".into());
        }
        if panels.is_empty() {
            return Err("Add a panel to make a Moss layout.".into());
        }

        let splash = panels.len() == 1;
        let framing = if splash {
            "One continuous full-page illustration in a single frame. The scene extends across the image without insets, split views, portraits outside the scene, or internal borders."
        } else {
            "Draw a comic page with clear panel borders and gutters."
        };
        let mut summary = vec![framing.into(), self.effective_style(style).to_string()];
        if !splash {
            summary.push(self.layout.sentence());
        }
        summary.extend(self.scene_direction());
        summary.extend(self.cast_lines(people));
        summary.push(self.relation.trim().into());
        summary.extend(self.art_instructions().map(str::to_string));
        if self.art_text || self.art_sfx {
            summary.push("Render the supplied lettering exactly as written, preserving its line breaks. Add no other lettering.".into());
        } else {
            summary.push("Deliver finished artwork only. Any displays, signs, and documents in the scene use pictograms, light, or abstract marks instead of writing.".into());
        }
        summary.retain(|part| !part.is_empty());

        let places = self.layout.places();
        let mut items = Vec::new();
        for (n, i) in self.layout.reading_order().into_iter().enumerate() {
            let panel = panels[i];
            let bbox = moss_box(panel, width, height)
                .ok_or_else(|| format!("Panel {} needs a positive area inside the page.", n + 1))?;
            let mut caption = if splash { "One uninterrupted scene.".into() } else { format!("Panel {}, {}.", n + 1, places[i]) };
            let shot = crate::characters::spoken(self.text(i).trim(), people);
            if !shot.is_empty() {
                caption.push(' ');
                caption.push_str(&shot);
            }
            let rows: Vec<_> = self.lettering(i).iter().filter(|row| !row.text.trim().is_empty()).collect();
            if !self.art_text && rows.iter().any(|row| row.kind.has_tail()) {
                caption.push_str(" Leave room for an uncluttered, low-detail background in the upper third.");
            }
            items.push(json!({"label": "object", "caption": caption, "bbox": bbox}));

            for sfx in [false, true] {
                let band: Vec<_> = rows.iter().copied()
                    .filter(|row| (row.kind == LetteringKind::Sfx) == sfx && self.in_art(row.kind))
                    .collect();
                let count = band.len() as f64;
                for (position, row) in band.into_iter().enumerate() {
                    let (left, top, span, band_height) = if sfx { (0.40, 0.68, 0.56, 0.26) } else { (0.04, 0.04, 0.92, 0.25) };
                    let slot = span / count;
                    let area = Rect {
                        x: panel.x + (left + position as f64 * slot) * panel.w,
                        y: panel.y + top * panel.h,
                        w: slot * 0.90 * panel.w,
                        h: band_height * panel.h,
                    };
                    let bbox = moss_box(area, width, height)
                        .ok_or_else(|| format!("Lettering in panel {} needs more room.", n + 1))?;
                    let mut caption = match row.kind {
                        LetteringKind::Balloon => "White oval speech balloon with a black outline, a tail toward the speaker, and legible comic lettering".to_string(),
                        LetteringKind::Thought => "White cloud-shaped thought bubble with a black outline and a trail of small dots toward the thinker".to_string(),
                        LetteringKind::Caption => "Rectangular caption box with legible comic lettering".to_string(),
                        LetteringKind::Sfx => "Lettered comic sound effect with a clear outline".to_string(),
                    };
                    if !row.placement.trim().is_empty() {
                        caption.push_str(", ");
                        caption.push_str(row.placement.trim());
                    }
                    items.push(json!({"label": "text", "caption": caption, "text": row.text, "bbox": bbox}));
                }
            }
        }

        Ok(json!({
            "summary": {"caption": summary.join("\n\n"), "canvas": if splash { "single" } else { "multi_panel" }},
            "items": items,
            "bbox_coord_space": "abs_centralized",
            "bbox_format": "yxyx",
        }).to_string())
    }
}

fn sent_switches(caption: &str) -> (bool, bool) {
    let omitted = |directive| caption.split("\n\n").any(|part| part.trim() == directive);
    (!omitted(OMIT_TEXT) && !omitted(OMIT_TEXT_BEFORE), !omitted(OMIT_SFX))
}

fn moss_box(rect: Rect, width: f64, height: f64) -> Option<[i32; 4]> {
    let (right, bottom) = (rect.right(), rect.bottom());
    if !(0.0 <= rect.x && rect.x < right && right <= width
        && 0.0 <= rect.y && rect.y < bottom && bottom <= height) {
        return None;
    }
    // Match the OpenMOSS compiler's enclosing pixel edges before centering.
    let round_edge = |edge: f64| (edge * 1e9).round() / 1e9;
    let mid_x = width as i32 / 2;
    let mid_y = height as i32 / 2;
    let bbox = [
        round_edge(rect.y).floor() as i32 - mid_y,
        round_edge(rect.x).floor() as i32 - mid_x,
        round_edge(bottom).ceil() as i32 - mid_y,
        round_edge(right).ceil() as i32 - mid_x,
    ];
    (bbox[0] < bbox[2] && bbox[1] < bbox[3]).then_some(bbox)
}

/// "one" to "twelve", then digits.
fn count(n: usize) -> String {
    const WORDS: [&str; 12] = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
    n.checked_sub(1).and_then(|i| WORDS.get(i)).map_or_else(|| n.to_string(), |w| w.to_string())
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

fn panels(n: usize) -> String {
    format!("{} panel{}", count(n), if n == 1 { "" } else { "s" })
}

/// Panels in tiers of equal height, each tier split evenly: `[1, 2, 2]` is
/// one wide panel over two rows of two.
pub fn tiers(name: &str, rows: &[usize]) -> Layout {
    tiers_on(name, rows, WIDTH, HEIGHT)
}

/// The page shapes on offer: a name, then width and height in pixels, each
/// a multiple of 16 as the image models need. The first is the usual page.
pub const FORMATS: [(&str, f64, f64); 5] = [
    ("Comic page", WIDTH, HEIGHT),
    ("Strip", 1536.0, 512.0),
    ("Tall scroll", 768.0, 2304.0),
    ("Square", 1024.0, 1024.0),
    ("Landscape page", 1536.0, 1024.0),
];

/// The size of the format a script or a person names: its name, or a usual
/// word for it ("webtoon" is the tall scroll, "manga" the comic page).
pub fn format_named(text: &str) -> Option<(f64, f64)> {
    let text = text.trim().to_lowercase();
    const WORDS: [(&str, usize); 11] = [
        ("page", 0), ("comic", 0), ("manga", 0), ("portrait", 0), ("strip", 1), ("webtoon", 2),
        ("scroll", 2), ("tall", 2), ("vertical", 2), ("square", 3), ("landscape", 4),
    ];
    FORMATS.iter().position(|(name, _, _)| name.to_lowercase() == text)
        .or_else(|| WORDS.iter().rev().find(|(word, _)| text.split(|c: char| !c.is_alphanumeric()).any(|w| w == *word)).map(|(_, at)| *at))
        .map(|at| (FORMATS[at].1, FORMATS[at].2))
}

/// `tiers` on a page of any size.
pub fn tiers_on(name: &str, rows: &[usize], width: f64, height: f64) -> Layout {
    let n = rows.len().max(1) as f64;
    let h = (height - 2.0 * MARGIN - GUTTER * (n - 1.0)) / n;
    let mut panels = Vec::new();
    for (r, &count) in rows.iter().enumerate() {
        let c = count.max(1) as f64;
        let w = (width - 2.0 * MARGIN - GUTTER * (c - 1.0)) / c;
        for i in 0..count.max(1) {
            panels.push(Rect {
                x: (MARGIN + i as f64 * (w + GUTTER)).round(),
                y: (MARGIN + r as f64 * (h + GUTTER)).round(),
                w: w.round(),
                h: h.round(),
            });
        }
    }
    Layout { name: name.into(), width, height, panels, rtl: false }
}

/// The layout a new comic's first page gets: the first preset for the page
/// format chosen in Settings (`library` is the data folder), else for the
/// usual page.
pub fn first_layout(library: &Path) -> Layout {
    let chosen = crate::state::load_app_settings(library).page_format;
    let (_, width, height) = FORMATS.into_iter().find(|format| format.0 == chosen).unwrap_or(FORMATS[0]);
    presets_for(width, height).remove(0)
}

/// The layouts every library starts with. They are not files: a saved
/// layout of the same name is listed in its place.
pub fn presets() -> Vec<Layout> {
    presets_for(WIDTH, HEIGHT)
}

/// The starting layouts for a page of this size: rows of panels for a wide
/// strip, a stack for a tall scroll, the usual six for anything else.
pub fn presets_for(width: f64, height: f64) -> Vec<Layout> {
    let rows: &[(&str, &[usize])] = if width >= height * 2.0 {
        &[("4 panels, in a row", &[4]), ("3 panels, in a row", &[3]), ("2 panels, in a row", &[2]),
          ("5 panels, in a row", &[5]), ("Splash", &[1])]
    } else if height >= width * 2.0 {
        &[("4 panels, stacked", &[1, 1, 1, 1]), ("5 panels, stacked", &[1, 1, 1, 1, 1]), ("3 panels, stacked", &[1, 1, 1]),
          ("6 panels, stacked", &[1, 1, 1, 1, 1, 1]), ("5 panels, one pair", &[1, 2, 1, 1]), ("Splash", &[1])]
    } else {
        &[("5 panels, top wide", &[1, 2, 2]), ("4 panels, grid", &[2, 2]), ("3 panels, tiers", &[1, 1, 1]),
          ("6 panels, grid", &[2, 2, 2]), ("5 panels, bottom wide", &[2, 2, 1]), ("Splash", &[1])]
    };
    rows.iter().map(|(name, rows)| tiers_on(name, rows, width, height)).collect()
}

impl Layout {
    /// The panels' indexes as a reader meets them: tier by tier from the
    /// top, left to right inside a tier, or right to left on an `rtl` page.
    /// A panel is in the tier of the first panel whose top half its own top
    /// falls in.
    pub fn reading_order(&self) -> Vec<usize> {
        let mut rows = self.rows();
        if self.rtl {
            rows.iter_mut().for_each(|row| row.reverse());
        }
        rows.concat()
    }

    /// The panels' indexes tier by tier, each tier from the left whatever
    /// the reading direction: this is where panels are, not their order.
    pub fn rows(&self) -> Vec<Vec<usize>> {
        let mut by_top: Vec<usize> = (0..self.panels.len()).collect();
        by_top.sort_by(|&a, &b| self.panels[a].y.total_cmp(&self.panels[b].y));
        let mut rows: Vec<Vec<usize>> = Vec::new();
        for i in by_top {
            let p = self.panels[i];
            match rows.last_mut() {
                Some(row) if p.y < self.panels[row[0]].y + self.panels[row[0]].h / 2.0 => row.push(i),
                _ => rows.push(vec![i]),
            }
        }
        for row in &mut rows {
            row.sort_by(|&a, &b| self.panels[a].x.total_cmp(&self.panels[b].x));
        }
        rows
    }

    /// A tier's name among `tiers`: top/bottom, top/middle/bottom, or
    /// "tier 2" on a page with more. Nothing on a one-tier page.
    fn tier_name(tiers: usize, t: usize) -> String {
        match (tiers, t) {
            (1, _) => String::new(),
            (2 | 3, 0) => "top".into(),
            (3, 1) => "middle".into(),
            (2 | 3, _) => "bottom".into(),
            _ => format!("tier {}", t + 1),
        }
    }

    /// Alone in its tier and over 60% of the page's width.
    fn wide(&self, row: &[usize]) -> bool {
        row.len() == 1 && self.panels[row[0]].w > self.width * 0.6
    }

    /// Where each panel is, in words, by panel index: "top wide",
    /// "middle-left", "bottom-right", "tier 4 centre", "full page".
    pub fn places(&self) -> Vec<String> {
        let rows = self.rows();
        let mut out = vec![String::new(); self.panels.len()];
        for (t, row) in rows.iter().enumerate() {
            let tier = Self::tier_name(rows.len(), t);
            for (n, &i) in row.iter().enumerate() {
                let within = match (row.len(), n) {
                    (1, _) if self.wide(row) && rows.len() > 1 => "wide".to_string(),
                    (1, _) => String::new(),
                    (2 | 3, 0) => "left".into(),
                    (3, 1) => "centre".into(),
                    (2 | 3, _) => "right".into(),
                    (m, n) => format!("{} of {m}", n + 1),
                };
                out[i] = match (tier.is_empty(), within.is_empty()) {
                    (true, true) => "full page".into(),
                    (true, false) => within,
                    (false, true) => tier.clone(),
                    (false, false) if within == "wide" || tier.starts_with("tier") || within.contains(' ') => format!("{tier} {within}"),
                    (false, false) => format!("{tier}-{within}"),
                };
            }
        }
        out
    }

    /// The layout in a sentence, for a model that cannot see the boxes:
    /// "Five panels in three tiers: one wide panel in the top tier, two
    /// panels in the middle tier, two panels in the bottom tier."
    pub fn sentence(&self) -> String {
        let rows = self.rows();
        match rows.as_slice() {
            [] => String::new(),
            [row] if row.len() == 1 => "One full-page panel.".into(),
            [row] => format!("{} side by side.", capital(&panels(row.len()))),
            _ => {
                let tiers: Vec<String> = rows
                    .iter()
                    .enumerate()
                    .map(|(t, row)| {
                        let what = if self.wide(row) { "one wide panel".to_string() } else { panels(row.len()) };
                        let name = Self::tier_name(rows.len(), t);
                        if name.starts_with("tier") {
                            format!("{what} in {name}")
                        } else {
                            format!("{what} in the {name} tier")
                        }
                    })
                    .collect();
                format!("{} in {} tiers: {}.", capital(&panels(self.panels.len())), count(rows.len()), tiers.join(", "))
            }
        }
    }

    /// Panel `i` becomes two with a gutter between: side by side (`across`)
    /// or one over the other. The new one follows it. Refused when the
    /// halves would be under `MIN`.
    pub fn split(&mut self, i: usize, across: bool) -> bool {
        let Some(&p) = self.panels.get(i) else { return false };
        let half = (((if across { p.w } else { p.h }) - GUTTER) / 2.0).floor();
        if half < MIN {
            return false;
        }
        let (a, b) = if across {
            (Rect { w: half, ..p }, Rect { x: p.right() - half, w: half, ..p })
        } else {
            (Rect { h: half, ..p }, Rect { y: p.bottom() - half, h: half, ..p })
        };
        self.panels[i] = a;
        self.panels.insert(i + 1, b);
        true
    }

    /// A new panel a third of the page wide in the middle of the page, each
    /// one a step down and right of the last so they do not hide each other.
    /// Returns its index.
    pub fn add(&mut self) -> usize {
        let (w, h) = ((self.width / 3.0).round(), (self.height / 4.0).round());
        let step = 24.0 * (self.panels.len() % 6) as f64;
        let rect = Rect { x: ((self.width - w) / 2.0).round() + step, y: ((self.height - h) / 2.0).round() + step, w, h };
        self.panels.push(self.fit(rect));
        self.panels.len() - 1
    }

    /// These panels on a page of another size. Between pages of one kind
    /// (page, square, landscape) each panel stretches with the page, margins
    /// kept. A strip or a tall scroll is its own kind: going to or from one
    /// takes that format's starting layout with as many panels, or sets the
    /// panels side by side on a strip and stacked anywhere else.
    pub fn on_page(&self, width: f64, height: f64) -> Layout {
        let kind = |w: f64, h: f64| if w >= h * 2.0 { 1 } else if h >= w * 2.0 { 2 } else { 0 };
        let n = self.panels.len();
        if kind(width, height) == kind(self.width, self.height) {
            let (sx, sy) = ((width - 2.0 * MARGIN) / (self.width - 2.0 * MARGIN), (height - 2.0 * MARGIN) / (self.height - 2.0 * MARGIN));
            let panels: Vec<Rect> = self.panels.iter()
                .map(|p| Rect {
                    x: (MARGIN + (p.x - MARGIN) * sx).round(), y: (MARGIN + (p.y - MARGIN) * sy).round(),
                    w: (p.w * sx).round(), h: (p.h * sy).round(),
                })
                .collect();
            if panels.iter().all(|p| p.w >= MIN && p.h >= MIN) {
                return Layout { name: self.name.clone(), width, height, panels, rtl: self.rtl };
            }
        }
        let mut fitted = presets_for(width, height).into_iter().find(|preset| preset.panels.len() == n).unwrap_or_else(|| {
            let rows = if kind(width, height) == 1 { vec![n] } else { vec![1; n] };
            tiers_on(&self.name, &rows, width, height)
        });
        fitted.rtl = self.rtl;
        fitted
    }

    /// `r` at least `MIN` on each side and inside the page.
    pub fn fit(&self, r: Rect) -> Rect {
        let w = r.w.clamp(MIN, self.width);
        let h = r.h.clamp(MIN, self.height);
        Rect { x: r.x.clamp(0.0, self.width - w).round(), y: r.y.clamp(0.0, self.height - h).round(), w: w.round(), h: h.round() }
    }

    /// Panel `i` moved so its top-left is at `x, y`, pulled onto a line when
    /// one is within `near`: the page margin, another panel's edge, or a
    /// gutter away from one. The left and top edges are tried first.
    pub fn moved(&self, i: usize, x: f64, y: f64, near: f64) -> Rect {
        let p = self.panels[i];
        let (xs, ys) = self.lines(i);
        let x = snap(x, &xs.0, near).or_else(|| snap(x + p.w, &xs.1, near).map(|r| r - p.w)).unwrap_or(x);
        let y = snap(y, &ys.0, near).or_else(|| snap(y + p.h, &ys.1, near).map(|b| b - p.h)).unwrap_or(y);
        self.fit(Rect { x, y, ..p })
    }

    /// Panel `i` with the edges named in `edges` (left, top, right, bottom)
    /// dragged by `dx, dy` from `start`, each snapped as in `moved`. An edge
    /// stops `MIN` short of the one opposite.
    pub fn resized(&self, i: usize, start: Rect, edges: [bool; 4], dx: f64, dy: f64, near: f64) -> Rect {
        let (xs, ys) = self.lines(i);
        let (mut l, mut t, mut r, mut b) = (start.x, start.y, start.right(), start.bottom());
        if edges[0] {
            l = snap(l + dx, &xs.0, near).unwrap_or(l + dx).clamp(0.0, r - MIN);
        }
        if edges[2] {
            r = snap(r + dx, &xs.1, near).unwrap_or(r + dx).clamp(l + MIN, self.width);
        }
        if edges[1] {
            t = snap(t + dy, &ys.0, near).unwrap_or(t + dy).clamp(0.0, b - MIN);
        }
        if edges[3] {
            b = snap(b + dy, &ys.1, near).unwrap_or(b + dy).clamp(t + MIN, self.height);
        }
        Rect { x: l.round(), y: t.round(), w: (r - l).round(), h: (b - t).round() }
    }

    /// The lines panel `skip`'s edges snap to: ((for a left edge, for a
    /// right edge), (for a top edge, for a bottom edge)).
    #[allow(clippy::type_complexity)]
    /// The snap lines the `edges` (left, top, right, bottom) of panel `i`
    /// sit on at `r`: (true for an up-and-down line at x, false for a level
    /// one at y), so the line an edge caught on can be drawn while dragged.
    pub fn snapped_on(&self, i: usize, r: Rect, edges: [bool; 4]) -> Vec<(bool, f64)> {
        let (xs, ys) = self.lines(i);
        let on = |v: f64, lines: &[f64]| lines.iter().any(|l| (l - v).abs() < 0.5);
        let mut found = Vec::new();
        if edges[0] && on(r.x, &xs.0) { found.push((true, r.x)) }
        if edges[2] && on(r.right(), &xs.1) { found.push((true, r.right())) }
        if edges[1] && on(r.y, &ys.0) { found.push((false, r.y)) }
        if edges[3] && on(r.bottom(), &ys.1) { found.push((false, r.bottom())) }
        found
    }

    fn lines(&self, skip: usize) -> ((Vec<f64>, Vec<f64>), (Vec<f64>, Vec<f64>)) {
        let mut xs = (vec![MARGIN], vec![self.width - MARGIN]);
        let mut ys = (vec![MARGIN], vec![self.height - MARGIN]);
        for (j, o) in self.panels.iter().enumerate() {
            if j == skip {
                continue;
            }
            xs.0.extend([o.x, o.right() + GUTTER]);
            xs.1.extend([o.right(), o.x - GUTTER]);
            ys.0.extend([o.y, o.bottom() + GUTTER]);
            ys.1.extend([o.bottom(), o.y - GUTTER]);
        }
        (xs, ys)
    }
}

/// The line nearest `v`, when one is within `near`.
fn snap(v: f64, lines: &[f64], near: f64) -> Option<f64> {
    lines
        .iter()
        .copied()
        .filter(|l| (l - v).abs() <= near)
        .min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs()))
}

fn dir(data: &Path, kind: &str) -> PathBuf {
    data.join("comics").join(kind)
}

/// A file name for `name`: what Windows refuses becomes `_`.
fn file_name(name: &str) -> String {
    let safe: String = name
        .trim()
        .chars()
        .map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c })
        .collect();
    format!("{}.json", safe.trim_end_matches(['.', ' ']))
}

fn read_all<T: for<'a> Deserialize<'a>>(folder: &Path) -> Vec<T> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    files
        .iter()
        .filter_map(|p| serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok())
        .collect()
}

/// The page and layout files of this comic that are there but cannot be read,
/// as "pages/Page 2.json". `pages` and `layouts` leave them out; this is how
/// the user learns that a page did not vanish.
pub fn unreadable(data: &Path) -> Vec<String> {
    fn bad<T: for<'a> Deserialize<'a>>(data: &Path, kind: &str) -> Vec<String> {
        let mut out: Vec<String> = std::fs::read_dir(dir(data, kind))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            // 2.1.0 kept set-aside copies here as "Page 2.damaged.json": they
            // are copies, not pages that failed to load.
            .filter(|p| !p.to_string_lossy().ends_with(".damaged.json"))
            .filter(|p| std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str::<T>(&s).ok()).is_none())
            .filter_map(|p| Some(format!("{kind}/{}", p.file_name()?.to_str()?)))
            .collect();
        out.sort();
        out
    }
    let mut out = bad::<Page>(data, "pages");
    out.extend(bad::<Layout>(data, "layouts"));
    out
}

/// The names of the page files on disk, lower case, readable or not: a new
/// page must not take the file of a page that could not be read.
fn page_files(data: &Path) -> Vec<String> {
    std::fs::read_dir(dir(data, "pages"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_str().map(str::to_lowercase))
        .filter(|name| name.ends_with(".json"))
        .collect()
}

/// The presets, then the saved layouts by file name; a saved layout takes
/// the place of a preset with its name.
pub fn layouts(data: &Path) -> Vec<Layout> {
    layouts_for(data, WIDTH, HEIGHT)
}

/// `layouts` for a page of this size: its presets, then every saved layout
/// (a saved layout brings its own page size).
pub fn layouts_for(data: &Path, width: f64, height: f64) -> Vec<Layout> {
    let saved: Vec<Layout> = read_all(&dir(data, "layouts"));
    let mut all: Vec<Layout> = presets_for(width, height).into_iter().filter(|p| saved.iter().all(|s| !s.name.trim().eq_ignore_ascii_case(p.name.trim()))).collect();
    all.extend(saved);
    all
}

/// Whether `name` is a layout saved in this library (a preset alone is not).
pub fn is_saved(data: &Path, name: &str) -> bool {
    !name.trim().is_empty() && dir(data, "layouts").join(file_name(name)).is_file()
}

/// Writes `layout` under its name, over a saved layout of that name.
/// Refused without a name.
pub fn save_layout(data: &Path, layout: &Layout) -> std::io::Result<()> {
    if layout.name.trim().is_empty() {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "A layout needs a name"));
    }
    let folder = dir(data, "layouts");
    std::fs::create_dir_all(&folder)?;
    Store::write_json(&folder.join(file_name(&layout.name)), &serde_json::to_value(layout)?)
}

/// Move one of a comic's earlier Assistant chats (`file`, a name in
/// `comics/assistant-chats`) to the trash, under `name`.
pub fn delete_assistant_chat(data: &Path, file: &str, name: &str) -> std::io::Result<()> {
    let plain = file.strip_suffix(".json").is_some_and(|stem| !stem.is_empty() && stem.bytes().all(|b| b.is_ascii_digit()));
    if !plain {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Not an earlier chat"));
    }
    bin(data, TrashKind::Chat, name, &[format!("comics/assistant-chats/{file}")])
}

pub fn delete_layout(data: &Path, name: &str) -> std::io::Result<()> {
    bin(data, TrashKind::Layout, name, &[format!("comics/layouts/{}", file_name(name))])
}

pub fn load_comic(data: &Path) -> Comic {
    std::fs::read_to_string(data.join("comics/comic.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn save_comic(data: &Path, comic: &Comic) -> std::io::Result<()> {
    std::fs::create_dir_all(data.join("comics"))?;
    let file = data.join("comics/comic.json");
    // A file that cannot be read loaded as an empty comic. Keep it beside
    // the new one, so its style, page order and book details can be recovered.
    if let Ok(text) = std::fs::read_to_string(&file) {
        if serde_json::from_str::<Comic>(&text).is_err() {
            Store::set_aside(&file, &dir(data, "damaged"))?;
        }
    }
    Store::write_json(&file, &serde_json::to_value(comic)?)
}

/// `name` with each run of digits padded, so "Page 2" sorts before "Page 10".
fn natural(name: &str) -> String {
    let mut out = String::new();
    let mut digits = String::new();
    for c in name.to_lowercase().chars().chain(['\0']) {
        if c.is_ascii_digit() {
            digits.push(c);
        } else {
            if !digits.is_empty() {
                out.push_str(&format!("{digits:0>8}"));
                digits.clear();
            }
            out.push(c);
        }
    }
    out
}

/// Every page in reading order: the order the user set, then the rest by
/// name, "Page 2" before "Page 10".
/// The pages still waiting for art, in page order, each with the prompt it
/// would be generated from; and the pages left out, with the reason. A page
/// with any render is not waiting, whatever that render is.
pub fn art_queue(data: &Path, output: Output, style: &str, people: &[Character]) -> (Vec<(Page, String)>, Vec<(String, String)>) {
    let (mut waiting, mut left_out) = (Vec::new(), Vec::new());
    for page in pages(data).into_iter().filter(|page| renders(data, page.id()).is_empty()) {
        match page.prompt(output, style, people) {
            Ok(text) if text.trim().is_empty() => left_out.push((page.name.clone(), "it has nothing to draw yet".to_string())),
            Ok(text) => waiting.push((page, text)),
            Err(why) => left_out.push((page.name.clone(), why)),
        }
    }
    (waiting, left_out)
}

pub fn pages(data: &Path) -> Vec<Page> {
    let order = load_comic(data).order;
    let mut all: Vec<Page> = read_all(&dir(data, "pages"));
    // A page from before pages had ids gets one from its file name: the
    // same each time it is read, so lists, the import's picker and the
    // order can name it before it is first saved with it.
    for page in &mut all {
        if !valid_page_id(&page.id) {
            let hash = Sha256::digest(format!("page:{}", file_name(&page.name).to_lowercase()).as_bytes());
            page.id = hash.iter().take(8).map(|b| format!("{b:02x}")).collect();
        }
    }
    all.sort_by_key(|p| {
        let at = order.iter().position(|id| !id.is_empty() && id == p.id()).unwrap_or(usize::MAX);
        (at, natural(&p.name))
    });
    all
}

/// The page order with `name` moved one place earlier or later, for
/// `Comic::order`. `None` at either end or for a page that is not saved. A
/// page from before pages had ids is given one, since the order lists ids.
pub fn moved_order(data: &Path, name: &str, earlier: bool) -> std::io::Result<Option<Vec<String>>> {
    let mut all = pages(data);
    let Some(at) = all.iter().position(|p| p.name == name) else { return Ok(None) };
    let to = if earlier { at.checked_sub(1) } else { Some(at + 1).filter(|&to| to < all.len()) };
    let Some(to) = to else { return Ok(None) };
    all.swap(at, to);
    Ok(Some(ids(data, all)?))
}

/// The reading order with page `name` moved to place `to`, counted from 0.
pub fn placed_order(data: &Path, name: &str, to: usize) -> std::io::Result<Option<Vec<String>>> {
    let mut all = pages(data);
    let Some(at) = all.iter().position(|p| p.name == name) else { return Ok(None) };
    if to == at || to >= all.len() {
        return Ok(None);
    }
    let page = all.remove(at);
    all.insert(to, page);
    Ok(Some(ids(data, all)?))
}

/// "Page N…" with N set to `n`, the rest of the name kept ("Page 3 — The
/// kitchen" at place 1 is "Page 1 — The kitchen"). `None` for a name that
/// does not start with "Page" and a number.
/// "Page 3 — Kitchen" numbered `n`: "Page n — Kitchen". None for a name
/// that is not "Page N…".
pub fn renumbered(name: &str, n: usize) -> Option<String> {
    let word = name.get(..5).filter(|w| w.eq_ignore_ascii_case("page "))?;
    let after = &name[5..];
    let digits = after.len() - after.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    (digits > 0).then(|| format!("{word}{n}{}", &after[digits..]))
}

/// After pages are moved: each page named "Page N…" takes the number of its
/// place in the reading order. Pages with other names (a cover) keep them
/// but still count as a place. Returns (old name, new name) for each page
/// renamed.
pub fn renumber_pages(data: &Path) -> io::Result<Vec<(String, String)>> {
    let all = pages(data);
    let mut changed: Vec<(Page, String)> = all.iter().enumerate()
        .filter_map(|(i, page)| renumbered(&page.name, i + 1).filter(|new| *new != page.name).map(|new| (page.clone(), new)))
        .collect();
    // A page that keeps its name keeps its file: a rename onto that file
    // would write over it (" Page 2" is not numbered, its file is Page 2.json).
    let kept: Vec<String> = all.iter()
        .filter(|page| !changed.iter().any(|(p, _)| p.id == page.id && p.name == page.name))
        .map(|page| file_name(&page.name).to_lowercase())
        .collect();
    changed.retain(|(_, new)| !kept.contains(&file_name(new).to_lowercase()));
    // Every new file first, then the old files no page has now: in a swap
    // each new name is the other page's old one.
    for (page, new) in &changed {
        let mut renamed = page.clone();
        renamed.name = new.clone();
        save_page(data, &renamed)?;
    }
    let now: Vec<String> = all.iter().map(|page| {
        let name = changed.iter().find(|(p, _)| p.id() == page.id() && p.name == page.name).map_or(&page.name, |(_, new)| new);
        file_name(name).to_lowercase()
    }).collect();
    let folder = dir(data, "pages");
    for (page, _) in &changed {
        let old = file_name(&page.name);
        if !now.contains(&old.to_lowercase()) {
            if let Err(error) = fs::remove_file(folder.join(&old)) {
                if error.kind() != io::ErrorKind::NotFound {
                    return Err(error);
                }
            }
        }
    }
    Ok(changed.into_iter().map(|(page, new)| (page.name, new)).collect())
}

/// Where a script page goes in a comic that has pages: replacing a page
/// (by id), or as a new page first, after a page (by id), or at the end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Spot {
    End,
    First,
    After(String),
    Replace(String),
}

/// Pages from a script put into this comic. Page `i` goes to `into[i]`:
/// the id of a page it replaces, or `None` for a new page at the end.
pub fn put_pages(data: &Path, pages: &[Page], into: &[Option<String>]) -> io::Result<()> {
    let spots: Vec<Spot> = into.iter().map(|id| id.clone().map_or(Spot::End, Spot::Replace)).collect();
    place_pages(data, pages, &spots)
}

/// Pages from a script put into this comic, page `i` at `spots[i]` (`End`
/// when there are fewer spots than pages). A replaced page keeps its name,
/// id, renders, preferred take, chapter and cast (the script's cast is
/// added), and takes the script page's layout, shots and lettering; its
/// approval goes, since what it shows changed. A spot naming a page that
/// is not there, or two script pages replacing one page, are refused. Then "Page N" pages are
/// renumbered by place.
pub fn place_pages(data: &Path, pages: &[Page], spots: &[Spot]) -> io::Result<()> {
    let spot = |i: usize| spots.get(i).cloned().unwrap_or(Spot::End);
    let mut seen = Vec::new();
    for i in 0..pages.len() {
        if let Spot::Replace(id) = spot(i) {
            if seen.contains(&id) {
                return Err(io::Error::new(io::ErrorKind::InvalidInput, "Two script pages are set to replace the same page"));
            }
            seen.push(id);
        }
    }
    // Ids for pages from before pages had them, written before any page is
    // replaced: the order is a list of ids.
    let mut order = ids(data, self::pages(data))?;
    let existing = self::pages(data);
    // Every page named must be here, before anything is written.
    for (i, from) in pages.iter().enumerate() {
        if let target @ (Spot::Replace(id) | Spot::After(id)) = &spot(i) {
            if !existing.iter().any(|p| p.id == *id) {
                return Err(io::Error::new(io::ErrorKind::NotFound, format!("The page {} was to {} is no longer in this comic. Nothing was added; close the import and open it again.", from.name, if matches!(target, Spot::Replace(_)) { "replace" } else { "follow" })));
            }
        }
    }
    let mut taken = page_files(data);
    // The first page put in: the one the comic opens on afterwards.
    let mut first = None;
    // The last page put after each place, so several go in script order.
    let mut after: Vec<(String, String)> = Vec::new();
    for (i, from) in pages.iter().enumerate() {
        let mut page = from.clone();
        page.approval = None;
        let target = spot(i);
        if let Spot::Replace(id) = &target {
            let old = existing.iter().find(|p| p.id == *id).expect("checked above");
            page.id = old.id.clone();
            page.name = old.name.clone();
            page.preferred_render = old.preferred_render.clone();
            if page.chapter.is_empty() {
                page.chapter = old.chapter.clone();
            }
            let mut cast = old.cast.clone();
            cast.extend(page.cast.iter().filter(|c| old.cast.iter().all(|o| o.id != c.id)).cloned());
            page.cast = cast;
            if page.note.is_empty() {
                page.note = old.note.clone();
            }
            save_page(data, &page)?;
            first.get_or_insert_with(|| page.id.clone());
            continue;
        }
        page.id = page_id();
        page.preferred_render = None;
        // A name no page has; the renumbering below sets its number.
        let count = order.len() + 1;
        let free = |name: &str| !taken.contains(&file_name(name).to_lowercase());
        let name = (count..)
            .map(|n| renumbered(&page.name, n).unwrap_or_else(|| if n == count { page.name.clone() } else { format!("{} {n}", page.name) }))
            .find(|name| free(name))
            .unwrap_or_else(|| page.name.clone());
        taken.push(file_name(&name).to_lowercase());
        page.name = name;
        save_page(data, &page)?;
        first.get_or_insert_with(|| page.id.clone());
        let anchor = match &target {
            Spot::First => Some(String::new()),
            Spot::After(id) => Some(id.clone()),
            _ => None,
        };
        match anchor {
            None => order.push(page.id.clone()),
            Some(anchor) => {
                let behind = after.iter().rev().find(|(a, _)| *a == anchor).map_or(anchor.clone(), |(_, last)| last.clone());
                let at = if behind.is_empty() { 0 } else { order.iter().position(|id| *id == behind).map_or(order.len(), |at| at + 1) };
                order.insert(at, page.id.clone());
                after.push((anchor, page.id.clone()));
            }
        }
    }
    let mut shared = load_comic(data);
    shared.order = order;
    save_comic(data, &shared)?;
    renumber_pages(data)?;
    // Open on the first page put in (by its name after renumbering), not
    // on the page that was open before.
    if let Some(page) = first.and_then(|id| self::pages(data).into_iter().find(|p| p.id == id)) {
        let mut shared = load_comic(data);
        shared.page = page.name;
        save_comic(data, &shared)?;
    }
    Ok(())
}

/// The ids of `pages`, in that order. A page from before pages had ids is
/// given one, since `Comic::order` lists ids.
fn ids(data: &Path, pages: Vec<Page>) -> io::Result<Vec<String>> {
    pages.into_iter().map(|mut page| {
        if !valid_page_id(&page.id) {
            page.ensure_id();
            save_page(data, &page)?;
        }
        Ok(page.id)
    }).collect()
}

/// Width and height of a PNG or JPEG, read from its header.
fn image_size(bytes: &[u8]) -> Option<(f64, f64)> {
    let be = |at: usize, len: usize| bytes.get(at..at + len).map(|b| b.iter().fold(0u32, |n, &b| n << 8 | b as u32));
    let (width, height) = match RenderImage::of(bytes)? {
        RenderImage::Png => (be(16, 4)?, be(20, 4)?),
        RenderImage::Jpeg => {
            // Walk the segments to the frame header (SOF0..SOF15, less the
            // three markers in that range that are not frame headers).
            let mut at = 2;
            loop {
                let marker = *bytes.get(at + 1)?;
                if bytes[at] != 0xff {
                    return None;
                }
                if (0xc0..=0xcf).contains(&marker) && ![0xc4, 0xc8, 0xcc].contains(&marker) {
                    break (be(at + 7, 2)?, be(at + 5, 2)?);
                }
                at += 2 + be(at + 2, 2)? as usize;
            }
        }
        _ => return None,
    };
    (width > 0 && height > 0).then_some((width as f64, height as f64))
}

pub const MAX_IMPORT_BYTES: u64 = 64 * 1024 * 1024;

/// Finished pictures as pages of the comic: one page per file, named after
/// the file, in file-name order ("2" before "10"), after the pages already there. Each page is
/// one panel shaped like its picture, and the picture is its preferred
/// render. Returns the names of the pages made and, for each file left out,
/// its name and why. Nothing already in the comic is changed.
pub fn import_images(data: &Path, files: &[PathBuf]) -> io::Result<(Vec<String>, Vec<(String, String)>)> {
    let mut added = Vec::new();
    let (mut made, mut skipped) = (Vec::new(), Vec::new());
    let mut files = files.to_vec();
    files.sort_by_key(|file| natural(&file.file_name().unwrap_or_default().to_string_lossy()));
    for file in &files {
        let shown = file.file_name().and_then(|n| n.to_str()).unwrap_or("file").to_string();
        let bytes = match fs::metadata(file) {
            Ok(meta) if meta.len() > MAX_IMPORT_BYTES => Err("larger than 64 MiB".to_string()),
            _ => fs::read(file).map_err(|e| e.to_string()),
        };
        let bytes = match bytes {
            Ok(bytes) if RenderImage::of(&bytes).is_some() => bytes,
            Ok(_) => { skipped.push((shown, "not a PNG, JPEG, WebP, GIF or BMP image".into())); continue }
            Err(why) => { skipped.push((shown, why)); continue }
        };
        let stem = file.file_stem().and_then(|n| n.to_str()).map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Page");
        let stem: String = stem.chars().filter(|c| !c.is_control()).take(100).collect();
        // Read again for each picture: the user may add or rename pages
        // while big pictures are being read.
        let taken = page_files(data);
        let name = (1..).map(|n| if n == 1 { stem.clone() } else { format!("{stem} {n}") })
            .find(|name| !taken.contains(&file_name(name).to_lowercase())).expect("a free name exists");
        // Page width as usual; height follows the picture, in steps of 16.
        let height = image_size(&bytes)
            .map_or(HEIGHT, |(w, h)| ((WIDTH * h / w / 16.0).round() * 16.0).clamp(256.0, 8192.0));
        let layout = Layout {
            name: "Imported image".into(),
            width: WIDTH,
            height,
            panels: vec![Rect { x: MARGIN, y: MARGIN, w: WIDTH - MARGIN * 2.0, h: height - MARGIN * 2.0 }],
            rtl: false,
        };
        let mut page = Page::new(&name, layout);
        // A finished picture has no lettering of ours in it, so all of the
        // page's lettering is still to be drawn on it.
        page.art_text = false;
        page.art_sfx = false;
        save_page(data, &page)?;
        let render = match save_render(data, page.id(), Output::Imported, "", 0, Some(page.art_pass()), &bytes) {
            Ok(render) => render,
            Err(e) => {
                let _ = delete_page(data, &name);
                return Err(e);
            }
        };
        page.preferred_render = Some(render.id);
        save_page(data, &page)?;
        added.push(page.id);
        made.push(name);
    }
    if !made.is_empty() {
        // The order as it is now (pages moved or added meanwhile stay where
        // they are), with the imported pages last.
        let mut order: Vec<String> = ids(data, pages(data))?.into_iter().filter(|id| !added.contains(id)).collect();
        order.extend(added);
        let mut comic = load_comic(data);
        comic.order = order;
        save_comic(data, &comic)?;
    }
    Ok((made, skipped))
}

/// The page to open: the one named in `comic.json`, else the first, else a
/// new "Page 1" on the first preset (nothing is written until it changes).
pub fn load_page(data: &Path) -> Page {
    let mut all = pages(data);
    let last = load_comic(data).page;
    let at = all.iter().position(|p| p.name == last).unwrap_or(0);
    if all.is_empty() {
        // A later comic's folder has no settings file: it got its first
        // page, in the chosen format, when it was made.
        Page::new("Page 1", first_layout(data))
    } else {
        all.swap_remove(at)
    }
}

/// A new page, at the end: "Page N" with N one more than the page count,
/// or the next N no page's name starts with. It
/// takes `from`'s layout, characters with their notes, and relation line
/// (the next page mostly has the same people); its panels are empty. It is
/// written at once.
pub fn new_page(data: &Path, from: &Page) -> std::io::Result<Page> {
    // File names, so a page that cannot be read still holds its number.
    let taken = page_files(data);
    // "Page 2: the kitchen" has taken 2 as well.
    let has = |n: usize| {
        let start = format!("page {n}");
        taken.iter().any(|t| t.strip_prefix(&start).is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_digit())))
    };
    // Goes at the end, so the number after the page count, or the next free
    // one: Cover, Page 2, Page 3 gets Page 4, never a freed Page 1.
    let n = (pages(data).len() + 1..).find(|&n| !has(n)).unwrap_or(1);
    let mut page = Page::new(&format!("Page {n}"), from.layout.clone());
    page.cast = from.cast.clone();
    page.relation = from.relation.clone();
    page.art_text = from.art_text;
    page.art_sfx = from.art_sfx;
    save_page(data, &page)?;
    Ok(page)
}

/// A copy of `from` as a new page: its layout, shots, lettering, cast and
/// art direction, under "<name> copy". It has no renders and no approval.
pub fn duplicate_page(data: &Path, from: &Page) -> std::io::Result<Page> {
    let taken = page_files(data);
    // A copy of a copy is another copy of the first: "Page 1 copy 3", not
    // "Page 1 copy copy copy".
    let mut base = from.name.trim_end();
    loop {
        let words = base.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end();
        match words.strip_suffix(" copy").or_else(|| base.strip_suffix(" copy")) {
            Some(rest) if !rest.trim().is_empty() => base = rest.trim_end(),
            _ => break,
        }
    }
    let stem = format!("{base} copy");
    let name = (1..).map(|n| if n == 1 { stem.clone() } else { format!("{stem} {n}") })
        .find(|name| !taken.contains(&file_name(name).to_lowercase())).expect("a free name exists");
    let mut page = from.clone();
    page.name = name;
    page.id = page_id();
    page.preferred_render = None;
    page.approval = None;
    page.note = String::new();
    // A copy does not start the chapter a second time.
    page.chapter = String::new();
    save_page(data, &page)?;
    Ok(page)
}

/// The page under another name: its file is written under the new name and
/// the old one removed. Refused without a name, or when another page has it.
pub fn rename_page(data: &Path, page: &mut Page, name: &str) -> std::io::Result<()> {
    let name = name.trim();
    let refuse = |m: &str| Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, m.to_string()));
    if name.is_empty() {
        return refuse("A page needs a name");
    }
    let (old, new) = (file_name(&page.name), file_name(name));
    let folder = dir(data, "pages");
    if !old.eq_ignore_ascii_case(&new) && folder.join(&new).exists() {
        return refuse("Another page has that name");
    }
    let mut renamed = page.clone();
    renamed.name = name.to_string();
    save_page(data, &renamed)?;
    if !old.eq_ignore_ascii_case(&new) {
        // Two files with one page id would let deleting the stale one take
        // the real page's renders to the trash: take the new file back.
        if let Err(error) = std::fs::remove_file(folder.join(old)) {
            if error.kind() != io::ErrorKind::NotFound {
                let _ = std::fs::remove_file(folder.join(new));
                return Err(io::Error::new(error.kind(), "The page's old file could not be removed; another program may have it open. Close it and try again."));
            }
        }
    }
    *page = renamed;
    Ok(())
}

/// What a deleted thing was.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum TrashKind {
    Page,
    Render,
    Comic,
    Layout,
    /// An Assistant chat set aside by New chat.
    Chat,
    /// A Style Lab test picture (kept under the comic's `style-lab`).
    StyleTest,
    /// A saved style (in the style library's own trash).
    Style,
}

/// Something deleted and kept in `comics/trash` until the trash is
/// emptied. `homes` are where its files were, relative to the data folder,
/// with `/` between parts; the first is the thing itself.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Trashed {
    #[serde(skip)]
    pub id: String,
    pub kind: TrashKind,
    pub name: String,
    /// Seconds since 1970, UTC.
    pub deleted: u64,
    homes: Vec<String>,
}

/// Move `homes` (those that exist; the first must) into a new trash entry.
/// A rename inside one folder tree: nothing is copied.
pub(crate) fn bin(data: &Path, kind: TrashKind, name: &str, homes: &[String]) -> io::Result<()> {
    let first = homes.first().ok_or_else(|| io::Error::other("Nothing to delete"))?;
    if !data.join(first).exists() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "It is already gone"));
    }
    let deleted = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let trash = dir(data, "trash");
    let folder = (0..).map(|n| trash.join(format!("{deleted:010}-{n}"))).find(|folder| !folder.exists()).expect("a free name exists");
    fs::create_dir_all(&folder)?;
    let kept: Vec<String> = homes.iter().filter(|home| data.join(home).exists()).cloned().collect();
    let entry = Trashed { id: String::new(), kind, name: name.into(), deleted, homes: kept.clone() };
    Store::write_json(&folder.join("item.json"), &serde_json::to_value(&entry)?)?;
    for (n, home) in kept.iter().enumerate() {
        if let Err(error) = fs::rename(data.join(home), folder.join(format!("payload{n}"))) {
            // Any move failing puts back those already made: the thing is
            // either all in the trash or all where it was, never split.
            let back: Vec<(PathBuf, PathBuf)> = (0..n).map(|m| (folder.join(format!("payload{m}")), data.join(&kept[m]))).collect();
            if undo_moves(&back) {
                let _ = fs::remove_dir_all(&folder);
            }
            return Err(error);
        }
    }
    Ok(())
}

/// Move each `(from, to)` back; whether every one went. One that will not
/// move is left where it is (still listed in the trash entry).
fn undo_moves(moves: &[(PathBuf, PathBuf)]) -> bool {
    moves.iter().rev().fold(true, |all, (from, to)| fs::rename(from, to).is_ok() && all)
}

/// What is in the trash, newest first.
pub fn trash(data: &Path) -> Vec<Trashed> {
    let mut all: Vec<Trashed> = fs::read_dir(dir(data, "trash")).into_iter().flatten().flatten()
        .filter_map(|entry| {
            let text = fs::read_to_string(entry.path().join("item.json")).ok()?;
            let mut item: Trashed = serde_json::from_str(&text).ok()?;
            item.id = entry.file_name().into_string().ok()?;
            Some(item)
        })
        .collect();
    all.sort_by(|a, b| b.id.cmp(&a.id));
    all
}

/// Put a deleted thing back where it was. Refused, with nothing moved, when
/// something now has its place, or when a render's page is gone.
pub fn restore(data: &Path, id: &str) -> io::Result<Trashed> {
    let _guard = RENDER_FILES.lock().map_err(|_| io::Error::other("The render store is unavailable"))?;
    let item = trash(data).into_iter().find(|item| item.id == id)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "This is no longer in the trash"))?;
    // A Style Lab test lives in the comic's style-lab folder; nothing else
    // comes back outside `comics/`.
    let root = if item.kind == TrashKind::StyleTest { "style-lab/comics/renders/" } else { "comics/" };
    let safe = |home: &String| home.starts_with(root) && !home.split('/').any(|part| part.is_empty() || part == ".." || part.contains(['\\', ':']));
    if item.homes.is_empty() || !item.homes.iter().all(safe) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "This trash entry is damaged"));
    }
    if item.homes.iter().any(|home| data.join(home).exists()) {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("Something else is now called {}. Rename it first.", item.name)));
    }
    if item.kind == TrashKind::Render {
        let page = item.homes[0].split('/').nth(2).unwrap_or_default();
        if !pages(data).iter().any(|p| p.id() == page) {
            return Err(io::Error::new(io::ErrorKind::NotFound, "The page this render belongs to is gone. Restore the page first."));
        }
    }
    // A comic deleted while another took its title would come back as a
    // second comic of that name.
    if item.kind == TrashKind::Comic {
        crate::comic_projects::free_title(data, &item.name, None)
            .map_err(|_| io::Error::new(io::ErrorKind::AlreadyExists, format!("Another comic is now called {}. Rename it first.", item.name)))?;
    }
    let folder = dir(data, "trash").join(id);
    for (n, home) in item.homes.iter().enumerate() {
        let to = data.join(home);
        let moved = match to.parent() {
            Some(parent) => fs::create_dir_all(parent).and_then(|_| fs::rename(folder.join(format!("payload{n}")), &to)),
            None => fs::rename(folder.join(format!("payload{n}")), &to),
        };
        if let Err(error) = moved {
            // Back into the trash with what was already moved, so the entry
            // still holds all of it and Empty trash cannot lose half.
            let back: Vec<(PathBuf, PathBuf)> = (0..n).map(|m| (data.join(&item.homes[m]), folder.join(format!("payload{m}")))).collect();
            undo_moves(&back);
            return Err(error);
        }
    }
    let _ = fs::remove_dir_all(folder);
    Ok(item)
}

/// Delete everything in the trash for good; how many things that was.
pub fn empty_trash(data: &Path) -> io::Result<usize> {
    let count = trash(data).len();
    match fs::remove_dir_all(dir(data, "trash")) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(count),
    }
}

/// The page and its renders go to the trash.
pub fn delete_page(data: &Path, name: &str) -> std::io::Result<()> {
    let _guard = RENDER_FILES.lock().map_err(|_| io::Error::other("The render store is unavailable"))?;
    let file = file_name(name);
    let page = fs::read_to_string(dir(data, "pages").join(&file)).ok().and_then(|s| serde_json::from_str::<Page>(&s).ok());
    let mut homes = vec![format!("comics/pages/{file}")];
    if let Some(page) = page.filter(|p| valid_page_id(p.id())) {
        homes.push(format!("comics/renders/{}", page.id()));
    }
    bin(data, TrashKind::Page, name, &homes)
}

/// Change every page of the comic at `data` with `change`, saving those
/// that changed; how many did.
pub fn change_every_page(data: &Path, change: impl Fn(&mut Page)) -> std::io::Result<usize> {
    let mut changed = 0;
    for mut page in pages(data) {
        let before = page.clone();
        change(&mut page);
        if page != before {
            save_page(data, &page)?;
            changed += 1;
        }
    }
    Ok(changed)
}

pub fn save_page(data: &Path, page: &Page) -> std::io::Result<()> {
    let folder = dir(data, "pages");
    std::fs::create_dir_all(&folder)?;
    let mut value = serde_json::to_value(page)?;
    if page.approved_render().is_none() {
        value.as_object_mut().expect("page is a JSON object").remove("approval");
    }
    let file = folder.join(file_name(&page.name));
    // The file of a page that could not be read is kept in comics/damaged/,
    // out of the pages folder, so the "cannot be read" notice lets it go.
    if std::fs::read_to_string(&file).is_ok_and(|s| serde_json::from_str::<Page>(&s).is_err()) {
        Store::set_aside(&file, &dir(data, "damaged"))?;
    }
    Store::write_json(&file, &value)
}

fn page_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    format!("{:016x}", std::collections::hash_map::RandomState::new().build_hasher().finish())
}

fn valid_page_id(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

fn valid_render_id(id: &str) -> bool {
    id.len() == 10 && id.bytes().all(|b| b.is_ascii_digit())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum RenderImage {
    Png,
    Jpeg,
    Webp,
    Gif,
    Bmp,
}

impl RenderImage {
    fn of(image: &[u8]) -> Option<Self> {
        match image {
            [137, 80, 78, 71, 13, 10, 26, 10, ..] => Some(Self::Png),
            [255, 216, 255, ..] => Some(Self::Jpeg),
            [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some(Self::Webp),
            [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => Some(Self::Gif),
            [b'B', b'M', ..] => Some(Self::Bmp),
            _ => None,
        }
    }

    fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Webp => "image/webp",
            Self::Gif => "image/gif",
            Self::Bmp => "image/bmp",
        }
    }

    fn file_name(self) -> &'static str {
        match self {
            Self::Png => "image.png",
            Self::Jpeg => "image.jpg",
            Self::Webp => "image.webp",
            Self::Gif => "image.gif",
            Self::Bmp => "image.bmp",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Render {
    pub id: String,
    pub output: Output,
    pub prompt: String,
    pub seed: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    art_pass: Option<ArtPass>,
    image: RenderImage,
    /// Where heads are in the picture, as shares of its width and height,
    /// so automatic lettering keeps off faces. None: not looked for yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub faces: Option<Vec<Face>>,
}

/// A head in a picture, and whose it is when SAM 3 could tell (the cast
/// member's name), so a balloon's tail can go to its speaker.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Face {
    #[serde(flatten)]
    pub at: Rect,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub who: String,
}

impl Render {
    pub fn cast_snapshot(&self) -> Option<&[Cast]> {
        self.art_pass.as_ref()?.cast.as_deref()
    }

    pub fn character_replacements(&self) -> &[CharacterReplacement] {
        self.art_pass.as_ref().map_or(&[], |pass| pass.replacements.as_slice())
    }

    pub fn can_apply_replacement_cast(&self) -> bool {
        self.art_pass.as_ref().is_some_and(|pass| !pass.replacements.is_empty() && !pass.partial_replacement)
    }

    pub fn swap_layout<'a>(&'a self, page: &'a Page) -> &'a Layout {
        self.art_pass.as_ref().map_or(&page.layout, |pass| &pass.layout)
    }

    /// The layout and lettering choices the take was made with, if any.
    pub fn art_pass(&self) -> Option<&ArtPass> {
        self.art_pass.as_ref()
    }

    /// What a render made with Remove text keeps: its pass, now with no
    /// words in the art, so the Lettering tab letters all of them. None for a
    /// lettered take (its words are the user's) and for one with no pass.
    pub fn text_removal_pass(&self) -> Option<ArtPass> {
        if matches!(self.output, Output::LetteringEdit | Output::LetteringOverlay) {
            return None;
        }
        self.art_pass.clone().map(|pass| ArtPass { text: false, sfx: false, ..pass })
    }

    pub fn cleanup_pass(&self) -> Option<&ArtPass> {
        self.art_pass.as_ref().filter(|pass| {
            matches!(self.output, Output::Art | Output::Moss | Output::CleanArt | Output::ImageEdit) && !pass.text && !pass.sfx
        })
    }
}

/// Convert a render's saved panel boxes into pixel regions of its actual art.
pub fn edit_regions(layout: &Layout, file: &Path, selected: &[usize]) -> Result<Vec<EditRegion>, String> {
    let (width, height) = image::image_dimensions(file).map_err(|error| format!("Could not read the source image size: {error}"))?;
    let edges = |origin: f64, size: f64, unit: f64, pixels: u32| {
        let position = |axis: f64| (axis / unit * f64::from(pixels)).round().clamp(0.0, f64::from(pixels)) as u32;
        (position(origin), position(origin + size))
    };
    let regions = layout.reading_order().into_iter().filter(|index| selected.contains(index)).map(|index| {
        let rect = layout.panels[index];
        let (x, right) = edges(rect.x, rect.w, layout.width, width);
        let (y, bottom) = edges(rect.y, rect.h, layout.height, height);
        let w = right.saturating_sub(x);
        let h = bottom.saturating_sub(y);
        (w >= 32 && h >= 32).then_some(EditRegion { x, y, width: w, height: h })
            .ok_or_else(|| format!("Panel {} is too small to edit at this render size.", index + 1))
    }).collect::<Result<Vec<_>, _>>()?;
    if regions.is_empty() {
        return Err("Select at least one panel to edit.".into());
    }
    Ok(regions)
}

// A page deletion and a returning render from the same process must agree
// on whether the page still exists. A later result must not recreate it.
static RENDER_FILES: Mutex<()> = Mutex::new(());

/// Stores each image in its own folder. The metadata is published last so
/// an interrupted write never appears in the render strip.
pub fn save_render(data: &Path, page_id: &str, output: Output, prompt: &str, seed: u64, art_pass: Option<ArtPass>, bytes: &[u8]) -> io::Result<Render> {
    save_render_with_workflow(data, page_id, output, prompt, seed, art_pass, None, bytes)
}

pub fn save_render_with_workflow(data: &Path, page_id: &str, output: Output, prompt: &str, seed: u64, art_pass: Option<ArtPass>, workflow: Option<String>, bytes: &[u8]) -> io::Result<Render> {
    let _guard = RENDER_FILES.lock().map_err(|_| io::Error::other("The render store is unavailable"))?;
    let image = RenderImage::of(bytes).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "The render is not a supported image"))?;
    if !valid_page_id(page_id) || !pages(data).iter().any(|page| page.id() == page_id) {
        return Err(io::Error::new(io::ErrorKind::NotFound, "The page for this render no longer exists"));
    }
    let root = dir(data, "renders").join(page_id);
    fs::create_dir_all(&root)?;
    let last = fs::read_dir(&root)?
        .filter_map(|entry| entry.ok()?.file_name().to_str()?.parse::<u32>().ok())
        .max().unwrap_or(0);
    let mut dirs = (last..u32::MAX).map(|n| format!("{:010}", n + 1));
    let (id, folder) = loop {
        let id = dirs.next().ok_or_else(|| io::Error::other("This page has run out of render numbers"))?;
        let folder = root.join(&id);
        match fs::create_dir(&folder) {
            Ok(()) => break (id, folder),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    };
    let render = Render { id, output, prompt: prompt.into(), seed, workflow, art_pass, image, faces: None };
    fs::write(folder.join(image.file_name()), bytes)?;
    Store::write_json(&folder.join("render.json"), &serde_json::to_value(&render)?)?;
    Ok(render)
}

impl Face {
    /// This face in page units, from shares of the picture.
    pub fn on_page(&self, width: f64, height: f64) -> Face {
        let Rect { x, y, w, h } = self.at;
        Face { at: Rect { x: x * width, y: y * height, w: w * width, h: h * height }, who: self.who.clone() }
    }
}

/// The Look in a Style Lab test's prompt: a test is sent as "{subject}.
/// {look}", and the subject is only what the test shows, never the comic's
/// style. With no subject, or another one than the test was made with,
/// the prompt as it is.
pub fn test_look<'a>(prompt: &'a str, subject: &str) -> &'a str {
    let subject = subject.trim();
    if subject.is_empty() {
        return prompt.trim();
    }
    prompt.trim().strip_prefix(subject).and_then(|rest| rest.strip_prefix('.')).map_or(prompt.trim(), str::trim)
}

/// Keep where the heads are in a render, as `Render::faces`.
pub fn save_render_faces(data: &Path, page_id: &str, id: &str, faces: Vec<Face>) -> io::Result<()> {
    let _guard = RENDER_FILES.lock().map_err(|_| io::Error::other("The render store is unavailable"))?;
    let mut render = read_render(data, page_id, id).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "This render is missing"))?;
    render.faces = Some(faces);
    Store::write_json(&dir(data, "renders").join(page_id).join(id).join("render.json"), &serde_json::to_value(&render)?)
}

/// What to ask SAM 3 to find, panel by panel: each cast member the
/// panel's shot names, by words it can find them by ("man in orange
/// engineer coveralls", from the Character Builder's gender and the first
/// thing they wear, or their hair). The panel as shares of the page.
pub fn who_to_find(page: &Page, people: &[Character]) -> Vec<(Rect, String, String)> {
    let first = |text: &str| text.split(',').next().unwrap_or_default().replace(':', " ").trim().to_string();
    let words: Vec<(String, String)> = page.cast.iter().filter_map(|cast| {
        let c = people.iter().find(|c| c.id() == cast.id)?;
        let gender = c.get("gender").to_lowercase();
        let noun = if ["female", "woman", "girl"].iter().any(|w| gender.contains(w)) { "woman" }
            else if ["male", "man", "boy"].iter().any(|w| gender.contains(w)) { "man" } else { "person" };
        let worn = first(c.get("clothing"));
        let hair = first(c.get("hair"));
        let words = if !worn.is_empty() && !worn.to_lowercase().starts_with("no") { format!("{noun} in {worn}") }
            else if !hair.is_empty() && !hair.to_lowercase().starts_with("no") { format!("{noun} with {hair}") }
            else { return None };
        Some((c.get("name").to_string(), words))
    }).collect();
    let (pw, ph) = (page.layout.width.max(1.0), page.layout.height.max(1.0));
    page.layout.panels.iter().enumerate().flat_map(|(i, p)| {
        let at = Rect { x: p.x / pw, y: p.y / ph, w: p.w / pw, h: p.h / ph };
        words.iter().filter(move |(name, _)| crate::assistant::named_in(page.text(i), name))
            .map(move |(name, words)| (at, name.clone(), words.clone()))
    }).collect()
}

/// The part of a picture at `at` (shares of it), as a PNG.
pub fn crop_share(picture: &[u8], at: Rect) -> Option<Vec<u8>> {
    let image = image::load_from_memory(picture).ok()?;
    let (w, h) = (image.width() as f64, image.height() as f64);
    let (x, y) = ((at.x * w).max(0.0) as u32, (at.y * h).max(0.0) as u32);
    let part = image.crop_imm(x, y, ((at.w * w) as u32).max(1), ((at.h * h) as u32).max(1));
    let mut out = Vec::new();
    part.write_to(&mut io::Cursor::new(&mut out), image::ImageFormat::Png).ok()?;
    Some(out)
}

/// Whose each head is. Each mask is SAM 3's answer for one character in
/// one part of the picture (`at`, shares of it); a head goes to the
/// character whose mask covers the most of it, if at least a third, and in
/// one part no character gets two heads (the better covered keeps them).
pub fn whose_heads(heads: Vec<Rect>, masks: &[(String, Rect, Vec<u8>)]) -> Vec<Face> {
    let grids: Vec<(&str, Rect, image::GrayImage)> = masks.iter().filter_map(|(name, at, png)| {
        Some((name.as_str(), *at, image::load_from_memory(png).ok()?.resize_exact(160, 160, image::imageops::FilterType::Triangle).to_luma8()))
    }).collect();
    let share = |head: &Rect, at: &Rect, grid: &image::GrayImage| {
        let (cx, cy) = (head.x + head.w / 2.0, head.y + head.h / 2.0);
        if cx < at.x || cy < at.y || cx > at.x + at.w || cy > at.y + at.h { return 0.0; }
        let to = |v: f64, from: f64, size: f64| (((v - from) / size).clamp(0.0, 1.0) * 160.0) as u32;
        let (x0, x1) = (to(head.x, at.x, at.w), to(head.x + head.w, at.x, at.w).max(to(head.x, at.x, at.w) + 1).min(160));
        let (y0, y1) = (to(head.y, at.y, at.h), to(head.y + head.h, at.y, at.h).max(to(head.y, at.y, at.h) + 1).min(160));
        let (mut on, mut all) = (0u32, 0u32);
        for y in y0..y1 { for x in x0..x1 { all += 1; on += u32::from(grid.get_pixel(x, y)[0] >= 128); } }
        if all == 0 { 0.0 } else { on as f64 / all as f64 }
    };
    // (head, mask, share) for every good enough match, best first.
    let mut matches: Vec<(usize, usize, f64)> = heads.iter().enumerate().flat_map(|(h, head)| {
        grids.iter().enumerate().map(move |(m, (_, at, grid))| (h, m, share(head, at, grid)))
    }).filter(|(_, _, s)| *s >= 1.0 / 3.0).collect();
    matches.sort_by(|a, b| b.2.total_cmp(&a.2));
    let mut who = vec![String::new(); heads.len()];
    let mut used = vec![false; grids.len()];
    for (h, m, _) in matches {
        if who[h].is_empty() && !used[m] {
            who[h] = grids[m].0.to_string();
            used[m] = true;
        }
    }
    heads.into_iter().zip(who).map(|(at, who)| Face { at, who }).collect()
}

/// The boxes around the white areas of a mask picture (SAM 3's answer),
/// as shares of its size. Specks under a five-hundredth of the picture
/// are left out.
pub fn mask_boxes(png: &[u8]) -> Vec<Rect> {
    let Ok(mask) = image::load_from_memory(png) else { return Vec::new() };
    const W: u32 = 160;
    let h = (W as f64 * mask.height() as f64 / mask.width().max(1) as f64).round().max(1.0) as u32;
    let grid = mask.resize_exact(W, h, image::imageops::FilterType::Triangle).to_luma8();
    let (w, h) = (W as usize, h as usize);
    let mut seen = vec![false; w * h];
    let mut boxes = Vec::new();
    for start in 0..w * h {
        if seen[start] || grid.as_raw()[start] < 128 {
            continue;
        }
        let (mut x0, mut y0, mut x1, mut y1, mut count) = (w, h, 0, 0, 0usize);
        let mut stack = vec![start];
        seen[start] = true;
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w, i / w);
            (x0, y0, x1, y1, count) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y), count + 1);
            let near = [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)];
            for j in near.into_iter().flatten() {
                if !seen[j] && grid.as_raw()[j] >= 128 {
                    seen[j] = true;
                    stack.push(j);
                }
            }
        }
        if count * 500 >= w * h {
            boxes.push(Rect { x: x0 as f64 / w as f64, y: y0 as f64 / h as f64,
                w: (x1 + 1 - x0) as f64 / w as f64, h: (y1 + 1 - y0) as f64 / h as f64 });
        }
    }
    boxes
}

/// Delete one render of a page. Its metadata goes first, so a folder the
/// filesystem will not fully remove no longer appears in the render strip.
pub fn delete_render(data: &Path, page_id: &str, id: &str) -> io::Result<()> {
    let _guard = RENDER_FILES.lock().map_err(|_| io::Error::other("The render store is unavailable"))?;
    if !valid_page_id(page_id) || !valid_render_id(id) {
        return Err(io::Error::new(io::ErrorKind::NotFound, "This render is missing"));
    }
    let page = pages(data).into_iter().find(|page| page.id() == page_id).map_or_else(|| "a page".to_string(), |page| page.name);
    bin(data, TrashKind::Render, &format!("Render of {page}"), &[format!("comics/renders/{page_id}/{id}")])
}

/// A render's picture size in pixels, read from the file's header.
pub fn render_size(data: &Path, page_id: &str, id: &str) -> Option<(u32, u32)> {
    let (file, _) = render_image(data, page_id, id)?;
    image::image_dimensions(file).ok()
}

/// Move a Style Lab test of the comic at `data` to that comic's trash.
pub fn delete_style_test(data: &Path, page_id: &str, id: &str) -> io::Result<()> {
    let _guard = RENDER_FILES.lock().map_err(|_| io::Error::other("The render store is unavailable"))?;
    if !valid_page_id(page_id) || !valid_render_id(id) {
        return Err(io::Error::new(io::ErrorKind::NotFound, "This test is missing"));
    }
    bin(data, TrashKind::StyleTest, "Style Lab test", &[format!("style-lab/comics/renders/{page_id}/{id}")])
}

pub fn renders(data: &Path, page_id: &str) -> Vec<Render> {
    if !valid_page_id(page_id) {
        return Vec::new();
    }
    let mut all: Vec<Render> = fs::read_dir(dir(data, "renders").join(page_id))
        .into_iter().flatten().flatten()
        .filter_map(|entry| {
            let id = entry.file_name();
            let id = id.to_str().filter(|id| valid_render_id(id))?;
            read_render(data, page_id, id)
        }).collect();
    all.sort_by(|a, b| b.id.cmp(&a.id));
    all
}

fn read_render(data: &Path, page_id: &str, id: &str) -> Option<Render> {
    let folder = dir(data, "renders").join(page_id).join(id);
    let render: Render = serde_json::from_str(&fs::read_to_string(folder.join("render.json")).ok()?).ok()?;
    (render.id == id && folder.join(render.image.file_name()).is_file()).then_some(render)
}

/// Only application-owned raster assets under this library are served to the webview.
pub fn render_image(data: &Path, page_id: &str, id: &str) -> Option<(PathBuf, &'static str)> {
    if !valid_page_id(page_id) || !valid_render_id(id) {
        return None;
    }
    let root = dir(data, "renders");
    let render = read_render(data, page_id, id)?;
    let path = root.join(page_id).join(id).join(render.image.file_name()).canonicalize().ok()?;
    if !path.starts_with(root.canonicalize().ok()?) {
        return None;
    }
    Some((path, render.image.mime()))
}

/// Where panel tries are kept: `comics/renders/<page>/panels/<id>.png`.
fn panel_dir(data: &Path, page_id: &str) -> PathBuf {
    dir(data, "renders").join(page_id).join("panels")
}

/// The file of a panel try, if it is there.
pub fn panel_try_file(data: &Path, page_id: &str, id: &str) -> Option<PathBuf> {
    if !valid_page_id(page_id) || !valid_render_id(id) {
        return None;
    }
    let file = panel_dir(data, page_id).join(format!("{id}.png"));
    file.is_file().then_some(file)
}

/// Move a panel try to the comic's trash.
pub fn delete_panel_try(data: &Path, page_id: &str, id: &str, name: &str) -> io::Result<()> {
    let _guard = RENDER_FILES.lock().map_err(|_| io::Error::other("The render store is unavailable"))?;
    if panel_try_file(data, page_id, id).is_none() {
        return Err(io::Error::new(io::ErrorKind::NotFound, "This try is missing"));
    }
    bin(data, TrashKind::Render, name, &[format!("comics/renders/{page_id}/panels/{id}.png")])
}

/// A panel try's width and height in pixels.
pub fn panel_try_size(data: &Path, page_id: &str, id: &str) -> Option<(u32, u32)> {
    image::image_dimensions(panel_try_file(data, page_id, id)?).ok()
}

/// Keep a picture made for one panel, as PNG; its id, width and height.
pub fn save_panel_try(data: &Path, page_id: &str, bytes: &[u8]) -> io::Result<(String, u32, u32)> {
    let _guard = RENDER_FILES.lock().map_err(|_| io::Error::other("The render store is unavailable"))?;
    if !valid_page_id(page_id) || !pages(data).iter().any(|page| page.id() == page_id) {
        return Err(io::Error::new(io::ErrorKind::NotFound, "The page for this panel no longer exists"));
    }
    let picture = image::load_from_memory(bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    let folder = panel_dir(data, page_id);
    fs::create_dir_all(&folder)?;
    let last = fs::read_dir(&folder)?
        .filter_map(|entry| entry.ok()?.path().file_stem()?.to_str()?.parse::<u32>().ok())
        .max().unwrap_or(0);
    let id = format!("{:010}", last + 1);
    picture.save_with_format(folder.join(format!("{id}.png")), image::ImageFormat::Png).map_err(io::Error::other)?;
    Ok((id, picture.width(), picture.height()))
}

/// The page with each panel's chosen art in its frame, as PNG: on `base`
/// (a render of the page, scaled to it) or on white at the layout's size,
/// each frame with a black border. None of the panels has art: an error.
/// The panels drawn on a page picture, found by their gutters: the page
/// colour is read from the picture's border, then the page is cut again and
/// again along rows and columns that are nearly all that colour, until only
/// panels are left. Returns the picture's size and the panels in its pixels.
/// Art that runs across a gutter joins its panels into one.
pub fn find_panels(file: &Path) -> Result<(u32, u32, Vec<Rect>), String> {
    let picture = image::open(file).map_err(|e| format!("Could not read the render: {e}"))?.to_luma8();
    let (w, h) = picture.dimensions();
    if w < 16 || h < 16 {
        return Err("The render is too small to find panels in".into());
    }
    let mut border: Vec<u8> = Vec::new();
    for (x, y, p) in picture.enumerate_pixels() {
        if x < 4 || y < 4 || x >= w - 4 || y >= h - 4 {
            border.push(p.0[0]);
        }
    }
    border.sort_unstable();
    let page = i16::from(border[border.len() / 2]);
    let gutters = Gutters { w, gut: picture.pixels().map(|p| (i16::from(p.0[0]) - page).abs() < 28).collect() };
    let mut found = Vec::new();
    gutters.cut((0, 0, w, h), 0, true, (w, h), &mut found);
    Ok((w, h, found))
}

/// Which pixels of a picture are page colour, for `find_panels`.
struct Gutters {
    w: u32,
    gut: Vec<bool>,
}

impl Gutters {
    /// Share of row `y` (horizontal) or column `y` between `a` and `b` that is page colour.
    fn share(&self, across: bool, at: u32, a: u32, b: u32) -> f64 {
        let n = (a..b).filter(|&i| if across { self.gut[(at * self.w + i) as usize] } else { self.gut[(i * self.w + at) as usize] }).count();
        n as f64 / f64::from((b - a).max(1))
    }

    /// Cut the box (x0, y0, x1, y1) along its gutters, rows first when
    /// `rows`, and keep what cannot be cut as a panel.
    fn cut(&self, (x0, y0, x1, y1): (u32, u32, u32, u32), depth: u32, rows: bool, size: (u32, u32), found: &mut Vec<Rect>) {
        const BLANK: f64 = 0.97;
        // Page colour around the box is no part of it.
        let ink_rows: Vec<u32> = (y0..y1).filter(|&y| self.share(true, y, x0, x1) <= BLANK).collect();
        let ink_cols: Vec<u32> = (x0..x1).filter(|&x| self.share(false, x, y0, y1) <= BLANK).collect();
        let (Some(&top), Some(&bottom), Some(&left), Some(&right)) = (ink_rows.first(), ink_rows.last(), ink_cols.first(), ink_cols.last()) else { return };
        let (x0, y0, x1, y1) = (left, top, right + 1, bottom + 1);
        if depth < 4 {
            for along_rows in [rows, !rows] {
                let (from, to, least) = if along_rows { (y0, y1, size.1) } else { (x0, x1, size.0) };
                // 2 px at least: a small picture (a 500-wide import) has gutters that thin.
                let least = (f64::from(least) * 0.004).max(2.0) as u32;
                // The gutters across the box, as runs of blank lines at least `least` long.
                let mut cuts = vec![from];
                let mut start = None;
                for i in from..=to {
                    let blank = i < to && if along_rows { self.share(true, i, x0, x1) } else { self.share(false, i, y0, y1) } > BLANK;
                    match (blank, start) {
                        (true, None) => start = Some(i),
                        (false, Some(s)) => {
                            if i - s >= least {
                                cuts.extend([s, i]);
                            }
                            start = None;
                        }
                        _ => {}
                    }
                }
                if cuts.len() > 1 {
                    cuts.push(to);
                    for part in cuts.chunks(2) {
                        let part = if along_rows { (x0, part[0], x1, part[1]) } else { (part[0], y0, part[1], y1) };
                        self.cut(part, depth + 1, !along_rows, size, found);
                    }
                    return;
                }
            }
        }
        let (bw, bh) = (f64::from(x1 - x0), f64::from(y1 - y0));
        if bw * bh > 0.01 * f64::from(size.0) * f64::from(size.1) {
            found.push(Rect { x: f64::from(x0), y: f64::from(y0), w: bw, h: bh });
        }
    }
}

impl Layout {
    /// The frames moved onto the panels `found` in a `w` x `h` picture of
    /// the page: each frame to the found panel it overlaps most. None unless
    /// as many were found as there are frames, or the page has one frame (an
    /// imported page): then the panels found are its frames.
    pub fn fitted_to(&self, found: &[Rect], w: f64, h: f64) -> Option<Vec<Rect>> {
        let one_frame = self.panels.len() == 1 && found.len() > 1;
        if (found.len() != self.panels.len() && !one_frame) || w <= 0.0 || h <= 0.0 {
            return None;
        }
        let (sx, sy) = (self.width / w, self.height / h);
        let found: Vec<Rect> = found.iter()
            .map(|r| Rect { x: (r.x * sx).round(), y: (r.y * sy).round(), w: (r.w * sx).round(), h: (r.h * sy).round() })
            .collect();
        if one_frame {
            return Some(found);
        }
        let overlap = |a: &Rect, b: &Rect| {
            let ix = (a.right().min(b.right()) - a.x.max(b.x)).max(0.0);
            let iy = (a.bottom().min(b.bottom()) - a.y.max(b.y)).max(0.0);
            let both = ix * iy;
            both / (a.w * a.h + b.w * b.h - both).max(1.0)
        };
        // Best pairs first; a frame overlapping nothing takes what is left.
        let mut pairs: Vec<(f64, usize, usize)> = self.panels.iter().enumerate()
            .flat_map(|(i, p)| found.iter().enumerate().map(move |(j, f)| (overlap(p, f), i, j)))
            .collect();
        pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut fitted = vec![None; self.panels.len()];
        let mut taken = vec![false; found.len()];
        for (_, i, j) in pairs {
            if fitted[i].is_none() && !taken[j] {
                fitted[i] = Some(found[j]);
                taken[j] = true;
            }
        }
        fitted.into_iter().collect()
    }
}

/// What a page made from the panels is made from: each panel's art and
/// place, the frames and the blank-page choice. Equal keys, same page.
pub fn panels_key(page: &Page) -> String {
    let made_from = (&page.panel_art, &page.layout, page.panel_blank);
    let digest = Sha256::digest(serde_json::to_vec(&made_from).expect("panels are serializable"));
    digest.iter().take(12).map(|b| format!("{b:02x}")).collect()
}

/// The render last made from the panels, if nothing it was made from has
/// changed since and it is still there.
pub fn made_from_panels(data: &Path, page: &Page) -> Option<String> {
    let (render, key) = page.panels_made.as_ref()?;
    (*key == panels_key(page) && render_image(data, page.id(), render).is_some()).then(|| render.clone())
}

/// Join the panels into a new render of the page, on `base` (a render of
/// the page) unless the page wants them on a blank one. Returns the render
/// and the key to keep in `panels_made`.
pub fn make_page_from_panels(data: &Path, page: &Page, base: Option<&str>, style: &str) -> Result<(String, String), String> {
    let base_file = base.filter(|_| !page.panel_blank)
        .and_then(|id| render_image(data, page.id(), id)).map(|(f, _)| f);
    let bytes = compose_panels(data, page, base_file.as_deref())?;
    let prompt = page.prompt(Output::Art, style, &[]).unwrap_or_default();
    let render = save_render_with_workflow(data, page.id(), Output::Art, &prompt, 0, Some(page.art_pass()), Some("Panels".into()), &bytes)
        .map_err(|e| e.to_string())?;
    Ok((render.id, panels_key(page)))
}

pub fn compose_panels(data: &Path, page: &Page, base: Option<&Path>) -> Result<Vec<u8>, String> {
    use image::{imageops, Rgba, RgbaImage};
    let layout = &page.layout;
    let mut sheet = match base {
        Some(file) => image::open(file).map_err(|e| format!("The page render could not be read: {e}"))?.to_rgba8(),
        None => RgbaImage::from_pixel(layout.width.max(1.0) as u32, layout.height.max(1.0) as u32, Rgba([255, 255, 255, 255])),
    };
    let (sx, sy) = (f64::from(sheet.width()) / layout.width, f64::from(sheet.height()) / layout.height);
    let border = (3.0 * sx).round().max(1.0) as u32;
    let mut placed = 0;
    for art in &page.panel_art {
        let (Some(rect), Some((id, _, _))) = (layout.panels.get(art.panel), art.chosen.as_ref()) else { continue };
        let Some(file) = panel_try_file(data, page.id(), id) else { continue };
        let picture = image::open(&file).map_err(|e| format!("Panel art could not be read: {e}"))?.to_rgba8();
        let (fx, fy) = ((rect.x * sx).round() as i64, (rect.y * sy).round() as i64);
        let (fw, fh) = ((rect.w * sx).round().max(1.0) as u32, (rect.h * sy).round().max(1.0) as u32);
        let Some((x, y, w, h)) = art.place(f64::from(fw), f64::from(fh)) else { continue };
        let mut frame = RgbaImage::from_pixel(fw, fh, Rgba([255, 255, 255, 255]));
        let scaled = imageops::resize(&picture, w.round().max(1.0) as u32, h.round().max(1.0) as u32, imageops::FilterType::Lanczos3);
        imageops::overlay(&mut frame, &scaled, x.round() as i64, y.round() as i64);
        for (px, py, pixel) in frame.enumerate_pixels_mut() {
            if px < border || py < border || px + border >= fw || py + border >= fh {
                *pixel = Rgba([0, 0, 0, 255]);
            }
        }
        imageops::replace(&mut sheet, &frame, fx, fy);
        placed += 1;
    }
    if placed == 0 {
        return Err("No panel has art of its own yet. Generate a panel first.".into());
    }
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(sheet).write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}
