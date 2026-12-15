//! Final proof: every page of the comic at once, to order, annotate and
//! bundle as a book.

use crate::{icons::Icon, ui::Ui};
use dioxus::prelude::*;
use pw_core::{
    comic::{self, Book, Comic, Page},
    comic_book::{self, Format},
};
use std::path::{Path, PathBuf};

fn label(format: Format) -> (&'static str, &'static str) {
    match format {
        Format::Epub => ("EPUB", "E-readers, phones and tablets"),
        Format::Cbz => ("CBZ", "Comic reader apps"),
        Format::Pdf => ("PDF", "Print and sharing"),
        Format::Folder => ("Image folder", "Numbered pictures"),
    }
}

/// Where the book goes (None: cancelled). With `PW_TEST_DIALOG_FILE` set its
/// content is the answer, as for the app's other dialogs.
async fn destination(format: Format, title: &str) -> Option<PathBuf> {
    let safe: String = title.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '-' } else { c }).collect();
    let safe = if safe.trim().is_empty() { "Comic".to_owned() } else { safe.trim().to_owned() };
    if let Some(answer) = std::env::var_os("PW_TEST_DIALOG_FILE") {
        return std::fs::read_to_string(answer).ok().filter(|s| !s.trim().is_empty()).map(|s| PathBuf::from(s.trim()));
    }
    match format.extension() {
        Some(extension) => rfd::AsyncFileDialog::new().set_title("Export book")
            .set_file_name(format!("{safe}.{extension}")).add_filter(label(format).0, &[extension])
            .save_file().await.map(|file| file.path().to_owned()),
        // The pictures go in a folder of the book's own name, not loose among other files.
        None => rfd::AsyncFileDialog::new().set_title("Choose where the book's folder is made")
            .pick_folder().await.map(|folder| folder.path().join(safe)),
    }
}

