//! Plain-text comic script intake. Parsing has no filesystem side effects.

use crate::comic::{self, Layout, Lettering, Page, Rect, TailSide};
use crate::comic_styles;
use std::fmt;

pub const EXAMPLE: &str = "Issue: A signal in the dark
Page 1 — Arrival
Scene: Docking ring of a dead station, cold blue light
Layout: 1 / 2
Panel 1: A battered salvage ship approaches the station.
Caption: Nothing called us here.
Panel 2: Lan checks the comms beside Vexa.
Lan [left]: Are you hearing this?
Vexa [right]: Every word.
Panel 3: The receiver lights up.
Lan [thought]: It knows my name.
Control [radio]: Do not dock.
SFX: KZZZT";

pub const MAX_BYTES: usize = 1024 * 1024;
const MAX_PAGES: usize = 200;
const MAX_PANELS: usize = 24;

#[derive(Debug)]
pub struct Script {
    pub title: String,
    pub style: String,
    pub pages: Vec<Page>,
    /// Where each page goes when it is put into a comic that already has
    /// pages, from its `Place:` line; `End` when it has none.
    pub places: Vec<Place>,
    /// The book details a new comic starts with: genre and age rating, from
    /// the `Genre:` and `Rating:` lines.
    pub book: comic::Book,
}

/// A page's `Place:` line: where it goes in a comic that already has pages.
/// The names are as written ("Page 3", "Page 3 — The dock"); the importer
/// matches them to the comic's pages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    End,
    First,
    After(String),
    Replaces(String),
}

impl Place {
    fn read(text: &str) -> Option<Place> {
        let lower = text.trim().to_ascii_lowercase();
        let rest = |prefix: &str| text.trim()[prefix.len()..].trim().to_string();
        Some(match lower.as_str() {
            "end" | "last" | "at the end" => Place::End,
            "first" | "start" | "front" | "at the start" => Place::First,
            _ if lower.starts_with("replaces ") => Place::Replaces(rest("replaces ")),
            _ if lower.starts_with("replace ") => Place::Replaces(rest("replace ")),
            _ if lower.starts_with("after ") => Place::After(rest("after ")),
            _ => return None,
        }).filter(|place| !matches!(place, Place::After(n) | Place::Replaces(n) if n.is_empty()))
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct ScriptError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Line {} — {}", self.line, self.message)
    }
}

fn error(line: usize, message: impl Into<String>) -> ScriptError {
    ScriptError {
        line,
        message: message.into(),
    }
}

struct PanelDraft {
    line: usize,
    shot: String,
    lettering: Vec<Lettering>,
}

struct PageDraft {
    line: usize,
    name: String,
    layout: Option<(usize, Layout)>,
    panels: Vec<PanelDraft>,
    /// The page's width and height, from the script's Format line.
    size: (f64, f64),
    rtl: bool,
    chapter: String,
    place: Place,
    placed: bool,
    /// Where the page happens, from its `Scene:` line.
    scene: String,
}

impl PageDraft {
    fn finish(self) -> Result<Page, ScriptError> {
        let count = self.panels.len();
        if count == 0 {
            return Err(error(self.line, "Add at least one Panel to this page"));
        }
        if let Some((index, panel)) = self.panels.iter().enumerate().find(|(_, panel)| panel.shot.is_empty()) {
            return Err(error(panel.line, format!("Describe the shot for Panel {}", index + 1)));
        }
        let layout = match self.layout {
            Some((line, layout)) if layout.panels.len() != count => {
                return Err(error(
                    line,
                    format!(
                        "Layout has {} slots for {count} panels",
                        layout.panels.len()
                    ),
                ));
            }
            Some((_, layout)) => layout,
            None => comic::presets_for(self.size.0, self.size.1)
                .into_iter()
                .find(|preset| preset.panels.len() == count)
                .unwrap_or_else(|| {
                    // Two on a page taller than wide stack: side by side
                    // they were two slivers 490 wide and 1504 tall.
                    let rows: Vec<_> = if count == 2 && self.size.1 > self.size.0 {
                        vec![1, 1]
                    } else {
                        (0..count.div_ceil(2)).map(|index| (count - index * 2).min(2)).collect()
                    };
                    comic::tiers_on("Script layout", &rows, self.size.0, self.size.1)
                }),
        };
        let mut layout = layout;
        layout.rtl = self.rtl;
        let order = layout.reading_order();
        let mut page = Page::new(&self.name, layout);
        for (panel, draft) in order.into_iter().zip(self.panels) {
            page.set_text(panel, draft.shot);
            page.edit_lettering(panel, |rows| *rows = draft.lettering);
        }
        page.chapter = self.chapter;
        page.scene = self.scene;
        Ok(page)
    }
}

