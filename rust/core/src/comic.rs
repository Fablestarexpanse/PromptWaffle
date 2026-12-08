//! Comic pages: a page is a sheet with panels on it. This is the geometry
//! (presets, split, snap, reading order) and where layouts and the working
//! page are kept: `comics/layouts/<name>.json` and `comics/pages/<name>.json`
//! in the data folder. Coordinates are page pixels from the top-left, the
//! same ones a Moss layout's boxes use.

use crate::store::Store;
use serde::{Deserialize, Serialize};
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

/// The page being worked on. Its text fields come with the later steps;
/// `default` on each keeps today's files readable then.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Page {
    pub name: String,
    pub layout: Layout,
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
        rows.concat()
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

/// The page last worked on: the first page file, or a new "Page 1" on the
/// first preset when there is none (nothing is written until it changes).
pub fn load_page(data: &Path) -> Page {
    read_all(&dir(data, "pages"))
        .into_iter()
        .next()
        .unwrap_or_else(|| Page { name: "Page 1".into(), layout: presets().remove(0) })
}

pub fn save_page(data: &Path, page: &Page) -> std::io::Result<()> {
    let folder = dir(data, "pages");
    std::fs::create_dir_all(&folder)?;
    Store::write_json(&folder.join(file_name(&page.name)), &serde_json::to_value(page)?)
}