#[component]
pub fn FinalProof(
    data: PathBuf,
    project: String,
    title: String,
    shared: Signal<Comic>,
    /// The page open in the editor: a change to it here goes through this,
    /// or the editor's next save would undo it.
    page: Signal<Page>,
    version: Signal<u32>,
    open: EventHandler<String>,
    changed: EventHandler<()>,
    /// A page was moved: the editor renumbers the pages.
    moved: EventHandler<()>,
) -> Element {
    let mut ui = use_context::<Ui>();
    let scope = use_signal(|| data);
    let pages = use_memo(move || {
        version.read();
        comic_book::proof(&scope.read())
    });
    let mut chosen = use_signal(|| page.peek().id().to_owned());
    let mut drag = use_signal(|| None::<usize>);
    let mut over = use_signal(|| None::<usize>);
    let mut format = use_signal(|| Format::Epub);
    let mut exporting = use_signal(|| false);
    let mut drawing = use_signal(|| false);

    let mut refresh = move || {
        version.with_mut(|version| *version = version.wrapping_add(1));
        changed.call(());
    };
    let mut edit = move |id: &str, what: &str, change: &dyn Fn(&mut Page, &Path) -> std::io::Result<()>| {
        let data = scope.peek().clone();
        let result = if page.peek().id() == id {
            let mut current = page.peek().clone();
            change(&mut current, &data).and_then(|()| comic::save_page(&data, &current)).map(|()| page.set(current))
        } else {
            match comic::pages(&data).into_iter().find(|p| p.id() == id) {
                Some(mut other) => change(&mut other, &data).and_then(|()| comic::save_page(&data, &other)),
                None => Ok(()),
            }
        };
        match result {
            Ok(()) => refresh(),
            Err(problem) => ui.toast("error", format!("{what}: {problem}")),
        }
    };
    let self_moved = moved;
    let mut place = move |name: &str, to: usize| {
        let data = scope.peek().clone();
        let moved = comic::placed_order(&data, name, to).and_then(|order| {
            let Some(order) = order else { return Ok(false) };
            shared.write().order = order;
            comic::save_comic(&data, &shared.peek()).map(|()| true)
        });
        match moved {
            Ok(true) => {
                refresh();
                self_moved.call(());
            }
            Ok(false) => {}
            Err(problem) => ui.toast("error", format!("The page was not moved: {problem}")),
        }
    };

    let list = pages();
    let approved = list.iter().filter(|p| p.approved).count();
    let unapproved: Vec<&str> = list.iter().filter(|p| !p.approved && p.render.is_some()).map(|p| p.name.as_str()).collect();
    let empty: Vec<&str> = list.iter().filter(|p| p.render.is_none()).map(|p| p.name.as_str()).collect();
    let wordless: Vec<&str> = list.iter().filter(|p| p.words_waiting).map(|p| p.name.as_str()).collect();
    let stale: Vec<&str> = list.iter().filter(|p| p.words_stale).map(|p| p.name.as_str()).collect();
    let wordless_ids: Vec<String> = list.iter().filter(|p| p.words_waiting).map(|p| p.id.clone()).collect();
    let names = |names: &[&str]| match names {
        [one] => format!("{one} is"),
        [one, two] => format!("{one} and {two} are"),
        many => format!("{} pages are", many.len()),
    };
    let picked = list.iter().position(|p| p.id == chosen());
    let book = shared.read().book.clone();
    let book_title = if book.title.trim().is_empty() { title.clone() } else { book.title.trim().to_owned() };
    rsx! {
        div { id: "comicProof", class: "comic-proof",
            div { class: "comic-proof-pages",
                p { class: "comic-proof-count",
                    "{list.len()} pages · {approved} approved · drag a page to move it"
                }
                div {
                    class: if drag().is_some() { "comic-proof-grid dragging" } else { "comic-proof-grid" },
                    onmouseup: move |_| {
                        let (from, to) = (drag.take(), over.take());
                        if let (Some(from), Some(to)) = (from, to) {
                            let name = pages.peek().get(from).map(|p| p.name.clone());
                            if let Some(name) = name { place(&name, to); }
                        }
                    },
                    onmouseleave: move |_| { drag.set(None); over.set(None); },
                    for (index, entry) in list.iter().enumerate() {
                        div {
                            key: "{entry.id}",
                            class: "comic-proof-card",
                            role: "button", tabindex: "0",
                            "data-page": "{entry.name}",
                            aria_pressed: "{picked == Some(index)}",
                            "data-drop": if drag().is_some_and(|from| from != index) && over() == Some(index) { "true" },
                            // Not the default: that would start selecting the text around the grid.
                            onmousedown: { let id = entry.id.clone(); move |e: MouseEvent| { e.prevent_default(); chosen.set(id.clone()); drag.set(Some(index)); over.set(None); } },
                            onmousemove: move |_| if drag.peek().is_some() && *over.peek() != Some(index) { over.set(Some(index)) },
                            onkeydown: { let id = entry.id.clone(); move |e: KeyboardEvent| if matches!(e.key(), Key::Enter) || e.code() == Code::Space { chosen.set(id.clone()) } },
                            ondoubleclick: { let name = entry.name.clone(); move |_| open.call(name.clone()) },
                            if let Some(render) = &entry.render {
                                img { src: crate::comic::render_url(&project, &entry.id, render), alt: "", draggable: "false", loading: "lazy" }
                            } else {
                                div { class: "comic-proof-blank", "No picture yet" }
                            }
                            div { class: "comic-proof-card-foot",
                                span { class: "comic-proof-name", title: if entry.chapter.is_empty() { String::new() } else { format!("Chapter: {}", entry.chapter) },
                                    if !entry.chapter.is_empty() { strong { "{entry.chapter} · " } }
                                    "{index + 1} · {entry.name}"
                                }
                                if !entry.note.trim().is_empty() {
                                    span { class: "comic-proof-noted", title: "Has a note", Icon { name: "message-square" } }
                                }
                                if entry.approved {
                                    span { class: "comic-proof-ok", title: "Approved", Icon { name: "check" } }
                                } else if entry.render.is_some() {
                                    small { "Not approved" }
                                }
                            }
                        }
                    }
                }
                if let Some(index) = picked {
                    section { class: "comic-proof-chosen", aria_label: "Chosen page",
                        label { r#for: "comicProofNote", "Note on {list[index].name}" }
                        textarea {
                            key: "{list[index].id}",
                            id: "comicProofNote", class: "comic-text", rows: "2",
                            placeholder: "A note to yourself about this page (not exported)",
                            initial_value: "{list[index].note}",
                            onchange: { let id = list[index].id.clone(); move |e: FormEvent| {
                                let note = e.value();
                                edit(&id, "The note was not saved", &|page, _| { page.note = note.trim().to_owned(); Ok(()) });
                            } },
                        }
                        div { class: "comic-row",
                            button { id: "comicProofOpen", class: "control-btn",
                                onclick: { let name = list[index].name.clone(); move |_| open.call(name.clone()) },
                                "Open page" }
                            if let Some(render) = list[index].render.clone() {
                                button { id: "comicProofApprove", class: "control-btn", aria_pressed: "{list[index].approved}",
                                    onclick: { let (id, was) = (list[index].id.clone(), list[index].approved); move |_| {
                                        let render = render.clone();
                                        edit(&id, "Could not update approval", &move |page, data| if was {
                                            page.clear_approval();
                                            Ok(())
                                        } else {
                                            page.approve_render(data, &render)
                                        });
                                    } },
                                    Icon { name: "check" }
                                    if list[index].approved { " Approved · reopen" } else { " Approve page" }
                                }
                            }
                            button { id: "comicProofEarlier", class: "control-btn", disabled: index == 0,
                                onclick: { let name = list[index].name.clone(); move |_| place(&name, index.saturating_sub(1)) },
                                Icon { name: "arrow-left" } " Earlier" }
                            button { id: "comicProofLater", class: "control-btn", disabled: index + 1 == list.len(),
                                onclick: { let name = list[index].name.clone(); move |_| place(&name, index + 1) },
                                "Later " Icon { name: "arrow-right" } }
                        }
                    }
                }
            }
            aside { class: "comic-proof-book", aria_label: "Book",
                BookDetails { data: scope.read().clone(), title: title.clone(), shared }
                h3 { "Bundle" }
                div { class: "comic-proof-formats", role: "radiogroup", aria_label: "Format",
                    for choice in Format::ALL {
                        label { class: "comic-proof-check",
                            input { r#type: "radio", name: "comicBookFormat", checked: format() == choice,
                                onchange: move |_| format.set(choice) }
                            span { "{label(choice).0}" }
                            small { "{label(choice).1}" }
                        }
                    }
                }
                // Stays at the foot of the column while the details scroll.
                div { class: "comic-proof-export",
                if !stale.is_empty() {
                    p { class: "comic-proof-warning", role: "status",
                        "{names(&stale)} lettered for panels moved since the picture was made: the words cannot be drawn on it. Generate the page again, or Reset panels in the Page tab." }
                }
                // Placed lettering is drawn by Draw as placed or a model;
                // undrawn, the book would have the page without words.
                if !wordless.is_empty() {
                    p { class: "comic-proof-warning", role: "status",
                        "{names(&wordless)} lettered but the words are not drawn on the picture yet: the book would have none." }
                    button { id: "comicProofDrawWords", class: "control-btn",
                        disabled: drawing() || exporting(),
                        title: "Draw the placed lettering on each of these pages, as Draw as placed does, and use the lettered take as the page's picture",
                        onclick: {
                            let ids = wordless_ids.clone();
                            let project = project.clone();
                            move |_| {
                                let ids = ids.clone();
                                let project = project.clone();
                                let mut edit = edit;
                                drawing.set(true);
                                spawn(async move {
                                    let data = scope.peek().clone();
                                    for id in ids {
                                        let Some(saved) = comic::pages(&data).into_iter().find(|p| p.id() == id) else { continue };
                                        let current = if page.peek().id() == id { page.peek().clone() } else { saved };
                                        let Some(render) = comic_book::proof(&data).into_iter().find(|p| p.id == id).and_then(|p| p.render)
                                            .and_then(|render| comic::renders(&data, &id).into_iter().find(|r| r.id == render)) else { continue };
                                        let Some((prompt, plan)) = current.words_to_draw(&render) else { continue };
                                        let image = crate::comic::render_url(&project, &id, &render.id);
                                        match crate::comic_lettering::apply(ui, data.clone(), id.clone(), image, &render.id, plan, prompt, render.seed).await {
                                            Ok(made) => edit(&id, "The lettered take was not made the page's picture", &|p, data| {
                                                if p.approved_render().is_some() { p.approve_render(data, &made) } else { p.preferred_render = Some(made.clone()); Ok(()) }
                                            }),
                                            Err(problem) => ui.toast("error", format!("{}: the words were not drawn: {problem}", current.name)),
                                        }
                                    }
                                    drawing.set(false);
                                });
                            }
                        },
                        if drawing() { "Drawing the words…" } else { "Draw the words on them" }
                    }
                }
                if !empty.is_empty() {
                    p { class: "comic-proof-warning", role: "status",
                        "{names(&empty)} without a picture. Render or import one before exporting." }
                } else if !unapproved.is_empty() {
                    p { class: "comic-proof-warning", role: "status",
                        "{names(&unapproved)} not approved. The export includes them all the same." }
                }
                // A page without a picture cannot go in the book: the button
                // waits, rather than asking where to save and then refusing.
                button { id: "comicExportBook", class: "control-btn primary",
                    disabled: exporting() || list.is_empty() || !empty.is_empty(),
                    onclick: move |_| {
                        let (format, data, title) = (format(), scope.peek().clone(), book_title.clone());
                        exporting.set(true);
                        spawn(async move {
                            if let Some(out) = destination(format, &title).await {
                                let shown = out.display().to_string();
                                match tokio::task::spawn_blocking(move || comic_book::export(&data, &title, &out, format)).await {
                                    Ok(Ok(count)) => ui.toast("success", format!("Exported {count} pages to {shown}")),
                                    Ok(Err(problem)) => ui.toast("error", format!("Could not export the book: {problem}")),
                                    Err(problem) => ui.toast("error", format!("Could not export the book: {problem}")),
                                }
                            }
                            exporting.set(false);
                        });
                    },
                    if exporting() { "Exporting…" } else { "Export book" }
                }
                }
            }
        }
    }
}

/// The details written into an exported book: in Final proof and in Start.
#[component]
pub fn BookDetails(data: ReadSignal<PathBuf>, title: String, shared: Signal<Comic>) -> Element {
    let mut ui = use_context::<Ui>();
    let mut set_book = move |change: &dyn Fn(&mut Book)| {
        change(&mut shared.write().book);
        if let Err(problem) = comic::save_comic(&data.peek(), &shared.peek()) {
            ui.toast("error", format!("The book details could not be saved: {problem}"));
        }
    };
    let book = shared.read().book.clone();
    // The text fields are given their text once and then left alone: a redraw
    // while someone types must not put the saved text back. `wide` fields
    // take the whole row.
    let fields: [(&str, &str, &str, bool, String, fn(&mut Book, String)); 14] = [
        ("comicBookTitle", "Title", &title, true, book.title.clone(), |book, value| book.title = value),
        ("comicBookAuthor", "Writer", "", false, book.author.clone(), |book, value| book.author = value),
        ("comicBookArtist", "Artist", "", false, book.artist.clone(), |book, value| book.artist = value),
        ("comicBookLetterer", "Letterer", "", false, book.letterer.clone(), |book, value| book.letterer = value),
        ("comicBookPublisher", "Publisher", "", false, book.publisher.clone(), |book, value| book.publisher = value),
        ("comicBookSeries", "Series", "", false, book.series.clone(), |book, value| book.series = value),
        ("comicBookIssue", "Issue", "", false, book.issue.clone(), |book, value| book.issue = value),
        ("comicBookYear", "Year", "", false, book.year.clone(), |book, value| book.year = value),
        ("comicBookLanguage", "Language (en, ja…)", "en", false, book.language.clone(), |book, value| book.language = value),
        ("comicBookGenre", "Genre", "", false, book.genre.clone(), |book, value| book.genre = value),
        ("comicBookRating", "", "", false, String::new(), |_, _| {}),
        ("comicBookTags", "Tags (comma between)", "", true, book.tags.clone(), |book, value| book.tags = value),
        ("comicBookRights", "Copyright", "", true, book.rights.clone(), |book, value| book.rights = value),
        ("comicBookWebsite", "Website", "", true, book.website.clone(), |book, value| book.website = value),
    ];
    let rating = book.age_rating.clone();
    rsx! {
        h3 { "Book details" }
        p { class: "comic-hint", "Written into the EPUB, CBZ and PDF you export. All optional." }
        div { class: "comic-book-grid",
            for (id, name, hint, wide, value, set) in fields {
                if id == "comicBookRating" {
                    div { class: "comic-book-field",
                        label { r#for: "comicBookRating", "Age rating" }
                        select { id: "comicBookRating", class: "comic-select",
                            onchange: move |e: FormEvent| set_book(&|book| book.age_rating = e.value()),
                            option { value: "", selected: rating.is_empty(), "Not rated" }
                            for r in comic::AGE_RATINGS {
                                option { value: "{r}", selected: rating == r, "{r}" }
                            }
                        }
                    }
                } else {
                    div { class: if wide { "comic-book-field wide" } else { "comic-book-field" },
                        label { r#for: id, "{name}" }
                        input { id, class: "comic-input wide", r#type: "text", initial_value: value, placeholder: hint,
                            onchange: move |e: FormEvent| set_book(&|book| set(book, e.value().trim().to_owned())) }
                    }
                }
            }
            div { class: "comic-book-field wide",
                label { r#for: "comicBookSummary", "Summary" }
                textarea { id: "comicBookSummary", class: "comic-text", rows: "3", initial_value: "{book.summary}",
                    onchange: move |e: FormEvent| set_book(&|book| book.summary = e.value().trim().to_owned()) }
            }
        }
        label { class: "comic-proof-check",
            input { id: "comicBookRtl", r#type: "checkbox", checked: book.rtl,
                onchange: move |e: FormEvent| set_book(&|book| book.rtl = e.checked()) }
            "Pages turn right to left"
        }
    }
}