/// Accepts panel counts per row, or relative height and width weights.
fn parse_layout(text: &str, (page_width, page_height): (f64, f64)) -> Option<Layout> {
    let number = |text: &str| {
        text.trim()
            .parse::<usize>()
            .ok()
            .filter(|n| (1..=1000).contains(n))
    };
    let rows: Vec<(usize, Vec<usize>)> = if text.contains(':') {
        text.split(';')
            .map(|row| {
                let (height, widths) = row.split_once(':')?;
                Some((
                    number(height)?,
                    widths.split(',').map(number).collect::<Option<_>>()?,
                ))
            })
            .collect::<Option<_>>()?
    } else {
        text.split('/')
            .map(|row| {
                let count = number(row)?;
                (count <= MAX_PANELS).then(|| (1, vec![1; count]))
            })
            .collect::<Option<_>>()?
    };
    if rows.iter().map(|(_, widths)| widths.len()).sum::<usize>() > MAX_PANELS {
        return None;
    }
    use comic::{GUTTER, MARGIN, MIN};
    let total_height = page_height - MARGIN * 2.0 - GUTTER * (rows.len() - 1) as f64;
    let height_weights = rows.iter().map(|(height, _)| height).sum::<usize>() as f64;
    let mut panels = Vec::new();
    let mut y = MARGIN;
    for (height, widths) in rows {
        let h = total_height * height as f64 / height_weights;
        let total_width = page_width - MARGIN * 2.0 - GUTTER * (widths.len() - 1) as f64;
        let width_weights = widths.iter().sum::<usize>() as f64;
        let mut x = MARGIN;
        for width in widths {
            let w = total_width * width as f64 / width_weights;
            if w < MIN || h < MIN {
                return None;
            }
            panels.push(Rect {
                x: x.round(),
                y: y.round(),
                w: (x + w).round() - x.round(),
                h: (y + h).round() - y.round(),
            });
            x += w + GUTTER;
        }
        y += h + GUTTER;
    }
    Some(Layout {
        name: "Script layout".into(),
        width: page_width,
        height: page_height,
        panels,
        rtl: false,
    })
}

const NUMBER_WORDS: [&str; 20] = [
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
    "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
    "twenty",
];

fn heading<'a>(prefix: &str, text: &'a str) -> Option<(usize, &'a str)> {
    let (word, rest) = text.split_once(char::is_whitespace)?;
    if !word.eq_ignore_ascii_case(prefix) {
        return None;
    }
    let rest = rest.trim_start();
    // "Page 2" or "PAGE TWO": digits, or a number word up to twenty.
    let digits = rest.starts_with(|c: char| c.is_ascii_digit());
    let tail = rest.trim_start_matches(|c: char| if digits { c.is_ascii_digit() } else { c.is_ascii_alphabetic() });
    if !tail.is_empty() && !tail.starts_with(|c: char| c.is_whitespace() || ":—–-.".contains(c))
    {
        return None;
    }
    let number = &rest[..rest.len() - tail.len()];
    let number = if digits {
        number.parse().ok()?
    } else {
        NUMBER_WORDS.iter().position(|word| word.eq_ignore_ascii_case(number))? + 1
    };
    let title = tail
        .trim_start()
        .trim_start_matches([':', '—', '–', '-', '.'])
        .trim();
    Some((number, title))
}

