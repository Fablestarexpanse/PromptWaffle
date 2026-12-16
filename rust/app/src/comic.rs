//! The Comic view: pages of panels. The panels are laid out by hand (move,
//! resize, snap, split; layouts saved by name), each has its own text, and
//! the comic's style is written once for every page. The page's prompt is
//! put together from those. The geometry, the prompt and the files are in
//! pw_core::comic.

#![allow(non_snake_case)]

use crate::icons::Icon;
use crate::ui::{Modal, Pending, Ui};
use dioxus::prelude::*;
use pw_core::{comic_book, comic_projects, comic_styles};
use pw_core::comic::{self, Lettering, LetteringKind, Output, Page, Rect, TailSide};
use pw_core::comfy::SeedMode;

/// An Import images run is reading pictures; a second one waits.
static IMPORTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// How near, in screen px, an edge is pulled onto a line.
const NEAR: f64 = 7.0;

/// The heading of a folded section of the Page tab: its name, and what it
/// holds now, so the value can be read without opening it. Pressing it
/// opens or closes section `at` of `folds`.
fn fold(mut folds: Signal<[bool; 4]>, at: usize, id: &'static str, title: &'static str, value: String) -> Element {
    let open = folds()[at];
    let icon = if open { "chevron-down" } else { "chevron-right" };
    rsx! {
        button { id, class: "comic-fold", aria_expanded: "{open}", onclick: move |_| folds.write()[at] = !open,
            Icon { name: icon }
            b { "{title}" }
            span { "{value}" }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Inspector {
    Panel,
    Page,
}

async fn export_comic(mut ui: Ui, data: std::path::PathBuf, title: String, approved: bool) {
    let out = if let Some(answer) = std::env::var_os("PW_TEST_DIALOG_FILE") {
        std::fs::read_to_string(answer).ok().filter(|s| !s.trim().is_empty())
            .map(|s| std::path::PathBuf::from(s.trim()))
    } else {
        let safe: String = title.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '-' } else { c }).collect();
        let suffix = if approved { "" } else { " - Draft" };
        rfd::AsyncFileDialog::new().set_title(if approved { "Export approved comic" } else { "Export draft comic" })
            .set_file_name(format!("{safe}{suffix}.cbz")).add_filter("Comic book archive", &["cbz"])
            .save_file().await.map(|file| file.path().to_owned())
    };
    let Some(out) = out else { return };
    // The same writer as Final proof's Export book, so one comic gives one book.
    let export = if approved { comic_book::export_approved } else { comic_book::export };
    match tokio::task::spawn_blocking(move || export(&data, &title, &out, comic_book::Format::Cbz)).await {
        Ok(Ok(count)) => ui.toast("success", format!("Exported {count} pages")),
        Ok(Err(error)) => ui.toast("error", format!("Could not export comic: {}", plain(&error))),
        Err(error) => ui.toast("error", format!("Could not export comic: {error}")),
    }
}

/// An error in words a user can act on: Windows' "os error 32" means
/// another program has the file open.
fn plain(error: &std::io::Error) -> String {
    match error.raw_os_error() {
        Some(32 | 33) => "another program has one of its files open. Close it and try again.".into(),
        _ if error.kind() == std::io::ErrorKind::PermissionDenied => "Windows refused access to one of its files. Close any program using it and try again.".into(),
        _ => error.to_string(),
    }
}

pub(crate) fn render_url(project: &str, page: &str, render: &str) -> String {
    if project == comic_projects::DEFAULT {
        format!("/comic-render/{page}/{render}")
    } else {
        format!("/comic-render/{project}/{page}/{render}")
    }
}

/// Serve raster files from the library without embedding every thumbnail's
/// full-sized image as base64 in the virtual DOM.
fn use_render_assets(ui: Ui) {
    use dioxus::desktop::wry::http::Response;
    dioxus::desktop::use_asset_handler("comic-render", move |request, responder| {
        let path = request.uri().path().to_string();
        let data = ui.data.peek().clone();
        std::thread::spawn(move || {
            let parts: Vec<_> = path.split('/').collect();
            let asset = match parts.as_slice() {
                // Before the page pattern, which has as many parts.
                ["", "comic-render", "style-library", id] => pw_core::style_library::cover(&data, id).map(|file| (file, "image/png")),
                ["", "comic-render", page, id] => comic::render_image(&data, page, id),
                ["", "comic-render", "panel", project, page, id] => comic_projects::data_for(&data, project)
                    .and_then(|scope| comic::panel_try_file(&scope, page, id)).map(|file| (file, "image/png")),
                ["", "comic-render", "style-lab", project, page, id] => comic_projects::data_for(&data, project)
                    .and_then(|scope| comic::render_image(&scope.join("style-lab"), page, id)),
                ["", "comic-render", project, page, id] => comic_projects::data_for(&data, project)
                    .and_then(|scope| comic::render_image(&scope, page, id)),
                _ => None,
            };
            if let Some((file, mime)) = asset {
                    if let Ok(bytes) = std::fs::read(file) {
                        return responder.respond(Response::builder().header("Content-Type", mime)
                            .header("Cache-Control", "private, max-age=31536000, immutable")
                            .header("X-Content-Type-Options", "nosniff")
                            .body(bytes).expect("valid image response headers"));
                    }
            }
            responder.respond(Response::builder().status(404).body(Vec::<u8>::new()).expect("valid status"));
        });
    });
}

/// What a render is, with its number among the page's renders.
fn take_label(render: &comic::Render, number: usize) -> String {
    let kind = match render.output {
        Output::LetteringEdit => "Model lettered",
        Output::LetteringOverlay => "Lettered by hand",
        Output::CleanArt => "Text removed",
        Output::CharacterSwap => "Character swap",
        Output::Moss => "Moss art",
        Output::Imported => "Imported",
        Output::ImageEdit => "Edited art",
        _ => "Prose art",
    };
    format!("{kind} {number}")
}

/// A panel in the mouse's hand.
#[derive(Clone, Copy, PartialEq)]
struct Grab {
    panel: usize,
    /// The edges being dragged (left, top, right, bottom); None moves it.
    edges: Option<[bool; 4]>,
    mouse: (f64, f64),
    start: Rect,
    /// Page px per screen px.
    scale: f64,
}

/// The eight resize handles: class suffix and the edges each one drags.
const HANDLES: [(&str, [bool; 4]); 8] = [
    ("nw", [true, true, false, false]),
    ("n", [false, true, false, false]),
    ("ne", [false, true, true, false]),
    ("e", [false, false, true, false]),
    ("se", [false, false, true, true]),
    ("s", [false, false, false, true]),
    ("sw", [true, false, false, true]),
    ("w", [true, false, false, false]),
];

#[component]
pub fn ComicView() -> Element {
    let mut ui = use_context::<Ui>();
    use_render_assets(ui);
    // Pane widths dragged earlier (assets/splits.js).
    use_hook(move || {
        let eval = document::eval(concat!(include_str!("../assets/splits.js"), "\nstartSplits(await dioxus.recv());"));
        let _ = eval.send(pw_core::state::load_layout(&ui.data.peek()));
    });
    let mut project = use_signal(|| comic_projects::active(&ui.data.peek()));
    // Bumped to read the open comic again after pages were imported into it.
    let mut reload = use_signal(|| 0u32);
    // A comic made or changed elsewhere (the Assistant's import) asks to be shown.
    use_effect(move || {
        if let Some(id) = ui.open_comic.cloned() {
            if *project.peek() == id {
                reload.with_mut(|n| *n += 1);
            }
            project.set(id);
            ui.open_comic.set(None);
        }
    });
    // The Assistant's chat follows the open comic, and is saved with it.
    use_effect(move || {
        let comic = (*ui.comic_view.read()).then(|| project());
        crate::assistant::follow_comic(ui, comic);
    });
    let chat = use_memo(move || crate::assistant::turns(&ui.assistant.read()));
    use_effect(move || crate::assistant::save_chat(ui, &chat()));
    if !*ui.comic_view.read() { return rsx! {} }
    rsx! {
        for id in [project()] {
            ComicWorkspace { key: "{id}-{reload}", project_id: id,
                switch: move |id: String| {
                    let library = ui.data.peek().clone();
                    match comic_projects::set_active(&library, &id) {
                        Ok(()) => {
                            if *project.peek() == id {
                                reload.with_mut(|n| *n += 1);
                            }
                            project.set(id);
                        }
                        Err(error) => ui.toast("error", error.to_string()),
                    }
                }
            }
        }
    }
}

/// The open page and how it is saved: what the Comic view's parts share
/// to change the page, save it, step back through its undo, or open another.
#[derive(Clone, Copy)]
struct PageStore {
    ui: Ui,
    scope: Memo<std::path::PathBuf>,
    page: Signal<Page>,
    shared: Signal<comic::Comic>,
    names: Signal<Vec<(String, String)>>,
    page_name: Signal<String>,
    name: Signal<String>,
    selected: Signal<Option<usize>>,
    render_choice: Signal<Option<String>>,
    render_view: Signal<Option<bool>>,
    compare: Signal<Option<String>>,
    /// The take drawn as placed while the model letters it: shown on the
    /// left, with the model's answer coming on the right.
    letter_wait: Signal<Option<String>>,
    full_size: Signal<bool>,
    lettering_preview: Signal<bool>,
    inspector: Signal<Inspector>,
    proof_row: Signal<Option<(usize, usize)>>,
    undo: Signal<Vec<Page>>,
    redo: Signal<Vec<Page>>,
    last_saved: Signal<Page>,
    last_push: Signal<Option<std::time::Instant>>,
    rail_version: Signal<u32>,
    /// Panel edges snap to the margins and other panels while dragged.
    snap: Signal<bool>,
    /// The snap lines the dragged panel sits on, drawn while it is dragged.
    guides: Signal<Vec<(bool, f64)>>,
}

// The signals are made once per comic; Ui is the app's own and the same for all.
impl PartialEq for PageStore {
    fn eq(&self, other: &Self) -> bool {
        self.page == other.page && self.scope == other.scope && self.shared == other.shared
    }
}

impl PageStore {
    fn page_names(self) -> Vec<(String, String)> {
        comic::pages(&self.scope.peek()).into_iter().map(|p| (p.name.clone(), p.id().to_string())).collect()
    }

    fn save_page(self) {
        let Self { mut ui, scope, mut page, mut undo, mut redo, mut last_saved, mut last_push, mut rail_version, .. } = self;
        let had_approval = page.peek().has_review();
        if had_approval && page.peek().approved_render().is_none() {
            page.write().clear_approval();
        }
        if *page.peek() != *last_saved.peek() {
            let now = std::time::Instant::now();
            let fresh = last_push.peek().is_none_or(|at| now.duration_since(at).as_millis() > 900);
            if fresh {
                let before = last_saved.peek().clone();
                undo.with_mut(|steps| {
                    steps.push(before);
                    if steps.len() > 50 {
                        steps.remove(0);
                    }
                });
            }
            last_push.set(Some(now));
            if !redo.peek().is_empty() {
                redo.write().clear();
            }
            let current = page.peek().clone();
            last_saved.set(current);
        }
        let result = comic::save_page(&scope.peek(), &page.peek());
        if let Err(e) = result {
            ui.toast("error", format!("The page could not be saved: {}", plain(&e)));
        } else if had_approval {
            rail_version.with_mut(|version| *version = version.wrapping_add(1));
        }
    }

    // One step back (or forward again). The page keeps its present name: a
    // rename moved its file, and undo must not write the old one back.
    fn step(self, back: bool) {
        let Self { mut ui, scope, mut page, mut name, mut selected, mut proof_row, undo, redo, mut last_saved, mut last_push, mut rail_version, .. } = self;
        let (mut from, mut to) = if back { (undo, redo) } else { (redo, undo) };
        let taken = from.write().pop();
        let Some(mut restored) = taken else { return };
        restored.name = page.peek().name.clone();
        let current = page.peek().clone();
        to.write().push(current);
        if let Err(e) = comic::save_page(&scope.peek(), &restored) {
            ui.toast("error", format!("The page could not be saved: {}", plain(&e)));
        }
        name.set(restored.layout.name.clone());
        if selected.peek().is_some_and(|panel| panel >= restored.layout.panels.len()) {
            selected.set(None);
        }
        proof_row.set(None);
        last_saved.set(restored.clone());
        last_push.set(None);
        page.set(restored);
        rail_version.with_mut(|version| *version = version.wrapping_add(1));
    }

    // A change to the page: `f` gets it and says whether it changed.
    fn change(self, f: &dyn Fn(&mut Page) -> bool) -> bool {
        let Self { mut page, .. } = self;
        let changed = f(&mut page.write());
        if changed {
            self.save_page();
        }
        changed
    }

    fn add_to_cast(self, id: &str) -> bool {
        let Self { mut ui, scope, mut page, mut names, mut rail_version, .. } = self;
        let mut updated = page.peek().clone();
        if updated.cast.iter().any(|member| member.id == id) {
            return true;
        }
        if !updated.cast_add(id) {
            return false;
        }
        updated.clear_approval();
        if let Err(error) = comic::save_page(&scope.peek(), &updated) {
            ui.toast("error", format!("Could not add the character to the page: {error}"));
            return false;
        }
        page.set(updated);
        names.set(self.page_names());
        rail_version.with_mut(|version| *version = version.wrapping_add(1));
        true
    }

    fn save_shared(self) {
        let Self { mut ui, scope, shared, .. } = self;
        let result = comic::save_comic(&scope.peek(), &shared.peek());
        if let Err(e) = result {
            ui.toast("error", format!("The comic's settings could not be saved: {}", plain(&e)));
        }
    }

    // Another page on screen; it is the one that opens next time.
    fn open(self, p: Page) {
        let Self { mut page, mut shared, mut names, mut page_name, mut name, mut selected, mut render_choice, mut render_view, mut compare, mut full_size, lettering_preview, mut inspector, mut proof_row, mut undo, mut redo, mut last_saved, mut last_push, .. } = self;
        shared.write().page = p.name.clone();
        self.save_shared();
        page_name.set(p.name.clone());
        name.set(p.layout.name.clone());
        selected.set(None);
        render_choice.set(None);
        render_view.set(None);
        compare.set(None);
        full_size.set(false);
        if *lettering_preview.peek() {
            render_view.set(Some(true));
            inspector.set(Inspector::Panel);
        } else {
            inspector.set(Inspector::Page);
        }
        proof_row.set(None);
        undo.write().clear();
        redo.write().clear();
        last_saved.set(p.clone());
        last_push.set(None);
        page.set(p);
        names.set(self.page_names());
    }

    // The open page one place earlier or later in the comic.
    fn move_page(self, earlier: bool) {
        let Self { mut ui, scope, mut page, mut shared, mut names, mut rail_version, .. } = self;
        let data = scope.peek().clone();
        if page.peek().id().is_empty() {
            page.write().ensure_id();
        }
        let moved = comic::save_page(&data, &page.peek())
            .and_then(|()| comic::moved_order(&data, &page.peek().name, earlier));
        match moved {
            Ok(Some(order)) => {
                shared.write().order = order;
                self.save_shared();
                names.set(self.page_names());
                rail_version.with_mut(|version| *version = version.wrapping_add(1));
                self.renumber();
            }
            Ok(None) => {}
            Err(e) => ui.toast("error", format!("The page was not moved: {}", plain(&e))),
        }
    }

    /// After a move: "Page N" pages take their place's number. The open
    /// page's name follows its file, or the next save would write the old one.
    fn renumber(self) {
        let Self { mut ui, scope, mut page, mut shared, mut names, mut page_name, mut last_saved, mut rail_version, .. } = self;
        let renumbered = comic::renumber_pages(&scope.peek());
        match renumbered {
            Ok(renamed) => {
                let open = page.peek().name.clone();
                if let Some((_, new)) = renamed.iter().find(|(old, _)| *old == open) {
                    page.write().name = new.clone();
                    last_saved.write().name = new.clone();
                    page_name.set(new.clone());
                    shared.write().page = new.clone();
                    self.save_shared();
                }
                if !renamed.is_empty() {
                    names.set(self.page_names());
                    rail_version.with_mut(|version| *version = version.wrapping_add(1));
                }
            }
            Err(e) => ui.toast("error", format!("The pages were moved but not renumbered: {}", plain(&e))),
        }
    }

    fn choose_page(self, chosen: &str) {
        let Self { scope, page, .. } = self;
        if page.peek().name != chosen {
            if let Some(p) = comic::pages(&scope.peek()).into_iter().find(|p| p.name == chosen) {
                self.open(p);
            }
        }
    }

    fn confirm_delete(self) {
        let Self { mut ui, scope, page, names, .. } = self;
        let saved_page = page.peek().name.clone();
        let neighbors = names.peek().clone();
        let index = neighbors.iter().position(|(name, _)| name == &saved_page);
        let neighbor = index.and_then(|index| neighbors.get(index + 1).or_else(|| index.checked_sub(1).and_then(|index| neighbors.get(index))))
            .map(|(name, _)| name.clone());
        ui.modal.set(Modal::Confirm {
            title: "Delete comic page".into(),
            message: format!("Delete {saved_page} and its saved renders? They go to the comic's trash (Start ▸ Trash)."),
            confirm: "Delete page".into(),
            action: Pending::DeleteComicPage(EventHandler::new(move |_| {
                let data = scope.peek().clone();
                match comic::delete_page(&data, &saved_page) {
                    Ok(()) => {
                        let next = comic::pages(&data).into_iter().find(|page| Some(&page.name) == neighbor.as_ref())
                            .unwrap_or_else(|| comic::load_page(&data));
                        self.open(next);
                    }
                    Err(error) => ui.toast("error", format!("The page was not deleted: {}", plain(&error))),
                }
            })),
        });
    }

    fn new_page(self) {
        let Self { mut ui, scope, page, mut shared, .. } = self;
        let data = scope.peek().clone();
        if let Err(e) = comic::save_page(&data, &page.peek()) {
            return ui.toast("error", format!("The page could not be saved: {}", plain(&e)));
        }
        let made = comic::new_page(&data, &page.peek()).and_then(|made| {
            // At the end of the comic, even when it takes a number freed
            // by a deleted page ("Page 3" after Page 5).
            let last = comic::pages(&data).len().saturating_sub(1);
            if let Some(order) = comic::placed_order(&data, &made.name, last)? {
                shared.write().order = order;
                self.save_shared();
            }
            Ok(made)
        });
        match made {
            Ok(p) => self.open(p),
            Err(e) => ui.toast("error", format!("The page was not made: {}", plain(&e))),
        }
    }

    fn duplicate_page(self) {
        let Self { mut ui, scope, page, mut shared, .. } = self;
        let data = scope.peek().clone();
        if let Err(e) = comic::save_page(&data, &page.peek()) {
            return ui.toast("error", format!("The page could not be saved: {}", plain(&e)));
        }
        let made = comic::duplicate_page(&data, &page.peek()).and_then(|copy| {
            // Straight after the page it copies, not at the end of the comic.
            let after = comic::pages(&data).iter().position(|p| p.name == page.peek().name).map_or(usize::MAX, |at| at + 1);
            if let Some(order) = comic::placed_order(&data, &copy.name, after)? {
                shared.write().order = order;
                self.save_shared();
            }
            Ok(copy)
        });
        match made {
            Ok(copy) => self.open(copy),
            Err(e) => ui.toast("error", format!("The page was not duplicated: {}", plain(&e))),
        }
    }
}

/// The comic picker over the pages, or (with `start`) the Start tab:
/// new, import, rename, page setup, book details, export, trash, delete.
#[component]
fn ComicMenu(
    store: PageStore,
    switch: EventHandler<String>,
    projects: Vec<(String, String)>,
    project: Signal<String>,
    title: String,
    original: bool,
    mut menu: Signal<bool>,
    mut creating: Signal<bool>,
    mut renaming: Signal<bool>,
    mut new_title: Signal<String>,
    mut importing: Signal<bool>,
    mut trash_open: Signal<bool>,
    mut exporting: Signal<bool>,
    /// Shown in the Start tab (the comics, this comic, book, export, more);
    /// otherwise only the comic picker over the pages.
    start: bool,
    generating: bool,
    output: Signal<Output>,
    people: Memo<Vec<pw_core::characters::Character>>,
    all_approved: bool,
    approved_pages: usize,
    total_pages: usize,
) -> Element {
    let PageStore { mut ui, scope, mut page, mut shared, mut names, mut rail_version, .. } = store;
    let open = move |p: Page| store.open(p);
    let page_names = move || store.page_names();
    let ask_delete = {
        let title = title.clone();
        let pages = names.peek().len();
        EventHandler::new(move |_: ()| {
            menu.set(false);
            let what = match pages { 0 => "no pages".to_string(), 1 => "its 1 page".to_string(), n => format!("all {n} pages") };
            ui.modal.set(Modal::Confirm {
                title: "Delete comic".into(),
                message: format!("Are you sure? This deletes the whole comic \"{title}\": {what}, their renders, lettering and notes.\n\nIt goes to the trash; Start ▸ Trash puts it back until the trash is emptied."),
                confirm: "Delete comic".into(),
                action: Pending::DeleteComicPage(EventHandler::new(move |_| {
                    let library = ui.data.peek().clone();
                    match comic_projects::delete(&library, &project.peek()) {
                        Ok(()) => switch.call(comic_projects::DEFAULT.into()),
                        Err(error) => ui.toast("error", format!("The comic was not deleted: {}", plain(&error))),
                    }
                })),
            });
        })
    };
    // Each comic with how many pages it has, for the Start list.
    let counted: Vec<(String, String, String)> = if start {
        let library = ui.data.peek().clone();
        projects.iter().map(|(id, name)| {
            let n = comic_projects::data_for(&library, id).map_or(0, |d| comic::pages(&d).len());
            (id.clone(), name.clone(), match n { 0 => "no pages".into(), 1 => "1 page".into(), n => format!("{n} pages") })
        }).collect()
    } else { Vec::new() };
    rsx! {
            if start {
                section { id: "comicStart", class: "comic-start", aria_label: "Start",
                    div { class: "comic-start-grid",
                        div { class: "comic-start-col",
                        section { class: "comic-card comic-start-card",
                            h3 { "Comics" }
                            div { class: "comic-start-list", role: "list",
                                for (id, name, count) in counted.iter().cloned() {
                                    div { key: "{id}", role: "listitem",
                                        class: if id == *project.read() { "comic-start-row current" } else { "comic-start-row" },
                                        button { class: "comic-start-comic", r#type: "button",
                                            aria_current: if id == *project.read() { "true" } else { "false" },
                                            title: if id == *project.read() { "This comic is open" } else { "Open this comic" },
                                            onclick: { let id = id.clone(); move |_| switch.call(id.clone()) },
                                            span { class: "comic-start-name", "{name}" }
                                            span { class: "comic-start-count", "{count}" }
                                        }
                                        if id == *project.read() {
                                            span { class: "comic-start-open", "Open" }
                                            if !original {
                                                button { id: "comicDeleteProject", class: "icon-btn comic-start-delete", r#type: "button",
                                                    title: "Delete this comic with its pages and renders", aria_label: "Delete comic {name}",
                                                    onclick: move |_| ask_delete.call(()),
                                                    Icon { name: "trash-2" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            div { class: "comic-start-actions",
                        button { id: "comicNewProject", class: "control-btn primary",
                            onclick: move |_| { menu.set(false); renaming.set(false); creating.set(true); },
                            "New comic…" }
                        button { id: "comicImportScript", class: "control-btn",
                            onclick: move |_| { menu.set(false); importing.set(true); },
                            "Import script…" }
                            }
                            if creating() {
                form {
                    class: "comic-project-create",
                    onsubmit: move |event| {
                        event.prevent_default();
                        let library = ui.data.peek().clone();
                        if renaming() {
                            let result = comic_projects::rename(&library, &project.peek(), &new_title.peek()); match result {
                                Ok(()) => { renaming.set(false); new_title.set(String::new()); }
                                Err(error) => ui.toast("error", error.to_string()),
                            }
                        } else {
                            let result = comic_projects::create(&library, &new_title.peek()); match result {
                                Ok(id) => switch.call(id),
                                Err(error) => ui.toast("error", error.to_string()),
                            }
                        }
                    },
                    input { id: "comicProjectTitle", class: "comic-input",
                        aria_label: "Comic title", placeholder: "Comic title",
                        maxlength: 120,
                        value: "{new_title}",
                        oninput: move |e: FormEvent| new_title.set(e.value()),
                    }
                    div { class: "comic-row",
                        button { id: "comicCreateProject", class: "control-btn", r#type: "submit",
                            disabled: new_title.read().trim().is_empty(),
                            if renaming() { "Rename" } else { "Create comic" }
                        }
                        button { class: "control-btn", r#type: "button",
                            onclick: move |_| { creating.set(false); renaming.set(false); new_title.set(String::new()); },
                            "Cancel" }
                    }
                }
                            }
                        }
                        section { class: "comic-card comic-start-card",
                            h3 { "More" }
                            div { class: "comic-start-actions",
                        button { id: "comicTour", class: "control-btn",
                            title: "A short walk through the Comic view",
                            onclick: move |_| { menu.set(false); crate::tutorial::start_comic(ui); },
                            "Take the tour" }
                        button { id: "comicTrash", class: "control-btn",
                            title: "Deleted pages, renders, layouts and comics, to put back or remove for good",
                            onclick: move |_| { menu.set(false); trash_open.set(true); },
                            "Trash…" }
                            }
                        }
                        }
                        div { class: "comic-start-col",
                        section { class: "comic-card comic-start-card",
                            h3 { "This comic" }
                            p { class: "comic-start-title", "{title}" }
                            div { class: "comic-start-actions",
                        button { id: "comicRenameProject", class: "control-btn", disabled: original,
                            title: if original { "The original comic keeps its name" } else { "Change this comic's title" },
                            onclick: {
                                let title = title.clone();
                                move |_| { menu.set(false); creating.set(false); new_title.set(title.clone()); renaming.set(true); }
                            },
                            "Rename…" }
                        button { id: "comicImportImages", class: "control-btn",
                            title: "Add finished pictures as pages of this comic, in file-name order",
                            onclick: move |_| {
                                menu.set(false);
                                if IMPORTING.load(std::sync::atomic::Ordering::SeqCst) {
                                    return ui.toast("info", "Pictures are still being imported. Wait until that is done.");
                                }
                                spawn(async move {
                                    let picked = rfd::AsyncFileDialog::new()
                                        .set_title("Import finished pages")
                                        .add_filter("Images", &["png", "jpg", "jpeg", "webp", "gif", "bmp"])
                                        .pick_files().await;
                                    let Some(picked) = picked else { return };
                                    let files: Vec<_> = picked.iter().map(|file| file.path().to_path_buf()).collect();
                                    let data = scope.peek().clone();
                                    // The open page first, so a page not yet on disk keeps its place.
                                    let saved = comic::save_page(&data, &page.peek());
                                    // Big pictures are read off the window's thread, so it does not freeze.
                                    let result = match saved {
                                        Ok(()) => {
                                            let into = data.clone();
                                            IMPORTING.store(true, std::sync::atomic::Ordering::SeqCst);
                                            let result = tokio::task::spawn_blocking(move || comic::import_images(&into, &files)).await
                                                .unwrap_or_else(|e| Err(std::io::Error::other(e.to_string())));
                                            IMPORTING.store(false, std::sync::atomic::Ordering::SeqCst);
                                            result
                                        }
                                        Err(e) => Err(e),
                                    };
                                    match result {
                                        // Another comic was opened meanwhile: the pages are in the first one.
                                        Ok((made, _)) if *scope.peek() != data => {
                                            ui.toast("success", format!("{} pages imported into the comic you had open.", made.len()));
                                        }
                                        Ok((made, skipped)) => {
                                            shared.set(comic::load_comic(&data));
                                            let first = made.first().and_then(|name| comic::pages(&data).into_iter().find(|page| &page.name == name));
                                            if let Some(first) = first {
                                                open(first);
                                            }
                                            rail_version.with_mut(|version| *version = version.wrapping_add(1));
                                            let left_out = skipped.first().map(|(name, why)| format!(" {} left out ({name}: {why}).", skipped.len())).unwrap_or_default();
                                            ui.toast(if made.is_empty() { "error" } else { "success" }, format!("{} pages imported.{left_out}", made.len()));
                                        }
                                        Err(e) => ui.toast("error", format!("The images were not imported: {}", plain(&e))),
                                    }
                                });
                            },
                            "Add pictures as pages…" }
                            }
                            if renaming() {
                form {
                    class: "comic-project-create",
                    onsubmit: move |event| {
                        event.prevent_default();
                        let library = ui.data.peek().clone();
                        if renaming() {
                            let result = comic_projects::rename(&library, &project.peek(), &new_title.peek()); match result {
                                Ok(()) => { renaming.set(false); new_title.set(String::new()); }
                                Err(error) => ui.toast("error", error.to_string()),
                            }
                        } else {
                            let result = comic_projects::create(&library, &new_title.peek()); match result {
                                Ok(id) => switch.call(id),
                                Err(error) => ui.toast("error", error.to_string()),
                            }
                        }
                    },
                    input { id: "comicProjectTitle", class: "comic-input",
                        aria_label: "Comic title", placeholder: "Comic title",
                        maxlength: 120,
                        value: "{new_title}",
                        oninput: move |e: FormEvent| new_title.set(e.value()),
                    }
                    div { class: "comic-row",
                        button { id: "comicCreateProject", class: "control-btn", r#type: "submit",
                            disabled: new_title.read().trim().is_empty(),
                            if renaming() { "Rename" } else { "Create comic" }
                        }
                        button { class: "control-btn", r#type: "button",
                            onclick: move |_| { creating.set(false); renaming.set(false); new_title.set(String::new()); },
                            "Cancel" }
                    }
                }
                            }
                            ComicPageSetup { store }
                        }
                        section { class: "comic-card comic-start-card",
                            h3 { "Make and export" }
                            p { class: "comic-hint", "Final proof exports the book as EPUB, CBZ, PDF or pictures, with its details." }
                            div { class: "comic-start-actions",
                        button { id: "comicGenerateAll", class: "control-btn",
                            disabled: generating || names.read().is_empty(),
                            title: "Make art for every page that has no render yet, one page after another",
                            onclick: move |_| {
                                menu.set(false);
                                if page.peek().id().is_empty() {
                                    page.write().ensure_id();
                                }
                                let data = scope.peek().clone();
                                if let Err(e) = comic::save_page(&data, &page.peek()) {
                                    return ui.toast("error", format!("The page could not be saved: {}", plain(&e)));
                                }
                                names.set(page_names());
                                let mode = if *output.peek() == Output::Moss { Output::Moss } else { Output::Art };
                                let (waiting, left_out) = comic::art_queue(&data, mode, &shared.peek().style, &people.peek());
                                let skipped = match left_out.as_slice() {
                                    [] => String::new(),
                                    [(name, why)] => format!(" {name} is left out: {why}."),
                                    [(name, why), ..] => format!(" {} pages are left out ({name}: {why}).", left_out.len()),
                                };
                                if waiting.is_empty() {
                                    return ui.toast("info", format!("No page is waiting for art.{skipped} Pages that have a render are generated one at a time."));
                                }
                                // A Style Lab setup in use is what runs, not Generate's workflow.
                                let workflow = pw_core::comfy::StyleSetup::load(&data.join("style-lab/active-workflow.json"))
                                    .map(|setup| setup.name.unwrap_or_else(|| "the Style Lab workflow".into()))
                                    .or_else(|| ui.gen.peek().workflow_label())
                                    .unwrap_or_else(|| "no workflow yet".into());
                                let kind = if mode == Output::Moss { "Moss layout" } else { "Prose" };
                                ui.modal.set(Modal::Confirm {
                                    title: "Generate all pages".into(),
                                    message: format!("Make {kind} art for {} {} with no render yet, one after another? Each is one run of {workflow}.{skipped}", waiting.len(), if waiting.len() == 1 { "page" } else { "pages" }),
                                    confirm: "Generate".into(),
                                    action: Pending::Run(EventHandler::new(move |_| {
                                        crate::generate::generate_comic_pages(ui, data.clone(), mode, waiting.clone());
                                    })),
                                });
                            },
                            "Generate all pages…" }
                        button { id: "comicExport", class: "control-btn",
                            disabled: exporting() || names.read().is_empty(),
                            title: "Export the preferred or latest renders as a draft CBZ",
                            onclick: {
                                let title = title.clone();
                                move |_| {
                                    menu.set(false);
                                    let data = scope.peek().clone();
                                    let title = title.clone();
                                    exporting.set(true);
                                    spawn(async move {
                                        export_comic(ui, data, title, false).await;
                                        exporting.set(false);
                                    });
                                }
                            },
                            "Export draft…" }
                        button { id: "comicExportApproved", class: "control-btn",
                            disabled: exporting() || !all_approved,
                            title: if all_approved { "Export only the reviewed page renders" } else { "Approve every page to export the reviewed issue" },
                            onclick: {
                                let title = title.clone();
                                move |_| {
                                    menu.set(false);
                                    let data = scope.peek().clone();
                                    let title = title.clone();
                                    exporting.set(true);
                                    spawn(async move {
                                        export_comic(ui, data, title, true).await;
                                        exporting.set(false);
                                    });
                                }
                            },
                            if all_approved { "Export approved…" } else { "Export approved ({approved_pages}/{total_pages})" } }
                            }
                        }
                        }
                        div { class: "comic-start-col",
                        section { class: "comic-card comic-start-card",
                            crate::comic_proof::BookDetails { data: scope.read().clone(), title: title.clone(), shared }
                        }
                        }
                    }
                }
            } else {
                div { class: "comic-project-controls",
                    select {
                        id: "comicProject", class: "comic-select",
                        aria_label: "Comic",
                        title: "Switch comics; Start makes, renames and deletes them",
                        onchange: move |e: FormEvent| switch.call(e.value()),
                        for (id, name) in &projects {
                            option { value: "{id}", selected: id == &*project.read(), "{name}" }
                        }
                    }
                }
            }
    }
}

/// Start's page setup: one page size and reading direction for every
/// page of the comic. A new page takes the shape of the page before it.
#[component]
fn ComicPageSetup(store: PageStore) -> Element {
    let PageStore { mut ui, scope, page, mut names, mut rail_version, .. } = store;
    rail_version.read();
    // A page added, duplicated or deleted changes the names: count again.
    names.read();
    // A page open and not yet saved is still a page (the pages list shows it).
    let mut all = comic::pages(&scope.read());
    if all.is_empty() {
        all.push(page.peek().clone());
    }
    let format_of = |w: f64, h: f64| comic::FORMATS.iter().find(|f| (f.1, f.2) == (w, h)).map_or("Custom", |f| f.0);
    let (open_w, open_h) = { let l = &page.peek().layout; (l.width, l.height) };
    // The chosen tile, and the custom width and height (kept as typed).
    let mut size = use_signal(|| format_of(open_w, open_h).to_string());
    let mut custom_w = use_signal(|| (open_w as u32).to_string());
    let mut custom_h = use_signal(|| (open_h as u32).to_string());
    let mut rtl = use_signal(|| page.peek().layout.rtl);
    let mut counts: Vec<(String, usize)> = Vec::new();
    for p in &all {
        let f = match format_of(p.layout.width, p.layout.height) {
            "Custom" => format!("{} × {}", p.layout.width, p.layout.height),
            named => named.to_string(),
        };
        match counts.iter_mut().find(|c| c.0 == f) { Some(c) => c.1 += 1, None => counts.push((f, 1)) }
    }
    let rtl_pages = all.iter().filter(|p| p.layout.rtl).count();
    let now = match (all.len(), counts.as_slice()) {
        (0, _) => "No pages yet. The first page takes the size chosen in Settings.".to_string(),
        (n, [(f, _)]) => format!("{} {n} {} {f}{}.", if n == 1 { "The" } else { "All" }, if n == 1 { "page is" } else { "pages are" },
            match rtl_pages { 0 => ", read left to right".to_string(), r if r == n => ", read right to left".to_string(), r => format!("; {r} read right to left") }),
        (_, many) => format!("Pages differ: {}.", many.iter().map(|(f, c)| format!("{c} {f}")).collect::<Vec<_>>().join(", ")),
    };
    let total = all.len();
    rsx! {
        div { class: "comic-start-setup",
            h4 { "Page setup" }
            p { class: "comic-hint", id: "comicStartSetupNow", "{now}" }
            div { id: "comicStartFormats", class: "comic-start-formats", role: "radiogroup", aria_label: "Page size for every page",
                for (format, width, height, box_w, box_h) in comic::FORMATS.into_iter().chain([("Custom", 0.0, 0.0)]).map(|(f, w, h)| {
                    // Drawn to the page's shape, inside 64 × 48.
                    let scale = if w > 0.0 { (64.0 / w).min(48.0 / h) } else { 0.0 };
                    (f, w, h, (w * scale).round(), (h * scale).round())
                }) {
                    button { key: "{format}", r#type: "button", role: "radio",
                        class: if *size.read() == format { "comic-start-format chosen" } else { "comic-start-format" },
                        aria_checked: "{*size.read() == format}",
                        "data-format": "{format}",
                        onclick: move |_| size.set(format.to_string()),
                        span { class: "comic-start-shape-box",
                            if width > 0.0 {
                                span { class: "comic-start-shape", style: "width:{box_w}px;height:{box_h}px" }
                            } else {
                                span { class: "comic-start-shape custom", "?" }
                            }
                        }
                        span { class: "comic-start-format-name", "{format}" }
                        small { if width > 0.0 { "{width} × {height}" } else { "your size" } }
                    }
                }
            }
            if *size.read() == "Custom" {
                div { class: "comic-row comic-start-custom",
                    label { r#for: "comicStartWidth", "Width" }
                    input { id: "comicStartWidth", class: "comic-input", r#type: "number", min: "256", max: "4096", step: "8",
                        value: "{custom_w}", oninput: move |e: FormEvent| custom_w.set(e.value()) }
                    label { r#for: "comicStartHeight", "Height" }
                    input { id: "comicStartHeight", class: "comic-input", r#type: "number", min: "256", max: "4096", step: "8",
                        value: "{custom_h}", oninput: move |e: FormEvent| custom_h.set(e.value()) }
                    small { class: "comic-hint", "px, 256 to 4096; rounded to 8" }
                }
            }
            label { class: "comic-proof-check",
                input { id: "comicStartRtl", r#type: "checkbox", checked: rtl(), onchange: move |e: FormEvent| rtl.set(e.checked()) }
                "Read panels right to left (manga)"
            }
            button { id: "comicStartApply", class: "control-btn", disabled: total == 0,
                title: "Give every page this size and reading direction; panels stretch to fit, and their text stays",
                onclick: move |_| {
                    let chosen = size.peek().clone();
                    // A custom side: whole pixels, a multiple of 8 (what image
                    // models take), from 256 to 4096.
                    let side = |typed: &str| typed.trim().parse::<f64>().ok().filter(|v| v.is_finite())
                        .map(|v| ((v / 8.0).round() * 8.0).clamp(256.0, 4096.0));
                    let (chosen, width, height) = match comic::FORMATS.into_iter().find(|f| f.0 == chosen) {
                        Some(found) => (chosen, found.1, found.2),
                        None => match { let (w, h) = (side(&custom_w.peek()), side(&custom_h.peek())); (w, h) } {
                            (Some(w), Some(h)) => {
                                custom_w.set(w.to_string());
                                custom_h.set(h.to_string());
                                (format!("{w} × {h}"), w, h)
                            }
                            _ => return ui.toast("error", "Give the custom size a width and height in pixels."),
                        },
                    };
                    let rtl = *rtl.peek();
                    ui.modal.set(Modal::Confirm {
                        title: "Page setup".into(),
                        message: format!("Make every page ({total}) {chosen}, read {}? Panels stretch to fit and keep their text. A page that changes needs approving again.", if rtl { "right to left" } else { "left to right" }),
                        confirm: "Apply to every page".into(),
                        action: Pending::Run(EventHandler::new(move |_| {
                            store.save_page();
                            let data = scope.peek().clone();
                            match comic::change_every_page(&data, |p| {
                                if (p.layout.width, p.layout.height) != (width, height) { p.put_on_page(width, height); }
                                p.layout.rtl = rtl;
                            }) {
                                Ok(changed) => {
                                    let open_id = page.peek().id().to_string();
                                    if let Some(fresh) = comic::pages(&data).into_iter().find(|p| p.id() == open_id) { store.open(fresh); }
                                    names.set(store.page_names());
                                    rail_version.with_mut(|v| *v = v.wrapping_add(1));
                                    ui.toast("success", format!("{changed} of {total} pages changed."));
                                }
                                Err(e) => ui.toast("error", format!("The pages were not all changed: {}", plain(&e))),
                            }
                        })),
                    });
                },
                "Apply to every page"
            }
        }
    }
}

/// The pages list: page buttons (new, copy, move, delete), the approval
/// count, files that could not be read, a running batch, and the pages.
#[component]
fn ComicPageRail(
    store: PageStore,
    page_rail: Memo<Vec<(String, Option<String>, bool, String)>>,
    unreadable: Memo<Vec<String>>,
    current: String,
    unsaved_page: bool,
    page_at: Option<usize>,
    total_pages: usize,
    shown_pages: usize,
    approved_pages: usize,
    batch: Option<(usize, usize)>,
    mut importing: Signal<bool>,
) -> Element {
    let PageStore { ui, names, .. } = store;
    let new_page = move || store.new_page();
    let duplicate_page = move || store.duplicate_page();
    let move_page = move |earlier: bool| store.move_page(earlier);
    let confirm_delete = move || store.confirm_delete();
    let choose_page = move |chosen: &str| store.choose_page(chosen);
    rsx! {
        div { class: "comic-pages-head",
            h2 { "Pages" }
            div { class: "comic-page-actions",
                button {
                    id: "comicNewPageBtn",
                    class: "control-btn comic-icon-btn",
                    title: "New page",
                    aria_label: "New page",
                    onclick: move |_| new_page(),
                    Icon { name: "plus" }
                }
                button {
                    id: "comicImportScriptBtn", class: "control-btn comic-icon-btn",
                    title: "Import a script or prompt: paste it in, then choose which pages it goes on (this comic or a new one)",
                    aria_label: "Import script",
                    onclick: move |_| importing.set(true),
                    Icon { name: "file-plus" }
                }
                button {
                    id: "comicDuplicatePageBtn", class: "control-btn comic-icon-btn",
                    title: "Duplicate page: its layout, shots, lettering and cast, without its renders",
                    aria_label: "Duplicate page",
                    disabled: unsaved_page,
                    onclick: move |_| duplicate_page(),
                    Icon { name: "copy" }
                }
                button {
                    id: "comicPageEarlier", class: "control-btn comic-icon-btn",
                    title: "Move page earlier", aria_label: "Move page earlier",
                    disabled: unsaved_page || page_at == Some(0),
                    onclick: move |_| move_page(true),
                    Icon { name: "arrow-up" }
                }
                button {
                    id: "comicPageLater", class: "control-btn comic-icon-btn",
                    title: "Move page later", aria_label: "Move page later",
                    disabled: unsaved_page || page_at.is_none_or(|at| at + 1 >= total_pages),
                    onclick: move |_| move_page(false),
                    Icon { name: "arrow-down" }
                }
                button {
                    id: "comicDeletePageBtn", class: "control-btn comic-icon-btn",
                    title: "Delete selected page", aria_label: "Delete selected page",
                    disabled: unsaved_page,
                    onclick: move |_| confirm_delete(),
                    Icon { name: "trash-2" }
                }
            }
        }
        span { id: "comicApprovalCount", "{approved_pages}/{shown_pages} approved" }
        if !unreadable.read().is_empty() {
            div { id: "comicUnreadable", class: "comic-unreadable", role: "status",
                if unreadable.read().len() == 1 {
                    strong { "1 file could not be read" }
                    " and is not shown here: "
                } else {
                    strong { "{unreadable.read().len()} files could not be read" }
                    " and are not shown here: "
                }
                {unreadable.read().join(", ")}
                ". Nothing was deleted: look in this comic's folder."
            }
        }
        if let Some((at, of)) = batch {
            div { id: "comicBatch", class: "comic-batch", role: "status",
                span { "Generating page {at} of {of}" }
                button { class: "control-btn", title: "Stop after dropping the page being made", onclick: move |_| crate::generate::cancel(ui), "Stop" }
            }
        }
        select {
            id: "comicPageSelect",
            class: "comic-select comic-page-picker",
            aria_label: "Page",
            onchange: move |e: FormEvent| choose_page(&e.value()),
            if unsaved_page {
                option { value: "{current}", selected: true, "{current}" }
            }
            for (name, _) in names.read().iter() {
                option { key: "{name}", value: "{name}", selected: *name == current, "{name}" }
            }
        }
        div { class: "comic-page-list",
            if unsaved_page {
                div { class: "comic-page-entry selected", aria_current: "page",
                    span { class: "comic-page-thumb", Icon { name: "file-text" } }
                    span { "{current}" }
                }
            }
            for (name, thumb, approved, chapter) in page_rail.read().iter() {
                if !chapter.is_empty() {
                    div { class: "comic-chapter-head", title: "Chapter: {chapter}", "{chapter}" }
                }
                button {
                    class: if *name == current { "comic-page-entry selected" } else { "comic-page-entry" },
                    aria_current: if *name == current { "page" } else { "false" },
                    title: if *approved { format!("{name} · Approved") } else if thumb.is_some() { format!("{name} · Needs review") } else { format!("{name} · No render") },
                    onclick: {
                        let name = name.clone();
                        move |_| choose_page(&name)
                    },
                    if let Some(src) = thumb {
                        img { class: "comic-page-thumb", src: "{src}", alt: "", loading: "lazy" }
                    } else {
                        span { class: "comic-page-thumb", Icon { name: "file-text" } }
                    }
                    span { class: "comic-page-label", "{name}" }
                    if *approved {
                        span { class: "comic-page-approved", aria_label: "Approved", Icon { name: "check" } }
                    }
                }
            }
        }
    }
}

/// The canvas's tab row (Style Lab, Layout, Lettering, Render, Edit,
/// Final proof) and its tools: undo, redo, the inspector and the zoom.
#[component]
fn ComicHeader(
    store: PageStore,
    mut style_lab: Signal<bool>,
    mut final_proof: Signal<bool>,
    mut start_view: Signal<bool>,
    mut edit_view: Signal<bool>,
    current: String,
    show_render: bool,
    image: Option<String>,
    /// Edit's selection, for its own undo and redo (selection, paint, masks).
    edit_selection: Signal<crate::comic_edit::Selection>,
) -> Element {
    let PageStore { mut render_view, mut render_choice, mut compare, mut full_size, mut lettering_preview, mut inspector, mut proof_row, undo, redo, .. } = store;
    let (edit_undo, edit_redo) = { let s = edit_selection.read(); (s.undo, s.redo) };
    let step = move |back: bool| store.step(back);
    let zoom = full_size();
    let zoom_icon = if zoom { "minimize-2" } else { "maximize-2" };
    rsx! {
            header { class: "comic-workspace-head",
                h2 { if start_view() { "Start" } else if style_lab() { "Style Lab" } else if final_proof() { "Final proof" } else { "{current}" } }
                div { class: "comic-view-toggle", role: "group", aria_label: "Canvas view",
                    button { id: "comicStartBtn", class: "control-btn", aria_pressed: "{start_view()}",
                        title: "Your comics: make, import, rename or delete one; page size, book details and export",
                        onclick: move |_| { start_view.set(true); style_lab.set(false); lettering_preview.set(false); final_proof.set(false); edit_view.set(false); }, "Start" }
                    button { id: "comicStyleLabBtn", class: "control-btn", aria_pressed: "{style_lab() && !start_view()}",
                        onclick: move |_| { start_view.set(false); style_lab.set(true); lettering_preview.set(false); final_proof.set(false); edit_view.set(false); }, "Style Lab" }
                    // Page: lay out the panels, describe them and make the art,
                    // seeing it there (Frames or Art), before Edit and Lettering.
                    button { id: "comicPageViewBtn", class: "control-btn",
                        aria_pressed: "{!start_view() && !style_lab() && !final_proof() && !lettering_preview() && !edit_view()}",
                        title: "Lay out the page, describe its panels and make its art",
                        onclick: move |_| { start_view.set(false); style_lab.set(false); render_view.set(None); lettering_preview.set(false); final_proof.set(false); edit_view.set(false); }, "Page" }
                    // Edit before Lettering: fix the art, then letter it.
                    button { id: "comicEditViewBtn", class: "control-btn", aria_pressed: "{!start_view() && !style_lab() && edit_view() && !final_proof()}",
                        title: "Select part of the take and change it",
                        onclick: move |_| {
                            start_view.set(false);
                            style_lab.set(false);
                            render_view.set(Some(true));
                            lettering_preview.set(false);
                            final_proof.set(false);
                            compare.set(None);
                            full_size.set(false);
                            edit_view.set(true);
                            // Panel by panel: Edit opens on the page made from the panels.
                            spawn(async move { page_from_panels(store).await; });
                        }, "Edit" }
                    button {
                        id: "comicLetteringPreviewBtn", class: "control-btn",
                        aria_pressed: "{!start_view() && !style_lab() && lettering_preview() && !final_proof()}",
                        onclick: move |_| {
                            start_view.set(false);
                            style_lab.set(false);
                            render_view.set(Some(true));
                            final_proof.set(false);
                            compare.set(None);
                            full_size.set(false);
                            render_choice.set(None);
                            proof_row.set(None);
                            edit_view.set(false);
                            lettering_preview.set(true);
                            inspector.set(Inspector::Panel);
                        },
                        "Lettering"
                    }
                    button {
                        id: "comicFinalProofBtn", class: "control-btn",
                        aria_pressed: "{final_proof() && !start_view()}",
                        title: "Every page at once: order them, leave notes, add book details and export the book",
                        onclick: move |_| { start_view.set(false); style_lab.set(false); lettering_preview.set(false); edit_view.set(false); final_proof.set(true); },
                        "Final proof"
                    }
                }
                // Always the same place and width, so the tabs never move:
                // undo, redo and Fit in every tab.
                div { class: "comic-head-tools",
                    // Edit's undo and redo (selection, paint, masks) take the
                    // same place; comic_edit.js picks up data-edit-cmd.
                    if edit_view() && !style_lab() && !final_proof() {
                        button { r#type: "button", class: "control-btn comic-icon-btn", "data-edit-cmd": "undo",
                            title: "Undo the last selection, paint or mask change", aria_label: "Undo in Edit", disabled: edit_undo == 0,
                            Icon { name: "rotate-ccw" } }
                        button { r#type: "button", class: "control-btn comic-icon-btn", "data-edit-cmd": "redo",
                            title: "Redo", aria_label: "Redo in Edit", disabled: edit_redo == 0,
                            Icon { name: "rotate-cw" } }
                    } else {
                    button {
                        id: "comicUndoBtn", class: "control-btn comic-icon-btn",
                        title: "Undo the last change to this page (Ctrl+Z)", aria_label: "Undo",
                        disabled: undo.read().is_empty(),
                        onclick: move |_| step(true),
                        Icon { name: "rotate-ccw" }
                    }
                    button {
                        id: "comicRedoBtn", class: "control-btn comic-icon-btn",
                        title: "Redo (Ctrl+Y)", aria_label: "Redo",
                        disabled: redo.read().is_empty(),
                        onclick: move |_| step(false),
                        Icon { name: "rotate-cw" }
                    }
                    }
                    // Kept, out of sight, where there is no picture to zoom.
                    button {
                        id: "comicRenderZoom",
                        class: if show_render && image.is_some() { "control-btn" } else { "control-btn comic-head-hidden" },
                        disabled: !(show_render && image.is_some()),
                        title: if zoom { "Fit to the canvas" } else { "View at actual size" },
                        aria_label: if zoom { "Fit to the canvas" } else { "View at actual size" },
                        aria_pressed: "{zoom}",
                        onclick: move |_| full_size.toggle(),
                        Icon { name: zoom_icon }
                        span { if zoom { "100%" } else { "Fit" } }
                    }
                }
            }
    }
}

/// The page's renders under the canvas: Prefer, Compare and Delete for the
/// one shown, and every take to pick from.
#[component]
fn ComicRenderStrip(
    store: PageStore,
    renders: Memo<Vec<comic::Render>>,
    project: Signal<String>,
    page_id: Memo<String>,
    chosen_id: Option<String>,
    show_render: bool,
    comparing: bool,
    has_compared: bool,
) -> Element {
    let PageStore { mut ui, scope, mut page, mut compare, mut lettering_preview, mut full_size, mut render_choice, mut render_view, mut proof_row, mut rail_version, .. } = store;
    let save_page = move || store.save_page();
    let history = renders.read();
    let chosen = chosen_id.as_ref().and_then(|id| history.iter().find(|render| &render.id == id));
    let compared = has_compared.then_some(());
    rsx! {
        div { class: "comic-renders", aria_label: "Page renders",
            // The heading and buttons keep their room; only the takes scroll.
            div { class: "comic-renders-tools",
            h3 { "Renders" }
            if let Some(chosen) = chosen.filter(|_| show_render && !lettering_preview()) {
              {
                let id = chosen.id.clone();
                let preferred = page.read().preferred_render.as_ref() == Some(&id);
                rsx! {
                button {
                    id: "comicPreferRender", class: "control-btn",
                    aria_pressed: "{preferred}",
                    title: "Use this render when reopening and exporting the page",
                    onclick: move |_| {
                        let mark = if page.peek().preferred_render.as_ref() == Some(&id) { None } else { Some(id.clone()) };
                        page.write().preferred_render = mark;
                        save_page();
                        rail_version.with_mut(|version| *version = version.wrapping_add(1));
                    },
                    Icon { name: "star" }
                    span { if preferred { "Preferred" } else { "Prefer render" } }
                }
                button {
                    id: "comicCompareRender", class: "control-btn",
                    aria_pressed: "{comparing}",
                    disabled: history.len() < 2,
                    title: if comparing { "Stop comparing" } else { "Hold this render on the left, then pick another to see beside it" },
                    onclick: {
                        let id = chosen.id.clone();
                        move |_| {
                            let next = if compare.peek().is_some() { None } else { Some(id.clone()) };
                            compare.set(next);
                            lettering_preview.set(false);
                            full_size.set(false);
                        }
                    },
                    Icon { name: "columns" }
                    span { if comparing { "Comparing" } else { "Compare" } }
                }
                button {
                    id: "comicDeleteRender", class: "control-btn comic-icon-btn",
                    title: "Delete this render", aria_label: "Delete this render",
                    onclick: {
                        let id = chosen.id.clone();
                        move |_| {
                            let id = id.clone();
                            ui.modal.set(Modal::Confirm {
                                title: "Delete render".into(),
                                message: "Delete this render of the page? It goes to the comic's trash (Start ▸ Trash).".into(),
                                confirm: "Delete render".into(),
                                action: Pending::DeleteComicPage(EventHandler::new(move |_| {
                                    let result = comic::delete_render(&scope.peek(), page.peek().id(), &id);
                                    if let Err(error) = result {
                                        return ui.toast("error", format!("The render was not deleted: {}", plain(&error)));
                                    }
                                    if page.peek().preferred_render.as_ref() == Some(&id) {
                                        page.write().preferred_render = None;
                                        save_page();
                                    }
                                    render_choice.set(None);
                                    compare.set(None);
                                    lettering_preview.set(false);
                                    rail_version.with_mut(|version| *version = version.wrapping_add(1));
                                })),
                            });
                        }
                    },
                    Icon { name: "trash-2" }
                }
                }
              }
            }
            }
            div { class: "comic-render-takes",
            if history.is_empty() {
                span { class: "comic-note quiet", "No renders yet" }
            }
            if comparing && compared.is_none() {
                span { class: "comic-note", "Pick another render to see beside it" }
            }
            for (index, render) in history.iter().enumerate() {
                {
                    let id = render.id.clone();
                    let src = render_url(&project.peek(), &page_id.read(), &id);
                    let label = take_label(render, history.len() - index);
                    let preferred = page.read().preferred_render.as_ref() == Some(&id);
                    let workflow = render.workflow.as_deref().unwrap_or("Workflow not recorded");
                    let active = show_render && chosen.is_some_and(|r| r.id == id);
                    rsx! {
                        button {
                            key: "{id}",
                            class: "comic-render-take",
                            aria_pressed: "{active}",
                            title: "{label}, seed {render.seed}, {workflow}",
                            onclick: move |_| {
                                render_choice.set(Some(id.clone()));
                                render_view.set(Some(true));
                                proof_row.set(None);
                            },
                            img { src: "{src}", alt: "", loading: "lazy" }
                            span {
                                strong { "{label}" }
                                if preferred { small { class: "comic-render-seed", "Preferred" } }
                                // An imported picture, and lettering drawn on one, has no seed.
                                if render.seed != 0 {
                                    small { class: "comic-render-seed", "Seed {render.seed}" }
                                }
                            }
                        }
                    }
                }
            }
            }
        }
    }
}

/// The inspector's Panel tab: the lettering on the page (in Lettering),
/// the panel picker, and the chosen panel's shot and lettering.
#[component]
fn ComicPanelTab(
    store: PageStore,
    lettering_stage: Option<comic::LetteringPlan>,
    order: Vec<usize>,
    sel: Option<usize>,
    places: Vec<String>,
    active_panel: Option<(usize, usize, String, String)>,
    proof_editable: bool,
    custom_styles: Signal<Vec<comic_styles::Preset>>,
    people: Memo<Vec<pw_core::characters::Character>>,
) -> Element {
    let PageStore { scope, mut page, mut selected, mut proof_row, lettering_preview, .. } = store;
    // The page's cast by @ name, for the shot box: @dex in a shot means Dex
    // is drawn in that panel.
    let at_names: Vec<(String, String)> = page.read().cast.iter()
        .filter_map(|cast| people.read().iter().find(|c| c.id() == cast.id)
            .map(|c| (pw_core::characters::handle(c), c.get("name").trim().to_string())))
        .filter(|(handle, _)| !handle.is_empty())
        .collect();
    let save_page = move || store.save_page();
    // Lettering: the panel of the piece chosen, else the panel clicked.
    let letter_panel = proof_row().map(|(panel, _)| panel).or(sel);
    let letter_number = letter_panel.and_then(|panel| order.iter().position(|&o| o == panel)).map_or(1, |n| n + 1);
    rsx! {
        section { class: "comic-card comic-panel-editor",
            if !order.is_empty() && !lettering_preview() {
                span { class: "comic-panel-picker-label", "Panels" }
                div {
                    id: "comicPanelPicker", class: "comic-panel-buttons",
                    role: "group", aria_label: "Panel to edit",
                    for (n, &i) in order.iter().enumerate() {
                        button {
                            key: "{i}", class: "control-btn",
                            "data-panel-index": "{i}",
                            aria_label: "Panel {n + 1}", aria_pressed: sel == Some(i),
                            title: "Panel {n + 1} · {places[i]}",
                            onclick: move |_| {
                                selected.set(Some(i));
                                proof_row.set(None);
                            },
                            "{n + 1}"
                        }
                    }
                }
            }
            if let Some((i, _, _, text)) = active_panel.filter(|_| !lettering_preview()) {
                div { key: "{i}", class: "comic-panel-content",
                    div { class: "comic-edit-field",
                        div { class: "comic-field-head",
                            label { r#for: "comicShotDescription", "Shot description" }
                            ComicTextActions {
                                label: "shot description", text: text.clone(),
                                clear: move |_| {
                                    page.write().set_text(i, String::new());
                                    save_page();
                                }
                            }
                        }
                        textarea {
                            id: "comicShotDescription",
                            class: "comic-text",
                            rows: "5",
                            placeholder: "What this panel shows: the shot, who is where, what happens.",
                            value: "{text}",
                            oninput: move |e: FormEvent| {
                                page.write().set_text(i, e.value());
                                save_page();
                            },
                        }
                        {
                            let unknown = pw_core::characters::mentioned(&text, &people.read()).1
                                .iter().map(|n| format!("@{n}")).collect::<Vec<_>>().join(", ");
                            rsx! {
                                div { class: "comic-at-names", role: "group", aria_label: "Characters by @ name",
                                    if at_names.is_empty() {
                                        span { class: "comic-at-hint", "Add people to the page's Cast to write them as @names: an @name in a shot means that person is drawn in the panel." }
                                    } else {
                                        span { class: "comic-at-hint", title: "An @name in a shot means that person is drawn in the panel; a plain name is only words. The model is sent the full name.", "Drawn here:" }
                                        for (handle, name) in at_names.clone() {
                                            button {
                                                key: "{handle}", class: "comic-at-name",
                                                title: "Put @{handle} ({name}) in the shot at the cursor",
                                                // Keep the cursor where it is in the shot box.
                                                onmousedown: move |e| e.prevent_default(),
                                                onclick: move |_| {
                                                    let put = document::eval(r#"
                                                        const handle = await dioxus.recv();
                                                        const box = document.getElementById("comicShotDescription");
                                                        if (box) {
                                                            const at = box.selectionStart ?? box.value.length;
                                                            const before = box.value.slice(0, at);
                                                            const word = (before && !/\s$/.test(before) ? " " : "") + "@" + handle + " ";
                                                            box.setRangeText(word, at, box.selectionEnd ?? at, "end");
                                                            box.dispatchEvent(new Event("input", { bubbles: true }));
                                                            box.focus();
                                                        }
                                                    "#);
                                                    let _ = put.send(handle.clone());
                                                },
                                                "@{handle}"
                                            }
                                        }
                                    }
                                }
                                if !unknown.is_empty() {
                                    p { class: "comic-at-unknown", role: "alert",
                                        "No character has the @ name {unknown}: it is sent as a plain word. Give a character that @ name in Characters, or pick one above."
                                    }
                                }
                            }
                        }
                    }
                }
            } else if !lettering_preview() {
                p { class: "comic-hint", "Click a panel on the page, or add one with Frames, to describe it." }
            }
            // Lettering: the whole page's lettering first, then the piece
            // chosen in it (below).
            if let Some(plan) = lettering_stage.as_ref().filter(|_| lettering_preview()) {
                {
                    use pw_core::comic::LetteringKind as Kind;
                    let pieces: Vec<_> = plan.panels.iter().flat_map(|panel| panel.rows.iter().map(|row| {
                        let (icon, name) = match row.row.kind {
                            Kind::Balloon if row.row.style.shape == "burst" => ("alert-octagon", "Shout"),
                            Kind::Balloon => ("message-circle", "Speech"),
                            Kind::Thought => ("cloud", "Thought"),
                            Kind::Caption => ("square", "Caption"),
                            Kind::Sfx => ("zap", "SFX"),
                        };
                        (panel.panel, panel.number, row.index, icon, name, row.row.text.clone())
                    })).collect();
                    let single = order.len() < 2;
                    rsx! {
                        section { id: "comicLetterList", class: "comic-letter-list", aria_label: "Lettering on this page",
                            h4 { "On this page" }
                            if pieces.is_empty() {
                                p { class: "comic-letter-list-empty", "No lettering yet. Drag a tool onto the picture." }
                            }
                            for (panel, number, index, icon, name, words) in pieces {
                                div { key: "{panel}-{index}", class: "comic-letter-list-row",
                                    "aria-current": if proof_row() == Some((panel, index)) { "true" } else { "false" },
                                    button {
                                        r#type: "button", class: "comic-letter-list-pick",
                                        title: "Choose this piece on the page",
                                        onclick: move |_| {
                                            selected.set(Some(panel));
                                            proof_row.set(Some((panel, index)));
                                            let _ = document::eval(&format!(
                                                "document.getElementById('comicLetteringLayer')?.pickLetter?.({panel},{index});"
                                            ));
                                        },
                                        crate::icons::Icon { name: icon }
                                        span { class: "comic-letter-list-words", "{words}" }
                                        span { class: "comic-letter-list-kind",
                                            if single { "{name}" } else { "{name} · panel {number}" }
                                        }
                                    }
                                    button {
                                        r#type: "button", class: "comic-letter-list-remove",
                                        aria_label: "Delete {name}: {words}", title: "Delete this piece",
                                        onclick: move |_| {
                                            page.write().edit_lettering(panel, |rows| {
                                                if index < rows.len() {
                                                    rows.remove(index);
                                                }
                                            });
                                            save_page();
                                            proof_row.set(None);
                                            let _ = document::eval("document.getElementById('comicLetteringLayer')?.deselectLetter?.();");
                                        },
                                        crate::icons::Icon { name: "trash-2" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if let Some(panel) = letter_panel.filter(|_| lettering_preview()) {
                ComicLettering { key: "{panel}", page, panel, number: letter_number,
                    scope, custom_styles, only_active: true,
                    active: proof_row().filter(|(row_panel, _)| *row_panel == panel).map(|(_, row)| row),
                    pin: proof_editable,
                    save: move |_| save_page()
                }
            }
        }
    }
}

/// The inspector's Page tab: the page's name and chapter, and its folded
/// sections (layout and format, look, cast, relationships).
#[component]
fn ComicPageTab(
    store: PageStore,
    project: Signal<String>,
    mut layouts: Signal<Vec<comic::Layout>>,
    folds: Signal<[bool; 4]>,
    layout: comic::Layout,
    listed: Option<comic::Layout>,
    edited: bool,
    can_delete: bool,
    cast: Vec<(String, String, Option<String>, Option<String>, String)>,
    cast_choices: Vec<(usize, String, String)>,
    other_choices: Vec<(String, String)>,
    cast_folders: Vec<(String, String)>,
    cast_summary: String,
    look_summary: String,
    no_people: bool,
    relation: String,
) -> Element {
    let PageStore { mut ui, scope, mut page, mut shared, mut names, mut page_name, mut name, mut selected, mut rail_version, .. } = store;
    let save_page = move || store.save_page();
    let save_shared = move || store.save_shared();
    let change = move |f: &dyn Fn(&mut Page) -> bool| store.change(f);
    let add_to_cast = move |id: &str| store.add_to_cast(id);
    let page_names = move || store.page_names();
    let scene_summary = match page.read().scene.trim() {
        "" => "not set".to_string(),
        scene => scene.chars().take(48).collect(),
    };
    rsx! {
        section { class: "comic-card",
            div { class: "comic-row",
                input {
                    id: "comicPageName",
                    class: "comic-input",
                    r#type: "text",
                    aria_label: "Page name",
                    placeholder: "Page 1: the kitchen",
                    value: "{page_name}",
                    oninput: move |e: FormEvent| page_name.set(e.value()),
                    // Enter or leaving the field renames the page.
                    onchange: move |_| {
                        let wanted = page_name.peek().trim().to_string();
                        if wanted == page.peek().name {
                            return;
                        }
                        let result = comic::rename_page(&scope.peek(), &mut page.write(), &wanted);
                        match result {
                            Ok(()) => {
                                shared.write().page = wanted;
                                save_shared();
                                names.set(page_names());
                            }
                            Err(e) => {
                                ui.toast("error", format!("The page was not renamed: {}", plain(&e)));
                                page_name.set(page.peek().name.clone());
                            }
                        }
                    },
                }
            }
            p { class: "comic-hint", "{layout.panels.len()} panels · {layout.width} × {layout.height} px" }
        }
        {fold(folds, 0, "comicFoldLayout", "Layout and format", format!("{} · {}", layout.name, if layout.rtl { "right to left" } else { "left to right" }))}
        if folds()[0] {
            div { class: "comic-layout-controls",
                section { class: "comic-card",
            div { class: "comic-row",
                select {
                    id: "comicPageFormat",
                    class: "comic-select",
                    aria_label: "Page format",
                    title: "The shape of this page. Its panels stretch to fit, and New page keeps the shape.",
                    onchange: move |e: FormEvent| {
                        if let Some((_, width, height)) = comic::FORMATS.into_iter().find(|format| format.0 == e.value()) {
                            selected.set(None);
                            change(&|p| {
                                p.put_on_page(width, height);
                                true
                            });
                            name.set(page.peek().layout.name.clone());
                        }
                    },
                    if comic::FORMATS.iter().all(|format| (format.1, format.2) != (layout.width, layout.height)) {
                        option { value: "", selected: true, "Own size · {layout.width} × {layout.height}" }
                    }
                    for (format, width, height) in comic::FORMATS {
                        option {
                            value: "{format}",
                            selected: (width, height) == (layout.width, layout.height),
                            "{format} · {width} × {height}"
                        }
                    }
                }
            }
            label { class: "comic-proof-check", title: "Panels in a tier are numbered and read from the right, as in manga. The boxes and their text stay where they are, and New page keeps the choice.",
                input { id: "comicPageRtl", r#type: "checkbox", checked: layout.rtl,
                    onchange: move |e: FormEvent| {
                        let rtl = e.checked();
                        selected.set(None);
                        change(&|p| {
                            p.layout.rtl = rtl;
                            true
                        });
                    } }
                "Read right to left"
            }
            div { class: "comic-row",
                select {
                    id: "comicLayoutSelect",
                    class: "comic-select",
                    aria_label: "Layout",
                    onchange: move |e: FormEvent| {
                        let chosen = layouts.peek().iter().find(|l| l.name == e.value()).cloned();
                        if let Some(l) = chosen {
                            name.set(l.name.clone());
                            selected.set(None);
                            change(&|p| {
                                p.set_layout(l.clone());
                                true
                            });
                        }
                    },
                    if listed.is_none() {
                        option { value: "", selected: true, "{layout.name} (not saved)" }
                    }
                    if edited {
                        option { value: "", selected: true, "Custom ({layout.panels.len()} panels, from {layout.name})" }
                    }
                    for l in layouts.read().iter() {
                        option {
                            key: "{l.name}",
                            value: "{l.name}",
                            selected: !edited && l.name == layout.name,
                            "{l.name}"
                        }
                    }
                }
            }
            div { class: "comic-row",
                input {
                    id: "comicLayoutName",
                    class: "comic-input",
                    r#type: "text",
                    aria_label: "Layout name",
                    placeholder: "Six panels, wide middle",
                    value: "{name}",
                    oninput: move |e: FormEvent| name.set(e.value()),
                }
                button {
                    id: "comicSaveLayoutBtn",
                    class: "control-btn",
                    title: "Save these panels as a layout under this name",
                    onclick: move |_| {
                        let mut l = page.peek().layout.clone();
                        l.name = name.peek().trim().to_string();
                        let result = comic::save_layout(&ui.data.peek(), &l);
                        match result {
                            Ok(()) => {
                                ui.toast("success", format!("Layout saved as {}", l.name));
                                layouts.set(comic::layouts_for(&ui.data.peek(), page.peek().layout.width, page.peek().layout.height));
                                change(&|p| {
                                    p.layout.name = l.name.clone();
                                    true
                                });
                            }
                            Err(e) => ui.toast("error", format!("The layout was not saved: {}", plain(&e))),
                        }
                    },
                    Icon { name: "save" }
                    " "
                    span { "Save layout" }
                }
                button {
                    id: "comicDeleteLayoutBtn",
                    class: "control-btn comic-icon-btn",
                    title: "Delete the saved layout with this name",
                    aria_label: "Delete saved layout",
                    disabled: !can_delete,
                    onclick: move |_| {
                        let n = name.peek().trim().to_string();
                        ui.modal.set(Modal::Confirm {
                            title: "Delete saved layout".into(),
                            message: format!("Delete the saved layout {n}? Pages that use it keep their panels. It goes to the trash (Start ▸ Trash)."),
                            confirm: "Delete layout".into(),
                            action: Pending::DeleteComicPage(EventHandler::new(move |_| {
                                let result = comic::delete_layout(&ui.data.peek(), &n);
                                match result {
                                    Ok(()) => {
                                        ui.toast("success", format!("Layout {n} deleted"));
                                        layouts.set(comic::layouts_for(&ui.data.peek(), page.peek().layout.width, page.peek().layout.height));
                                    }
                                    Err(e) => ui.toast("error", format!("The layout was not deleted: {}", plain(&e))),
                                }
                            })),
                        });
                    },
                    Icon { name: "trash-2" }
                }
            }
                }
            }
        }
        // The comic's look is set in Style Lab only; here it is a line.
        button { id: "comicLookLine", class: "comic-fold comic-look-line",
            title: "The look of every page. Change it in Style Lab.",
            onclick: move |_| { let mut lab = ui.comic_style_lab; lab.set(true); },
            Icon { name: "arrow-right" }
            b { "Look" }
            span { "{look_summary} · Style Lab" }
        }
        {fold(folds, 1, "comicFoldLook", "Scene", scene_summary)}
        if folds()[1] {
            section { class: "comic-card",
            div { class: "comic-edit-field",
                div { class: "comic-field-head",
                    label { r#for: "comicPageScene", "Scene direction" }
                    ComicTextActions {
                        label: "scene direction", text: page.read().scene.clone(),
                        clear: move |_| { page.write().scene.clear(); save_page(); }
                    }
                }
                textarea {
                    id: "comicPageScene", class: "comic-text", rows: "3",
                    placeholder: "Setting, atmosphere, and composition for this page",
                    value: "{page.read().scene}",
                    oninput: move |event: FormEvent| {
                        page.write().scene = event.value();
                        save_page();
                    }
                }
            }
            if !page.read().style_override.trim().is_empty() {
            details {
                class: "comic-page-style", open: true,
                summary { "This page's own style (older pages)" }
                div { class: "comic-edit-field",
                    div { class: "comic-field-head",
                        label { r#for: "comicPageStyle", "Visual style for this page" }
                        ComicTextActions {
                            label: "page style", text: page.read().style_override.clone(),
                            clear: move |_| { page.write().style_override.clear(); save_page(); }
                        }
                    }
                    textarea {
                        id: "comicPageStyle", class: "comic-text", rows: "3",
                        placeholder: "Inherit the comic style",
                        value: "{page.read().style_override}",
                        oninput: move |event: FormEvent| {
                            page.write().style_override = event.value();
                            save_page();
                        }
                    }
                    p { class: "comic-hint", "Clear this field to use the comic's look from Style Lab again. New pages have none." }
                }
            }
            }
            }
        }
        {fold(folds, 2, "comicFoldCast", "Cast", cast_summary.clone())}
        if folds()[2] {
            section { class: "comic-card",
            for (id, who, look, portrait, note) in cast {
                div { key: "{id}", class: "comic-cast",
                    if let Some(src) = portrait {
                        img { class: "comic-cast-portrait", src: "{src}", alt: "" }
                    } else {
                        span { class: "comic-cast-portrait none", Icon { name: "user" } }
                    }
                    div { class: "comic-cast-body",
                        div { class: "comic-cast-head",
                            span { class: "comic-cast-name", "{who}" }
                            button {
                                class: "action-button",
                                title: "Take {who} off this page",
                                aria_label: "Take {who} off this page",
                                onclick: {
                                    let id = id.clone();
                                    move |_| {
                                        change(&|p| {
                                            p.cast.retain(|c| c.id != id);
                                            true
                                        });
                                    }
                                },
                                Icon { name: "x" }
                            }
                        }
                        match look {
                            Some(l) if l.is_empty() => rsx! { p { class: "comic-cast-look", "No details set in the Character Builder." } },
                            Some(l) => rsx! { p { class: "comic-cast-look", "{l}" } },
                            None => rsx! { p { class: "comic-cast-look", "Not in the library any more; left out of the prompt." } },
                        }
                        ComicTextActions {
                            label: format!("{who} page note"), text: note.clone(),
                            clear: {
                                let id = id.clone();
                                move |_| {
                                    if let Some(character) = page.write().cast.iter_mut().find(|character| character.id == id) {
                                        character.note.clear();
                                    }
                                    save_page();
                                }
                            }
                        }
                        input {
                            class: "comic-input",
                            r#type: "text",
                            aria_label: "{who} on this page",
                            placeholder: "On this page: short black skirt, ears forced upright",
                            value: "{note}",
                            oninput: {
                                let id = id.clone();
                                move |e: FormEvent| {
                                    if let Some(c) = page.write().cast.iter_mut().find(|c| c.id == id) {
                                        c.note = e.value();
                                    }
                                    save_page();
                                }
                            },
                        }
                    }
                }
            }
            div { class: "comic-row comic-cast-picker",
                if !cast_choices.is_empty() || !other_choices.is_empty() {
                    select {
                        id: "comicAddCharacter",
                        class: "comic-select",
                        aria_label: "Add a character",
                        onchange: move |e: FormEvent| {
                            let id = e.value();
                            add_to_cast(&id);
                        },
                        option { value: "", selected: true, "Add a character…" }
                        for (index, (key, folder)) in cast_folders.iter().enumerate() {
                            if cast_choices.iter().any(|(group, _, _)| *group == index) {
                                optgroup { key: "{key}", label: "{folder}",
                                    for (_, id, who) in cast_choices.iter().filter(|(group, _, _)| *group == index) {
                                        option { key: "{id}", value: "{id}", "{who}" }
                                    }
                                }
                            }
                        }
                        if !other_choices.is_empty() {
                            optgroup { label: "From a deleted comic",
                                for (id, who) in other_choices {
                                    option { key: "{id}", value: "{id}", "{who}" }
                                }
                            }
                        }
                    }
                }
                button {
                    id: "comicNewCharacter", class: "control-btn",
                    title: "Create a character for this page in Character Builder",
                    onclick: move |_| {
                        let target = page.peek().id().to_owned();
                        crate::characters::open_for_comic(ui, project.peek().clone(), Callback::new(move |id: String| {
                            if page.peek().id() != target {
                                ui.toast("info", "The character is saved. Select it on the comic page where you want to use it.");
                                return false;
                            }
                            add_to_cast(&id)
                        }));
                    },
                    Icon { name: "plus" }
                    " New character"
                }
            }
            if no_people {
                p { class: "comic-hint", "Your character library is empty." }
            }
            if !no_people && page.read().cast.is_empty() {
                p { class: "comic-hint", "No cast selected." }
            }
            div { class: "comic-field-head",
                label { r#for: "comicRelation", "Character relationship" }
                ComicTextActions {
                    label: "character relationship", text: relation.clone(),
                    clear: move |_| { page.write().relation.clear(); save_page(); }
                }
            }
            input {
                id: "comicRelation",
                class: "comic-input wide",
                r#type: "text",
                aria_label: "How the characters compare",
                placeholder: "When they stand, the top of her head reaches his chest.",
                value: "{relation}",
                oninput: move |e: FormEvent| {
                    page.write().relation = e.value();
                    save_page();
                },
            }
            p { class: "comic-hint", "The prompt uses the selected characters’ appearances and any notes you enter for this page." }
            }
        }
        {fold(folds, 3, "comicFoldChapter", "Chapter", if page.read().chapter.is_empty() { "none".to_string() } else { page.read().chapter.clone() })}
        if folds()[3] {
            section { class: "comic-card",
            div { class: "comic-row",
                input {
                    id: "comicPageChapter",
                    class: "comic-input",
                    r#type: "text",
                    maxlength: 100,
                    aria_label: "Chapter that starts on this page",
                    title: "Name a chapter to start it on this page. It shows in the page list and in the exported book's contents.",
                    placeholder: "Chapter starts here: its title",
                    value: "{page.read().chapter}",
                    onchange: move |e: FormEvent| {
                        let title = e.value().trim().to_string();
                        change(&|p| {
                            let changed = p.chapter != title;
                            p.chapter = title.clone();
                            changed
                        });
                        rail_version.with_mut(|version| *version = version.wrapping_add(1));
                    },
                }
            }
            }
        }
    }
}

/// The inspector's Output tab: the page prompt as it will be sent, with
/// Copy, and the lettering and full prompt for reference.
#[component]
fn ComicOutputTab(
    store: PageStore,
    people: Memo<Vec<pw_core::characters::Character>>,
    mode: Output,
    prompt: Result<String, String>,
    prompt_meta: String,
    can_output: bool,
    edit: Option<(String, u64, String, Option<comic::LetteringPlan>)>,
) -> Element {
    let PageStore { mut ui, mut page, shared, .. } = store;
    // In Lettering: the prompt Letter with model sends, to read or rewrite.
    if let Some((_, _, lettering, _)) = &edit {
        let made = crate::generate::polish_prompt(lettering, &shared.read().lettering_style);
        let own = page.read().lettering_prompt.clone();
        let written = !own.trim().is_empty();
        let text = if written { own } else { made.clone() };
        return rsx! {
            section { class: "comic-card comic-lettering-prompt",
                div { class: "comic-prompt-head",
                    h3 { "Lettering prompt" }
                    span { class: "comic-note quiet", if written { "Your own words" } else { "Made from the lettering" } }
                    button {
                        class: "control-btn comic-copy", title: "Copy the lettering prompt",
                        onclick: {
                            let text = text.clone();
                            move |_| { if crate::board::write_clipboard(&text) { ui.toast("success", "Lettering prompt copied to clipboard"); } }
                        },
                        Icon { name: "copy" } " " span { "Copy" }
                    }
                }
                p { class: "comic-hint", if written { "What Letter with model sends. These are your own words for this page, so the lettering style above is not in them: Use the made prompt puts it back." } else { "What Letter with model sends, with the lettering style above. Change it here; it is kept with this page." } }
                textarea {
                    id: "comicLetteringPrompt", class: "comic-text comic-lettering-prompt-text", spellcheck: true,
                    value: "{text}",
                    aria_label: "Lettering prompt sent to the model",
                    oninput: {
                        let made = made.clone();
                        move |event: FormEvent| {
                            let value = event.value();
                            // Back to the made prompt word for word: nothing of one's own.
                            page.write().lettering_prompt = if value.trim() == made.trim() { String::new() } else { value };
                            store.save_page();
                        }
                    },
                }
                if written {
                    button {
                        id: "comicLetteringPromptReset", class: "control-btn",
                        title: "Forget your words and send the prompt made from the lettering again",
                        onclick: move |_| { page.write().lettering_prompt.clear(); store.save_page(); },
                        "Use the made prompt"
                    }
                }
            }
        };
    }
    rsx! {
        section { class: "comic-card",
            div { class: "comic-prompt-head",
                h3 { "Page prompt" }
                span { class: "comic-note quiet", "{prompt_meta}" }
                button {
                    id: "comicCopyBtn",
                    class: "control-btn comic-copy",
                    title: "Copy the selected output",
                    disabled: !can_output,
                    onclick: {
                        let prompt = prompt.clone();
                        move |_| {
                            if let Ok(text) = &prompt {
                                if crate::board::write_clipboard(text) {
                                    ui.toast("success", "Page prompt copied to clipboard");
                                }
                            }
                        }
                    },
                    Icon { name: "copy" }
                    " "
                    span { "Copy" }
                }
            }
            if mode == Output::Moss {
                p { class: "comic-hint", "Match the ComfyUI workflow to this page size." }
            }
            ComicPromptDetails { title: "Full prompt reference", text: page.read().full_prompt(&shared.read().style, &people.read()) }
            match &prompt {
                Ok(text) => {
                    // What Generate page sends, to read or rewrite: kept with
                    // the page until "Use the made prompt".
                    let made = page.read().made_prompt(mode, &shared.read().style, &people.read()).unwrap_or_default();
                    let written = !page.read().art_prompt.trim().is_empty();
                    rsx! {
                        p { class: "comic-hint comic-prompt-own",
                            if written { "Your own words: Generate page sends these. " } else { "What Generate page sends. Change it here; it is kept with this page. " }
                        }
                        textarea {
                            id: "comicPrompt",
                            class: if mode == Output::Moss { "comic-text comic-prompt moss" } else { "comic-text comic-prompt" },
                            spellcheck: mode != Output::Moss,
                            value: "{text}",
                            aria_label: "Page prompt sent to the model",
                            oninput: move |event: FormEvent| {
                                let value = event.value();
                                page.write().art_prompt = if value.trim() == made.trim() { String::new() } else { value };
                                store.save_page();
                            },
                        }
                        if written {
                            button {
                                id: "comicPromptReset", class: "control-btn",
                                title: "Forget your words and send the prompt made from the panels again",
                                onclick: move |_| { page.write().art_prompt.clear(); store.save_page(); },
                                "Use the made prompt"
                            }
                        }
                    }
                }
                Err(error) => rsx! { p { class: "comic-note", role: "alert", "{error}" } },
            }
        }
    }
}

/// What Letter with model sends: the page's own lettering prompt when the
/// user wrote one, else the one made from `placed` (the lettering as drawn).
fn lettering_prompt_for(page: &Page, placed: &str, style: &str) -> String {
    let own = page.lettering_prompt.trim();
    if own.is_empty() { crate::generate::polish_prompt(placed, style) } else { own.to_string() }
}

/// The comic's lettering style, picked from the starting points or written,
/// kept for every page of the comic.
#[component]
fn LetteringStyle(store: PageStore) -> Element {
    let mut shared = store.shared;
    let style = shared.read().lettering_style.clone();
    let picked = crate::generate::LETTERING_STYLES.iter().position(|(_, words)| *words == style)
        .or_else(|| style.trim().is_empty().then_some(0));
    let shown = if style.trim().is_empty() { crate::generate::LETTERING_STYLES[0].1.to_string() } else { style.clone() };
    let mut set = move |value: String| {
        let value = if value.trim() == crate::generate::LETTERING_STYLES[0].1 { String::new() } else { value };
        shared.write().lettering_style = value;
        store.save_shared();
    };
    rsx! {
        div { class: "comic-lettering-style",
            label { r#for: "comicLetteringStylePick", "Lettering style" }
            span { class: "comic-note quiet", "Every page of this comic" }
            select { id: "comicLetteringStylePick", class: "comic-select",
                title: "A starting point for how the letters look; change the words under it to make it your own",
                onchange: move |e: FormEvent| if let Ok(i) = e.value().parse::<usize>() { set(crate::generate::LETTERING_STYLES[i].1.to_string()) },
                for (i, (name, _)) in crate::generate::LETTERING_STYLES.iter().enumerate() {
                    option { value: "{i}", selected: picked == Some(i), "{name}" }
                }
                if picked.is_none() { option { value: "", selected: true, "Your own" } }
            }
            textarea { id: "comicLetteringStyle", class: "comic-text", rows: 3, spellcheck: true,
                aria_label: "Lettering style for every page",
                title: "Describe the letters by weight, shape and mood (bold, condensed, rounded, rough ink, upper-case), the balloons, and an era or genre if you like. A font's name does not work.",
                value: "{shown}",
                onchange: move |e: FormEvent| set(e.value()),
            }
        }
    }
}

/// Art made as one page or panel by panel: the switch, and for panel by
/// panel the panel's size, how it fits its frame, its tries, and the runs.
#[component]
fn PanelArtBox(store: PageStore, project: Signal<String>, busy: bool) -> Element {
    let PageStore { ui, scope, mut page, mut selected, mut render_view, .. } = store;
    let change = move |f: &dyn Fn(&mut Page) -> bool| store.change(f);
    let on = page.read().panel_by_panel;
    let order = page.read().layout.reading_order();
    let number = |i: usize| order.iter().position(|&o| o == i).map_or(0, |n| n + 1);
    let current = selected().filter(|i| order.contains(i)).or_else(|| order.first().copied());
    let read = page.read();
    let art = current.and_then(|i| read.panel_art(i)).cloned();
    let frame = current.and_then(|i| read.layout.panels.get(i).copied());
    let draw = current.and_then(|i| read.panel_draw_size(i));
    let custom = read.panel_size;
    let blank = read.panel_blank;
    let with_art = read.panel_art.iter().filter(|a| a.chosen.is_some() && a.panel < read.layout.panels.len()).count();
    let page_id = read.id().to_string();
    drop(read);
    let fit = art.as_ref().map(|a| a.fit).unwrap_or_default();
    let zoom = art.as_ref().map_or(100.0, |a| (a.zoom * 100.0).round());
    let chosen_try = art.as_ref().and_then(|a| a.chosen.as_ref().map(|c| c.0.clone()));
    let tries: Vec<String> = art.as_ref().map(|a| a.tries.iter().rev().cloned().collect()).unwrap_or_default();
    let set_art = move |i: usize, f: &dyn Fn(&mut comic::PanelArt)| { change(&|p| { f(p.panel_art_mut(i)); true }); };
    let mut making = use_signal(|| false);
    // The chosen try of the panel picked goes to the comic's trash; the
    // panel shows its newest other try, or none.
    let shown_number = current.map_or(0, number);
    let delete_try = move |_| {
        let mut ui = ui;
        let Some(i) = current else { return };
        let Some((id, _, _)) = page.peek().panel_art(i).and_then(|a| a.chosen.clone()) else { return };
        let data = scope.peek().clone();
        let (page_id, name) = (page.peek().id().to_string(), page.peek().name.clone());
        if let Err(e) = comic::delete_panel_try(&data, &page_id, &id, &format!("Panel {shown_number} try of {name}")) {
            return ui.toast("error", format!("The try was not deleted: {e}"));
        }
        let next = page.peek().panel_art(i).and_then(|a| a.tries.iter().rev().find(|t| **t != id).cloned());
        let size = next.as_ref().and_then(|t| comic::panel_try_size(&data, &page_id, t));
        change(&|p| {
            let art = p.panel_art_mut(i);
            art.tries.retain(|t| *t != id);
            art.chosen = next.clone().zip(size).map(|(t, (w, h))| (t, w, h));
            true
        });
        ui.toast("info", "Panel art moved to the comic trash.");
    };
    let compose = move |_| {
        let mut ui = ui;
        making.set(true);
        spawn(async move {
            let made = page_from_panels(store).await;
            making.set(false);
            match made {
                Some((_, true)) => ui.toast("success", "Page made from the panels: a new render. The panels' art stays, to change and make again."),
                Some((_, false)) => ui.toast("info", "The page made from these panels is up to date."),
                None => {}
            }
        });
    };
    rsx! {
        div { class: "comic-panel-mode", role: "group", aria_label: "How the art is made",
            button { id: "comicWholePageBtn", r#type: "button", class: "control-btn", aria_pressed: "{!on}",
                title: "Draw the whole page in one picture",
                onclick: move |_| { change(&|p| { p.panel_by_panel = false; true }); }, "Whole page" }
            button { id: "comicPanelByPanelBtn", r#type: "button", class: "control-btn", aria_pressed: "{on}",
                title: "Draw each panel on its own, at its own size, then put them in their frames",
                onclick: move |_| {
                    change(&|p| { p.panel_by_panel = true; true });
                    render_view.set(Some(true));
                },
                "Panel by panel" }
        }
        if on {
            div { class: "comic-panel-box", id: "comicPanelBox",
                title: "Each panel is drawn on its own with this comic's workflow, then put in its frame. A panel without its own art shows the page render under it.",
                div { class: "comic-panel-row", role: "group", aria_label: "Panel",
                    span { class: "comic-run-label", "Panel" }
                    for i in order.iter().copied() {
                        button { key: "{i}", r#type: "button", class: "comic-panel-chip",
                            aria_pressed: "{current == Some(i)}",
                            title: if page.read().panel_art(i).is_some_and(|a| a.chosen.is_some()) { "Panel {number(i)}: has its own art" } else { "Panel {number(i)}: no art of its own yet" },
                            onclick: move |_| selected.set(Some(i)),
                            "{number(i)}"
                            if page.read().panel_art(i).is_some_and(|a| a.chosen.is_some()) { i { class: "comic-panel-chip-dot" } }
                        }
                    }
                }
                div { class: "comic-panel-row",
                    span { class: "comic-run-label", "Under" }
                    button { id: "comicPanelUnderRender", r#type: "button", class: "control-btn comic-pill", aria_pressed: "{!blank}",
                        title: "Put the panels on the page render, so panels without their own art keep the render's",
                        onclick: move |_| { change(&|p| { p.panel_blank = false; true }); }, "Page render" }
                    button { id: "comicPanelUnderBlank", r#type: "button", class: "control-btn comic-pill", aria_pressed: "{blank}",
                        title: "Put the panels on a blank page, with only the layout's frames; for a page render whose panels do not line up with them",
                        onclick: move |_| { change(&|p| { p.panel_blank = true; true }); }, "Blank page" }
                }
                if let (Some(i), Some(frame), Some((dw, dh))) = (current, frame, draw) {
                    div { class: "comic-panel-row",
                        span { class: "comic-run-label", "Size" }
                        button { id: "comicPanelSizeShape", r#type: "button", class: "control-btn comic-pill", aria_pressed: "{custom.is_none()}",
                            title: "Draw each panel at its frame's shape, about a megapixel, and scale it into the frame",
                            onclick: move |_| { change(&|p| { p.panel_size = None; true }); }, "Panel shape" }
                        button { id: "comicPanelSizeCustom", r#type: "button", class: "control-btn comic-pill", aria_pressed: "{custom.is_some()}",
                            title: "Set the long side in pixels; the other side follows each frame's shape",
                            onclick: move |_| { change(&|p| { if p.panel_size.is_none() { p.panel_size = Some((1536, 1536)) } true }); }, "Set size" }
                        if let Some((cw, ch)) = custom {
                            input { id: "comicPanelLong", r#type: "number", class: "comic-input", min: "256", max: "2048", step: "16", value: "{cw.max(ch)}",
                                aria_label: "Long side in pixels", title: "The long side in pixels (256-2048); the other side follows the frame's shape",
                                onchange: move |e| if let Ok(v) = e.value().parse::<u32>() { let v = (v.clamp(256, 2048) / 16) * 16; change(&|p| { p.panel_size = Some((v, v)); true }); } }
                        }
                        span { class: "comic-panel-size", id: "comicPanelSizeNote",
                            title: "Panel {number(i)}'s frame is {frame.w.round()} × {frame.h.round()} px on the page; it is drawn at {dw} × {dh}, the same shape",
                            "{dw} × {dh}" }
                    }
                    if art.as_ref().is_some_and(|a| a.chosen.is_some()) {
                        div { class: "comic-panel-row",
                            span { class: "comic-run-label", "Fit" }
                            button { id: "comicPanelFill", r#type: "button", class: "control-btn comic-pill", aria_pressed: "{fit == comic::PanelFit::Fill}",
                                title: "Cover the frame; what sticks out is cut off",
                                onclick: move |_| set_art(i, &|a| a.fit = comic::PanelFit::Fill), "Fill" }
                            button { id: "comicPanelWhole", r#type: "button", class: "control-btn comic-pill", aria_pressed: "{fit == comic::PanelFit::Whole}",
                                title: "Show all of it, with white bars where it does not reach",
                                onclick: move |_| set_art(i, &|a| a.fit = comic::PanelFit::Whole), "Whole" }
                        }
                        div { class: "comic-panel-row",
                            span { class: "comic-run-label", "Zoom" }
                            input { id: "comicPanelZoom", r#type: "range", min: "20", max: "300", step: "5", value: "{zoom}",
                                oninput: move |e| if let Ok(z) = e.value().parse::<f64>() { page.write().panel_art_mut(i).zoom = (z / 100.0).clamp(0.2, 5.0); },
                                onchange: move |_| store.save_page() }
                            span { class: "comic-panel-zoom", "{zoom}%" }
                            button { id: "comicPanelReset", r#type: "button", class: "control-btn comic-pill", title: "Back to just filling the frame, in the middle",
                                onclick: move |_| set_art(i, &|a| { a.zoom = 1.0; a.dx = 0.0; a.dy = 0.0; }), "Reset" }
                            button { id: "comicPanelDeleteTry", r#type: "button", class: "control-btn comic-pill comic-icon-btn",
                                title: "Delete this panel's art (Delete key); it goes to the comic trash", aria_label: "Delete this panel's art",
                                onclick: delete_try, Icon { name: "trash-2" } }
                        }
                    }
                    if !tries.is_empty() {
                        div { class: "comic-panel-row",
                            span { class: "comic-run-label", "Tries" }
                            div { class: "comic-panel-tries", role: "group", aria_label: "Panel {number(i)} tries",
                                for id in tries {
                                    button { key: "{id}", r#type: "button", class: "comic-panel-try",
                                        aria_pressed: "{chosen_try.as_deref() == Some(id.as_str())}",
                                        title: "Use this try in the frame",
                                        onclick: {
                                            let id = id.clone();
                                            move |_| {
                                                // Read first: the page must not be borrowed while it is changed.
                                                let size = comic::panel_try_size(&scope.peek(), page.peek().id(), &id);
                                                if let Some((w, h)) = size {
                                                    let id = id.clone();
                                                    set_art(i, &|a| a.chosen = Some((id.clone(), w, h)));
                                                }
                                            }
                                        },
                                        img { src: "/comic-render/panel/{project}/{page_id}/{id}", alt: "", loading: "lazy" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if let Some(i) = current {
                button { id: "comicGeneratePanelBtn", r#type: "button", class: "control-btn comic-generate-primary", disabled: busy,
                    title: "Draw this panel on its own from its shot, the cast, the scene and the comic's look",
                    onclick: move |_| {
                        store.save_page();
                        crate::generate::generate_panels(ui, scope.peek().clone(), page.peek().id().to_string(), vec![i]);
                    },
                    Icon { name: "play" } " Generate panel {number(i)}" }
                div { class: "comic-panel-runs",
                    button { id: "comicGenerateAllPanelsBtn", r#type: "button", class: "control-btn", disabled: busy,
                        title: "Draw every panel on its own, one after another",
                        onclick: move |_| {
                            store.save_page();
                            let order = page.peek().layout.reading_order();
                            crate::generate::generate_panels(ui, scope.peek().clone(), page.peek().id().to_string(), order);
                        },
                        "All panels ({order.len()})" }
                    button { id: "comicMakePageBtn", r#type: "button", class: "control-btn", disabled: busy || making() || with_art == 0,
                        title: if with_art == 0 { "Generate a panel first" } else { "Put each panel's art in its frame and keep the page as a new render, for Edit and Lettering" },
                        onclick: compose,
                        if making() { "Making…" } else { "Make page →" } }
                }
                if art.as_ref().is_some_and(|a| a.chosen.is_some()) {
                    p { class: "comic-hint comic-panel-drag", "Drag the panel on the page to move its art; the wheel zooms." }
                }
            }
        }
    }
}

/// The steps under the inspector: art (generate, cancel, output and
/// run settings), lettering, and approval, with the run's status.
#[component]
fn ComicGenerateFooter(
    store: PageStore,
    renders: Memo<Vec<comic::Render>>,
    chosen_id: Option<String>,
    people: Memo<Vec<pw_core::characters::Character>>,
    project: Signal<String>,
    mut output: Signal<Output>,
    mut applying: Signal<bool>,
    mut workflow_version: Signal<u32>,
    adopted_workflow: Option<pw_core::comfy::StyleSetup>,
    workflow: Option<String>,
    workflow_text: String,
    workflow_negative: Option<String>,
    page_negative: Option<String>,
    lettering_workflow: Option<String>,
    edit_label: String,
    edit: Option<(String, u64, String, Option<comic::LetteringPlan>)>,
    mode: Output,
    mode_label: &'static str,
    held: &'static str,
    described: String,
    current: String,
    art_only: bool,
    art_text: bool,
    art_sfx: bool,
    can_cancel: bool,
    can_letter: bool,
    can_output: bool,
    changed_since_render: bool,
    comic_run: bool,
    generating: bool,
    gen_failed: bool,
    gen_status: String,
    show_render: bool,
    render_seed: Option<u64>,
    seed: u64,
    seed_mode: SeedMode,
) -> Element {
    let PageStore { mut ui, scope, mut page, shared, mut names, mut compare, mut letter_wait, mut full_size, mut inspector, mut lettering_preview, mut render_choice, mut rail_version, .. } = store;
    let save_page = move || store.save_page();
    let page_names = move || store.page_names();
    let history = renders.read();
    let chosen = chosen_id.as_ref().and_then(|id| history.iter().find(|render| &render.id == id));
    // On the Page tab the art tools are coloured tiles; the one picked opens
    // its box under them. Lettering keeps its own steps.
    let mut art_tool = use_signal(|| None::<&'static str>);
    let tiles = !lettering_preview();
    let tool = if tiles { art_tool() } else { None };
    let panel_mode = tiles && page.read().panel_by_panel;
    // The run's state, under Generate on the Page tab, else at the foot.
    let run_note: Option<(&'static str, String)> = if applying() {
        Some(("comic-run-note", "Applying lettering…".into()))
    } else if comic_run && (generating || gen_failed) && !gen_status.is_empty() {
        Some((if gen_failed { "comic-run-note error" } else { "comic-run-note" }, gen_status.clone()))
    } else if changed_since_render {
        Some(("comic-run-note changed", if tiles { "Page changed since this render. Generate again to match.".into() } else { "Page changed since this render".into() }))
    } else {
        None
    };
    rsx! {
        footer { class: "comic-generate",
            {
                let on_render = show_render && chosen.is_some();
                let apply = edit.as_ref().filter(|_| show_render).and_then(|(id, seed, lettering, plan)| {
                    plan.as_ref().filter(|plan| !plan.panels.is_empty()).map(|plan| (id.clone(), *seed, lettering.clone(), plan.clone()))
                });
                let pass = edit.as_ref().filter(|_| show_render).map(|(id, _, lettering, _)| (id.clone(), lettering.clone()));
                // Remove text: any render but one the app lettered.
                let removable = chosen.filter(|render| show_render && !matches!(render.output, Output::LetteringEdit | Output::LetteringOverlay))
                    .map(|render| (render.id.clone(), render.text_removal_pass()));
                let edit_workflows: Vec<_> = pw_core::comfy::load_edit_workflows(&ui.data.peek()).into_iter().filter(|w| w.mask().is_none()).collect();
                let remove_model = lettering_workflow.clone().unwrap_or_else(|| "Ideogram 4.6 edit".into());
                // Lettering approves too: the render being lettered (or the lettered
                // one, when that is open) is the page's art.
                let shown = chosen.filter(|_| show_render).map(|render| render.id.clone());
                // In Lettering, an art take with words still to draw is not the
                // page: Approve takes the newest lettered take instead, and
                // with none it waits for the words to be drawn.
                // Only one made after the take shown: an older one was
                // lettered on other art (before Remove text, say).
                let lettered_take = history.iter()
                    .take_while(|render| Some(&render.id) != shown.as_ref())
                    .find(|render| matches!(render.output, Output::LetteringEdit | Output::LetteringOverlay))
                    .map(|render| render.id.clone());
                let words_waiting = !tiles && apply.is_some();
                let approve = if words_waiting && page.read().approved_render() != shown.as_deref() { lettered_take.clone() } else { shown };
                let approved = approve.as_deref().is_some_and(|id| page.read().approved_render() == Some(id));
                let busy = generating || applying();
                let no_render = "Open a render of this page first";
                let toggle_approve = Callback::new({
                    let approve = approve.clone();
                    move |_: ()| {
                                // Panel by panel: the page made from the panels is what is approved.
                                if !approved && page.peek().panel_by_panel && page.peek().panel_art.iter().any(|a| a.chosen.is_some()) {
                                    spawn(async move {
                                        let Some((made, _)) = page_from_panels(store).await else { return };
                                        let mut updated = page.peek().clone();
                                        let data = scope.peek().clone();
                                        match updated.approve_render(&data, &made).and_then(|()| comic::save_page(&data, &updated)) {
                                            Ok(()) => {
                                                page.set(updated);
                                                render_choice.set(Some(made));
                                                rail_version.with_mut(|version| *version = version.wrapping_add(1));
                                            }
                                            Err(problem) => ui.toast("error", format!("Could not update approval: {problem}")),
                                        }
                                    });
                                    return;
                                }
                                let Some(approval_id) = approve.clone() else { return };
                                let mut updated = page.peek().clone();
                                let data = scope.peek();
                                let result = if approved {
                                    updated.clear_approval();
                                    Ok(())
                                } else {
                                    updated.approve_render(&data, &approval_id)
                                }.and_then(|()| comic::save_page(&data, &updated));
                                match result {
                                    Ok(()) => {
                                        page.set(updated);
                                        rail_version.with_mut(|version| *version = version.wrapping_add(1));
                                    }
                                    Err(problem) => ui.toast("error", format!("Could not update approval: {problem}")),
                                }
                            
                    }
                });
                let apply_why = if !on_render { no_render } else if apply.is_none() { "This render has no lettering left to draw" } else { "Draw the held-back lettering on this render without rerendering the art" };
                let pass_why = if !on_render { no_render } else if pass.is_none() { "This render has no lettering left to add" } else if lettering_workflow.is_none() { "Choose an image-edit workflow in Generate first" } else { "Send this render and its held-back lettering to the image-edit workflow" };
                let remove_why = if !on_render { no_render } else if removable.is_none() { "This take has your lettering on it; open the art take to remove the model's text" } else { "Send this render to the edit model to take out every speech balloon, caption, sound effect and other text, and paint the art behind them. The result is a new render; this one stays." };
                // A take the app drew the lettering on: what a model can redraw.
                let placed = chosen.filter(|render| show_render && render.output == Output::LetteringOverlay)
                    .map(|render| (render.id.clone(), render.prompt.clone()));
                let model_why = if !on_render { no_render }
                    else if lettering_workflow.is_none() { "Choose a model first: Use Ideogram 4.6 edit, or an image-edit workflow in Generate" }
                    else if placed.is_some() { "Send this lettered page to the model to redraw the lettering as comic lettering, same words, same places" }
                    else if apply.is_some() { "Draw the lettering as placed, then send that page to the model to redraw it as comic lettering" }
                    else { "Add lettering to a panel first" };
                let lettering_state = if !on_render { "Needs a render of the page" }
                    else if placed.is_some() { "Drawn as placed. A model can redraw it." }
                    else if apply.is_some() { "Lettering waiting to be drawn" }
                    else if can_letter && lettering_preview() { "Use the tools beside the page to place lettering" }
                    else if can_letter { "Open Lettering to place text on the page" }
                    else if chosen.is_some_and(|render| render.output == Output::LetteringEdit) { "A model lettered this take. To change its words, letter the art take again." }
                    else if chosen.and_then(|render| page.read().lettering_plan(render)).is_some_and(|plan| !plan.editable) { "This take is not on the page's current layout. Choose an editable art take below." }
                    else { "Nothing to letter on this render" };
                let approve_why = if !on_render { no_render } else if words_waiting && approve.is_none() { "This take has no words yet: draw them first (Draw as placed or Letter with model), then approve the lettered take" } else if approve.is_none() { "Approve the page from the Page tab" } else if approved { "Reopen this page for review" } else if words_waiting { "Approve the newest lettered take of this page; the take shown still has words waiting" } else { "Approve this exact render and make it preferred" };
                rsx! {
                    div { class: if tiles { "comic-step comic-art-step in-card" } else { "comic-step comic-art-step" },
                        span { class: "comic-step-number", "1" }
                        span { class: "comic-step-name", "Art" }
                        span { class: "comic-step-hint", "{workflow_text} · {described}" }
                        if tiles {
                            PanelArtBox { store, project, busy: generating || can_cancel }
                        }
                        div { class: "comic-art-actions",
                            if can_cancel {
                                button { class: "control-btn", onclick: move |_| crate::generate::cancel(ui), "Cancel run" }
                            } else if !panel_mode {
                                button {
                                    id: "comicGenerateBtn",
                                    class: "control-btn comic-generate-primary",
                                    title: "Send the selected output to ComfyUI",
                                    disabled: !can_output || generating,
                                    onclick: move |_| {
                                        let send = Callback::new(move |_: ()| {
                                            let mode = *output.peek();
                                            let prompt = page.peek().prompt(mode, &shared.peek().style, &people.peek());
                                            if let Ok(text) = prompt {
                                                if text.is_empty() {
                                                    return;
                                                }
                                                page.write().ensure_id();
                                                let result = comic::save_page(&scope.peek(), &page.peek());
                                                if let Err(e) = result {
                                                    return ui.toast("error", format!("The page could not be saved: {}", plain(&e)));
                                                }
                                                names.set(page_names());
                                                let page = page.peek();
                                                crate::generate::generate_comic(ui, scope.peek().clone(), page.id().to_string(), mode, text, page.art_pass(), page.negative_prompt.clone());
                                            }
                                        });
                                        // No panel says what it shows: the model would
                                        // only have the style and the cast to go on.
                                        let page = page.peek();
                                        let panels = page.layout.panels.len();
                                        if panels > 0 && (0..panels).all(|i| page.text(i).trim().is_empty()) {
                                            drop(page);
                                            ui.modal.set(Modal::Confirm {
                                                title: "No panel is described yet".into(),
                                                message: "None of this page's panels says what it shows, so the picture will be the model's guess from the style and cast alone. Describe them under Panel first, or generate anyway.".into(),
                                                confirm: "Generate anyway".into(),
                                                action: Pending::Run(EventHandler::new(move |_| send.call(()))),
                                            });
                                        } else {
                                            drop(page);
                                            send.call(());
                                        }
                                    },
                                    Icon { name: "play" }
                                    " Generate page"
                                }
                            }
                        }
                        if tiles {
                            if let Some((class, words)) = run_note.clone() {
                                p { class: "{class}", role: "status", "{words}" }
                            }
                        }
                    }
                    if tiles {
                        div { class: "comic-art-tiles", role: "group", aria_label: "Art tools",
                            p { class: "comic-art-tools-head", "Tools for the render shown" }
                            for (key, icon, name, hint) in [
                                ("run", "sliders", "Prompt and run", format!("{mode_label} · seed {seed}")),
                                ("swap", "users", "Replace characters", "Ideogram".to_string()),
                                ("remove", "x-square", "Remove text", remove_model.clone()),
                            ] {
                                // Replace and Remove work on a render: none yet, nothing to open.
                                button { key: "{key}", r#type: "button", class: "comic-art-tile tile-{key}", id: "comicTile-{key}",
                                    aria_expanded: "{tool == Some(key)}",
                                    disabled: key != "run" && !on_render,
                                    title: if key != "run" && !on_render { no_render } else { "" },
                                    onclick: move |_| art_tool.set(if *art_tool.peek() == Some(key) { None } else { Some(key) }),
                                    Icon { name: icon }
                                    span { class: "comic-art-tile-name", "{name}" }
                                    span { class: "comic-art-tile-hint", if key != "run" && !on_render { "Needs a render" } else { "{hint}" } }
                                }
                            }
                            button { r#type: "button", class: "comic-art-tile tile-approve", id: "comicTile-approve",
                                aria_pressed: "{approved}", title: approve_why, disabled: approve.is_none(),
                                onclick: move |_| toggle_approve.call(()),
                                Icon { name: "check" }
                                span { class: "comic-art-tile-name", if approved { "Approved" } else { "Approve page" } }
                                span { class: "comic-art-tile-hint", if approved { "Click to reopen" } else if approve.is_none() { "Needs a render" } else { "Needs review" } }
                            }
                        }
                    }
                    details { class: if tiles { "comic-run-settings comic-tool-box tile-run" } else { "comic-run-settings" },
                        open: if tiles { Some(tool == Some("run")) } else { None },
                        summary { id: "comicRunSettings", "Prompt and run · {mode_label} · seed {seed}{held}" }
                        div { class: "comic-view-toggle", role: "group", aria_label: "Prompt output",
                            button { id: "comicOutputArt", class: "control-btn", aria_pressed: "{mode == Output::Art}",
                                title: "Describe the whole page in words, for any picture workflow",
                                onclick: move |_| output.set(Output::Art), "Prose" }
                            button { id: "comicOutputMoss", class: "control-btn", aria_pressed: "{mode == Output::Moss}",
                                title: "Also send where each panel sits on the page, for a model that can place panels (MOSS-Image)",
                                onclick: move |_| output.set(Output::Moss), "Moss layout" }
                        }
                        p { class: "comic-hint",
                            if mode == Output::Moss { "Moss layout: the page is sent with each panel's box, so the panels land where you drew them. Needs a workflow that reads a layout." }
                            else { "Prose: the page is sent as one description in words. The model decides where the panels go." }
                        }
                        div { class: "comic-run-toolbar", aria_label: "Workflow and seed",
                            div { class: "comic-run-workflow",
                                span { class: "comic-run-label", "Workflow" }
                                // With the Style Lab setup in use, the Generate
                                // panel's choice is not what renders: the button
                                // goes where the setup is chosen.
                                button {
                                    id: "comicWorkflowSettings",
                                    class: "control-btn",
                                    title: if adopted_workflow.is_some() { "Every page of this comic renders with the setup chosen in Style Lab. Open Style Lab to change it.".to_string() } else { workflow.clone().unwrap_or_else(|| "Choose a workflow".into()) },
                                    aria_label: if adopted_workflow.is_some() { "Open Style Lab" } else { "Open Generate workflow settings" },
                                    onclick: { let to_lab = adopted_workflow.is_some(); move |_| if to_lab { let mut lab = ui.comic_style_lab; lab.set(true); } else { ui.gen.write().open = true } },
                                    Icon { name: "share-2" }
                                    span { "{workflow_text}" }
                                }
                                // The Style Lab setup wins over Generate's choice until it is set aside.
                                if adopted_workflow.is_some() {
                                    button {
                                        id: "comicStopStyleSetup",
                                        class: "control-btn",
                                        title: "Render every page of this comic with the workflow chosen in the Generate panel again, not only this page. Style Lab's Use settings for comic brings the setup back.",
                                        onclick: move |_| {
                                            let active = scope.peek().join("style-lab/active-workflow.json");
                                            match std::fs::rename(&active, active.with_file_name("active-workflow.stopped.json")) {
                                                Ok(()) => {
                                                    workflow_version.with_mut(|version| *version = version.wrapping_add(1));
                                                    ui.toast("success", "Pages now use the workflow chosen in the Generate panel.");
                                                }
                                                Err(error) => ui.toast("error", format!("Could not stop using the Style Lab setup: {error}")),
                                            }
                                        },
                                        "Stop Style Lab setup"
                                    }
                                }
                            }
                            label { class: "comic-run-field",
                                span { class: "comic-run-label", "Next seed" }
                                input {
                                    id: "comicSeed",
                                    class: "comic-input",
                                    r#type: "number",
                                    min: "0",
                                    max: "4294967295",
                                    value: "{seed}",
                                    onchange: move |e| crate::generate::set_seed(ui, &e.value()),
                                }
                            }
                            label { class: "comic-run-field",
                                span { class: "comic-run-label", "After each run" }
                                select {
                                    id: "comicSeedMode",
                                    class: "comic-select",
                                    onchange: move |e: FormEvent| {
                                        if let Some(mode) = SeedMode::from_name(&e.value()) {
                                            crate::generate::set_seed_mode(ui, mode);
                                        }
                                    },
                                    for mode in SeedMode::ALL {
                                        option { value: mode.name(), selected: seed_mode == mode, "{mode.label()}" }
                                    }
                                }
                            }
                            if let Some(seed) = render_seed {
                                button {
                                    id: "comicReuseSeed",
                                    class: "control-btn comic-reuse-seed",
                                    title: "Use seed {seed} for the next run and keep it fixed",
                                    onclick: move |_| crate::generate::reuse_seed(ui, seed),
                                    Icon { name: "hash" }
                                    " Use render seed"
                                }
                            }
                        }
                    if let Some(default_negative) = workflow_negative.as_ref() {
                        {
                            let negative = page_negative.as_deref().unwrap_or(default_negative);
                            let workflow_default = default_negative.clone();
                            rsx! {
                                label { class: "comic-negative-prompt", r#for: "comicNegativePrompt",
                                    span { "Negative prompt" }
                                    textarea {
                                        id: "comicNegativePrompt", class: "comic-input", rows: "2",
                                        placeholder: "What should the model avoid?",
                                        value: "{negative}", disabled: generating,
                                        oninput: move |event| {
                                            let value = event.value();
                                            page.write().negative_prompt = (value != workflow_default).then_some(value);
                                            save_page();
                                        },
                                    }
                                }
                            }
                        }
                    }
                    div { class: "comic-step-options",
                        span { "Draw in the art:" }
                        label {
                            input {
                                id: "comicArtText", r#type: "checkbox", checked: art_text,
                                onchange: move |e: FormEvent| {
                                    page.write().art_text = e.checked();
                                    save_page();
                                },
                            }
                            "Text"
                        }
                        label {
                            input {
                                id: "comicArtSfx", r#type: "checkbox", checked: art_sfx,
                                onchange: move |e: FormEvent| {
                                    page.write().art_sfx = e.checked();
                                    save_page();
                                },
                            }
                            "SFX"
                        }
                        if art_only {
                            span { class: "comic-step-hint", "Art only: the words are kept for the Lettering tab." }
                        } else if !art_text || !art_sfx {
                            span { class: "comic-step-hint", "Unchecked words are kept for the Lettering tab." }
                        }
                    }
                    }
                    if let Some(render) = chosen.filter(|_| show_render && !lettering_preview()) {
                        CharacterSwapTools {
                            key: "{current}-{render.id}",
                            open: if tiles { Some(tool == Some("swap")) } else { None },
                            page: page.read().clone(),
                            render: render.clone(),
                            data: scope.peek().clone(),
                            people: people.read().clone(),
                            busy,
                            compare: move |id: String| compare.set(Some(id)),
                            accept: move |cast: Vec<comic::Cast>| {
                                page.write().cast = cast;
                                save_page();
                            },
                        }
                    }
                    // On the Page tab's art and in Lettering: take out what
                    // the art model lettered, with any edit model.
                    if !tiles || tool == Some("remove") {
                    div { class: if tiles { "comic-step comic-remove-step comic-tool-box tile-remove" } else { "comic-step comic-remove-step" },
                        span { class: "comic-step-name", "Remove text" }
                        button {
                            id: "comicRemoveText", class: "control-btn",
                            title: remove_why, disabled: busy || removable.is_none(),
                            onclick: {
                                let removable = removable.clone();
                                move |_| {
                                    let Some((id, art_pass)) = removable.clone() else { return };
                                    crate::generate::remove_text(ui, scope.peek().clone(), page.peek().id().into(), id, art_pass)
                                }
                            },
                            Icon { name: "x-square" }
                            " Remove text and balloons"
                        }
                        // The same edit model as With a model; it returns to
                        // its first line after each pick.
                        select {
                            id: "comicRemoveTextModel", class: "comic-remove-model", disabled: busy,
                            title: "The edit model Remove text uses (also used by Lettering's With a model)",
                            onchange: {
                                let workflows = edit_workflows.clone();
                                move |e: FormEvent| {
                                    let value = e.value();
                                    if value == "ideogram" {
                                        crate::generate::use_ideogram_lettering(ui);
                                    } else if value == "open" {
                                        crate::generate::use_open_workflow(ui, crate::generate::WorkflowUse::Lettering);
                                    } else if let Some(w) = value.strip_prefix("mine-").and_then(|id| workflows.iter().find(|w| w.id == id)) {
                                        crate::generate::adopt_lettering(ui, w.nodes.clone(), Some(w.name.clone()));
                                    }
                                }
                            },
                            option { value: "", selected: true, disabled: true, "Model: {remove_model}" }
                            option { value: "ideogram", "Ideogram 4.6 edit (comes with PromptWaffle)" }
                            if !edit_workflows.is_empty() {
                                optgroup { label: "Your edit workflows",
                                    for w in edit_workflows.iter() {
                                        option { key: "{w.id}", value: "mine-{w.id}", "{w.name}" }
                                    }
                                }
                            }
                            option { value: "open", "The workflow open in the Workflow view" }
                        }
                    }
                    }
                    div { class: "comic-step comic-letter-step",
                        span { class: "comic-step-number", "2" }
                        span { class: "comic-step-name", "Lettering" }
                        span { class: "comic-step-hint", "{lettering_state}" }
                    }
                    // Two plain choices, each saying what it does: draw it
                    // yourself as placed, or have a model letter it.
                    div { class: "comic-letter-pair",
                    div { class: "comic-letter-path comic-letter-choice",
                        div { class: "comic-letter-choice-head",
                            Icon { name: "edit-3" }
                            span { class: "comic-letter-path-name", "By hand" }
                        }
                        p { class: "comic-letter-choice-what", "Draws your lettering into the picture exactly as you placed it. Quick, no model." }
                        button {
                            id: "comicPlaceLettering", class: "control-btn",
                            aria_pressed: "{lettering_preview()}",
                            title: if can_letter { "Add lettering on the page and drag each piece where it belongs" }
                                else if !on_render { no_render } else { "This render's lettering is already drawn in. Open the art render to change it." },
                            disabled: busy || history.is_empty(),
                            onclick: move |_| {
                            render_choice.set(None);
                            lettering_preview.set(true);
                            // Lettering is placed on one picture; a comparison would hide it.
                            if lettering_preview() {
                                compare.set(None);
                                full_size.set(false);
                                inspector.set(Inspector::Panel);
                            }
                        },
                            "Open Lettering"
                        }
                        button {
                            id: "comicApplyLetteringBtn", class: "control-btn comic-letter-go",
                            title: apply_why, disabled: busy || apply.is_none(),
                            onclick: {
                                let apply = apply.clone();
                                move |_| {
                                    let Some((id, seed, prompt, plan)) = apply.clone() else { return };
                                    if *applying.peek() { return; }
                                    let page = page.peek().id().to_string();
                                    let image = render_url(&project.peek(), &page, &id);
                                    applying.set(true);
                                    spawn(async move {
                                        let result = crate::comic_lettering::apply(ui, scope.peek().clone(), page, image, &id, plan, prompt, seed).await;
                                        applying.set(false);
                                        // Show the lettered take: the art take left on screen
                                        // still read "words waiting".
                                        match result {
                                            Ok(made) => render_choice.set(Some(made)),
                                            Err(error) => ui.toast("error", error),
                                        }
                                    });
                                }
                            },
                            "Draw as placed"
                        }
                    }
                    div { class: "comic-letter-path comic-model-lettering comic-letter-choice",
                        div { class: "comic-letter-choice-head",
                            Icon { name: "zap" }
                            span { class: "comic-letter-path-name", "With a model" }
                        }
                        p { class: "comic-letter-choice-what", "Draws it as placed, then the model redraws it as real comic lettering: same words, same places." }
                        button {
                            id: "comicLetterWithModel", class: "control-btn comic-letter-go",
                            title: model_why,
                            disabled: busy || lettering_workflow.is_none() || (placed.is_none() && apply.is_none()),
                            onclick: {
                                let (placed, apply) = (placed.clone(), apply.clone());
                                move |_| {
                                    let data = scope.peek().clone();
                                    let page_id = page.peek().id().to_string();
                                    // Already drawn as placed: send that take.
                                    if let Some((id, prompt)) = placed.clone() {
                                        compare.set(Some(id.clone()));
                                        letter_wait.set(Some(id.clone()));
                                        return crate::generate::letter_comic(ui, data, page_id, id, lettering_prompt_for(&page.peek(), &prompt, &shared.peek().lettering_style));
                                    }
                                    // Otherwise draw it as placed first, then send that.
                                    let Some((id, seed, prompt, plan)) = apply.clone() else { return };
                                    if *applying.peek() { return; }
                                    let image = render_url(&project.peek(), &page_id, &id);
                                    applying.set(true);
                                    spawn(async move {
                                        let drawn = crate::comic_lettering::apply(ui, data.clone(), page_id.clone(), image, &id, plan, prompt.clone(), seed).await;
                                        applying.set(false);
                                        match drawn {
                                            Ok(id) => {
                                                compare.set(Some(id.clone()));
                                                letter_wait.set(Some(id.clone()));
                                                crate::generate::letter_comic(ui, data, page_id, id, lettering_prompt_for(&page.peek(), &prompt, &shared.peek().lettering_style));
                                            }
                                            Err(error) => ui.toast("error", error),
                                        }
                                    });
                                }
                            },
                            "Letter with model"
                        }
                        p { class: "comic-letter-model",
                            "Model: {edit_label}"
                            if lettering_workflow.as_deref() != Some(crate::generate::IDEOGRAM_LETTERING) {
                                button {
                                    id: "comicUseIdeogram", class: "control-btn comic-model-pick",
                                    title: "Use the bundled Ideogram 4.6 image-edit workflow. Needs the Ideogram 4.6 Dev models in ComfyUI.",
                                    onclick: move |_| crate::generate::use_ideogram_lettering(ui),
                                    "Use Ideogram 4.6 edit"
                                }
                            }
                        }
                        details { class: "comic-letter-more",
                            summary { "Other model jobs" }
                            button {
                                id: "comicLetteringPassBtn", class: "control-btn",
                                title: pass_why, disabled: busy || pass.is_none() || lettering_workflow.is_none(),
                                onclick: move |_| {
                                    let Some((id, lettering)) = pass.clone() else { return };
                                    crate::generate::letter_comic(ui, scope.peek().clone(), page.peek().id().to_string(), id, lettering)
                                },
                                "Model places it too"
                            }
                            span { class: "comic-letter-more-what", "The model decides where the words go, using each piece's placement note." }
                        }
                    }
                    }
                    if !tiles {
                    div { class: "comic-step comic-review-step",
                        span { class: "comic-step-number", "3" }
                        span { class: "comic-step-name", "Review" }
                        button {
                            id: "comicApproveRender", class: "control-btn comic-step-main",
                            aria_pressed: "{approved}", title: approve_why, disabled: approve.is_none(),
                            onclick: move |_| toggle_approve.call(()),
                            Icon { name: "check" }
                            if approved { " Approved · reopen" } else { " Approve page" }
                        }
                    }
                    }
                }
            }
            if !tiles {
                if let Some((class, words)) = run_note.clone() {
                    p { class: "{class}", role: "status", "{words}" }
                }
            }
        }
    }
}

/// The snap lines a dragged panel's edges sit on, across the page.
fn guide_lines(lines: &[(bool, f64)], width: f64, height: f64) -> Element {
    rsx! {
        for (n, (upright, at)) in lines.iter().copied().enumerate() {
            span { key: "guide{n}", class: if upright { "comic-snap-guide upright" } else { "comic-snap-guide level" },
                style: if upright { format!("left: {}%;", at / width * 100.0) } else { format!("top: {}%;", at / height * 100.0) } }
        }
    }
}

/// Wait until no run of the Generate panel is going.
/// After a run was asked for: Ok when it was sent and ended well, else why not.
/// Panels are sent from a task of their own, a moment after they are asked
/// for, and one after another: it waits for the first and for the last.
async fn generate_outcome(ui: Ui) -> Result<(), String> {
    let going = move || ui.gen.peek().busy() || ui.gen.peek().batch.is_some();
    for _ in 0..15 {
        if going() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    if !going() {
        let why = ui.gen.peek().status.clone();
        return Err(if why.is_empty() { "The run was not sent.".into() } else { why });
    }
    while going() {
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    }
    if ui.gen.peek().failed {
        return Err(ui.gen.peek().status.clone());
    }
    Ok(())
}

/// Run one step of the Assistant's "step by step" on the open comic, through
/// the page store, as the buttons do. What was done, or why not.
async fn run_step(store: PageStore, project: Signal<String>, step: pw_core::assistant::Step) -> Result<String, String> {
    use pw_core::assistant::Step;
    let PageStore { ui, scope, mut page, shared, mut render_choice, mut render_view, mut rail_version, .. } = store;
    let data = scope.peek().clone();
    let Some(number) = step.page() else { return Ok(String::new()) };
    let pages = comic::pages(&data);
    let Some(target) = pages.get(number.wrapping_sub(1)).cloned() else {
        return Err(format!("This comic has {} pages; there is no page {number}.", pages.len()));
    };
    if page.peek().id() != target.id() {
        store.open(target);
    }
    let id = page.peek().id().to_string();
    let order = page.peek().layout.reading_order();
    let panel_index = |panel: usize| order.get(panel.wrapping_sub(1)).copied()
        .ok_or_else(|| format!("Page {number} has {} panels; there is no panel {panel}.", order.len()));
    let busy = || if ui.gen.peek().busy() || ui.gen.peek().batch.is_some() { Err("A run is going already; wait for it or stop it first.".to_string()) } else { Ok(()) };
    let newest = |data: &std::path::Path| comic::renders(data, &id).into_iter().next();
    let mut show = move |render: String| {
        render_choice.set(Some(render));
        render_view.set(Some(true));
    };
    match step {
        Step::Done => Ok(String::new()),
        Step::Open { .. } => Ok(format!("Page {number} is open.")),
        Step::Revise { panel, shot, .. } => {
            let i = panel_index(panel)?;
            {
                let mut p = page.write();
                if p.texts.len() <= i {
                    p.texts.resize(i + 1, String::new());
                }
                p.texts[i] = shot.clone();
            }
            store.save_page();
            Ok(format!("Panel {panel}'s shot is now: {shot}"))
        }
        Step::Generate { .. } => {
            busy()?;
            let now = page.peek().clone();
            if now.panel_by_panel {
                crate::generate::generate_panels(ui, data.clone(), id.clone(), order.clone());
                generate_outcome(ui).await?;
                let (made, _) = page_from_panels(store).await.ok_or("The panels were drawn, but the page could not be made from them.")?;
                show(made);
                return Ok(format!("All {} panels were drawn and made into a new render of the page.", order.len()));
            }
            let people = pw_core::characters::load(&ui.data.peek());
            let prompt = now.prompt(Output::Art, &shared.peek().style, &people)?;
            crate::generate::generate_comic(ui, data.clone(), id.clone(), Output::Art, prompt, now.art_pass(), now.negative_prompt.clone());
            generate_outcome(ui).await?;
            if let Some(render) = newest(&data) {
                show(render.id);
            }
            Ok("A new render of the page was made.".into())
        }
        Step::Redraw { panel, .. } => {
            busy()?;
            let i = panel_index(panel)?;
            if !page.peek().panel_by_panel {
                page.write().panel_by_panel = true;
                store.save_page();
            }
            let before = page.peek().panel_art.iter().find(|art| art.panel == i).and_then(|art| art.chosen.clone());
            crate::generate::generate_panels(ui, data.clone(), id.clone(), vec![i]);
            generate_outcome(ui).await?;
            // The kept try reaches the open page through its own effect.
            for _ in 0..25 {
                if page.peek().panel_art.iter().find(|art| art.panel == i).and_then(|art| art.chosen.clone()) != before {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }
            let (made, _) = page_from_panels(store).await.ok_or("The panel was drawn, but the page could not be made with it.")?;
            show(made);
            Ok(format!("Panel {panel} was drawn again and put on the page: a new render. The page is now drawn panel by panel, with its earlier art under the other panels."))
        }
        Step::Letter { model, .. } => {
            busy()?;
            if model && ui.gen.peek().lettering.is_none() {
                return Err("No lettering model is chosen. In Lettering, choose Use Ideogram 4.6 edit (or an image-edit workflow), then try again.".into());
            }
            let now = page.peek().clone();
            let (render, (prompt, plan)) = comic::renders(&data, &id).into_iter()
                .find_map(|render| now.words_to_draw(&render).filter(|(_, plan)| plan.editable && !plan.panels.is_empty()).map(|words| (render, words)))
                .ok_or("No art take of this page has lettering waiting to be drawn. Place the lettering in the Lettering tab first, or generate the art.")?;
            let image = render_url(&project.peek(), &id, &render.id);
            let made = crate::comic_lettering::apply(ui, data.clone(), id.clone(), image, &render.id, plan, prompt.clone(), render.seed).await?;
            show(made.clone());
            if !model {
                return Ok("The lettering was drawn as placed: a new lettered take.".into());
            }
            let words = lettering_prompt_for(&page.peek(), &prompt, &shared.peek().lettering_style);
            crate::generate::letter_comic(ui, data.clone(), id.clone(), made, words);
            generate_outcome(ui).await?;
            if let Some(render) = newest(&data) {
                show(render.id);
            }
            Ok("The lettering was drawn as placed, then the model redrew it: a new lettered take.".into())
        }
        Step::Check { .. } => {
            let render = newest(&data).ok_or(format!("Page {number} has no render to check yet."))?;
            show(render.id);
            Ok(String::new())
        }
        Step::Approve { .. } => {
            let render = newest(&data).ok_or(format!("Page {number} has no render to approve yet."))?;
            let mut updated = page.peek().clone();
            updated.approve_render(&data, &render.id).and_then(|()| comic::save_page(&data, &updated)).map_err(|e| e.to_string())?;
            page.set(updated);
            show(render.id);
            rail_version.with_mut(|version| *version = version.wrapping_add(1));
            Ok(format!("Page {number}'s newest render is approved."))
        }
    }
}

/// Panel by panel: the render made from the panels, made now when the
/// panels changed since it was last made (on the render shown under them).
/// None when the page is not panel by panel, no panel has art, or making
/// failed (said in a toast). The bool is true when it was just made.
async fn page_from_panels(store: PageStore) -> Option<(String, bool)> {
    let PageStore { mut ui, scope, mut page, render_choice, .. } = store;
    let (data, now) = (scope.peek().clone(), page.peek().clone());
    if !now.panel_by_panel || !now.panel_art.iter().any(|a| a.chosen.is_some()) {
        return None;
    }
    if let Some(made) = comic::made_from_panels(&data, &now) {
        return Some((made, false));
    }
    // Under the panels goes art, never a lettered take: its words would be
    // in the new picture and drawn again by Lettering.
    let all = comic::renders(&data, now.id());
    let art = |id: &String| all.iter().any(|r| &r.id == id && !matches!(r.output, Output::LetteringEdit | Output::LetteringOverlay));
    let base = render_choice.peek().clone().filter(art).or_else(|| now.preferred_render.clone().filter(art))
        .or_else(|| all.iter().find(|r| art(&r.id)).map(|r| r.id.clone()));
    let style = comic::load_comic(&data).style;
    let page_id = now.id().to_string();
    let made = tokio::task::spawn_blocking(move || comic::make_page_from_panels(&data, &now, base.as_deref(), &style))
        .await.unwrap_or_else(|e| Err(e.to_string()));
    match made {
        Ok((render, key)) => {
            if page.peek().id() == page_id {
                page.write().panels_made = Some((render.clone(), key));
                store.save_page();
            }
            ui.gen.write().last_comic_render = Some((page_id, render.clone()));
            Some((render, true))
        }
        Err(why) => {
            ui.toast("error", why);
            None
        }
    }
}

/// The page stage: the tools above the canvas (panel tools in Layout,
/// lettering tools in Lettering, Edit's tools) and the canvas itself.
#[component]
fn ComicStage(
    store: PageStore,
    renders: Memo<Vec<comic::Render>>,
    chosen_id: Option<String>,
    page_id: Memo<String>,
    mut grab: Signal<Option<Grab>>,
    sheet: Signal<Option<std::rc::Rc<MountedData>>>,
    edit_view: Signal<bool>,
    edit_tab: crate::comic_edit::EditState,
    layout: comic::Layout,
    sel: Option<usize>,
    panel_texts: Vec<(usize, usize, String, String)>,
    empty: usize,
    image: Option<String>,
    lettering_stage: Option<comic::LetteringPlan>,
    compared: Option<((String, String), Option<(String, String)>)>,
    readout: String,
    show_render: bool,
    workflow: Option<String>,
    current: String,
    /// This page's art is being made: the run's status line.
    #[props(default)] making: Option<String>,
    project: Signal<String>,
) -> Element {
    let PageStore { mut ui, scope, mut page, mut selected, mut inspector, mut lettering_preview, mut proof_row, mut render_choice, mut render_view, full_size, .. } = store;
    // Panel by panel: each panel's own art over the page, or over white
    // when the page has no render yet; the chosen panel's can be moved.
    let panel_mode = page.read().panel_by_panel && !lettering_preview() && !edit_view();
    let blank_under = panel_mode && page.read().panel_blank;
    let mut panels_box = use_signal(|| None::<std::rc::Rc<MountedData>>);
    // (panel, mouse at the start, its dx and dy then, the frame's size on screen)
    let mut nudge = use_signal(|| None::<(usize, (f64, f64), (f64, f64), (f64, f64))>);
    let (lw, lh) = (layout.width, layout.height);
    let save_page = move || store.save_page();
    let change = move |f: &dyn Fn(&mut Page) -> bool| store.change(f);
    let history = renders.read();
    let chosen = chosen_id.as_ref().and_then(|id| history.iter().find(|render| &render.id == id));
    // Panel by panel goes on art: a lettered take shown here is passed over
    // for the newest art take, as Make page does.
    let lettered = |render: &comic::Render| matches!(render.output, Output::LetteringEdit | Output::LetteringOverlay);
    let image = match chosen {
        Some(render) if panel_mode && lettered(render) => history.iter().find(|r| !lettered(r))
            .map(|r| render_url(&project.peek(), &page.read().id().to_string(), &r.id)),
        _ => image,
    };
    let image = image.filter(|_| !blank_under).or_else(|| panel_mode.then(|| format!(
        "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='{}' height='{}'%3E%3Crect width='100%25' height='100%25' fill='white'/%3E%3C/svg%3E",
        layout.width, layout.height)));
    let zoom = full_size();
    // The same two helpers ComicWorkspace uses for its own reckoning.
    let order = layout.reading_order();
    let number = |i: usize| order.iter().position(|&o| o == i).map_or(0, |n| n + 1);
    let editable_art = |render: &&comic::Render| page.read().lettering_plan(render).is_some_and(|plan| plan.editable);
    let mut start = move |e: MouseEvent, panel: usize, edges: Option<[bool; 4]>| {
        e.stop_propagation();
        selected.set(Some(panel));
        let at = e.client_coordinates();
        let rect = page.peek().layout.panels[panel];
        // Held at once, so letting go always ends it; it moves nothing until
        // the sheet's size on screen is known (scale 0 till then).
        let held = Grab { panel, edges, mouse: (at.x, at.y), start: rect, scale: 0.0 };
        grab.set(Some(held));
        // On the art, panel by panel, the page is the art's own box.
        let on_art = if panel_mode && show_render { panels_box.peek().clone() } else { None };
        let Some(el) = on_art.or_else(|| sheet.peek().clone()) else { return };
        spawn(async move {
            if let Ok(r) = el.get_client_rect().await {
                if r.width() > 0.0 && *grab.peek() == Some(held) {
                    let scale = page.peek().layout.width / r.width();
                    grab.set(Some(Grab { scale, ..held }));
                }
            }
        });
    };
    rsx! {
        div { class: "comic-layout-tools", aria_label: "Panel tools",
            if lettering_preview() && lettering_stage.as_ref().is_none_or(|plan| !plan.editable) {
                div { class: "comic-lettering-source-note",
                    p { class: "comic-hint",
                        if image.is_none() { "Lettering needs page art. Make it on the Page tab under Art, or import a picture there; your lettering stays and goes on top." }
                        else if history.iter().find(|r| Some(&r.id) == chosen_id.as_ref()).is_some_and(|r| matches!(r.output, Output::LetteringEdit | Output::LetteringOverlay)) {
                            "This take is already lettered. To change its words, letter an art take again."
                        }
                        else { "This take can’t be edited on the current layout. Choose an editable art take below." }
                    }
                    if image.is_none() {
                        button { class: "control-btn",
                            onclick: move |_| { lettering_preview.set(false); render_view.set(Some(true)); },
                            "Go to Art"
                        }
                    } else if let Some(art) = history.iter().find(editable_art) {
                        button { class: "control-btn", onclick: {
                            let id = art.id.clone();
                            move |_| { render_choice.set(Some(id.clone())); proof_row.set(None); }
                        }, "Switch to editable art" }
                    }
                }
            }
            if lettering_preview() && lettering_stage.as_ref().is_some_and(|plan| plan.editable) {
                crate::comic_lettering::LetteringQuick {
                    page, chosen: proof_row(),
                    save: move |_| save_page(),
                    more: move |_| {
                        inspector.set(Inspector::Panel);
                        let _ = document::eval("requestAnimationFrame(() => { const r = document.querySelector('.comic-lettering-row.proof-selected'); r?.querySelector('details')?.setAttribute('open', ''); r?.scrollIntoView({block: 'start'}); })");
                    },
                }
            }
            if edit_view() {
                if image.is_some() {
                    crate::comic_edit::EditOptions { edit: edit_tab }
                } else {
                    p { class: "comic-hint", "Edit needs page art. Generate or import art in the Page tab first." }
                }
            }
            if !lettering_preview() && !edit_view() {
                div { class: "comic-row comic-page-tools",
                    div { class: "comic-view-toggle comic-frames-art", role: "group", aria_label: "Show the page as",
                        button { id: "comicFramesBtn", class: "control-btn", aria_pressed: "{!show_render}",
                            title: "The panel frames, to draw and split them",
                            onclick: move |_| render_view.set(Some(false)), "Frames" }
                        button { id: "comicArtBtn", class: "control-btn", aria_pressed: "{show_render}",
                            disabled: chosen.is_none() && !page.read().panel_by_panel,
                            title: if chosen.is_some() { "The chosen render, to see the art before lettering" } else if page.read().panel_by_panel { "The page with each panel's own art" } else { "No art yet: Generate page first" },
                            onclick: move |_| render_view.set(Some(true)), "Art" }
                    }
                    button { id: "comicSnapBtn", class: "control-btn", aria_pressed: "{(store.snap)()}",
                        title: "Snap panel edges to the page margin and to other panels while you drag them; off to place them freely, across other panels too (Alt skips it for one drag)",
                        onclick: move |_| { let mut snap = store.snap; snap.toggle(); },
                        if (store.snap)() { "Snap on" } else { "Snap off" } }
                    button { id: "comicResetPanelsBtn", class: "control-btn",
                        title: "Put the panels back where this page's layout first had them (Undo brings yours back)",
                        onclick: move |_| {
                            let mut ui = store.ui;
                            let original = page.peek().original_panels(&scope.peek());
                            match original {
                                Some(panels) => {
                                    store.change(&|p| { p.layout.panels = panels.clone(); true });
                                    ui.toast("info", "Panels back where the layout first had them. Undo brings yours back.");
                                }
                                // A split, added or deleted panel: Reset moves frames,
                                // it does not join or bring back panels (their words).
                                None => match page.peek().original_count() {
                                    Some(first) => ui.toast("info", format!(
                                        "The layout first had {first} panel{}; the page has {} now. Reset only moves panels: Undo takes back a split or a new panel.",
                                        if first == 1 { "" } else { "s" }, page.peek().layout.panels.len())),
                                    None => ui.toast("info", "The panels are where the layout first had them."),
                                },
                            }
                        },
                        Icon { name: "rotate-ccw" } " Reset panels" }
                    button { id: "comicFitPanelsBtn", class: "control-btn",
                        disabled: chosen.is_none(),
                        title: "Find the panels the model drew in the render shown and move the page's frames onto them (Undo or Reset panels bring them back)",
                        onclick: {
                            let render = chosen.map(|r| r.id.clone());
                            move |_| {
                                let mut ui = store.ui;
                                let Some(render) = render.clone() else { return };
                                let (data, page_id) = (scope.peek().clone(), page.peek().id().to_string());
                                spawn(async move {
                                    let found = tokio::task::spawn_blocking(move || {
                                        let (file, _) = comic::render_image(&data, &page_id, &render).ok_or("The render is missing")?;
                                        comic::find_panels(&file)
                                    }).await.unwrap_or_else(|e| Err(e.to_string()));
                                    let (w, h, found) = match found {
                                        Ok(found) => found,
                                        Err(why) => return ui.toast("error", why),
                                    };
                                    let have = page.peek().layout.panels.len();
                                    // One region over nearly all the picture is no
                                    // panel at all: no gutters were found (art to the
                                    // edges, or panels whose art runs together).
                                    if found.len() <= 1 && found.iter().map(|r| r.w * r.h).sum::<f64>() >= 0.9 * f64::from(w) * f64::from(h) {
                                        return ui.toast("info", "No gutters found in this render: its panels run together or reach the edges. Nothing moved.");
                                    }
                                    let fitted = page.peek().layout.fitted_to(&found, f64::from(w), f64::from(h));
                                    match fitted {
                                        Some(panels) => {
                                            let made = panels.len();
                                            store.change(&|p| { p.layout.panels = panels.clone(); true });
                                            ui.toast("info", if made == have { format!("Frames moved onto the {have} panels in this render.") }
                                                else { format!("This page's one frame is now the {made} panels found in its render.") });
                                        }
                                        None => ui.toast("info", format!(
                                            "Found {} panel{} in this render; the page has {have}. Nothing moved: where art runs across a gutter the panels join.",
                                            found.len(), if found.len() == 1 { "" } else { "s" })),
                                    }
                                });
                            }
                        },
                        Icon { name: "maximize" } " Fit to render" }
                    if show_render {
                        span { class: "comic-hint",
                            if page.read().panel_by_panel { "Drag a corner or edge of the chosen panel to resize it; Frames for the rest." }
                            else { "Switch to Frames to change the panels." } }
                    }
                }
            }
            if !show_render && !lettering_preview() && !edit_view() {
                div { class: "comic-row",
                    button {
                        id: "comicAddPanelBtn",
                        class: "control-btn",
                        title: "Add a panel in the middle of the page",
                        onclick: move |_| {
                            let i = page.write().add();
                            selected.set(Some(i));
                            save_page();
                        },
                        Icon { name: "plus" }
                        " "
                        span { "Add panel" }
                    }
                    button {
                        id: "comicSplitAcrossBtn",
                        class: "control-btn",
                        title: "Split the selected panel into two side by side",
                        disabled: sel.is_none(),
                        onclick: move |_| {
                            if let Some(i) = sel {
                                if !change(&|p| p.split(i, true)) {
                                    ui.toast("error", "That panel is too narrow to split");
                                }
                            }
                        },
                        Icon { name: "columns" }
                        " "
                        span { "Split left/right" }
                    }
                    button {
                        id: "comicSplitDownBtn",
                        class: "control-btn",
                        title: "Split the selected panel into two, one over the other",
                        disabled: sel.is_none(),
                        onclick: move |_| {
                            if let Some(i) = sel {
                                if !change(&|p| p.split(i, false)) {
                                    ui.toast("error", "That panel is too short to split");
                                }
                            }
                        },
                        Icon { name: "server" }
                        " "
                        span { "Split top/bottom" }
                    }
                    button {
                        id: "comicRemovePanelBtn",
                        class: "control-btn",
                        title: "Remove the selected panel",
                        disabled: sel.is_none(),
                        onclick: move |_| {
                            if let Some(i) = sel {
                                selected.set(None);
                                change(&|p| {
                                    p.remove(i);
                                    true
                                });
                            }
                        },
                        Icon { name: "trash-2" }
                        " "
                        span { "Remove" }
                    }
                }
                p { class: "comic-readout", role: "status", "{readout}" }
            }
        }
        div { id: "comicCanvas", class: if zoom && show_render { "comic-stage actual-size" } else { "comic-stage" },
            if let Some(status) = making.as_ref().filter(|_| !lettering_preview() && !edit_view()) {
                div { class: "comic-stage-making", role: "status",
                    div { class: "comic-stage-making-card",
                        div { class: "comic-edit-spinner now" }
                        p { if panel_mode { "Making a panel's art. It goes in its frame when it is done." } else { "Making this page's art. The picture shows here when it is done." } }
                        if !status.is_empty() { p { class: "comic-compare-status", "{status}" } }
                    }
                }
            }
            if show_render {
                if let Some(src) = &image {
                    if let Some(((left, left_label), right)) = &compared {
                        div { class: "comic-compare",
                            figure {
                                figcaption { "{left_label}" }
                                img { src: "{left}", alt: "{left_label}" }
                            }
                            if let Some((right, right_label)) = right {
                                figure {
                                    figcaption { "{right_label}" }
                                    img { src: "{right}", alt: "{right_label}" }
                                }
                            } else {
                                figure { class: "comic-compare-wait", role: "status",
                                    figcaption { "Model lettered (coming)" }
                                    div { class: "comic-compare-waiting",
                                        div { class: "comic-edit-spinner now" }
                                        p { "The model is lettering this page. Its answer shows here when it is done." }
                                        p { class: "comic-compare-status", "{ui.gen.read().status}" }
                                    }
                                }
                            }
                        }
                    } else {
                        div { class: "comic-stage-fit",
                            img { id: "comicRenderImage", src: "{src}", alt: "Rendered comic page: {current}" }
                            if !zoom && !lettering_preview() && !edit_view() && compared.is_none() {
                                div {
                                    class: match (inspector() == Inspector::Panel, panel_mode) {
                                        (_, true) => "comic-render-panels picking panel-art-mode",
                                        (true, false) => "comic-render-panels picking",
                                        _ => "comic-render-panels",
                                    },
                                    style: "--comic-ratio: {layout.width / layout.height}; --comic-page-width: {layout.width}px;",
                                    // Also the sheet the frame handles measure, in panel by panel.
                                    onmounted: move |e| panels_box.set(Some(e.data())),
                                    onmousemove: move |e| {
                                        let Some((i, (x0, y0), (dx, dy), (fw, fh))) = *nudge.peek() else { return };
                                        let at = e.client_coordinates();
                                        let mut page = page;
                                        let mut p = page.write();
                                        let art = p.panel_art_mut(i);
                                        art.dx = (dx + (at.x - x0) / fw.max(1.0)).clamp(-2.0, 2.0);
                                        art.dy = (dy + (at.y - y0) / fh.max(1.0)).clamp(-2.0, 2.0);
                                    },
                                    onmouseup: move |_| if nudge.peek().is_some() { nudge.set(None); save_page(); },
                                    onmouseleave: move |_| if nudge.peek().is_some() { nudge.set(None); save_page(); },
                                    {guide_lines(&store.guides.read(), layout.width, layout.height)}
                                    for (i, p) in layout.panels.iter().copied().enumerate() {
                                        {
                                        let art = page.read().panel_art(i).filter(|_| panel_mode).and_then(|a| {
                                            let (id, _, _) = a.chosen.as_ref()?;
                                            let (x, y, w, h) = a.place(p.w, p.h)?;
                                            Some((format!("/comic-render/panel/{}/{}/{id}", project.peek(), page_id.peek()),
                                                format!("left: {}%; top: {}%; width: {}%; height: {}%;", x / p.w * 100.0, y / p.h * 100.0, w / p.w * 100.0, h / p.h * 100.0)))
                                        });
                                        let movable = art.is_some() && sel == Some(i);
                                        rsx! {
                                        button {
                                            key: "{i}",
                                            class: match (sel == Some(i), movable) {
                                                (true, true) => "comic-render-panel selected movable",
                                                (true, false) => "comic-render-panel selected",
                                                _ => "comic-render-panel",
                                            },
                                            aria_label: "Panel {number(i)}",
                                            title: if movable { "Panel {number(i)}: drag to move its art in the frame, wheel to zoom" } else { "Panel {number(i)}: edit its shot and lettering" },
                                            style: "left: {p.x / layout.width * 100.0}%; top: {p.y / layout.height * 100.0}%; width: {p.w / layout.width * 100.0}%; height: {p.h / layout.height * 100.0}%;",
                                            onclick: move |_| {
                                                selected.set(Some(i));
                                                proof_row.set(None);
                                                inspector.set(Inspector::Panel);
                                            },
                                            onmousedown: move |e| {
                                                if !movable { return }
                                                e.prevent_default();
                                                let at = e.client_coordinates();
                                                let (dx, dy) = page.peek().panel_art(i).map_or((0.0, 0.0), |a| (a.dx, a.dy));
                                                let Some(el) = panels_box.peek().clone() else { return };
                                                spawn(async move {
                                                    if let Ok(r) = el.get_client_rect().await {
                                                        nudge.set(Some((i, (at.x, at.y), (dx, dy), (r.width() * p.w / lw, r.height() * p.h / lh))));
                                                    }
                                                });
                                            },
                                            onwheel: move |e| {
                                                if !movable { return }
                                                e.prevent_default();
                                                let up = e.delta().strip_units().y < 0.0;
                                                let mut page = page;
                                                {
                                                    let mut p = page.write();
                                                    let art = p.panel_art_mut(i);
                                                    art.zoom = (art.zoom * if up { 1.1 } else { 1.0 / 1.1 }).clamp(0.2, 5.0);
                                                }
                                                save_page();
                                            },
                                            if let Some((src, style)) = art {
                                                div { class: "comic-panel-art", img { src: "{src}", alt: "", draggable: "false", style: "{style}" } }
                                            }
                                            span { "{number(i)}" }
                                            // Panel by panel: the chosen frame can be resized here too.
                                            if panel_mode && sel == Some(i) {
                                                // The whole of each side is a grip, not only its square.
                                                for (dir, edges) in HANDLES.into_iter().filter(|(d, _)| d.len() == 1) {
                                                    span { key: "edge{dir}", class: "comic-edge {dir}",
                                                        onclick: move |e| e.stop_propagation(),
                                                        onmousedown: move |e| start(e, i, Some(edges)) }
                                                }
                                                for (dir, edges) in HANDLES {
                                                    span { key: "{dir}", class: "comic-handle {dir}", title: "Drag to resize this panel's frame",
                                                        onclick: move |e| e.stop_propagation(),
                                                        onmousedown: move |e| start(e, i, Some(edges)) }
                                                }
                                            }
                                        }
                                        }
                                        }
                                    }
                                }
                            }
                            if let Some(plan) = lettering_stage.as_ref().filter(|_| lettering_preview()) {
                                crate::comic_lettering::LetteringPreview {
                                    key: "{src}",
                                    plan: plan.clone(),
                                    page,
                                    save: move |_| save_page(),
                                    removed: move |_| proof_row.set(None),
                                    select: move |(panel, row)| {
                                        selected.set(Some(panel));
                                        inspector.set(Inspector::Panel);
                                        proof_row.set(Some((panel, row)));
                                    }
                                }
                            }
                            if edit_view() {
                                crate::comic_edit::EditCanvas {
                                    key: "{src}",
                                    plan: crate::comic_edit::EditPlan {
                                        width: layout.width, height: layout.height,
                                        panels: layout.panels.iter().enumerate().map(|(i, p)| crate::comic_edit::EditPanel { x: p.x, y: p.y, w: p.w, h: p.h, shot: page.read().text(i).trim().to_string() }).collect(),
                                    },
                                    edit: edit_tab,
                                    target: crate::comic_edit::Target {
                                        data: scope.peek().clone(),
                                        page: page_id.peek().clone(),
                                        render: chosen.map(|r| r.id.clone()).unwrap_or_default(),
                                    },
                                }
                                crate::comic_edit::EditTools {}
                                div { class: "comic-edit-side",
                                    div { class: "pw-split", "data-split": "editSide", title: "Drag to resize Fix and Layers; double-click for the usual width" }
                                    crate::comic_edit::EditFix { edit: edit_tab }
                                    crate::comic_edit::EditLayers { edit: edit_tab }
                                }
                            }
                        }
                    }
                } else {
                    div { class: "comic-stage-fit",
                        div { class: "comic-guide",
                            h3 { "No picture of this page yet" }
                            ol {
                                li { "Describe each panel under " strong { "Panel" } ", and set the comic's look under " strong { "Page" } "." }
                                li {
                                    "Choose the ComfyUI workflow that makes the art."
                                    if workflow.is_none() {
                                        for (index, (name, what, _)) in crate::generate::ART_WORKFLOWS.into_iter().enumerate() {
                                            button { id: "comicUseBundled{index}", class: "control-btn", title: "{what}. Needs its models in ComfyUI.",
                                                onclick: move |_| crate::generate::use_bundled_art(ui, index), "Use {name}" }
                                        }
                                        button { class: "control-btn", onclick: move |_| ui.gen.write().open = true, "Choose another" }
                                    }
                                }
                                li { "Press " strong { "Generate page" } ". The picture appears here and is kept with the page." }
                            }
                        }
                    }
                }
            } else {
                div { class: "comic-stage-fit",
                // Nothing is written on the page yet: say where to start.
                if !panel_texts.is_empty() && empty == panel_texts.len() {
                    p { id: "comicEmptyHint", class: "comic-empty-hint",
                        "Click a panel and say what it shows. Or let "
                        strong { "Start ▸ Import script" }
                        " fill the pages from a script."
                    }
                }
                div {
                    class: "comic-sheet",
                    style: "--comic-ratio: {layout.width / layout.height};",
                    onmounted: move |e| sheet.set(Some(e.data())),
                    onmousedown: move |_| selected.set(None),
                    {guide_lines(&store.guides.read(), layout.width, layout.height)}
                    for (i, p) in layout.panels.iter().copied().enumerate() {
                        div {
                            key: "{i}",
                            class: if sel == Some(i) { "comic-panel selected" } else { "comic-panel" },
                            "data-panel-index": "{i}",
                            style: "left: {p.x / layout.width * 100.0}%; top: {p.y / layout.height * 100.0}%; width: {p.w / layout.width * 100.0}%; height: {p.h / layout.height * 100.0}%;",
                            onmousedown: move |e| {
                                proof_row.set(None);
                                inspector.set(Inspector::Panel);
                                start(e, i, None);
                            },
                            span { class: "comic-panel-number", "{number(i)}" }
                            {
                                let shot = page.read().text(i).trim().to_string();
                                let letters = page.read().lettering(i).iter().filter(|row| !row.text.trim().is_empty()).count();
                                rsx! {
                                    if !shot.is_empty() {
                                        span { class: "comic-panel-shot", "{shot}" }
                                    }
                                    if letters > 0 {
                                        span { class: "comic-panel-letters", title: "Lettering rows in this panel",
                                            Icon { name: "message-square" }
                                            " {letters}"
                                        }
                                    }
                                }
                            }
                            if sel == Some(i) {
                                for (dir, edges) in HANDLES.into_iter().filter(|(d, _)| d.len() == 1) {
                                    span { key: "edge{dir}", class: "comic-edge {dir}", onmousedown: move |e| start(e, i, Some(edges)) }
                                }
                                for (dir, edges) in HANDLES {
                                    span {
                                        key: "{dir}",
                                        class: "comic-handle {dir}",
                                        onmousedown: move |e| start(e, i, Some(edges)),
                                    }
                                }
                            }
                        }
                    }
                }
            }
            }
        }
    }
}

#[component]
fn ComicWorkspace(project_id: String, switch: EventHandler<String>) -> Element {
    let mut ui = use_context::<Ui>();
    use_drop(move || crate::characters::close_comic_editor(ui));
    // The first time the Comic view is shown, its tour opens by itself.
    use_hook(move || {
        if !pw_core::state::load_startup_state(&ui.data.peek()).comic_tutorial_shown {
            spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(700)).await;
                if ui.tour.peek().is_none() {
                    crate::tutorial::start_comic(ui);
                }
            });
        }
    });
    let project_id = use_hook(|| project_id);
    let project = use_signal(|| project_id);
    let scope = use_memo(move || comic_projects::data_for(&ui.data.read(), &project.read()).unwrap_or_else(|| ui.data.peek().clone()));
    let mut new_title = use_signal(String::new);
    let mut creating = use_signal(|| false);
    let mut renaming = use_signal(|| false);
    let mut menu = use_signal(|| false);
    let mut importing = use_signal(|| false);
    let mut trash_open = use_signal(|| false);
    let exporting = use_signal(|| false);
    let mut rail_version = use_signal(|| 0u32);
    let mut faces_tried = use_signal(std::collections::HashSet::<String>::new);
    let workflow_version = use_signal(|| 0u32);
    // Read so a rename (its box closing) draws the new title.
    renaming.read();
    let projects = comic_projects::list(&ui.data.peek());
    let title = projects.iter().find(|(id, _)| id == &*project.peek()).map(|(_, name)| name.clone()).unwrap_or_default();
    let original = *project.peek() == comic_projects::DEFAULT;
    let mut page = use_signal(|| comic::load_page(&scope.peek()));
    let output = use_signal(|| Output::Art);
    let mut shared = use_signal(|| comic::load_comic(&scope.peek()));
    let page_names = move || -> Vec<(String, String)> {
        comic::pages(&scope.peek()).into_iter().map(|p| (p.name.clone(), p.id().to_string())).collect()
    };
    let mut names = use_signal(page_names);
    let page_name = use_signal(|| page.peek().name.clone());
    let mut layouts = use_signal(|| comic::layouts(&ui.data.peek()));
    // The starting layouts follow the page's shape: rows for a strip, a
    // stack for a tall scroll.
    let page_size = use_memo(move || { let p = page.read(); (p.layout.width as u32, p.layout.height as u32) });
    use_effect(move || {
        let (width, height) = page_size();
        layouts.set(comic::layouts_for(&ui.data.peek(), width as f64, height as f64));
    });
    // The library's characters, read again whenever the library changes
    // (the Character Builder reloads the tree when it saves).
    let people = use_memo(move || {
        ui.tree.read();
        pw_core::characters::load(&ui.data.read())
    });
    let selected = use_signal(|| None::<usize>);
    let mut grab = use_signal(|| None::<Grab>);
    let name = use_signal(|| page.peek().layout.name.clone());
    let sheet: Signal<Option<std::rc::Rc<MountedData>>> = use_signal(|| None);
    // No inspector tabs any more: panel picking on the art is always on.
    let inspector = use_signal(|| Inspector::Panel);
    // The Page tab's folded sections that are open: layout, look, cast, chapter.
    let folds = use_signal(|| [crate::ui::test_open("comic-open"); 4]);
    let mut render_view = use_signal(|| None::<bool>);
    let mut render_choice = use_signal(|| None::<String>);
    let full_size = use_signal(|| false);
    let applying = use_signal(|| false);
    let mut lettering_preview = use_signal(|| false);
    // Every page at once, in place of the canvas.
    let mut final_proof = use_signal(|| false);
    // Start: the comics, this comic's setup and book details, export.
    let mut start_view = ui.comic_start;
    // The Edit tab: select part of a take and change it.
    let edit_view = use_signal(|| false);
    // Edit hides the inspector to give the page room; this brings it back.
    let edit_tab = crate::comic_edit::use_edit_state();
    let mut style_lab = ui.comic_style_lab;
    // The take held on the left while another is looked at beside it.
    let mut compare = use_signal(|| None::<String>);
    let mut letter_wait = use_signal(|| None::<String>);
    // A run that ends (done, failed or stopped) ends the wait.
    let mut was_busy = use_signal(|| false);
    use_effect(move || {
        let busy = ui.gen.read().busy();
        if *was_busy.peek() && !busy { letter_wait.set(None); }
        was_busy.set(busy);
    });
    // Undo for the open page: what it was before each saved change. Changes
    // that follow each other within a moment (typing) are one step.
    let undo = use_signal(Vec::<Page>::new);
    let redo = use_signal(Vec::<Page>::new);
    let last_saved = use_signal(|| page.peek().clone());
    let last_push = use_signal(|| None::<std::time::Instant>);
    let mut proof_row = use_signal(|| None::<(usize, usize)>);
    // Escape, when nothing else is on top (tutorial::close_top): the Comic
    // menu or its name box closes; otherwise one step back out of Compare,
    // Place lettering (the picked row first) or Final proof.
    let back = use_callback(move |typing: bool| {
        if *menu.peek() || *creating.peek() || *renaming.peek() {
            menu.set(false);
            creating.set(false);
            renaming.set(false);
            new_title.set(String::new());
        } else if typing {
            return false;
        } else if compare.peek().is_some() {
            compare.set(None);
        } else if *lettering_preview.peek() {
            if proof_row.peek().is_some() { proof_row.set(None) } else { lettering_preview.set(false) }
        } else if *start_view.peek() {
            start_view.set(false);
        } else if *style_lab.peek() {
            style_lab.set(false);
        } else if *final_proof.peek() {
            final_proof.set(false);
        } else {
            return false;
        }
        true
    });
    let mut escape = ui.comic_escape;
    use_hook(|| escape.set(Some(back)));
    // Another comic's view may have taken its place already.
    use_drop(move || if *escape.peek() == Some(back) { escape.set(None) });
    let custom_styles = use_signal(|| match comic_styles::custom(&scope.peek()) {
        Ok(styles) => styles,
        Err(problem) => {
            ui.toast("error", format!("Could not read lettering styles: {problem}"));
            Vec::new()
        }
    });
    use_effect(move || {
        if let Some((panel, row)) = proof_row() {
            let _ = document::eval(&format!(
                "requestAnimationFrame(() => document.querySelector('[data-lettering-row=\"{panel}-{row}\"]')?.scrollIntoView({{block:'nearest'}}));"
            ));
        }
    });

    let page_id = use_memo(move || page.read().id().to_string());
    let last_render = use_memo(move || ui.gen.read().last_comic_render.clone());
    let mut seen = use_signal(|| last_render.peek().clone());
    let renders = use_memo(move || {
        last_render.read();
        rail_version.read();
        comic::renders(&scope.read(), &page_id.read())
    });
    // Page and layout files that are there but cannot be read: said under
    // the page count, so a page that is not listed is not taken for deleted.
    let unreadable = use_memo(move || {
        rail_version.read();
        names.read();
        comic::unreadable(&scope.read())
    });
    let page_rail = use_memo(move || {
        last_render.read();
        rail_version.read();
        let data = scope.read();
        let records: std::collections::HashMap<_, _> = comic::pages(&data).into_iter()
            .map(|p| (p.id().to_owned(), p)).collect();
        names.read().iter().map(|(name, id)| {
            let history = comic::renders(&data, id);
            let record = records.get(id);
            let thumb = record.and_then(|p| p.preferred_render.as_deref())
                .and_then(|wanted| history.iter().find(|r| r.id == wanted))
                .or_else(|| history.first()).map(|r| render_url(&project.peek(), id, &r.id));
            let approved = record.and_then(Page::approved_render).is_some_and(|render| {
                history.iter().any(|entry| entry.id == render)
                    && comic::render_image(&data, id, render).is_some()
            });
            let chapter = record.map(|p| p.chapter.trim().to_owned()).unwrap_or_default();
            (name.clone(), thumb, approved, chapter)
        }).collect::<Vec<_>>()
    });
    use_effect(move || {
        let done = last_render();
        if *seen.peek() != done {
            seen.set(done.clone());
            if done.as_ref().is_some_and(|(id, _)| id == page.peek().id()) && grab.peek().is_none() {
                let next = done.as_ref().map(|(_, id)| id.clone());
                // While two takes are compared, a new one shows on the right
                // (the model's lettering), editable or not.
                let can_select = !*lettering_preview.peek() || compare.peek().is_some() || next.as_ref().is_some_and(|id| {
                    comic::renders(&scope.peek(), page.peek().id()).iter().any(|render| {
                        &render.id == id && page.peek().lettering_plan(render).is_some_and(|plan| plan.editable)
                    })
                });
                if can_select { render_choice.set(next); }
                if *render_view.peek() != Some(false) {
                    render_view.set(Some(true));
                }
            }
        }
    });

    let snap = use_signal(|| true);
    let guides = use_signal(Vec::new);
    let store = PageStore { ui, scope, page, shared, names, page_name, name, selected, render_choice, render_view, compare, letter_wait, full_size, lettering_preview, inspector, proof_row, undo, redo, last_saved, last_push, rail_version, snap, guides };
    // Edit's Use this one: that take becomes the page's preferred one, so
    // Lettering, the Pages list and the book open on it.
    use_effect(move || {
        let Some((page_for, render)) = ui.gen.read().prefer_comic_render.clone() else { return };
        let mut ui = ui;
        ui.gen.write().prefer_comic_render = None;
        let mut page = page;
        if page.peek().id() != page_for {
            return;
        }
        page.write().preferred_render = Some(render.clone());
        render_choice.clone().set(Some(render));
        store.save_page();
        rail_version.clone().with_mut(|v| *v = v.wrapping_add(1));
    });
    // A panel try just kept (already in the page's file): into the open page.
    use_effect(move || {
        let Some((page_for, panel, id, w, h)) = ui.gen.read().panel_try.clone() else { return };
        let mut ui = ui;
        ui.gen.write().panel_try = None;
        let mut page = page;
        if page.peek().id() != page_for {
            return;
        }
        {
            let mut p = page.write();
            let art = p.panel_art_mut(panel);
            if !art.tries.contains(&id) { art.tries.push(id.clone()) }
            art.chosen = Some((id, w, h));
        }
        store.save_page();
    });
    let save_page = move || store.save_page();
    let save_shared = move || store.save_shared();
    let choose_page = move |chosen: &str| store.choose_page(chosen);
    // A revision the Assistant wrote for this page: its words go on the page
    // through the same save as a hand edit, so Undo takes it back.
    use_effect(move || {
        let Some((id, revised, turn)) = ui.page_revision.cloned() else { return };
        ui.page_revision.set(None);
        if page.peek().id() != id {
            return ui.toast("error", "Open the page this revision was written for, then apply it again.");
        }
        let result = pw_core::comic_script::revise(&mut page.write(), &revised);
        match result {
            Ok(()) => {
                save_page();
                crate::assistant::applied(ui, turn);
                ui.toast("success", "Page revised. Undo puts it back.");
            }
            Err(e) => ui.toast("error", e),
        }
    });

    // A step the Assistant's user pressed Go on: run it here, with the page
    // store, and say what came of it.
    use_effect(move || {
        let Some((run, step)) = ui.agent_step.cloned() else { return };
        ui.agent_step.set(None);
        spawn(async move {
            let outcome = run_step(store, project, step).await;
            ui.agent_done.set(Some((run, outcome)));
        });
    });

    let layout = page.read().layout.clone();
    let order = layout.reading_order();
    let number = |i: usize| order.iter().position(|&o| o == i).map_or(0, |n| n + 1);
    let sel = selected().filter(|&i| i < layout.panels.len()).or_else(|| order.first().copied());
    let listed = layouts.read().iter().find(|l| l.name == layout.name).cloned();
    let edited = listed.as_ref().is_some_and(|l| l.panels != layout.panels);
    let typed = name.read().trim().to_string();
    let can_delete = comic::is_saved(&ui.data.peek(), &typed);
    let places = layout.places();
    let panel_texts: Vec<(usize, usize, String, String)> = order
        .iter()
        .enumerate()
        .map(|(n, &i)| (i, n + 1, places[i].clone(), page.read().text(i).to_string()))
        .collect();
    let mode = output();
    let (art_text, art_sfx) = (page.read().art_text, page.read().art_sfx);
    let art_only = !art_text && !art_sfx;
    let page_negative = page.read().negative_prompt.clone();
    // Read again when Stop using this setup moves the file aside.
    workflow_version.read();
    let adopted_workflow = pw_core::comfy::StyleSetup::load(&scope.peek().join("style-lab/active-workflow.json"));
    let workflow_negative = if let Some(setup) = &adopted_workflow {
        setup.prompt_target().and_then(|target| pw_core::comfy::negative_target(&setup.nodes, &target))
            .and_then(|target| setup.nodes[&target.node]["inputs"][&target.input].as_str().map(str::to_owned))
    } else {
        ui.gen.read().workflow_negative_prompt().map(str::to_owned)
    };
    let prompt = page.read().prompt(mode, &shared.read().style, &people.read());
    let can_output = prompt.as_ref().is_ok_and(|text| !text.is_empty());
    let (generating, workflow, lettering_workflow, seed, seed_mode, comic_run, can_cancel, gen_status, gen_failed) = {
        let g = ui.gen.read();
        let comic_run = g.comic_page.as_deref().is_some_and(|id| id == page.read().id());
        let lettering = g.lettering.as_ref().map(|edit| edit.name.clone().unwrap_or_else(|| "Unnamed edit workflow".into()));
        (g.busy() || g.batch.is_some(), g.workflow_label(), lettering, g.settings.seed, g.settings.seed_mode,
            comic_run, comic_run && g.cancellable(), g.status.clone(), g.failed)
    };
    let generating = generating || applying();
    let batch = ui.gen.read().batch;
    let words = prompt.as_ref().map_or(0, |text| text.split_whitespace().count());
    let empty = panel_texts.iter().filter(|p| p.3.trim().is_empty()).count();
    let prompt_meta = match (mode, empty) {
        (Output::Moss, _) => format!("{} × {} px", layout.width, layout.height),
        (Output::LetteringEdit, _) | (_, 0) => format!("{words} words"),
        (_, 1) => format!("{words} words · 1 panel has no text"),
        (_, n) => format!("{words} words · {n} panels have no text"),
    };
    // The page's characters: id, name, look, portrait, note; None for the
    // look when the character is no longer in the library.
    let cast: Vec<(String, String, Option<String>, Option<String>, String)> = page
        .read()
        .cast
        .iter()
        .map(|c| match people.read().iter().find(|p| p.id() == c.id) {
            Some(p) => (
                c.id.clone(),
                p.get("name").to_string(),
                Some(comic::look(p)),
                Some(p.display_image_path()).filter(|i| !i.is_empty()).and_then(|i| crate::images::portrait_url(&ui.data.peek(), i)),
                c.note.clone(),
            ),
            None => (c.id.clone(), "Deleted character".to_string(), None, None, c.note.clone()),
        })
        .collect();
    let offered: Vec<(String, String, String)> = people
        .read()
        .iter()
        .filter(|p| page.read().cast.iter().all(|c| c.id != p.id()))
        .map(|p| (p.id().to_string(), p.get("name").to_string(), p.project_id().to_string()))
        .collect();
    let project_key = project.read().clone();
    let mut cast_folders = projects.clone();
    cast_folders.insert(0, (String::new(), "Shared characters".into()));
    cast_folders.sort_by_key(|(id, _)| if *id == project_key { 0 } else if id.is_empty() { 1 } else { 2 });
    let mut cast_choices = Vec::new();
    let mut other_choices = Vec::new();
    for (id, name, folder) in offered {
        if let Some(index) = cast_folders.iter().position(|(key, _)| *key == folder) {
            cast_choices.push((index, id, name));
        } else {
            other_choices.push((id, name));
        }
    }
    let no_people = people.read().is_empty();
    let cast_summary = if cast.is_empty() { "none".to_string() } else { cast.iter().map(|c| c.1.clone()).collect::<Vec<_>>().join(", ") };
    let look_summary = match shared.read().style.trim() {
        "" => "not set".to_string(),
        style => style.chars().take(48).collect(),
    };
    let described = format!("{} of {} panels described", panel_texts.len() - empty, panel_texts.len());
    let mode_label = if mode == Output::Moss { "Moss layout" } else { "Prose" };
    let held = if art_only { " · no lettering drawn" } else if !art_text || !art_sfx { " · some lettering held" } else { "" };
    let relation = page.read().relation.clone();
    let current = page.read().name.clone();
    let unsaved_page = !names.read().iter().any(|(name, _)| name == &current);
    let total_pages = names.read().len();
    // A comic's first page is on screen before it is saved: it counts.
    let shown_pages = total_pages + usize::from(unsaved_page);
    let page_at = names.read().iter().position(|(name, _)| name == &current);
    let approved_pages = page_rail.read().iter().filter(|(_, _, approved, _)| *approved).count();
    let all_approved = total_pages > 0 && approved_pages == total_pages;
    let workflow_text = adopted_workflow.as_ref().map(|setup| setup.name.as_deref().unwrap_or("Style Lab workflow"))
        .or(workflow.as_deref()).unwrap_or("Choose workflow");
    let history = renders.read();
    let explicit_render = render_choice.read();
    let selected_render = history.iter().find(|r| Some(&r.id) == explicit_render.as_ref());
    let preferred_or_latest = || {
        page.read().preferred_render.as_ref().and_then(|id| history.iter().find(|r| &r.id == id))
            .or_else(|| history.first())
    };
    let editable_art = |render: &&comic::Render| page.read().lettering_plan(render).is_some_and(|plan| plan.editable);
    let lettering_art = if lettering_preview() && selected_render.is_none() {
        preferred_or_latest().filter(editable_art).or_else(|| history.iter().find(editable_art))
    } else {
        None
    };
    let chosen = selected_render.or(lettering_art).or_else(preferred_or_latest);
    let show_render = render_view().unwrap_or(chosen.is_some()) && (!lettering_preview() || chosen.is_some());
    let render_seed = chosen.filter(|_| show_render).map(|render| render.seed);
    // Lettering open on a take whose heads were never looked for: look once
    // (SAM 3, a few seconds), so the automatic balloons keep off faces.
    let look_for_faces = chosen.filter(|render| lettering_preview() && render.faces.is_none() && editable_art(render))
        .map(|render| (page_id.read().clone(), render.id.clone()));
    use_effect(use_reactive!(|look_for_faces| {
        let Some((page, render)) = look_for_faces else { return };
        if !faces_tried.write().insert(render.clone()) { return; }
        let (address, data, library) = (ui.gen.peek().settings.address.clone(), scope.peek().clone(), ui.data.peek().clone());
        spawn(async move {
            if crate::comic_lettering::find_faces(address, data, library, page, render).await.is_ok() {
                *rail_version.write() += 1;
            }
        });
    }));
    let image = chosen.map(|r| render_url(&project.peek(), &page_id.read(), &r.id));
    // What the Assistant's "Show it the page" sends: the render on screen.
    let shown_now = chosen.filter(|_| show_render).map(|r| (page_id.read().clone(), r.id.clone()));
    use_effect(use_reactive!(|shown_now| {
        if ui.assistant.peek().shown != shown_now {
            ui.assistant.write().shown = shown_now;
        }
    }));
    let edit = chosen.and_then(|render| {
        page.read().lettering_for_render(render).filter(|prompt| !prompt.is_empty())
            .map(|prompt| (render.id.clone(), render.seed, prompt, page.read().lettering_plan(render)))
    });
    let comparing = show_render && compare.read().is_some();
    // The model is lettering a take: it on the left, the answer to come.
    let waiting = letter_wait.read().clone().and_then(|placed| {
        let i = history.iter().position(|render| render.id == placed)?;
        Some(((render_url(&project.peek(), &page_id.read(), &placed), take_label(&history[i], history.len() - i)), None))
    });
    let compared = waiting.or_else(|| compare.read().as_ref().filter(|_| show_render).and_then(|left| {
        let shown = chosen.filter(|render| render.id != *left)?;
        let l = history.iter().position(|render| render.id == *left)?;
        let r = history.iter().position(|render| render.id == shown.id)?;
        // Unlettered art always sits on the left and the lettered take on
        // the right, whichever was held first.
        let lettered = |render: &comic::Render| matches!(render.output, Output::LetteringOverlay | Output::LetteringEdit);
        let (l, r) = if lettered(&history[l]) && !lettered(&history[r]) { (r, l) } else { (l, r) };
        let side = |i: usize| (
            render_url(&project.peek(), &page_id.read(), &history[i].id),
            take_label(&history[i], history.len() - i),
        );
        Some((side(l), Some(side(r))))
    }));
    let edit_label = lettering_workflow.as_deref().unwrap_or("Choose an edit workflow");
    let proof = edit.as_ref().and_then(|(_, _, _, plan)| plan.as_ref()).filter(|plan| !plan.panels.is_empty());
    // What the lettering tools work on: a render whose lettering can still
    // be edited, even one with no lettering yet, or one with a proof to show.
    let lettering_stage = chosen.and_then(|render| page.read().lettering_plan(render))
        .filter(|plan| plan.editable || !plan.panels.is_empty());
    let can_letter = show_render && lettering_stage.is_some();
    let changed_since_render = chosen.is_some_and(|render| {
        !matches!(render.output, Output::LetteringEdit | Output::LetteringOverlay | Output::CleanArt | Output::CharacterSwap | Output::Imported | Output::ImageEdit) &&
            page.read().prompt(render.output, &shared.read().style, &people.read()).as_deref() != Ok(render.prompt.as_str())
    });
    let active_panel = panel_texts.iter().find(|p| Some(p.0) == sel).cloned();
    let readout = match sel {
        Some(i) => {
            let p = layout.panels[i];
            format!("Panel {} · {:.0} × {:.0} at {:.0}, {:.0}", number(i), p.w, p.h, p.x, p.y)
        }
        None => format!("{} panels on a {} × {} page", layout.panels.len(), layout.width, layout.height),
    };

    rsx! {
        div {
            class: format!("comic-pane{}{}", if grab().is_some() { " dragging" } else { "" },
                if edit_view() && !style_lab() && !final_proof() { " edit-wide" } else { "" }),
            "data-comic-view": if start_view() { "start" } else if style_lab() { "style" } else if final_proof() { "proof" }
                else if lettering_preview() { "lettering" } else if show_render { "render" } else { "layout" },
            onmousemove: move |e: MouseEvent| {
                let Some(g) = grab().filter(|g| g.scale > 0.0) else { return };
                let at = e.client_coordinates();
                let (dx, dy) = ((at.x - g.mouse.0) * g.scale, (at.y - g.mouse.1) * g.scale);
                // Alt: no snapping.
                let near = if e.modifiers().alt() || !*store.snap.peek() { 0.0 } else { NEAR * g.scale };
                // Worked out on a read; the page is only written (and the
                // view redrawn) when the panel really moves.
                let p = page.peek();
                if g.panel >= p.layout.panels.len() {
                    return;
                }
                let rect = match g.edges {
                    None => p.layout.moved(g.panel, g.start.x + dx, g.start.y + dy, near),
                    Some(edges) => p.layout.resized(g.panel, g.start, edges, dx, dy, near),
                };
                if p.layout.panels[g.panel] == rect {
                    return;
                }
                let on = if near > 0.0 { p.layout.snapped_on(g.panel, rect, g.edges.unwrap_or([true; 4])) } else { Vec::new() };
                drop(p);
                page.write().layout.panels[g.panel] = rect;
                let mut guides = store.guides;
                if *guides.peek() != on { guides.set(on); }
            },
            onmouseup: move |_| {
                if grab.take().is_some() {
                    store.guides.clone().set(Vec::new());
                    save_page();
                }
            },
            onmouseleave: move |_| {
                if grab.take().is_some() {
                    store.guides.clone().set(Vec::new());
                    save_page();
                }
            },
            textarea { id: "comicSplitsInput", hidden: true, aria_hidden: "true",
                oninput: move |e| {
                    let Ok(widths) = serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&e.value()) else { return };
                    let saved = pw_core::state::save_layout(&ui.data.peek(), &widths);
                    if let Err(err) = saved {
                        ui.toast("error", format!("The pane widths could not be saved: {err}"));
                    }
                },
            }
            div { class: "pw-split pw-split-assistant", "data-split": "assistant", title: "Drag to resize the Assistant; double-click for its usual width" }
            nav { class: "comic-pages", aria_label: "Comic pages",
                div { class: "pw-split", "data-split": "pages", title: "Drag to resize the pages list, or to the left to shut it; double-click for its usual width" }
                if importing() {
                    crate::comic_production::ImportScript {
                        library: ui.data.peek().clone(),
                        cancel: move |_| importing.set(false),
                        imported: move |(id, _)| {
                            importing.set(false);
                            switch.call(id);
                        }
                    }
                }
                if trash_open() {
                    ComicTrash {
                        library: ui.data.peek().clone(),
                        scope: scope.peek().clone(),
                        close: move |_| trash_open.set(false),
                        // A comic put back shows in the list when the dialog
                        // closes: the view is drawn again then.
                        restored: move |kind| {
                            // The Assistant's Earlier chats list is read when it is drawn.
                            if kind == comic::TrashKind::Chat { ui.assistant.write(); }
                            names.set(page_names());
                            layouts.set(comic::layouts_for(&ui.data.peek(), page.peek().layout.width, page.peek().layout.height));
                            rail_version.with_mut(|version| *version = version.wrapping_add(1));
                        }
                    }
                }
                ComicMenu {
                    store, switch, projects: projects.clone(), project, title: title.clone(), original,
                    menu, creating, renaming, new_title, importing, trash_open, exporting,
                    generating, output, people, all_approved, approved_pages, total_pages, start: false,
                }
                ComicPageRail {
                    store, page_rail, unreadable, current: current.clone(), unsaved_page, page_at,
                    total_pages, shown_pages, approved_pages, batch, importing,
                }
            }
            section { class: if style_lab() { "comic-workspace in-style-lab" } else { "comic-workspace" }, aria_label: "Comic canvas",
                ComicHeader {
                    store, style_lab, final_proof, edit_view, start_view,
                    current: current.clone(), show_render, image: image.clone(),
                    edit_selection: edit_tab.selection,
                }
                if start_view() {
                    ComicMenu {
                        store, switch, projects: projects.clone(), project, title: title.clone(), original,
                        menu, creating, renaming, new_title, importing, trash_open, exporting,
                        generating, output, people, all_approved, approved_pages, total_pages, start: true,
                    }
                }
                if style_lab() {
                    StyleLab {
                        data: scope.peek().join("style-lab"),
                        project: project.peek().clone(),
                        style: shared.read().style.clone(),
                        apply: move |text| {
                            shared.write().style = text;
                            save_shared();
                        },
                    }
                }
                if final_proof() {
                    crate::comic_proof::FinalProof {
                        data: scope.peek().clone(),
                        project: project.peek().clone(),
                        title: title.clone(),
                        shared, page, version: rail_version,
                        open: move |name: String| {
                            final_proof.set(false);
                            choose_page(&name);
                        },
                        changed: move |_| names.set(page_names()),
                        moved: move |_| store.renumber(),
                    }
                }
                ComicStage {
                    store, renders, chosen_id: chosen.map(|render| render.id.clone()), page_id, grab, sheet, edit_view, edit_tab,
                    layout: layout.clone(), sel, panel_texts: panel_texts.clone(), empty, image: image.clone(),
                    lettering_stage: lettering_stage.clone(), compared: compared.clone(), readout: readout.clone(),
                    show_render, workflow: workflow.clone(), current: current.clone(), project,
                    making: (generating && comic_run && letter_wait.read().is_none()).then(|| gen_status.clone()),
                }
                ComicRenderStrip {
                    store, renders, project, page_id, chosen_id: chosen.map(|render| render.id.clone()),
                    show_render, comparing, has_compared: compared.is_some(),
                }
            }
            aside { class: "comic-inspector", aria_label: "Comic inspector",
                div { class: "pw-split", "data-split": "inspector", title: "Drag to resize the inspector, or to the right to shut it; double-click for its usual width" }
                // Each step shows only its own: Page has the page, the panel
                // and its words, and what was sent; Lettering has the
                // page's lettering and the piece chosen.
                div { class: if lettering_preview() { "comic-inspector-body" } else { "comic-inspector-body page-active" },
                    div { class: "comic-inspector-detail",
                    if !lettering_preview() {
                        ComicPageTab {
                            store, project, layouts, folds, layout: layout.clone(), listed: listed.clone(), edited, can_delete,
                            cast: cast.clone(), cast_choices: cast_choices.clone(), other_choices: other_choices.clone(),
                            cast_folders: cast_folders.clone(), cast_summary: cast_summary.clone(), look_summary: look_summary.clone(),
                            no_people, relation: relation.clone(),
                        }
                    }
                    ComicPanelTab {
                        store, lettering_stage: lettering_stage.clone(), order: order.clone(), sel, places: places.clone(),
                        active_panel: active_panel.clone(), proof_editable: proof.is_some_and(|p| p.editable), custom_styles, people,
                    }
                    if lettering_preview() {
                        section { class: "comic-card comic-lettering-prompt", LetteringStyle { store } }
                    }
                    details { class: "comic-card comic-prompt-sent",
                        summary { if lettering_preview() { "Lettering prompt sent" } else { "Prompt sent" } }
                        ComicOutputTab {
                            store, people, mode, prompt: prompt.clone(), prompt_meta: prompt_meta.clone(), can_output, edit: edit.clone().filter(|_| lettering_preview()),
                        }
                    }
                }
                }
                ComicGenerateFooter {
                    store, renders, chosen_id: chosen.map(|render| render.id.clone()), people, project, output, applying, workflow_version,
                    adopted_workflow: adopted_workflow.clone(), workflow: workflow.clone(), workflow_text: workflow_text.to_string(),
                    workflow_negative: workflow_negative.clone(), page_negative: page_negative.clone(),
                    lettering_workflow: lettering_workflow.clone(), edit_label: edit_label.to_string(), edit: edit.clone(),
                    mode, mode_label, held, described: described.clone(), current: current.clone(),
                    art_only, art_text, art_sfx, can_cancel, can_letter, can_output, changed_since_render, comic_run,
                    generating, gen_failed, gen_status: gen_status.clone(), show_render, render_seed, seed, seed_mode,
                }
            }
        }
    }
}

#[component]
fn StyleLab(data: std::path::PathBuf, project: String, style: String, apply: EventHandler<String>) -> Element {
    let mut ui = use_context::<Ui>();
    let draft_file = data.join("prompt.txt");
    let mut prompt = use_signal(|| std::fs::read_to_string(&draft_file).unwrap_or(style));
    // What the test shows (a person, a place), kept apart from the look so
    // Use prompt as comic style takes the look only.
    let subject_file = draft_file.with_file_name("test-subject.txt");
    let mut subject = use_signal({ let file = subject_file.clone(); move || std::fs::read_to_string(&file).unwrap_or_default() });
    use pw_core::comfy::StyleSetup;
    let mut selected = use_signal(|| None::<String>);
    let draft_setup = data.join("workflow-draft.json");
    let mut setup = use_signal(|| StyleSetup::load(&draft_setup));
    let gen = ui.gen.read();
    let generate_setup = gen.workflow.clone().map(|nodes| StyleSetup {
        nodes, target: gen.settings.target.clone(), name: gen.workflow_label(), seed: gen.settings.seed,
        seed_mode: gen.settings.seed_mode,
    });
    let busy = gen.busy();
    let test_page = comic::pages(&data).into_iter().next();
    // Only what the last style test said: a run from the Generate panel or
    // a page is not this comic's Style Lab ("Done in 24 s" on a new comic).
    let status = if test_page.as_ref().is_some_and(|page| gen.comic_page.as_deref() == Some(page.id())) { gen.status.clone() } else { String::new() };
    // A test of this comic's Style Lab is being made (not some other run).
    let testing = busy && test_page.as_ref().is_some_and(|page| gen.comic_page.as_deref() == Some(page.id()));
    let history = test_page.as_ref().map(|page| comic::renders(&data, page.id())).unwrap_or_default();
    let choice = history.iter().find(|render| Some(&render.id) == selected.read().as_ref())
        .or_else(|| history.first());
    let url = |id: &str| test_page.as_ref().map(|page| format!("/comic-render/style-lab/{project}/{}/{id}", page.id()));
    // Compare: the chosen test on the left, `against` on the right, side by
    // side or one over the other with a line to drag between them.
    let mut against = use_signal(|| None::<String>);
    let mut slider = use_signal(|| false);
    let mut wipe = use_signal(|| 50.0_f64);
    let compared = against.read().clone()
        .and_then(|id| history.iter().find(|render| render.id == id && Some(&render.id) != choice.map(|c| &c.id)));
    let test_page_id = test_page.as_ref().map(|page| page.id().to_string()).unwrap_or_default();
    let comic_data = data.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
    // The left test's shape, so the slider's frame is exactly the picture.
    let (shape_w, shape_h) = choice.filter(|_| compared.is_some())
        .and_then(|render| comic::render_size(&data, &test_page_id, &render.id))
        .unwrap_or((1, 1));
    let snapshot = choice.and_then(|render| {
        let (image, _) = comic::render_image(&data, test_page.as_ref()?.id(), &render.id)?;
        StyleSetup::load(&image.parent()?.join("setup.json"))
    });
    let active_file = data.join("active-workflow.json");
    let settings_file = active_file.clone();
    let save_draft = use_callback(move |value: StyleSetup| {
        if let Err(error) = value.save(&draft_setup) {
            ui.toast("error", format!("Could not save the Style Lab workflow: {error}"));
            return;
        }
        setup.set(Some(value));
    });
    // Saved styles: the library in the picture area, and the name to save under.
    let mut browsing = use_signal(|| false);
    let mut library_rev = use_signal(|| 0_u32);
    let mut style_name = use_signal(String::new);
    // A test with its own saved setup is saved as it was made, so the cover
    // matches; with no such test, the setup and prompt on the right now.
    let cover_file = choice.and_then(|render| comic::render_image(&data, &test_page_id, &render.id)).map(|(file, _)| file);
    // Only the Look: the test subject is not part of a style.
    let save_from = snapshot.clone().zip(choice.map(|render| comic::test_look(&render.prompt, &subject.read()).to_string()));
    let use_draft_file = draft_file.clone();
    // What the Workflow list did last: checking ComfyUI, or a missing model.
    let mut picked = use_signal(String::new);
    let seed = gen.settings.seed;
    let generate_label = gen.workflow_label();
    let current_name = setup.read().as_ref().and_then(|s| s.name.clone());
    let has_generate = generate_setup.is_some();
    // Every diffusion model ComfyUI has that PromptWaffle knows how to run,
    // by family, each made into a plain text-to-image workflow when picked.
    let models = use_resource(move || {
        let address = ui.gen.read().settings.address.clone();
        async move {
            tokio::task::spawn_blocking(move || {
                let mut list = crate::edit_models::installed(&address).unwrap_or_default();
                list.retain(|(family, _)| *family != crate::edit_models::INSTRUCT_FIBO);
                list
            })
                .await.unwrap_or_default()
        }
    });
    let model_list = models.read().clone().unwrap_or_default();
    let pick_models = model_list.clone();
    let short = |file: &str| file.rsplit(['/', '\\']).next().unwrap_or(file).trim_end_matches(".safetensors").to_string();
    // Runs of one family, each with the index of its first model.
    let mut model_groups: Vec<(&str, usize, Vec<String>)> = Vec::new();
    for (index, (family, file)) in model_list.iter().enumerate() {
        match model_groups.last_mut() {
            Some((last, _, run)) if last == family => run.push(short(file)),
            _ => model_groups.push((family, index, vec![short(file)])),
        }
    }
    let pick = move |e: FormEvent| {
        let value = e.value();
        if value == "generate" {
            if let Some(found) = generate_setup.clone() {
                save_draft.call(found);
                picked.set(String::new());
            }
        } else if value == "other" {
            ui.gen.write().open = true;
            picked.set("Choose or load a workflow in the Generate panel, then pick “Generate panel’s workflow” here.".into());
        } else if let Some((family, file)) = value.strip_prefix("model-").and_then(|i| i.parse::<usize>().ok()).and_then(|i| pick_models.get(i).cloned()) {
            let address = ui.gen.peek().settings.address.clone();
            let shown = short(&file);
            picked.set("Checking ComfyUI for the models…".into());
            spawn(async move {
                let built = tokio::task::spawn_blocking(move || crate::edit_models::art_graph(&address, &file)).await;
                match built {
                    Ok(Ok(nodes)) => {
                        let seed_mode = setup.peek().as_ref().map_or(pw_core::comfy::SeedMode::Hold, |s| s.seed_mode);
                        save_draft.call(StyleSetup { nodes, target: Some(("5".into(), "value".into())), name: Some(format!("{family} · {shown}")), seed, seed_mode });
                        picked.set(String::new());
                    }
                    Ok(Err(error)) => picked.set(error),
                    Err(_) => picked.set("Could not build the workflow.".into()),
                }
            });
        } else if let Some(index) = value.strip_prefix("bundled-").and_then(|i| i.parse::<usize>().ok()) {
            let address = ui.gen.peek().settings.address.clone();
            let name = crate::generate::ART_WORKFLOWS[index].0;
            picked.set("Checking ComfyUI for the models…".into());
            spawn(async move {
                let (nodes, missing, reached) = crate::generate::bundled_art(address, index).await;
                // A bundled workflow keeps the seed rule of the one it replaces.
                let seed_mode = setup.peek().as_ref().map_or(pw_core::comfy::SeedMode::Hold, |s| s.seed_mode);
                save_draft.call(StyleSetup { nodes, target: Some(("5".into(), "value".into())), name: Some(name.into()), seed, seed_mode });
                picked.set(if !missing.is_empty() {
                    format!("ComfyUI does not have: {}. Add them to its models folder before testing.", missing.join(", "))
                } else if reached {
                    String::new()
                } else {
                    "ComfyUI did not answer, so the models were not checked.".into()
                });
            });
        }
    };
    let generate_page = test_page.clone();
    let generate = move |_| {
        let Some(workflow) = setup.peek().clone() else { return };
        if workflow.prompt_target().is_none() {
            ui.toast("error", "Choose a prompt input for this workflow.");
            return;
        }
        let page = match generate_page.as_ref() {
            Some(page) => page.clone(),
            None => {
                let page = Page::new("Style test", comic::presets().remove(0));
                if let Err(error) = comic::save_page(&data, &page) {
                    ui.toast("error", format!("Could not prepare Style Lab: {error}"));
                    return;
                }
                page
            }
        };
        selected.set(None);
        let sends = ui.gen.peek().sends;
        let test_prompt = match subject.peek().trim() {
            "" => prompt.peek().clone(),
            shown => format!("{shown}. {}", prompt.peek().trim()),
        };
        crate::generate::generate_style_test(ui, data.clone(), page.id().to_string(), test_prompt, workflow.clone());
        // As ComfyUI's "control after generate": a test that went out used
        // the seed shown; the next one gets the seed its rule gives.
        let next = workflow.seed_mode.next(workflow.seed, crate::generate::random_seed());
        if ui.gen.peek().sends != sends && next != workflow.seed {
            save_draft.call(StyleSetup { seed: next, ..workflow });
        }
    };
    rsx! {
        section { class: "comic-style-lab", aria_label: "Style Lab",
            div { class: "comic-style-controls",
                label { r#for: "comicStyleTestSubject", "Test subject" }
                input {
                    id: "comicStyleTestSubject", class: "comic-input",
                    placeholder: "Who or what the test shows. Not part of the comic's look.",
                    value: "{subject}",
                    oninput: move |event| subject.set(event.value()),
                    onchange: move |event| {
                        if let Err(e) = std::fs::write(&subject_file, event.value()) {
                            ui.toast("error", format!("Could not save the test subject: {}", plain(&e)));
                        }
                    },
                }
                label { r#for: "comicStyleTestPrompt", "Look" }
                textarea {
                    id: "comicStyleTestPrompt", class: "comic-text", rows: "5",
                    placeholder: "Drawing style, line, colour and light: what every page shares. No balloons or text: the app letters the page.",
                    value: "{prompt}",
                    oninput: move |event| prompt.set(event.value()),
                    onchange: move |event| {
                        let saved = draft_file.parent().map_or(Ok(()), std::fs::create_dir_all)
                            .and_then(|()| std::fs::write(&draft_file, event.value()));
                        if let Err(e) = saved {
                            ui.toast("error", format!("Could not save the test prompt: {}", plain(&e)));
                        }
                    },
                }
                label { r#for: "styleWorkflowPick", "Workflow" }
                // The value is reset to the placeholder after each pick, so
                // picking the same entry again loads it again.
                select {
                    id: "styleWorkflowPick", class: "comic-select", disabled: busy,
                    onchange: pick,
                    option { value: "", selected: true, disabled: true,
                        if let Some(name) = &current_name { "{name}" } else if setup.read().is_some() { "Copied workflow" } else { "Choose a workflow…" }
                    }
                    for (index, (name, what, _)) in crate::generate::ART_WORKFLOWS.iter().enumerate() {
                        option { value: "bundled-{index}", "{name} · {what}" }
                    }
                    for (family, start, run) in model_groups.iter() {
                        optgroup { label: "{family}",
                            for (offset, name) in run.iter().enumerate() {
                                option { value: "model-{start + offset}", "{family} · {name}" }
                            }
                        }
                    }
                    if let Some(label) = &generate_label {
                        option { value: "generate", "Generate panel’s workflow · {label}" }
                    } else if has_generate {
                        option { value: "generate", "Generate panel’s workflow" }
                    }
                    option { value: "other", "Other… (open the Generate panel)" }
                }
                if !picked.read().is_empty() {
                    p { class: "comic-hint", role: "status", "{picked}" }
                }
                div { class: "comic-row comic-style-actions",
                    button { id: "comicStyleTestGenerate", class: "control-btn primary",
                        disabled: busy || prompt.read().trim().is_empty() || setup.read().is_none(), onclick: generate, "Generate test" }
                    button { class: "control-btn", disabled: prompt.read().trim().is_empty(),
                        title: "Use the Look as the comic's style, without the test subject or changing its workflow",
                        onclick: move |_| apply.call(prompt.peek().trim().to_string()), "Use Look as comic style" }
                    // The workflow and every setting, LoRAs included, without
                    // the test prompt: the comic's Look stays as it is.
                    button { id: "styleUseSettings", class: "control-btn",
                        disabled: busy || setup.read().as_ref().is_none_or(|s| pw_core::comfy::canvas_size(&s.nodes).is_none()),
                        title: "Render the comic's pages with this workflow and these settings. The comic's Look is not changed.",
                        onclick: move |_| {
                                let Some(current) = setup.peek().clone() else { return };
                                match current.save(&settings_file) {
                                    Ok(()) => ui.toast("success", "Pages now render with these Style Lab settings. The comic's Look is unchanged."),
                                    Err(error) => ui.toast("error", format!("Could not use these settings for the comic: {error}")),
                                }
                        },
                        "Use settings for comic"
                    }
                }
                fieldset { class: "style-save",
                    legend { "Saved styles" }
                    label { class: "generate-field", r#for: "styleSaveName", span { "Save the chosen test as" } }
                    div { class: "comic-row",
                        input { id: "styleSaveName", class: "comic-input", value: "{style_name}",
                            oninput: move |e| style_name.set(e.value()) }
                        button { id: "styleSave", class: "control-btn",
                            disabled: (save_from.is_none() && (setup.read().is_none() || prompt.read().trim().is_empty())) || style_name.read().trim().is_empty(),
                            title: "Keep the chosen test as a style: its workflow, settings, LoRAs and prompt, with its picture as the cover",
                            onclick: move |_| {
                                let (current, text, cover) = match save_from.clone() {
                                    Some((test, text)) => (test, text, cover_file.as_ref().and_then(|file| std::fs::read(file).ok())),
                                    None => match setup.peek().clone() {
                                        Some(current) => (current, prompt.peek().trim().to_string(), None),
                                        None => return,
                                    },
                                };
                                let done = pw_core::style_library::save(&ui.data.peek(), &style_name.peek(), text.trim(), &current, cover.as_deref()); match done {
                                    Ok(_) => {
                                        ui.toast("success", "Style saved. Browse styles shows it.");
                                        style_name.set(String::new());
                                        library_rev += 1;
                                    }
                                    Err(error) => ui.toast("error", format!("Could not save the style: {error}")),
                                }
                            },
                            "Save style"
                        }
                    }
                    button { id: "styleBrowse", class: "control-btn", aria_pressed: "{browsing}",
                        onclick: move |_| { let open = !*browsing.peek(); browsing.set(open); },
                        Icon { name: "grid" } " Browse styles"
                    }
                }
                if let Some(value) = setup.read().as_ref() {
                    crate::style_workflow::WorkflowEditor { value: value.clone(), busy, on_change: save_draft }
                } else {
                    p { class: "comic-hint", "Choose a workflow above to start testing." }
                }
                p { class: "comic-hint", "Test images stay in this comic’s Style Lab history." }
                p { role: "status", class: "comic-hint", "{status}" }
            }
            div { class: "comic-style-viewer", aria_label: "Style test preview",
                if testing {
                    div { id: "styleMaking", class: "comic-stage-making", role: "status",
                        div { class: "comic-stage-making-card",
                            div { class: "comic-edit-spinner now" }
                            p { "Making the style test. The picture shows here when it is done." }
                            if !status.is_empty() { p { class: "comic-compare-status", "{status}" } }
                        }
                    }
                }
                if *browsing.read() {
                    crate::style_library::StyleLibrary { rev: library_rev, busy,
                        on_close: move |_| browsing.set(false),
                        on_use: move |style: pw_core::style_library::Style| {
                            let saved = use_draft_file.parent().map_or(Ok(()), std::fs::create_dir_all)
                                .and_then(|()| std::fs::write(&use_draft_file, &style.prompt));
                            if let Err(e) = saved {
                                ui.toast("error", format!("Could not save the test prompt: {}", plain(&e)));
                            }
                            prompt.set(style.prompt.clone());
                            save_draft.call(style.setup.clone());
                            browsing.set(false);
                            ui.toast("success", format!("“{}” is loaded. Generate test to try it here.", style.name));
                        },
                    }
                } else {
                if let (Some(left), Some(right)) = (choice, compared) {
                    div { id: "styleCompare", class: "style-compare",
                        div { class: "style-compare-tools",
                            div { class: "comic-view-toggle", role: "group", aria_label: "Compare as",
                                button { id: "styleCompareSide", class: "control-btn", aria_pressed: "{!slider()}", onclick: move |_| slider.set(false), "Side by side" }
                                button { id: "styleCompareSlider", class: "control-btn", aria_pressed: "{slider()}", onclick: move |_| slider.set(true), "Slider" }
                            }
                            span { class: "comic-hint", "Click a test below to change the right side." }
                            button { id: "styleCompareStop", class: "control-btn", onclick: move |_| against.set(None), "Stop comparing" }
                        }
                        if slider() {
                            div { class: "style-wipe", div { class: "style-wipe-frame", style: "--w: {shape_w}; --h: {shape_h}",
                                img { class: "style-wipe-under", src: url(&right.id).unwrap_or_default(), alt: "Seed {right.seed}" }
                                img { class: "style-wipe-over", src: url(&left.id).unwrap_or_default(), alt: "Seed {left.seed}",
                                    style: "clip-path: inset(0 {100.0 - wipe()}% 0 0)" }
                                div { class: "style-wipe-line", style: "left: {wipe()}%", b {} }
                                span { class: "style-wipe-label l", "Seed {left.seed}" }
                                span { class: "style-wipe-label r", "Seed {right.seed}" }
                                input { id: "styleWipe", class: "style-wipe-range", r#type: "range", min: "0", max: "100", step: "0.5",
                                    aria_label: "Move the line between the two tests", value: "{wipe}",
                                    oninput: move |e: FormEvent| if let Ok(v) = e.value().parse() { wipe.set(v) } }
                            } }
                        } else {
                            div { class: "style-side",
                                for (render, side) in [(left, "Left"), (right, "Right")] {
                                    figure { key: "{side}",
                                        img { src: url(&render.id).unwrap_or_default(), alt: "{side}: seed {render.seed}" }
                                        figcaption { small { if let Some(workflow) = &render.workflow { "{workflow} · " } "Seed {render.seed}" } }
                                    }
                                }
                            }
                        }
                    }
                } else if let Some(render) = choice {
                    figure { class: "comic-style-result",
                        img { src: url(&render.id).unwrap_or_default(), alt: "Selected style test" }
                        figcaption {
                            p { "{render.prompt}" }
                            small {
                                if let Some(workflow) = &render.workflow { "{workflow} · " }
                                "Seed {render.seed}"
                            }
                            button { class: "control-btn",
                                onclick: { let seed = render.seed; move |_| crate::generate::reuse_seed(ui, seed) },
                                "Reuse seed"
                            }
                            button { id: "styleCompareBtn", class: "control-btn", disabled: history.len() < 2,
                                title: "See this test beside another, or over it with a line to drag",
                                onclick: {
                                    let other = history.iter().find(|r| r.id != render.id).map(|r| r.id.clone());
                                    move |_| against.set(other.clone())
                                },
                                Icon { name: "columns" } " Compare"
                            }
                            button { id: "styleDeleteTest", class: "icon-btn comic-start-delete", disabled: busy,
                                title: "Delete this test (it goes to the trash)", aria_label: "Delete this test",
                                onclick: {
                                    let id = render.id.clone();
                                    let page_id = test_page_id.clone();
                                    let comic_data = comic_data.clone();
                                    move |_| {
                                        let (id, page_id, comic_data) = (id.clone(), page_id.clone(), comic_data.clone());
                                        ui.modal.set(Modal::Confirm {
                                            title: "Delete test".into(),
                                            message: "Delete this Style Lab test picture? It goes to the comic's trash; Start ▸ Trash puts it back.".into(),
                                            confirm: "Delete test".into(),
                                            action: Pending::DeleteComicPage(EventHandler::new(move |_| {
                                                match comic::delete_style_test(&comic_data, &page_id, &id) {
                                                    Ok(()) => { selected.set(None); against.set(None); }
                                                    Err(e) => ui.toast("error", format!("The test was not deleted: {}", plain(&e))),
                                                }
                                            })),
                                        });
                                    }
                                },
                                Icon { name: "trash-2" }
                            }
                            if let Some(snapshot) = snapshot.as_ref() {
                                button { id: "styleRestoreSetup", class: "control-btn", disabled: busy,
                                    onclick: {
                                        let snapshot = snapshot.clone();
                                        let text = comic::test_look(&render.prompt, &subject.read()).to_string();
                                        let prompt_file = active_file.with_file_name("prompt.txt");
                                        move |_| {
                                            save_draft.call(snapshot.clone());
                                            let _ = std::fs::write(&prompt_file, &text);
                                            prompt.set(text.clone());
                                        }
                                    },
                                    "Restore test setup"
                                }
                                if pw_core::comfy::canvas_size(&snapshot.nodes).is_none() {
                                    p { class: "comic-hint", "This workflow has no editable image size. Choose one that can use the page dimensions from Layout." }
                                }
                                button { id: "styleApplySetup", class: "control-btn primary",
                                    disabled: busy || pw_core::comfy::canvas_size(&snapshot.nodes).is_none(),
                                    onclick: {
                                        let snapshot = snapshot.clone();
                                        let text = comic::test_look(&render.prompt, &subject.read()).to_string();
                                        move |_| match snapshot.save(&active_file) {
                                            Ok(()) => {
                                                apply.call(text.clone());
                                                ui.toast("success", "Style Lab workflow set for future page renders.");
                                            }
                                            Err(error) => ui.toast("error", format!("Could not apply the comic workflow: {error}")),
                                        }
                                    },
                                    "Use this test's setup and prompt"
                                }
                            } else {
                                p { class: "comic-hint", "This test predates saved workflow settings." }
                            }
                        }
                    }
                } else {
                    p { class: "comic-hint", "Your first test image will appear here." }
                }
                div { class: "comic-style-history", aria_label: "Style test history",
                    for render in &history {
                        button { key: "{render.id}",
                            class: if compared.is_some_and(|other| other.id == render.id) { "control-btn style-against" } else { "control-btn" },
                            aria_pressed: "{choice.is_some_and(|picked| picked.id == render.id)}",
                            title: if against.read().is_some() { "Show this on the right" } else { "{render.prompt}" },
                            onclick: { let id = render.id.clone(); move |_| if against.peek().is_some() { against.set(Some(id.clone())) } else { selected.set(Some(id.clone())) } },
                            img { src: url(&render.id).unwrap_or_default(), alt: "Style test {render.id}", loading: "lazy" }
                        }
                    }
                }
                }
            }
        }
    }
}

#[component]
pub(crate) fn ComicTextActions(label: String, text: String, clear: EventHandler<()>) -> Element {
    let mut ui = use_context::<Ui>();
    let empty = text.is_empty();
    rsx! {
        div { class: "comic-field-actions",
            button {
                class: "control-btn", r#type: "button", disabled: empty,
                title: "Copy {label}", aria_label: "Copy {label}",
                onclick: move |_| {
                    if crate::board::write_clipboard(&text) {
                        ui.toast("success", "Copied to clipboard");
                    }
                },
                Icon { name: "copy" } "Copy"
            }
            button {
                class: "control-btn", r#type: "button", disabled: empty,
                title: "Clear {label}", aria_label: "Clear {label}",
                onclick: move |_| clear.call(()),
                "Clear"
            }
        }
    }
}

#[component]
fn CharacterSwapTools(
    page: Page,
    render: comic::Render,
    data: std::path::PathBuf,
    people: Vec<pw_core::characters::Character>,
    busy: bool,
    compare: EventHandler<String>,
    accept: EventHandler<Vec<comic::Cast>>,
    /// Some on the Page tab, where its tile opens it (no summary of its own).
    open: Option<bool>,
) -> Element {
    let ui = use_context::<Ui>();
    let mut rows = use_signal(|| vec![comic::CharacterReplacement::default()]);
    let panel_order = render.swap_layout(&page).reading_order();
    let mut selected_panels = use_signal(|| panel_order.clone());
    let draft = rows.read().clone();
    let source = render.cast_snapshot().unwrap_or(&page.cast);
    if source.is_empty() {
        return rsx! {
            if open == Some(true) {
                p { class: "comic-note comic-tool-box tile-swap", "This render has no cast to replace. Add characters under Cast, then generate the page." }
            }
        };
    }
    let originals: Vec<_> = people.iter().filter(|person| source.iter().any(|member| member.id == person.id())).collect();
    let library = ui.data.peek();
    let replacements: Vec<_> = people.iter().filter(|person| {
        source.iter().all(|member| member.id != person.id()) && person.reference_sheet_file(&library).is_some()
    }).collect();
    let ready = !selected_panels.read().is_empty() && comic::swapped_cast(source, &draft).is_ok();
    let can_add = draft.len() == 1 && originals.len() > 1 && replacements.len() > 1;
    let applied_cast = render.can_apply_replacement_cast()
        .then(|| comic::swapped_cast(&page.cast, render.character_replacements()).ok()).flatten();
    rsx! {
        details { class: if open.is_some() { "comic-character-swap comic-tool-box tile-swap" } else { "comic-character-swap" },
            open: open,
            summary { id: "comicCharacterSwap", "Replace characters with Ideogram" }
            if originals.is_empty() || replacements.is_empty() {
                p { class: "comic-note", "Choose a page with a saved cast and add a reference sheet to a replacement character in Character Builder." }
            } else {
                if panel_order.len() > 1 {
                    div { class: "comic-swap-panels", role: "group", aria_label: "Panels to edit",
                        span { "Panels" }
                        for (number, index) in panel_order.into_iter().enumerate() {
                            button {
                                class: "control-btn", key: "{index}", disabled: busy,
                                aria_pressed: "{selected_panels.read().contains(&index)}",
                                onclick: move |_| {
                                    let mut panels = selected_panels.write();
                                    if let Some(position) = panels.iter().position(|p| *p == index) {
                                        panels.remove(position);
                                    } else {
                                        panels.push(index);
                                    }
                                },
                                "{number + 1}"
                            }
                        }
                    }
                }
                for (index, row) in draft.iter().enumerate() {
                    div { class: "comic-character-swap-row",
                        label {
                            span { "Replace" }
                            select {
                                class: "comic-select comic-swap-from",
                                disabled: busy,
                                onchange: move |event| rows.write()[index].from = event.value(),
                                option { value: "", selected: row.from.is_empty(), "Original character" }
                                for person in &originals {
                                    option { key: "{person.id()}", value: "{person.id()}", selected: row.from == person.id(), "{person.get(\"name\")}" }
                                }
                            }
                        }
                        label {
                            span { "With" }
                            select {
                                class: "comic-select comic-swap-to",
                                disabled: busy,
                                // "<id>:<slot>": each of the character's reference pictures, by name.
                                onchange: move |event| {
                                    let value = event.value();
                                    let (to, picture) = value.rsplit_once(':').map_or((value.clone(), 0), |(id, n)| (id.to_string(), n.parse().unwrap_or(0)));
                                    let mut rows = rows.write();
                                    rows[index].to = to;
                                    rows[index].picture = picture;
                                },
                                option { value: "", selected: row.to.is_empty(), "Character with a reference picture" }
                                for person in &replacements {
                                    optgroup { key: "{person.id()}", label: "{person.get(\"name\")}",
                                        for (i, r) in person.references().into_iter().filter(|r| person.reference_file(&library, r.slot).is_some()).enumerate() {
                                            option { key: "{r.slot}", value: "{person.id()}:{r.slot}",
                                                selected: row.to == person.id() && (row.picture == r.slot || (row.picture == 0 && i == 0)),
                                                "{person.get(\"name\")}: {r.name}" }
                                        }
                                    }
                                }
                            }
                        }
                        input {
                            class: "comic-input comic-swap-cue", r#type: "text",
                            aria_label: "How to identify the original on this page",
                            placeholder: "Optional cue, e.g. person holding the lamp",
                            value: "{row.cue}", disabled: busy,
                            oninput: move |event| rows.write()[index].cue = event.value(),
                        }
                    }
                }
                div { class: "comic-row",
                    if can_add {
                        button { id: "comicAddSwapCharacter", class: "control-btn", disabled: busy,
                            onclick: move |_| rows.write().push(comic::CharacterReplacement::default()),
                            "Add second character"
                        }
                    } else if draft.len() == 2 {
                        button { class: "control-btn", disabled: busy,
                            onclick: move |_| { rows.write().pop(); },
                            "Remove second character"
                        }
                    }
                    button {
                        id: "comicRunCharacterSwap", class: "control-btn",
                        disabled: !ready || busy,
                        onclick: move |_| {
                            compare.call(render.id.clone());
                            crate::generate::swap_comic_characters(ui, data.clone(), &page, &render, &rows.peek(), &selected_panels.peek());
                        },
                        "Generate swap"
                    }
                }
            }
        }
        if let Some(cast) = applied_cast {
            button {
                id: "comicApplyReplacementCast", class: "control-btn",
                disabled: busy,
                onclick: move |_| accept.call(cast.clone()),
                "Use replacement cast"
            }
        }
    }
}

#[component]
fn ComicPromptDetails(title: &'static str, text: String) -> Element {
    let mut ui = use_context::<Ui>();
    rsx! {
        details { class: "comic-prompt-details",
            summary { "{title}" }
            button {
                class: "control-btn",
                onclick: {
                    let text = text.clone();
                    move |_| {
                        if crate::board::write_clipboard(&text) {
                            ui.toast("success", "Prompt copied");
                        }
                    }
                },
                Icon { name: "copy" }
                " Copy"
            }
            pre { class: "comic-prompt", "{text}" }
        }
    }
}

#[component]
fn ComicLettering(mut page: Signal<Page>, panel: usize, number: usize, active: Option<usize>, pin: bool,
    scope: Memo<std::path::PathBuf>, custom_styles: Signal<Vec<comic_styles::Preset>>, save: EventHandler<()>,
    /// Page: what the panel says, kind and words only; placing and styling
    /// are Lettering's.
    #[props(default)] words_only: bool,
    /// Lettering: only the piece chosen on the page or in the list.
    #[props(default)] only_active: bool,
) -> Element {
    let all_rows = page.read().lettering(panel).to_vec();
    let has_text = all_rows.iter().any(|row| !row.text.trim().is_empty());
    let rows: Vec<(usize, Lettering)> = all_rows.into_iter().enumerate()
        .filter(|(index, _)| !only_active || active == Some(*index)).collect();
    let has_edit = use_context::<Ui>().gen.read().lettering.is_some();
    rsx! {
        section { class: "comic-lettering", aria_label: "Panel {number} lettering",
            div { class: "comic-row comic-lettering-head",
                h4 { if words_only { "Words" } else if only_active { "Chosen piece · panel {number}" } else { "Lettering" } }
                if pin && has_text {
                    button {
                        id: "comicPinLettering",
                        class: "control-btn",
                        title: "Hold the current lettering positions in this panel",
                        onclick: move |_| {
                            let _ = document::eval(&format!("document.getElementById('comicLetteringLayer')?.pinLettering?.({panel});"));
                        },
                        "Pin positions"
                    }
                }
            }
            if words_only {
                p { class: "comic-hint comic-lettering-where", "What this panel says. Place and style it in the Lettering tab." }
            }
            if only_active && rows.is_empty() {
                p { class: "comic-hint", "Click a piece of lettering on the page or in the list to change it, or add words to this panel." }
            }
            for (index, row) in rows.into_iter() {
                div { key: "{index}",
                    class: if active == Some(index) { "comic-lettering-row proof-selected" } else { "comic-lettering-row" },
                    "data-lettering-row": "{panel}-{index}",
                    div { class: "comic-row",
                        div { class: "comic-view-toggle comic-lettering-kind", role: "group",
                            aria_label: "Panel {number}, lettering {index + 1} type",
                            for (kind, label) in [(LetteringKind::Balloon, "Speech"), (LetteringKind::Thought, "Thought"), (LetteringKind::Caption, "Caption"), (LetteringKind::Sfx, "SFX")] {
                                button {
                                    key: "{label}", class: "control-btn", r#type: "button",
                                    aria_pressed: "{row.kind == kind}",
                                    onclick: move |_| {
                                        page.write().edit_lettering(panel, |rows| {
                                            if let Some(row) = rows.get_mut(index) { row.kind = kind; }
                                        });
                                        save.call(());
                                    },
                                    "{label}"
                                }
                            }
                        }
                        button {
                            class: "action-button",
                            aria_label: "Remove lettering {index + 1} from panel {number}",
                            title: "Remove this lettering",
                            onclick: move |_| {
                                page.write().edit_lettering(panel, |rows| {
                                    if index < rows.len() { rows.remove(index); }
                                });
                                save.call(());
                            },
                            Icon { name: "x" }
                        }
                    }
                    div { class: "comic-field-head",
                        span { "Lettering text" }
                        ComicTextActions {
                            label: format!("panel {number}, lettering {} text", index + 1), text: row.text.clone(),
                            clear: move |_| {
                                page.write().edit_lettering(panel, |rows| {
                                    if let Some(row) = rows.get_mut(index) { row.text.clear(); }
                                });
                                save.call(());
                            }
                        }
                    }
                    textarea {
                        class: "comic-text",
                        rows: "2",
                        value: "{row.text}",
                        aria_label: "Panel {number}, lettering {index + 1} text",
                        placeholder: "Exact words to draw",
                        oninput: move |e: FormEvent| {
                            page.write().edit_lettering(panel, |rows| {
                                if let Some(row) = rows.get_mut(index) { row.text = e.value(); }
                            });
                            save.call(());
                        },
                    }
                    if !words_only {
                    if row.kind.has_tail() {
                        div { class: "comic-row comic-speaker-controls",
                          div { class: "comic-edit-field",
                            span { "Speaker" }
                            input {
                                class: "comic-input",
                                value: "{row.speaker}",
                                placeholder: "Optional name",
                                aria_label: "Panel {number}, lettering {index + 1} speaker",
                                oninput: move |e: FormEvent| {
                                    page.write().edit_lettering(panel, |rows| {
                                        if let Some(row) = rows.get_mut(index) { row.speaker = e.value(); }
                                    });
                                    save.call(());
                                },
                            }
                          }
                          label { class: "comic-edit-field",
                            span { "Speaker side" }
                            select {
                                class: "comic-select",
                                aria_label: "Panel {number}, lettering {index + 1} speaker side",
                                onchange: move |e: FormEvent| {
                                    let side = match e.value().as_str() {
                                        "left" => TailSide::Left,
                                        "center" => TailSide::Center,
                                        "right" => TailSide::Right,
                                        _ => TailSide::Auto,
                                    };
                                    page.write().edit_lettering(panel, |rows| {
                                        if let Some(row) = rows.get_mut(index) { row.tail = side; }
                                    });
                                    save.call(());
                                },
                                option { value: "auto", selected: row.tail == TailSide::Auto, "Auto" }
                                option { value: "left", selected: row.tail == TailSide::Left, "Left" }
                                option { value: "center", selected: row.tail == TailSide::Center, "Center" }
                                option { value: "right", selected: row.tail == TailSide::Right, "Right" }
                            }
                          }
                        if pin && !row.text.trim().is_empty() && row.style.shape != "plain" && row.style.tail_style != "none" {
                            button {
                                id: "comicAimTail-{panel}-{index}", class: "control-btn",
                                aria_label: "Aim tail for lettering {index + 1} in panel {number}",
                                onclick: move |_| {
                                    let _ = document::eval(&format!(
                                        "document.getElementById('comicLetteringLayer')?.aimTail?.({panel},{index},document.getElementById('comicAimTail-{panel}-{index}'));"
                                    ));
                                },
                                "Aim tail"
                            }
                        }
                        }
                    }
                    if row.position.is_some() || row.tip.is_some() || row.tail_origin.is_some() {
                        button {
                            class: "control-btn",
                            aria_label: "Reset placement of lettering {index + 1} in panel {number}",
                            onclick: move |_| {
                                page.write().edit_lettering(panel, |rows| {
                                    if let Some(row) = rows.get_mut(index) {
                                        row.position = None;
                                        row.tip = None;
                                        row.tail_origin = None;
                                    }
                                });
                                save.call(());
                            },
                            "Reset placement"
                        }
                    }
                    crate::comic_lettering::LetteringAppearance {
                        page, panel, number, index, kind: row.kind, style: row.style.clone(), scope, custom_styles, save
                    }
                    if has_edit || !row.placement.trim().is_empty() {
                        // Folded: only Model places it reads it.
                        details { class: "comic-placement-note",
                        summary { if row.placement.trim().is_empty() { "Placement note for the model" } else { "Placement note for the model (written)" } }
                        label { class: "comic-edit-field",
                            span { class: "comic-note",
                                "Used by Model places it too. Name the figure by panel and look, the empty area the lettering goes in, and how much of it may be covered."
                            }
                        input {
                            class: "comic-input",
                            r#type: "text",
                            value: "{row.placement}",
                            aria_label: "Panel {number}, lettering {index + 1} placement",
                            placeholder: "e.g. in the white gap top centre, just behind the witch in the top-left panel; her hat covers only the first letters",
                            oninput: move |e: FormEvent| {
                                page.write().edit_lettering(panel, |rows| {
                                    if let Some(row) = rows.get_mut(index) { row.placement = e.value(); }
                                });
                                save.call(());
                            },
                        }
                        }
                        }
                    }
                    }
                }
            }
            // Words are written here (Lettering), not in Page. The tools
            // beside the page add a piece where you click; this adds one
            // to the panel without placing it.
            button {
                class: "control-btn comic-add-lettering",
                aria_label: "Add words to panel {number}",
                onclick: move |_| {
                    page.write().edit_lettering(panel, |rows| rows.push(Lettering::default()));
                    save.call(());
                },
                Icon { name: "plus" }
                " Add words to panel {number}"
            }
        }
    }
}

/// What was deleted in this comic and in the library, to put back or to
/// remove for good.
#[component]
fn ComicTrash(library: std::path::PathBuf, scope: std::path::PathBuf, close: EventHandler<()>, restored: EventHandler<comic::TrashKind>) -> Element {
    let mut ui = use_context::<Ui>();
    // The library holds deleted comics and layouts; a comic holds its own
    // deleted pages and renders. The original comic is the library itself.
    let roots: Vec<std::path::PathBuf> = if scope == library { vec![library] } else { vec![scope, library] };
    let roots = use_signal(|| roots);
    let read = move || -> Vec<(usize, comic::Trashed)> {
        let mut all: Vec<_> = roots.peek().iter().enumerate()
            .flat_map(|(at, root)| comic::trash(root).into_iter().map(move |item| (at, item))).collect();
        all.sort_by(|a, b| b.1.deleted.cmp(&a.1.deleted));
        all
    };
    let mut items = use_signal(read);
    let mut emptying = use_signal(|| false);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let shut = move || {
        let _ = document::eval("document.getElementById('comicTrashDialog')?.close()");
        close.call(());
    };
    let count = items.read().len();
    rsx! {
        dialog {
            id: "comicTrashDialog", class: "comic-import-dialog comic-trash-dialog",
            aria_labelledby: "comicTrashTitle",
            onmounted: move |_| {
                let _ = document::eval("document.getElementById('comicTrashDialog')?.showModal()");
            },
            onkeydown: move |event| {
                if event.key() == Key::Escape {
                    event.prevent_default();
                    shut();
                }
            },
            div { class: "dialog-header",
                h3 { id: "comicTrashTitle", "Trash" }
                button { class: "dialog-close", aria_label: "Close trash", onclick: move |_| shut(), Icon { name: "x" } }
            }
            div { class: "comic-trash-list",
                if count == 0 {
                    p { class: "comic-note", "Nothing is in the trash. Deleted pages, renders, saved layouts, chats and comics wait here." }
                }
                for (at, item) in items.read().iter().cloned() {
                    div { key: "{at}-{item.id}", class: "comic-trash-item",
                        span { class: "comic-trash-kind", {match item.kind {
                            comic::TrashKind::Page => "Page",
                            comic::TrashKind::Render => "Render",
                            comic::TrashKind::Comic => "Comic",
                            comic::TrashKind::Layout => "Layout",
                            comic::TrashKind::Chat => "Chat",
                            comic::TrashKind::StyleTest => "Style test",
                            comic::TrashKind::Style => "Saved style",
                        }} }
                        span { class: "comic-trash-name", "{item.name}",
                            // In another comic, the library's own pages are the Original comic's.
                            if at == 1 && matches!(item.kind, comic::TrashKind::Page | comic::TrashKind::Render) {
                                small { " · Original comic" }
                            }
                        }
                        span { class: "comic-trash-when", {match now.saturating_sub(item.deleted) {
                            age if age < 90 => "just now".to_string(),
                            age if age < 5400 => format!("{} min ago", age / 60),
                            age if age < 129_600 => format!("{} h ago", age / 3600),
                            age => format!("{} days ago", age / 86_400),
                        }} }
                        button { class: "control-btn", onclick: move |_| {
                            let result = comic::restore(&roots.peek()[at], &item.id);
                            match result {
                                Ok(back) => {
                                    ui.toast("success", format!("{} is back.", back.name));
                                    items.set(read());
                                    restored.call(back.kind);
                                }
                                Err(error) => ui.toast("error", format!("Not put back: {}", plain(&error))),
                            }
                        }, "Put back" }
                    }
                }
            }
            div { class: "comic-trash-foot",
                if emptying() {
                    span { "Remove {count} for good? This cannot be undone." }
                    button { class: "control-btn", onclick: move |_| emptying.set(false), "Keep" }
                    button { id: "comicTrashEmptyConfirm", class: "control-btn danger", onclick: move |_| {
                        let failed = roots.peek().iter().filter_map(|root| comic::empty_trash(root).err()).next();
                        if let Some(error) = failed {
                            ui.toast("error", format!("The trash was not emptied: {}", plain(&error)));
                        }
                        emptying.set(false);
                        items.set(read());
                    }, "Remove for good" }
                } else {
                    button { id: "comicTrashEmpty", class: "control-btn", disabled: count == 0, onclick: move |_| emptying.set(true), "Empty trash…" }
                }
            }
        }
    }
}
