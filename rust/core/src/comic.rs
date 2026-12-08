//! Comic pages: a page is a sheet with panels on it. This is the geometry
//! (presets, split, snap, reading order) and where layouts and the working
//! page are kept: `comics/layouts/<name>.json` and `comics/pages/<name>.json`
//! in the data folder. Coordinates are page pixels from the top-left, the
//! same ones a Moss layout's boxes use.

use crate::characters::Character;
use crate::store::Store;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::{Path, PathBuf};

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
}

/// A page: its panels and what each one shows. `texts` runs beside
/// `layout.panels`, index for index; a missing entry is an empty panel.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Page {
    pub name: String,
    pub layout: Layout,
    #[serde(default)]
    pub texts: Vec<String>,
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
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Lettering {
    pub kind: LetteringKind,
    pub text: String,
    #[serde(default)]
    pub placement: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LetteringKind {
    #[default]
    Balloon,
    Caption,
    Sfx,
}

impl LetteringKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Balloon => "Speech balloon",
            Self::Caption => "Caption",
            Self::Sfx => "SFX",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Output {
    #[default]
    Full,
    Art,
    LetteringEdit,
    Moss,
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

/// How a character looks, for a page prompt: the Character Builder's
/// fields that can be drawn. Its style, personality and tags are left out
/// (the comic has one style; the rest is not visible).
pub fn look(c: &Character) -> String {
    let parts: Vec<&str> = ["gender", "age", "hair", "eyes", "clothing", "genitals"]
        .iter()
        .map(|k| c.get(k).trim())
        .filter(|v| !v.is_empty())
        .collect();
    parts.join(", ")
}

/// What every page of the comic shares, kept in `comics/comic.json`.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Comic {
    /// The look of the comic, written once: medium, line, colour, gutters.
    #[serde(default)]
    pub style: String,
    /// The page that was open last.
    #[serde(default)]
    pub page: String,
}

impl Page {
    pub fn new(name: &str, layout: Layout) -> Page {
        Page {
            name: name.into(),
            layout,
            texts: Vec::new(),
            cast: Vec::new(),
            relation: String::new(),
            lettering: Vec::new(),
            art_text: false,
            art_sfx: false,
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

    /// `Layout::split`; the first half keeps the shot text and lettering.
    pub fn split(&mut self, i: usize, across: bool) -> bool {
        self.texts.resize(self.layout.panels.len(), String::new());
        let done = self.layout.split(i, across);
        if done {
            self.texts.insert(i + 1, String::new());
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
            if i < self.lettering.len() {
                self.lettering.remove(i);
            }
        }
    }

    /// Shot text and lettering follow reading order into the new layout.
    /// When it has fewer panels, its last panel receives the extra content.
    pub fn set_layout(&mut self, layout: Layout) {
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
        self.layout = layout;
        self.texts = texts;
        self.lettering = lettering;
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
        self.cast
            .iter()
            .filter_map(|cast| {
                let c = people.iter().find(|c| c.id() == cast.id)?;
                let said: Vec<String> = [look(c), cast.note.trim().to_string()].into_iter().filter(|p| !p.is_empty()).collect();
                Some(format!("{}: {}", c.get("name"), said.join(". ")).trim_end_matches(": ").to_string())
            })
            .collect()
    }

    /// The whole page as one prompt, with blank lines between: the comic's
    /// style, the characters, how they compare, the panels in a sentence,
    /// then each panel that has text as "Panel 2, middle-left: …".
    pub fn full_prompt(&self, style: &str, people: &[Character]) -> String {
        self.prose_prompt(Output::Full, style, people)
    }

    pub fn prompt(&self, output: Output, style: &str, people: &[Character]) -> Result<String, String> {
        if output == Output::Moss {
            self.moss_prompt(style, people)
        } else {
            Ok(self.prose_prompt(output, style, people))
        }
    }

    fn in_art(&self, kind: LetteringKind) -> bool {
        if kind == LetteringKind::Sfx { self.art_sfx } else { self.art_text }
    }

    fn art_instructions(&self) -> impl Iterator<Item = &'static str> {
        [
            (!self.art_text).then_some("Draw no speech balloons, captions, or dialogue text. Keep speaking characters' mouths closed."),
            (!self.art_sfx).then_some("Draw no lettered sound effects."),
        ].into_iter().flatten()
    }

    fn prose_prompt(&self, output: Output, style: &str, people: &[Character]) -> String {
        let places = self.layout.places();
        let mut parts = Vec::new();
        if output != Output::LetteringEdit {
            if !style.trim().is_empty() {
                parts.push(style.trim().to_string());
            }
            parts.extend(self.cast_lines(people));
            if !self.relation.trim().is_empty() {
                parts.push(self.relation.trim().to_string());
            }
            if !self.layout.panels.is_empty() {
                parts.push(self.layout.sentence());
            }
            if output == Output::Art {
                parts.extend(self.art_instructions().map(str::to_string));
            }
        }
        for (n, &i) in self.layout.reading_order().iter().enumerate() {
            let heading = format!("Panel {}, {}:", n + 1, places[i]);
            let shot = self.text(i).trim();
            let mut panel = if output != Output::LetteringEdit && !shot.is_empty() {
                vec![format!("{heading} {shot}")]
            } else {
                vec![heading]
            };
            for row in self.lettering(i).iter().filter(|row| !row.text.trim().is_empty()) {
                let in_art = self.in_art(row.kind);
                let placement = match row.placement.trim() {
                    "" if row.kind == LetteringKind::Balloon => "top third",
                    placement => placement,
                };
                if output == Output::Art && !in_art && row.kind == LetteringKind::Balloon {
                    let space = format!("Leave room for a speech balloon ({placement}).");
                    if !panel.contains(&space) {
                        panel.push(space);
                    }
                }
                if output == Output::Full || (output == Output::Art && in_art) || (output == Output::LetteringEdit && !in_art) {
                    let label = row.kind.label();
                    let label = if placement.is_empty() { label.to_string() } else { format!("{label} ({placement})") };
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

        let mut summary = vec![style.trim().to_string(), self.layout.sentence(), "Draw a comic page with clear panel borders and gutters.".into()];
        summary.extend(self.cast_lines(people));
        summary.push(self.relation.trim().into());
        summary.extend(self.art_instructions().map(str::to_string));
        if self.art_text || self.art_sfx {
            summary.push("Render the supplied lettering exactly as written, preserving its line breaks. Add no other lettering.".into());
        }
        summary.retain(|part| !part.is_empty());

        let places = self.layout.places();
        let mut items = Vec::new();
        for (n, i) in self.layout.reading_order().into_iter().enumerate() {
            let panel = panels[i];
            let bbox = moss_box(panel, width, height)
                .ok_or_else(|| format!("Panel {} needs a positive area inside the page.", n + 1))?;
            let mut caption = format!("Panel {}, {}.", n + 1, places[i]);
            let shot = self.text(i).trim();
            if !shot.is_empty() {
                caption.push(' ');
                caption.push_str(shot);
            }
            let rows: Vec<_> = self.lettering(i).iter().filter(|row| !row.text.trim().is_empty()).collect();
            if !self.art_text && rows.iter().any(|row| row.kind == LetteringKind::Balloon) {
                caption.push_str(" Leave room for speech balloons in the top third.");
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
            "summary": {"caption": summary.join("\n\n"), "canvas": "multi_panel"},
            "items": items,
            "bbox_coord_space": "abs_centralized",
            "bbox_format": "yxyx",
        }).to_string())
    }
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
    let n = rows.len().max(1) as f64;
    let h = (HEIGHT - 2.0 * MARGIN - GUTTER * (n - 1.0)) / n;
    let mut panels = Vec::new();
    for (r, &count) in rows.iter().enumerate() {
        let c = count.max(1) as f64;
        let w = (WIDTH - 2.0 * MARGIN - GUTTER * (c - 1.0)) / c;
        for i in 0..count.max(1) {
            panels.push(Rect {
                x: (MARGIN + i as f64 * (w + GUTTER)).round(),
                y: (MARGIN + r as f64 * (h + GUTTER)).round(),
                w: w.round(),
                h: h.round(),
            });
        }
    }
    Layout { name: name.into(), width: WIDTH, height: HEIGHT, panels }
}

/// The layouts every library starts with. They are not files: a saved
/// layout of the same name is listed in its place.
pub fn presets() -> Vec<Layout> {
    vec![
        tiers("5 panels, top wide", &[1, 2, 2]),
        tiers("4 panels, grid", &[2, 2]),
        tiers("3 panels, tiers", &[1, 1, 1]),
        tiers("6 panels, grid", &[2, 2, 2]),
        tiers("5 panels, bottom wide", &[2, 2, 1]),
        tiers("Splash", &[1]),
    ]
}

impl Layout {
    /// The panels' indexes as a reader meets them: tier by tier from the
    /// top, left to right inside a tier. A panel is in the tier of the first
    /// panel whose top half its own top falls in.
    pub fn reading_order(&self) -> Vec<usize> {
        self.rows().concat()
    }

    /// The panels' indexes tier by tier (see `reading_order`).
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

/// The presets, then the saved layouts by file name; a saved layout takes
/// the place of a preset with its name.
pub fn layouts(data: &Path) -> Vec<Layout> {
    let saved: Vec<Layout> = read_all(&dir(data, "layouts"));
    let mut all: Vec<Layout> = presets().into_iter().filter(|p| saved.iter().all(|s| s.name != p.name)).collect();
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

pub fn delete_layout(data: &Path, name: &str) -> std::io::Result<()> {
    std::fs::remove_file(dir(data, "layouts").join(file_name(name)))
}

pub fn load_comic(data: &Path) -> Comic {
    std::fs::read_to_string(data.join("comics/comic.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn save_comic(data: &Path, comic: &Comic) -> std::io::Result<()> {
    std::fs::create_dir_all(data.join("comics"))?;
    Store::write_json(&data.join("comics/comic.json"), &serde_json::to_value(comic)?)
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

/// Every page, "Page 2" before "Page 10".
pub fn pages(data: &Path) -> Vec<Page> {
    let mut all: Vec<Page> = read_all(&dir(data, "pages"));
    all.sort_by_key(|p| natural(&p.name));
    all
}

/// The page to open: the one named in `comic.json`, else the first, else a
/// new "Page 1" on the first preset (nothing is written until it changes).
pub fn load_page(data: &Path) -> Page {
    let mut all = pages(data);
    let last = load_comic(data).page;
    let at = all.iter().position(|p| p.name == last).unwrap_or(0);
    if all.is_empty() {
        Page::new("Page 1", presets().remove(0))
    } else {
        all.swap_remove(at)
    }
}

/// A new page: "Page N" with the first N no page's name starts with. It
/// takes `from`'s layout, characters with their notes, and relation line
/// (the next page mostly has the same people); its panels are empty. It is
/// written at once.
pub fn new_page(data: &Path, from: &Page) -> std::io::Result<Page> {
    let taken: Vec<String> = pages(data).into_iter().map(|p| p.name.to_lowercase()).collect();
    // "Page 2: the kitchen" has taken 2 as well.
    let has = |n: usize| {
        let start = format!("page {n}");
        taken.iter().any(|t| t.strip_prefix(&start).is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_digit())))
    };
    let n = (1..).find(|&n| !has(n)).unwrap_or(1);
    let mut page = Page::new(&format!("Page {n}"), from.layout.clone());
    page.cast = from.cast.clone();
    page.relation = from.relation.clone();
    page.art_text = from.art_text;
    page.art_sfx = from.art_sfx;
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
    page.name = name.to_string();
    save_page(data, page)?;
    if !old.eq_ignore_ascii_case(&new) {
        let _ = std::fs::remove_file(folder.join(old));
    }
    Ok(())
}

pub fn delete_page(data: &Path, name: &str) -> std::io::Result<()> {
    std::fs::remove_file(dir(data, "pages").join(file_name(name)))
}

pub fn save_page(data: &Path, page: &Page) -> std::io::Result<()> {
    let folder = dir(data, "pages");
    std::fs::create_dir_all(&folder)?;
    Store::write_json(&folder.join(file_name(&page.name)), &serde_json::to_value(page)?)
}