fn lettering(label: &str, text: &str, built_ins: &[comic_styles::Preset]) -> Option<Lettering> {
    let speaker = label.split('[').next()?.trim();
    let reserved = match speaker.to_ascii_lowercase().as_str() {
        "caption" | "narration" => Some("Caption"),
        "thought" => Some("Thought"),
        "radio" => Some("Radio"),
        "sfx" => Some("SFX"),
        "title" => Some("Title"),
        "subtitle" => Some("Subtitle"),
        "credits" => Some("Credits"),
        _ => None,
    };
    let mut style = reserved.unwrap_or("Speech");
    let mut tail = TailSide::Auto;
    let mut tags = label[speaker.len()..].trim();
    while !tags.is_empty() {
        let (tag, rest) = tags.strip_prefix('[')?.split_once(']')?;
        match tag.trim().to_ascii_lowercase().as_str() {
            "radio" => style = "Radio",
            "thought" => style = "Thought",
            "caption" | "narration" => style = "Caption",
            "left" => tail = TailSide::Left,
            "right" => tail = TailSide::Right,
            "center" => tail = TailSide::Center,
            // A delivery note such as [laughter] or [whispering], which
            // models write: the words still go in, as plain speech.
            _ => {}
        }
        tags = rest.trim();
    }
    let preset = built_ins.iter().find(|preset| preset.name == style)?;
    Some(Lettering {
        text: text.into(),
        speaker: if reserved.is_none() {
            speaker.into()
        } else {
            String::new()
        },
        kind: preset.kind,
        style: preset.style.clone(),
        tail: if preset.kind.has_tail() {
            tail
        } else {
            TailSide::Auto
        },
        ..Lettering::default()
    })
}

pub fn parse(input: &str) -> Result<Script, ScriptError> {
    if input.len() > MAX_BYTES {
        return Err(error(1, "The script exceeds 1 MiB"));
    }
    let mut script = Script {
        title: String::new(),
        style: String::new(),
        pages: Vec::new(),
        places: Vec::new(),
        book: comic::Book::default(),
    };
    let built_ins = comic_styles::built_ins();
    let mut draft: Option<PageDraft> = None;
    let mut size: Option<(f64, f64)> = None;
    let mut rtl: Option<bool> = None;
    // A Chapter line waits for the Page line after it.
    let mut chapter: Option<(usize, String)> = None;
    let mut last_letter = false;
    let mut first_page = None::<usize>;
    for (index, raw) in input.trim_start_matches('\u{feff}').lines().enumerate() {
        let line = index + 1;
        let text = raw.trim().trim_start_matches('#').trim_start();
        if text.is_empty() {
            continue;
        }
        if let Some((number, title)) = heading("page", text) {
            if let Some(page) = draft.take() {
                script.places.push(page.place.clone());
                script.pages.push(page.finish()?);
            }
            // The first page may have any number (pages written to go
            // into a comic: "Page 3" after its Page 2); the rest follow on.
            let first = *first_page.get_or_insert(number);
            let expected = first + script.pages.len();
            if number != expected || script.pages.len() >= MAX_PAGES {
                return Err(error(
                    line,
                    format!(
                        "Expected Page {expected} (maximum {MAX_PAGES} pages)"
                    ),
                ));
            }
            if title.chars().count() > 100 || title.chars().any(char::is_control) {
                return Err(error(
                    line,
                    "Keep the page title at 100 characters or fewer",
                ));
            }
            let name = if title.is_empty() {
                format!("Page {number}")
            } else {
                format!("Page {number} — {title}")
            };
            draft = Some(PageDraft {
                line,
                name,
                layout: None,
                panels: Vec::new(),
                size: size.unwrap_or((comic::WIDTH, comic::HEIGHT)),
                rtl: rtl.unwrap_or(false),
                chapter: chapter.take().map(|(_, title)| title).unwrap_or_default(),
                place: Place::End,
                placed: false,
                scene: String::new(),
            });
            last_letter = false;
            continue;
        }
        if let Some((number, shot)) = heading("panel", text) {
            let page = draft
                .as_mut()
                .ok_or_else(|| error(line, "Start a Page before adding panels"))?;
            if number != page.panels.len() + 1 || number > MAX_PANELS {
                return Err(error(
                    line,
                    format!(
                        "Expected Panel {} (maximum {MAX_PANELS} panels)",
                        page.panels.len() + 1
                    ),
                ));
            }
            page.panels.push(PanelDraft {
                line,
                shot: shot.into(),
                lettering: Vec::new(),
            });
            last_letter = false;
            continue;
        }
        if let Some(continuation) = text.strip_prefix('|') {
            let panel = draft
                .as_mut()
                .and_then(|page| page.panels.last_mut())
                .ok_or_else(|| {
                    error(
                        line,
                        "Put a continuation directly below a shot or lettering line",
                    )
                })?;
            let target = if last_letter {
                &mut panel
                    .lettering
                    .last_mut()
                    .expect("a lettering line precedes this")
                    .text
            } else {
                &mut panel.shot
            };
            target.push('\n');
            target.push_str(continuation.trim_start());
            continue;
        }
        // A panel heading on its own line takes the next line as its shot,
        // colon or not, unless that line is plainly lettering. After that,
        // a line with no label carries on the shot or lettering above it.
        let labelled = text.split_once(':').map(|(label, _)| label.trim().to_ascii_lowercase());
        let reserved = matches!(labelled.as_deref(), Some("caption" | "narration" | "thought" | "radio" | "sfx" | "title" | "subtitle" | "credits" | "place" | "scene"));
        if let Some(panel) = draft.as_mut().and_then(|page| page.panels.last_mut()) {
            if panel.shot.is_empty() && panel.lettering.is_empty() && !reserved {
                panel.shot = text.into();
                continue;
            }
            if labelled.is_none() {
                let target = match panel.lettering.last_mut() {
                    Some(row) if last_letter => &mut row.text,
                    _ => &mut panel.shot,
                };
                target.push(' ');
                target.push_str(text);
                continue;
            }
        }
        let (label, content) = text.split_once(':').ok_or_else(|| {
            error(
                line,
                "Use a Page heading, Panel number, or a label followed by a colon",
            )
        })?;
        let (label, content) = (label.trim(), content.trim());
        if label.is_empty() || content.is_empty() {
            return Err(error(line, "Enter both a label and its text"));
        }
        match label.to_ascii_lowercase().as_str() {
            "issue" | "style" => {
                if draft.is_some() {
                    return Err(error(line, "Put Issue and Style before Page 1"));
                }
                let target = if label.eq_ignore_ascii_case("issue") {
                    &mut script.title
                } else {
                    &mut script.style
                };
                if !target.is_empty()
                    || (label.eq_ignore_ascii_case("issue") && content.chars().count() > 120)
                {
                    return Err(error(
                        line,
                        "Use one Issue title of up to 120 characters and one optional Style line",
                    ));
                }
                *target = content.into();
            }
            "genre" => {
                if draft.is_some() || !script.book.genre.is_empty() {
                    return Err(error(line, "Put one Genre before Page 1"));
                }
                script.book.genre = content.chars().take(100).collect();
            }
            // A rating a comic reader knows; "18+", "adult" and the like
            // read as the nearest one.
            "rating" => {
                if draft.is_some() || !script.book.age_rating.is_empty() {
                    return Err(error(line, "Put one Rating before Page 1"));
                }
                script.book.age_rating = rating_named(content).ok_or_else(|| error(line, format!("Use Rating: {}", comic::AGE_RATINGS.join(", "))))?.into();
            }
            "format" => {
                if draft.is_some() || size.is_some() {
                    return Err(error(line, "Put one Format before Page 1"));
                }
                size = Some(comic::format_named(content).ok_or_else(|| error(line, "Use Format: page, strip, tall scroll, square, or landscape"))?);
            }
            "chapter" => {
                if chapter.is_some() {
                    return Err(error(line, "Put a Page between two Chapter lines"));
                }
                if content.is_empty() || content.chars().count() > 100 {
                    return Err(error(line, "Give the Chapter a title of 100 characters or fewer"));
                }
                chapter = Some((line, content.to_string()));
                last_letter = false;
            }
            "reading" => {
                if draft.is_some() || rtl.is_some() {
                    return Err(error(line, "Put one Reading before Page 1"));
                }
                let words = content.to_ascii_lowercase().replace('-', " ");
                rtl = Some(match words.trim() {
                    "right to left" | "rtl" | "manga" => true,
                    "left to right" | "ltr" => false,
                    _ => return Err(error(line, "Use Reading: right to left, or Reading: left to right")),
                });
            }
            // Where the page goes in a comic that has pages.
            "place" => {
                let page = draft.as_mut().ok_or_else(|| error(line, "Put Place under a Page line"))?;
                // Under a panel it would read as a balloon and the page
                // would quietly go to the end.
                if !page.panels.is_empty() || page.placed {
                    return Err(error(line, "Put one Place line before the page's first Panel"));
                }
                page.place = Place::read(content).ok_or_else(|| error(line, "Use Place: first, Place: after Page 2, Place: replaces Page 3, or Place: end"))?;
                page.placed = true;
            }
            // Where the page happens: the page's Scene, sent with every
            // panel so the place stays the same from panel to panel.
            "scene" => {
                let page = draft.as_mut().ok_or_else(|| error(line, "Put Scene under a Page line"))?;
                if !page.panels.is_empty() || !page.scene.is_empty() {
                    return Err(error(line, "Put one Scene line before the page's first Panel"));
                }
                page.scene = content.chars().take(400).collect();
            }
            "layout" => {
                let page = draft
                    .as_mut()
                    .ok_or_else(|| error(line, "Start a Page before defining its Layout"))?;
                if !page.panels.is_empty() || page.layout.is_some() {
                    return Err(error(line, "Put one Layout before the page’s first Panel"));
                }
                let layout = parse_layout(content, page.size).ok_or_else(|| error(line, "Use row counts such as 1 / 2 / 1, with panels large enough to fit the page"))?;
                page.layout = Some((line, layout));
            }
            _ => {
                let panel = draft
                    .as_mut()
                    .and_then(|page| page.panels.last_mut())
                    .ok_or_else(|| error(line, "Start a Panel before adding lettering"))?;
                // A sound effect is a sound word drawn on the page (KRAKK).
                // A sentence describing a sound ("an unholy chorus of dead
                // voices") is for the artist: it joins the shot.
                if label.eq_ignore_ascii_case("sfx") && content.split_whitespace().count() > 4 {
                    panel.shot.push_str(&format!(" Sound: {}.", content.trim_end_matches('.')));
                    last_letter = false;
                    continue;
                }
                panel.lettering.push(lettering(label, content, &built_ins).ok_or_else(|| error(line, "Use a speaker or Caption, Thought, Title, Subtitle, Credits, Radio, or SFX, with any [tag] closed by ]."))?);
                last_letter = true;
            }
        }
    }
    if script.title.is_empty() || draft.is_none() {
        return Err(error(
            1,
            "Start with an Issue title and at least one Page with panels",
        ));
    }
    if let Some((line, _)) = chapter {
        return Err(error(line, "Put the Chapter line just before the Page it starts on"));
    }
    let last = draft.expect("a page exists");
    script.places.push(last.place.clone());
    script.pages.push(last.finish()?);
    Ok(script)
}

/// The age rating `text` names: one of `comic::AGE_RATINGS`, matched
/// without case, or a common way of saying one ("18+", "adult", "mature").
fn rating_named(text: &str) -> Option<&'static str> {
    let words = text.trim().to_lowercase();
    if let Some(known) = comic::AGE_RATINGS.iter().find(|r| r.to_lowercase() == words) {
        return Some(known);
    }
    let has = |w: &str| words.contains(w);
    Some(if has("18") || has("adult") || has("explicit") || has("nsfw") || words == "r" {
        "Adults Only 18+"
    } else if has("17") || has("mature") || has("16") {
        "Mature 17+"
    } else if has("teen") || has("13") {
        "Teen"
    } else if has("10") {
        "Everyone 10+"
    } else if has("everyone") || has("all ages") {
        "Everyone"
    } else {
        return None;
    })
}

/// What stands in for a panel that has no shot yet in `write_page`.
const NO_SHOT: &str = "(no shot written yet)";

/// One page as a script the importer reads back: its panels in reading
/// order with their shots and lettering. The layout is left out; a revision
/// changes words, not the page's shape.
pub fn write_page(title: &str, style: &str, page: &Page) -> String {
    let line = |text: &str| text.trim().lines().map(str::trim).collect::<Vec<_>>().join("\n| ");
    let one = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let built_ins = comic_styles::built_ins();
    let mut out = format!("Issue: {}\n", if title.trim().is_empty() { "Untitled".into() } else { one(title) });
    if !style.trim().is_empty() {
        out.push_str(&format!("Style: {}\n", one(style)));
    }
    if page.layout.rtl {
        out.push_str("Reading: right to left\n");
    }
    if !page.chapter.trim().is_empty() {
        out.push_str(&format!("Chapter: {}\n", one(page.chapter.trim())));
    }
    out.push_str("Page 1\n");
    if !page.scene.trim().is_empty() {
        out.push_str(&format!("Scene: {}\n", one(&page.scene)));
    }
    for (number, panel) in page.layout.reading_order().into_iter().enumerate() {
        let shot = page.text(panel).trim();
        out.push_str(&format!("Panel {}: {}\n", number + 1, if shot.is_empty() { NO_SHOT.into() } else { line(shot) }));
        for item in page.lettering(panel) {
            if item.text.trim().is_empty() {
                continue;
            }
            // The built-in the item was made from names its line; a restyled
            // item falls back on its kind.
            let named = built_ins.iter().find(|preset| preset.kind == item.kind && preset.style == item.style).map(|preset| preset.name.as_str());
            let speaker = item.speaker.replace([':', '[', ']'], " ");
            let speaker = one(&speaker);
            let mut label = match (named, item.kind) {
                (Some("Title"), _) => "Title".to_string(),
                (Some("Radio"), _) if speaker.is_empty() => "Radio".into(),
                (Some("Radio"), _) => format!("{speaker} [radio]"),
                (_, comic::LetteringKind::Sfx) => "SFX".into(),
                (_, comic::LetteringKind::Caption) if speaker.is_empty() => "Caption".into(),
                (_, comic::LetteringKind::Caption) => format!("{speaker} [caption]"),
                (_, comic::LetteringKind::Thought) if speaker.is_empty() => "Thought".into(),
                (_, comic::LetteringKind::Thought) => format!("{speaker} [thought]"),
                _ if speaker.is_empty() => "Voice".into(),
                _ => speaker,
            };
            if item.kind.has_tail() {
                label.push_str(match item.tail {
                    TailSide::Left => " [left]",
                    TailSide::Right => " [right]",
                    TailSide::Center => " [center]",
                    TailSide::Auto => "",
                });
            }
            out.push_str(&format!("{label}: {}\n", line(&item.text)));
        }
    }
    out
}

/// Put a revised page's words on `page`: each panel's shot and lettering,
/// panel for panel in reading order. The layout, the cast and everything
/// else stay. A lettering item keeps its place and look when the revision
/// has one of the same kind in the same row; others come in unplaced.
/// Refused when the panel counts differ.
pub fn revise(page: &mut Page, revised: &Page) -> Result<(), String> {
    let (old, new) = (page.layout.reading_order(), revised.layout.reading_order());
    if old.len() != new.len() {
        return Err(format!(
            "The revision has {} panel{} and the page has {}. Change the panels on the page first, or ask for the same number.",
            new.len(),
            if new.len() == 1 { "" } else { "s" },
            old.len()
        ));
    }
    if !revised.scene.trim().is_empty() {
        page.scene = revised.scene.trim().to_string();
    }
    for (to, from) in old.into_iter().zip(new) {
        let shot = revised.text(from).trim();
        page.set_text(to, if shot == NO_SHOT { String::new() } else { shot.to_string() });
        let rows: Vec<Lettering> = revised.lettering(from).to_vec();
        page.edit_lettering(to, |kept| {
            let before = std::mem::take(kept);
            *kept = rows
                .into_iter()
                .enumerate()
                .map(|(row, fresh)| match before.get(row) {
                    Some(was) if was.kind == fresh.kind => Lettering {
                        text: fresh.text,
                        speaker: fresh.speaker,
                        tail: if fresh.tail == TailSide::Auto { was.tail } else { fresh.tail },
                        ..was.clone()
                    },
                    _ => fresh,
                })
                .collect();
        });
    }
    Ok(())
}
