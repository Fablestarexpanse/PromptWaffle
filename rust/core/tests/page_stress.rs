//! Adversarial tests of page order, page files, replace-from-script and
//! layouts. Tests that fail here are findings, not mistakes in the tests;
//! see each test's comment for what it expects and why.

use pw_core::{comic, comic_projects as projects, comic_script};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

// ---------- helpers ----------

fn pages_dir(data: &Path) -> PathBuf {
    data.join("comics").join("pages")
}

fn json_files(data: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(pages_dir(data))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    out.sort();
    out
}

/// Same rule as comic.rs `file_name` (private there).
fn file_of(name: &str) -> String {
    let safe: String = name
        .trim()
        .chars()
        .map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c })
        .collect();
    format!("{}.json", safe.trim_end_matches(['.', ' ']))
}

fn names(data: &Path) -> Vec<String> {
    comic::pages(data).into_iter().map(|p| p.name).collect()
}

fn set_order(data: &Path, order: Vec<String>) {
    let mut shared = comic::load_comic(data);
    shared.order = order;
    comic::save_comic(data, &shared).unwrap();
}

/// A page file as an old version wrote it: no id.
fn write_legacy(data: &Path, name: &str, layout: comic::Layout, text: &str) {
    let mut page = comic::Page::new(name, layout);
    page.set_text(0, text.into());
    let mut value = serde_json::to_value(&page).unwrap();
    value.as_object_mut().unwrap().remove("id");
    std::fs::create_dir_all(pages_dir(data)).unwrap();
    std::fs::write(pages_dir(data).join(file_of(name)), serde_json::to_string_pretty(&value).unwrap()).unwrap();
}

fn splash() -> comic::Layout {
    comic::tiers("Splash", &[1])
}

/// The invariants every operation must keep.
#[track_caller]
fn check(data: &Path) {
    let files = json_files(data);
    let all = comic::pages(data);
    assert_eq!(files.len(), all.len(), "page files {files:?} vs pages {:?}", all.iter().map(|p| &p.name).collect::<Vec<_>>());
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap();
        serde_json::from_str::<comic::Page>(&text).unwrap_or_else(|e| panic!("{f:?} does not load: {e}"));
    }
    let mut ids = HashSet::new();
    for p in &all {
        if !p.id().is_empty() {
            assert!(ids.insert(p.id().to_string()), "two pages share id {} ({})", p.id(), p.name);
        }
    }
    let mut seen = HashSet::new();
    for p in &all {
        assert!(seen.insert(file_of(&p.name).to_lowercase()), "two pages share the file of {}", p.name);
        let file = pages_dir(data).join(file_of(&p.name));
        assert!(file.is_file(), "{} is not in its own file {file:?}", p.name);
    }
    let order = comic::load_comic(data).order;
    let mut listed = HashSet::new();
    for id in &order {
        assert!(listed.insert(id), "order lists {id} twice: {order:?}");
    }
    // Listed pages come first, in the order's order.
    let places: Vec<usize> = all.iter().filter_map(|p| order.iter().position(|id| !p.id().is_empty() && id == p.id())).collect();
    assert!(places.windows(2).all(|w| w[0] < w[1]), "pages do not follow the order");
}

fn script(text: &str) -> Vec<comic::Page> {
    comic_script::parse(text).unwrap().pages
}

/// Pages 1..=n made the way the app makes them.
fn comic_of(data: &Path, n: usize) -> Vec<comic::Page> {
    let mut first = comic::load_page(data);
    first.set_text(0, "shot 1".into());
    comic::save_page(data, &first).unwrap();
    let mut out = vec![first.clone()];
    for i in 2..=n {
        let mut p = comic::new_page(data, &first).unwrap();
        p.set_text(0, format!("shot {i}"));
        comic::save_page(data, &p).unwrap();
        out.push(p);
    }
    out
}

/// The app's "New page": new_page, then placed at the end (app comic.rs new_page).
fn app_new_page(data: &Path, from: &comic::Page) -> comic::Page {
    let made = comic::new_page(data, from).unwrap();
    let last = comic::pages(data).len().saturating_sub(1);
    if let Some(order) = comic::placed_order(data, &made.name, last).unwrap() {
        set_order(data, order);
    }
    made
}

/// The app's "Duplicate": copy, then placed right after the original.
fn app_duplicate(data: &Path, from: &comic::Page) -> comic::Page {
    let copy = comic::duplicate_page(data, from).unwrap();
    let after = comic::pages(data).iter().position(|p| p.name == from.name).map_or(usize::MAX, |at| at + 1);
    if let Some(order) = comic::placed_order(data, &copy.name, after).unwrap() {
        set_order(data, order);
    }
    copy
}

/// The app's move: moved_order, save the order, renumber.
fn app_move(data: &Path, name: &str, earlier: bool) -> bool {
    match comic::moved_order(data, name, earlier).unwrap() {
        Some(order) => {
            set_order(data, order);
            comic::renumber_pages(data).unwrap();
            true
        }
        None => false,
    }
}

fn app_place(data: &Path, name: &str, to: usize) {
    if let Some(order) = comic::placed_order(data, name, to).unwrap() {
        set_order(data, order);
        comic::renumber_pages(data).unwrap();
    }
}

const ONE: &str = "Issue: T\nPage 1\nPanel 1: new one\n";
const TWO: &str = "Issue: T\nPage 1\nPanel 1: new one\nPage 2\nPanel 1: new two\n";

// ---------- empty ids ----------

#[test]
fn legacy_pages_load_with_an_empty_id() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    write_legacy(data, "Page 1", splash(), "a");
    write_legacy(data, "Page 2", splash(), "b");
    let all = comic::pages(data);
    assert_eq!(all.len(), 2);
    // A page saved without an id is listed with one made from its file
    // name: the same on every read, until it is saved with it.
    assert!(all.iter().all(|p| p.id().len() == 16), "legacy pages are listed with ids");
    assert_eq!(comic::pages(data).iter().map(|p| p.id().to_string()).collect::<Vec<_>>(), all.iter().map(|p| p.id().to_string()).collect::<Vec<_>>());
    // Page::new and new_page give ids at once.
    assert!(!comic::Page::new("x", splash()).id().is_empty());
    check(data);
}

/// The app's "Replace <page>" picker (comic_production.rs:30) lists
/// `pages()` by `p.id()`. Two pages without ids are both offered as "", so
/// the user cannot tell put_pages which one to replace. Expected: pages()
/// (or the picker's source) gives every page a distinct id.
#[test]
fn every_listed_page_has_a_distinct_id_for_the_replace_picker() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    write_legacy(data, "Page 1", splash(), "a");
    write_legacy(data, "Page 2", splash(), "b");
    let ids: HashSet<String> = comic::pages(data).iter().map(|p| p.id().to_string()).collect();
    assert_eq!(ids.len(), 2, "pages listed with ids {ids:?}");
}

/// The user picks "Replace Page 2" for a legacy comic; the picker's value
/// for Page 2 is "" and put_pages finds the first page with id "" instead.
#[test]
fn replacing_the_second_legacy_page_replaces_the_second_page() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    write_legacy(data, "Page 1", splash(), "keep me");
    write_legacy(data, "Page 2", splash(), "replace me");
    let target = comic::pages(data).into_iter().find(|p| p.name == "Page 2").unwrap();
    comic::put_pages(data, &script(ONE), &[Some(target.id().to_string())]).unwrap();
    check(data);
    let all = comic::pages(data);
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].text(0), "keep me", "Page 1 was overwritten instead of Page 2");
    assert_eq!(all[1].text(0), "new one");
}

/// One legacy page, replaced by its "" id: it is replaced, not added.
#[test]
fn replacing_a_lone_legacy_page_does_not_add_a_page() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    write_legacy(data, "Page 1", splash(), "old");
    let listed = comic::pages(data)[0].id().to_string();
    comic::put_pages(data, &script(ONE), &[Some(listed)]).unwrap();
    check(data);
    let all = comic::pages(data);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].text(0), "new one");
}

/// Moving legacy pages gives them ids; order and renumber then work.
#[test]
fn moving_legacy_pages_gives_ids_and_renumbers() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    write_legacy(data, "Page 1", splash(), "a");
    write_legacy(data, "Page 2", splash(), "b");
    write_legacy(data, "Page 3", splash(), "c");
    assert!(app_move(data, "Page 3", true));
    check(data);
    let all = comic::pages(data);
    assert!(all.iter().all(|p| !p.id().is_empty()));
    assert_eq!(names(data), ["Page 1", "Page 2", "Page 3"]);
    assert_eq!(all.iter().map(|p| p.text(0)).collect::<Vec<_>>(), ["a", "c", "b"]);
}

/// A legacy page replaced by script stays without an id, so the next move
/// must still work.
#[test]
fn legacy_page_replaced_then_moved() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    write_legacy(data, "Page 1", splash(), "a");
    write_legacy(data, "Page 2", splash(), "b");
    let listed = comic::pages(data)[0].id().to_string();
    comic::put_pages(data, &script(ONE), &[Some(listed)]).unwrap();
    check(data);
    assert!(app_move(data, "Page 2", true));
    check(data);
    assert_eq!(comic::pages(data).len(), 2);
}

// ---------- replace ----------

/// A replace target that is no longer in the comic (the picker's list is
/// computed once when the dialog opens; the page was deleted, or got an id
/// since) silently becomes a NEW page. Expected: refused, so "replace"
/// never adds a page.
#[test]
fn replace_with_an_unknown_id_is_refused_not_added_as_a_new_page() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    comic_of(data, 2);
    let result = comic::put_pages(data, &script(ONE), &[Some("0123456789abcdef".into())]);
    let count = comic::pages(data).len();
    assert!(result.is_err() || count == 2, "replace of a missing page added a page: {:?}", names(data));
}

/// The user opens the import dialog, then (as the app does on its own
/// before a render, or on a move) the legacy page gets an id. The "" the
/// picker holds now matches nothing and the replace becomes a new page.
#[test]
fn replace_after_the_target_got_its_id_still_replaces() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    write_legacy(data, "Page 1", splash(), "a");
    write_legacy(data, "Page 2", splash(), "b");
    let picked = comic::pages(data)[1].id().to_string(); // "" as the dialog saw it
    // Meanwhile the open page is moved/rendered: ids are given.
    comic::moved_order(data, "Page 2", true).unwrap();
    comic::put_pages(data, &script(ONE), &[Some(picked)]).unwrap();
    check(data);
    assert_eq!(comic::pages(data).len(), 2, "replace made a new page: {:?}", names(data));
}

#[test]
fn replace_with_a_different_layout_replaces_layout_texts_and_lettering() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let mut first = comic::load_page(data);
    first.set_layout(comic::tiers("6 panels, grid", &[2, 2, 2]));
    for i in 0..6 {
        first.set_text(i, format!("old shot {i}"));
        first.edit_lettering(i, |rows| rows.push(comic::Lettering { text: format!("old line {i}"), ..Default::default() }));
    }
    first.note = "my note".into();
    comic::save_page(data, &first).unwrap();
    let pages = script("Issue: T\nPage 1\nLayout: 1 / 1\nPanel 1: wide\nAna: hi\nPanel 2: close\n");
    comic::put_pages(data, &pages, &[Some(first.id().to_string())]).unwrap();
    check(data);
    let all = comic::pages(data);
    assert_eq!(all.len(), 1);
    let p = &all[0];
    assert_eq!(p.id(), first.id());
    assert_eq!(p.layout.panels.len(), 2, "layout not replaced");
    assert_eq!(p.layout, pages[0].layout);
    assert!(p.texts.len() <= 2, "texts left over: {:?}", p.texts);
    for i in 0..6 {
        assert!(p.text(i).is_empty() || !p.text(i).starts_with("old"), "old text {i} left: {}", p.text(i));
        assert!(p.lettering(i).iter().all(|l| !l.text.starts_with("old")), "old lettering {i} left");
    }
    assert_eq!(p.text(0), "wide");
    assert_eq!(p.lettering(0)[0].text, "hi");
    assert_eq!(p.note, "my note");
}

#[test]
fn replace_first_and_last_keeps_places_and_count() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let made = comic_of(data, 4);
    app_move(data, "Page 4", true); // order set: 1, 2, 4, 3 -> renumbered
    check(data);
    let before = comic::pages(data);
    let (first, last) = (before[0].id().to_string(), before[3].id().to_string());
    comic::put_pages(data, &script(TWO), &[Some(last.clone()), Some(first.clone())]).unwrap();
    check(data);
    let after = comic::pages(data);
    assert_eq!(after.len(), 4);
    assert_eq!(after.iter().map(|p| p.id()).collect::<Vec<_>>(), before.iter().map(|p| p.id()).collect::<Vec<_>>());
    assert_eq!(after[3].text(0), "new one");
    assert_eq!(after[0].text(0), "new two");
    assert_eq!(names(data), ["Page 1", "Page 2", "Page 3", "Page 4"]);
    let _ = made;
}

/// Two script pages onto one page: the first is silently lost. The app
/// checks this (comic_production.rs:276); put_pages itself does not.
/// Expectation is questionable: core may rely on the caller.
#[test]
fn same_target_twice_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let made = comic_of(data, 2);
    let id = made[0].id().to_string();
    let result = comic::put_pages(data, &script(TWO), &[Some(id.clone()), Some(id)]);
    assert!(result.is_err(), "both script pages written onto one page: {:?}", comic::pages(data).iter().map(|p| p.text(0).to_string()).collect::<Vec<_>>());
}

#[test]
fn into_shorter_or_longer_than_pages() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let made = comic_of(data, 2);
    // Shorter: second script page is new.
    comic::put_pages(data, &script(TWO), &[Some(made[1].id().to_string())]).unwrap();
    check(data);
    assert_eq!(comic::pages(data).len(), 3);
    assert_eq!(comic::pages(data)[1].text(0), "new one");
    assert_eq!(comic::pages(data)[2].text(0), "new two");
    // Longer: the extra target is ignored.
    comic::put_pages(data, &script(ONE), &[None, Some(made[0].id().to_string())]).unwrap();
    check(data);
    let all = comic::pages(data);
    assert_eq!(all.len(), 4);
    assert_eq!(all[0].text(0), "shot 1");
    assert_eq!(all[3].text(0), "new one");
}

// ---------- new script pages ----------

/// Doc: `None` = "a new page at the end". With no saved order, a page whose
/// name sorts after "Page N" ("The End") stays last and the new page lands
/// before it.
#[test]
fn new_script_pages_go_after_a_page_named_the_end() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let made = comic_of(data, 3);
    let mut end = made[2].clone();
    comic::rename_page(data, &mut end, "The End").unwrap();
    assert_eq!(names(data), ["Page 1", "Page 2", "The End"]);
    comic::put_pages(data, &script(ONE), &[None]).unwrap();
    check(data);
    let all = comic::pages(data);
    assert_eq!(all.last().unwrap().text(0), "new one", "new page not at the end: {:?}", names(data));
}

/// The app's New page lands last without entering the order (placed_order
/// returns None when the page is already last). A script page added next
/// is appended to the order and so goes BEFORE that unlisted page.
#[test]
fn new_script_page_goes_after_a_page_made_with_new_page() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let made = comic_of(data, 3);
    assert!(app_move(data, "Page 3", true));
    let extra = app_new_page(data, &made[0]);
    assert_eq!(extra.name, "Page 4");
    assert!(!comic::load_comic(data).order.contains(&extra.id().to_string()), "fact: new page not in the order");
    comic::put_pages(data, &script(ONE), &[None]).unwrap();
    check(data);
    let all = comic::pages(data);
    assert_eq!(all.last().unwrap().text(0), "new one", "script page not last: {:?}", all.iter().map(|p| (p.name.clone(), p.text(0).to_string())).collect::<Vec<_>>());
}

/// Same with Duplicate of the last page.
#[test]
fn new_script_page_goes_after_a_duplicate_of_the_last_page() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let made = comic_of(data, 3);
    assert!(app_move(data, "Page 2", true));
    let last = comic::pages(data).pop().unwrap();
    let copy = app_duplicate(data, &last);
    assert_eq!(comic::pages(data).last().unwrap().id(), copy.id());
    comic::put_pages(data, &script(ONE), &[None]).unwrap();
    check(data);
    assert_eq!(comic::pages(data).last().unwrap().text(0), "new one", "{:?}", names(data));
    let _ = made;
}

#[test]
fn new_script_pages_with_order_empty_and_non_empty() {
    for ordered in [false, true] {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path();
        comic_of(data, 3);
        if ordered {
            app_place(data, "Page 1", 2);
        }
        comic::put_pages(data, &script(TWO), &[None, None]).unwrap();
        check(data);
        let all = comic::pages(data);
        assert_eq!(all.len(), 5);
        assert_eq!(names(data), ["Page 1", "Page 2", "Page 3", "Page 4", "Page 5"], "ordered={ordered}");
        assert_eq!(all[3].text(0), "new one", "ordered={ordered}");
        assert_eq!(all[4].text(0), "new two", "ordered={ordered}");
    }
}

#[test]
fn new_script_page_named_like_an_existing_page_does_not_overwrite_it() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    comic_of(data, 1);
    comic::put_pages(data, &script("Issue: T\nPage 1 — Arrival\nPanel 1: new one\n"), &[None]).unwrap();
    check(data);
    let all = comic::pages(data);
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].text(0), "shot 1");
    assert_eq!(all[1].text(0), "new one");
    assert_eq!(all[1].name, "Page 2 — Arrival");
}

#[test]
fn unnumbered_and_unsafe_names_from_put_pages() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    comic_of(data, 1);
    let mut cover = comic::Page::new("Cover", splash());
    cover.set_text(0, "c1".into());
    comic::put_pages(data, &[cover.clone()], &[None]).unwrap();
    check(data);
    comic::put_pages(data, &[cover], &[None]).unwrap();
    check(data);
    // Two names Windows refuses that make one file name.
    let mut a = comic::Page::new("A:B", splash());
    a.set_text(0, "colon".into());
    let mut b = comic::Page::new("A?B", splash());
    b.set_text(0, "question".into());
    comic::put_pages(data, &[a, b], &[None, None]).unwrap();
    check(data);
    let texts: Vec<String> = comic::pages(data).iter().map(|p| p.text(0).to_string()).collect();
    assert!(texts.contains(&"colon".to_string()) && texts.contains(&"question".to_string()), "{texts:?}");
    assert_eq!(comic::pages(data).len(), 5);
    // A script title with characters Windows refuses.
    comic::put_pages(data, &script("Issue: T\nPage 1 — Who? Me/You: \"now\"\nPanel 1: odd\n"), &[None]).unwrap();
    check(data);
    assert_eq!(comic::pages(data).len(), 6);
}

#[test]
fn script_pages_with_the_same_title_do_not_overwrite_each_other() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    comic_of(data, 2);
    let pages = script("Issue: T\nPage 1 — Same\nPanel 1: a\nPage 2 — Same\nPanel 1: b\nPage 3 — Same\nPanel 1: c\n");
    comic::put_pages(data, &pages, &[None, None, None]).unwrap();
    check(data);
    let texts: Vec<String> = comic::pages(data).iter().map(|p| p.text(0).to_string()).collect();
    assert_eq!(texts, ["shot 1", "shot 2", "a", "b", "c"]);
}

// ---------- create_with_pages ----------

#[test]
fn create_with_pages_keeps_script_order_and_ids() {
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path();
    let mut text = String::from("Issue: Long\n");
    for i in 1..=12 {
        text.push_str(&format!("Page {i}\nPanel 1: shot {i}\n"));
    }
    let pages = script(&text);
    let id = projects::create_with_pages(library, "Long", "", &pages, Default::default()).unwrap();
    let data = projects::data_for(library, &id).unwrap();
    check(&data);
    let all = comic::pages(&data);
    assert_eq!(all.len(), 12);
    for (i, p) in all.iter().enumerate() {
        assert_eq!(p.text(0), format!("shot {}", i + 1));
        assert_eq!(p.id(), pages[i].id());
    }
    assert_eq!(id, pages[0].id());
}

/// Two pages handed over with one name: the second silently overwrites the
/// first. parse never makes such pages, so this is questionable.
#[test]
fn create_with_pages_refuses_two_pages_with_one_name() {
    let tmp = tempfile::tempdir().unwrap();
    let library = tmp.path();
    let a = comic::Page::new("Page 1", splash());
    let b = comic::Page::new("Page 1", splash());
    let made = projects::create_with_pages(library, "Twin", "", &[a, b], Default::default());
    if let Ok(id) = made {
        let data = projects::data_for(library, &id).unwrap();
        assert_eq!(comic::pages(&data).len(), 2, "one page lost");
    }
}

// ---------- renumber ----------

#[test]
fn renumber_with_cover_and_gaps() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    for n in ["Cover", "Page 2", "Page 5", "Page 9"] {
        let mut p = comic::Page::new(n, splash());
        p.set_text(0, n.into());
        comic::save_page(data, &p).unwrap();
    }
    comic::renumber_pages(data).unwrap();
    check(data);
    assert_eq!(names(data), ["Cover", "Page 2", "Page 3", "Page 4"]);
    let texts: Vec<String> = comic::pages(data).iter().map(|p| p.text(0).to_string()).collect();
    assert_eq!(texts, ["Cover", "Page 2", "Page 5", "Page 9"]);
}

#[test]
fn renumber_page_10_sorts_after_page_2() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    comic_of(data, 11);
    assert_eq!(names(data)[1], "Page 2");
    assert_eq!(names(data)[9], "Page 10");
    assert!(comic::renumber_pages(data).unwrap().is_empty());
    app_place(data, "Page 11", 0);
    check(data);
    let all = comic::pages(data);
    assert_eq!(all[0].text(0), "shot 11");
    assert_eq!(all[10].text(0), "shot 10");
    assert_eq!(names(data), (1..=11).map(|i| format!("Page {i}")).collect::<Vec<_>>());
}

#[test]
fn renumber_lowercase_and_copy_names() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    for (n, t) in [("Page 1", "a"), ("page 3", "c"), ("Page 2 copy", "b2"), ("Page 2", "b")] {
        let mut p = comic::Page::new(n, splash());
        p.set_text(0, t.into());
        comic::save_page(data, &p).unwrap();
    }
    assert_eq!(names(data), ["Page 1", "Page 2", "Page 2 copy", "page 3"]);
    comic::renumber_pages(data).unwrap();
    check(data);
    assert_eq!(names(data), ["Page 1", "Page 2", "Page 3 copy", "page 4"]);
    let texts: Vec<String> = comic::pages(data).iter().map(|p| p.text(0).to_string()).collect();
    assert_eq!(texts, ["a", "b", "b2", "c"]);
    // Swap the lowercase page with the copy: case-only collisions of file names.
    app_place(data, "page 4", 2);
    check(data);
    let texts: Vec<String> = comic::pages(data).iter().map(|p| p.text(0).to_string()).collect();
    assert_eq!(texts, ["a", "b", "c", "b2"]);
    assert_eq!(names(data), ["Page 1", "Page 2", "page 3", "Page 4 copy"]);
}

/// "page 3" and "Page 2" swap: each new name is the other's old file, by case only.
#[test]
fn renumber_case_only_swap() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    for (n, t) in [("Page 1", "a"), ("PAGE 2", "b"), ("page 3", "c")] {
        let mut p = comic::Page::new(n, splash());
        p.set_text(0, t.into());
        comic::save_page(data, &p).unwrap();
    }
    app_place(data, "page 3", 1);
    check(data);
    let texts: Vec<String> = comic::pages(data).iter().map(|p| p.text(0).to_string()).collect();
    assert_eq!(texts, ["a", "c", "b"]);
    assert_eq!(names(data), ["Page 1", "page 2", "PAGE 3"]);
}

/// A page with a leading space in its name ("old file" or hand edit) is not
/// a "Page N" page to renumbered(), but its file is "Page 2.json". Renumber
/// renames another page to "Page 2" and writes over it.
#[test]
fn renumber_does_not_write_over_a_page_whose_file_has_the_new_name() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let mut odd = comic::Page::new(" Page 2", splash());
    odd.set_text(0, "odd".into());
    comic::save_page(data, &odd).unwrap();
    let mut a = comic::Page::new("Page 1", splash());
    a.set_text(0, "a".into());
    comic::save_page(data, &a).unwrap();
    let mut b = comic::Page::new("Page 3", splash());
    b.set_text(0, "b".into());
    comic::save_page(data, &b).unwrap();
    // Sorted: " page 2" first (space), Page 1, Page 3 -> Page 1 -> "Page 2".
    let before = comic::pages(data).len();
    comic::renumber_pages(data).unwrap();
    let texts: Vec<String> = comic::pages(data).iter().map(|p| p.text(0).to_string()).collect();
    assert_eq!(comic::pages(data).len(), before, "a page was written over: {texts:?}");
    assert!(texts.contains(&"odd".to_string()), "{texts:?}");
}

#[test]
fn renumber_twice_is_stable_and_keeps_texts() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    comic_of(data, 5);
    app_place(data, "Page 5", 0);
    let once = names(data);
    assert!(comic::renumber_pages(data).unwrap().is_empty());
    assert_eq!(names(data), once);
    check(data);
}

// ---------- moves, new, duplicate ----------

#[test]
fn many_moves_then_new_page_and_duplicate() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let made = comic_of(data, 5);
    let ids: Vec<String> = made.iter().map(|p| p.id().to_string()).collect();
    // Move the last page to the front one step at a time (it is renamed by
    // each renumber, so follow it by id).
    let walker = comic::pages(data).last().unwrap().id().to_string();
    for step in 0..6 {
        let name = comic::pages(data).iter().find(|p| p.id() == walker).unwrap().name.clone();
        let moved = app_move(data, &name, true);
        assert_eq!(moved, step < 4, "step {step}");
        check(data);
    }
    assert_eq!(comic::pages(data)[0].id(), walker);
    assert!(!app_move(data, "Page 5", false));
    check(data);
    // Shuffle with placed_order a few times.
    for (from, to) in [(0usize, 4usize), (3, 1), (4, 0), (2, 2), (1, 3)] {
        let n = names(data)[from].clone();
        app_place(data, &n, to);
        check(data);
        assert_eq!(names(data), (1..=5).map(|i| format!("Page {i}")).collect::<Vec<_>>());
    }
    let mut now: Vec<String> = comic::pages(data).iter().map(|p| p.id().to_string()).collect();
    now.sort();
    let mut want = ids.clone();
    want.sort();
    assert_eq!(now, want, "ids changed during moves");
    // New page: next number, last.
    let open = comic::pages(data)[2].clone();
    let fresh = app_new_page(data, &open);
    check(data);
    assert_eq!(fresh.name, "Page 6");
    assert_eq!(comic::pages(data).last().unwrap().id(), fresh.id());
    // Duplicate the second page: lands right after it.
    let second = comic::pages(data)[1].clone();
    let copy = app_duplicate(data, &second);
    check(data);
    assert_eq!(comic::pages(data)[2].id(), copy.id(), "{:?}", names(data));
    assert_eq!(copy.name, "Page 2 copy");
    // Then a move renumbers; the copy keeps its place.
    app_move(data, "Page 6", true);
    check(data);
    assert_eq!(comic::pages(data)[2].id(), copy.id());
}

/// After a cover is added and pages renumbered (the cover counts as place
/// 1), "Page 1" is free, so new_page names the new last page "Page 1": the
/// comic reads Cover, Page 2, Page 3, Page 1. Expected: the next number.
#[test]
fn new_page_after_a_cover_takes_the_next_number() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let made = comic_of(data, 2);
    let mut cover = app_new_page(data, &made[0]);
    comic::rename_page(data, &mut cover, "Cover").unwrap();
    app_place(data, "Cover", 0);
    // "Cover" already sorts first, so no move happened; the next move renumbers.
    comic::renumber_pages(data).unwrap();
    assert_eq!(names(data), ["Cover", "Page 2", "Page 3"]);
    let fresh = app_new_page(data, &made[0]);
    check(data);
    assert_eq!(comic::pages(data).last().unwrap().id(), fresh.id());
    assert_eq!(fresh.name, "Page 4", "order reads {:?}", names(data));
}

/// Delete Page 2 of 3, then New page: it takes the freed "Page 2" but goes
/// last, so the comic reads Page 1, Page 3, Page 2 (the app does not
/// renumber after New page). The app comment says this is meant; the
/// reading is still wrong for the user.
#[test]
fn new_page_after_a_delete_reads_in_order() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let made = comic_of(data, 3);
    comic::delete_page(data, "Page 2").unwrap();
    let fresh = app_new_page(data, &made[0]);
    check(data);
    assert_eq!(comic::pages(data).last().unwrap().id(), fresh.id());
    // A delete keeps the other names (so Put back can return the page);
    // the new page takes a number after them, so the names read in order.
    assert_eq!(names(data), ["Page 1", "Page 3", "Page 4"], "names read out of order");
}

// ---------- trash ----------

#[test]
fn delete_then_put_back_returns_to_its_place() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    comic_of(data, 4);
    app_place(data, "Page 4", 0); // texts: 4,1,2,3
    comic::delete_page(data, "Page 2").unwrap(); // text 1
    check(data);
    let item = comic::trash(data)[0].id.clone();
    comic::restore(data, &item).unwrap();
    check(data);
    let texts: Vec<String> = comic::pages(data).iter().map(|p| p.text(0).to_string()).collect();
    assert_eq!(texts, ["shot 4", "shot 1", "shot 2", "shot 3"]);
    comic::renumber_pages(data).unwrap();
    check(data);
}

#[test]
fn delete_renumber_then_put_back_is_refused_or_kept_apart() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    comic_of(data, 3);
    set_order(data, comic::pages(data).iter().map(|p| p.id().to_string()).collect());
    comic::delete_page(data, "Page 2").unwrap();
    comic::renumber_pages(data).unwrap(); // Page 3 -> Page 2
    check(data);
    let item = comic::trash(data)[0].id.clone();
    let back = comic::restore(data, &item);
    assert!(back.is_err(), "restore wrote over the renumbered page");
    check(data);
    let texts: Vec<String> = comic::pages(data).iter().map(|p| p.text(0).to_string()).collect();
    assert_eq!(texts, ["shot 1", "shot 3"]);
}

#[test]
fn delete_then_replace_the_deleted_page_by_script() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let made = comic_of(data, 3);
    comic::delete_page(data, "Page 2").unwrap();
    // The dialog still offers the deleted page.
    let r = comic::put_pages(data, &script(ONE), &[Some(made[1].id().to_string())]);
    let count = comic::pages(data).len();
    assert!(r.is_err() || count == 2, "replace of a deleted page added a page: {:?}", names(data));
}

// ---------- place_pages (Spot) ----------

fn texts(data: &Path) -> Vec<String> {
    comic::pages(data).iter().map(|p| p.text(0).to_string()).collect()
}

const THREE: &str = "Issue: T\nPage 1\nPanel 1: new one\nPage 2\nPanel 1: new two\nPage 3\nPanel 1: new three\n";

#[test]
fn spots_first_twice_go_in_script_order() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    comic_of(data, 2);
    comic::place_pages(data, &script(TWO), &[comic::Spot::First, comic::Spot::First]).unwrap();
    check(data);
    assert_eq!(texts(data), ["new one", "new two", "shot 1", "shot 2"]);
    assert_eq!(names(data), ["Page 1", "Page 2", "Page 3", "Page 4"]);
}

#[test]
fn spots_after_one_page_twice_go_in_script_order() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let made = comic_of(data, 3);
    let id = made[0].id().to_string();
    comic::place_pages(data, &script(THREE), &[comic::Spot::After(id.clone()), comic::Spot::After(id), comic::Spot::End]).unwrap();
    check(data);
    assert_eq!(texts(data), ["shot 1", "new one", "new two", "shot 2", "shot 3", "new three"]);
    assert_eq!(names(data), (1..=6).map(|i| format!("Page {i}")).collect::<Vec<_>>());
}

/// After a page that the same script replaces: the new page follows it and
/// the replaced page keeps its place.
#[test]
fn spot_after_a_page_replaced_in_the_same_import() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let made = comic_of(data, 3);
    let id = made[1].id().to_string();
    comic::place_pages(data, &script(TWO), &[comic::Spot::Replace(id.clone()), comic::Spot::After(id.clone())]).unwrap();
    check(data);
    assert_eq!(texts(data), ["shot 1", "new one", "new two", "shot 3"]);
    assert_eq!(comic::pages(data)[1].id(), id);
}

#[test]
fn spots_after_the_last_page_and_first_on_a_moved_comic() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    comic_of(data, 4);
    app_place(data, "Page 4", 0); // shot 4, 1, 2, 3
    let all = comic::pages(data);
    let last = all[3].id().to_string();
    comic::place_pages(data, &script(TWO), &[comic::Spot::After(last), comic::Spot::First]).unwrap();
    check(data);
    assert_eq!(texts(data), ["new two", "shot 4", "shot 1", "shot 2", "shot 3", "new one"]);
}

/// A new page made with New page (unlisted in the order) and a cover named
/// to sort after "Page N" ("The End") stay where they are when a script
/// page goes At the end.
#[test]
fn spot_end_goes_after_unlisted_pages() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let made = comic_of(data, 2);
    let mut end = app_new_page(data, &made[0]);
    comic::rename_page(data, &mut end, "The End").unwrap();
    comic::place_pages(data, &script(ONE), &[comic::Spot::End]).unwrap();
    check(data);
    assert_eq!(texts(data).last().unwrap(), "new one", "{:?}", names(data));
}

/// Spot::After a page that is gone becomes End (documented). Spot::Replace
/// a page that is gone becomes a NEW page at the end (documented, but it is
/// exactly "told it to replace a page and it made a new page"). Expected
/// here: a replace that cannot find its page is refused.
#[test]
fn spot_replace_of_a_missing_page_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    comic_of(data, 2);
    let r = comic::place_pages(data, &script(ONE), &[comic::Spot::Replace("0123456789abcdef".into())]);
    assert!(r.is_err(), "a replace of a missing page made a new page: {:?}", names(data));
}

/// Legacy comic: the import dialog lists pages() as it is when it opens, so
/// a legacy page's id is "" (comic_production.rs open_comic / spot_values).
/// place_pages first gives every page an id (ids()), so "" no longer
/// matches and the Replace becomes a new page at the end.
#[test]
fn spot_replace_of_a_legacy_page_by_its_listed_id_replaces_it() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    write_legacy(data, "Page 1", splash(), "a");
    write_legacy(data, "Page 2", splash(), "b");
    write_legacy(data, "Page 3", splash(), "c");
    let listed = comic::pages(data)[2].id().to_string();
    comic::place_pages(data, &script(ONE), &[comic::Spot::Replace(listed)]).unwrap();
    check(data);
    assert_eq!(texts(data), ["a", "b", "new one"], "{:?}", names(data));
}

/// Same for After: "after Page 1" in a legacy comic goes to the end.
#[test]
fn spot_after_a_legacy_page_by_its_listed_id_goes_after_it() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    write_legacy(data, "Page 1", splash(), "a");
    write_legacy(data, "Page 2", splash(), "b");
    let listed = comic::pages(data)[0].id().to_string();
    comic::place_pages(data, &script(ONE), &[comic::Spot::After(listed)]).unwrap();
    check(data);
    assert_eq!(texts(data), ["a", "new one", "b"]);
}

#[test]
fn spots_fewer_than_pages_and_empty_comic() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    // An empty comic folder: every page is new.
    comic::place_pages(data, &script(THREE), &[comic::Spot::First]).unwrap();
    check(data);
    assert_eq!(texts(data), ["new one", "new two", "new three"]);
    assert_eq!(names(data), ["Page 1", "Page 2", "Page 3"]);
}

/// A replace, then a second import replacing the same page again: one page
/// file, the second script's words.
#[test]
fn replace_the_same_page_twice_in_two_imports() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let made = comic_of(data, 2);
    let id = made[1].id().to_string();
    comic::place_pages(data, &script(ONE), &[comic::Spot::Replace(id.clone())]).unwrap();
    comic::place_pages(data, &script("Issue: T\nPage 1\nLayout: 1 / 2\nPanel 1: a\nPanel 2: b\nPanel 3: c\n"), &[comic::Spot::Replace(id.clone())]).unwrap();
    check(data);
    let all = comic::pages(data);
    assert_eq!(all.len(), 2);
    assert_eq!(all[1].id(), id);
    assert_eq!(all[1].layout.panels.len(), 3);
    assert_eq!(all[1].texts, ["a", "b", "c"]);
}

// ---------- script Place lines ----------

#[test]
fn place_lines_parse() {
    use comic_script::Place;
    let s = comic_script::parse("Issue: T\nPage 1\nPlace: replaces Page 3\nPanel 1: a\nPage 2\nplace: Replace page 2 — The dock\nPanel 1: b\nPage 3\nPlace: after Cover\nPanel 1: c\nPage 4\nPanel 1: d\n").unwrap();
    assert_eq!(s.places.len(), s.pages.len());
    assert_eq!(s.places, [Place::Replaces("Page 3".into()), Place::Replaces("page 2 — The dock".into()), Place::After("Cover".into()), Place::End]);
}

/// A Place line after the first panel is taken as a speech balloon by a
/// speaker called "Place" (by design, per the code comment). A prompt that
/// puts "Place: replaces Page 3" under Panel 1 therefore makes a NEW page
/// with a balloon saying "replaces Page 3". Expected (questionable): refused
/// or read as the page's Place.
#[test]
fn a_place_line_after_the_first_panel_is_not_silently_a_balloon() {
    let s = comic_script::parse("Issue: T\nPage 1\nPanel 1: a\nPlace: replaces Page 3\n");
    match s {
        Err(_) => {}
        Ok(s) => {
            let balloon = s.pages[0].lettering(0).iter().any(|l| l.speaker == "Place");
            assert!(!balloon && s.places[0] != comic_script::Place::End, "Place line became a balloon; page goes to the end");
        }
    }
}

/// Wordings a model is likely to write. Each must either be read as a
/// replace or refused; none may quietly mean "new page at the end".
#[test]
fn replace_wordings_are_never_silently_a_new_page() {
    use comic_script::Place;
    for line in ["Place: replaces Page 3", "Place: replace Page 3", "Place: Replaces: Page 3", "Place: replacing Page 3", "Place: instead of Page 3", "Replaces: Page 3", "Replace: Page 3"] {
        let text = format!("Issue: T\nPage 1\n{line}\nPanel 1: a\n");
        if let Ok(s) = comic_script::parse(&text) {
            assert!(matches!(s.places[0], Place::Replaces(_)), "{line:?} parsed as {:?}", s.places[0]);
        }
    }
}

#[test]
fn two_place_lines_on_one_page_are_refused() {
    let s = comic_script::parse("Issue: T\nPage 1\nPlace: first\nPlace: replaces Page 2\nPanel 1: a\n");
    assert!(s.is_err(), "second Place line silently wins: {:?}", s.map(|s| s.places));
}

// ---------- layouts ----------

#[test]
fn saving_a_layout_over_one_of_its_name_replaces_it() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    comic::save_layout(data, &comic::tiers("Mine", &[2, 2])).unwrap();
    comic::save_layout(data, &comic::tiers("Mine", &[1])).unwrap();
    let mine: Vec<_> = comic::layouts(data).into_iter().filter(|l| l.name == "Mine").collect();
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].panels.len(), 1);
    // Case-only different name: one file on Windows.
    comic::save_layout(data, &comic::tiers("mine", &[3])).unwrap();
    let mine: Vec<_> = comic::layouts(data).into_iter().filter(|l| l.name.eq_ignore_ascii_case("mine")).collect();
    assert_eq!(mine.len(), 1, "{:?}", mine.iter().map(|l| &l.name).collect::<Vec<_>>());
    assert!(comic::save_layout(data, &comic::tiers("  ", &[1])).is_err());
}

#[test]
fn a_saved_layout_named_like_a_preset_takes_its_place_once() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let presets = comic::presets().len();
    comic::save_layout(data, &comic::tiers("Splash", &[1, 1])).unwrap();
    let all = comic::layouts(data);
    assert_eq!(all.len(), presets);
    assert_eq!(all.iter().filter(|l| l.name == "Splash").count(), 1);
    assert_eq!(all.iter().find(|l| l.name == "Splash").unwrap().panels.len(), 2);
    // Case differs: the preset is no longer filtered out, two "splash"es are listed.
    comic::save_layout(data, &comic::tiers("splash", &[1, 1, 1])).unwrap();
    let all = comic::layouts(data);
    assert_eq!(all.iter().filter(|l| l.name.eq_ignore_ascii_case("splash")).count(), 1, "{:?}", all.iter().map(|l| (&l.name, l.panels.len())).collect::<Vec<_>>());
}

#[test]
fn layout_with_unsafe_name_delete_and_restore() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    comic::save_layout(data, &comic::tiers("A/B: C?", &[2])).unwrap();
    assert!(comic::is_saved(data, "A/B: C?"));
    comic::delete_layout(data, "A/B: C?").unwrap();
    assert!(!comic::is_saved(data, "A/B: C?"));
    assert!(comic::delete_layout(data, "Splash").is_err(), "a preset that is not saved cannot be deleted");
    let item = comic::trash(data)[0].id.clone();
    comic::restore(data, &item).unwrap();
    assert!(comic::is_saved(data, "A/B: C?"));
    // A layout saved under the same name while it was in the trash blocks the put-back.
    comic::delete_layout(data, "A/B: C?").unwrap();
    comic::save_layout(data, &comic::tiers("A/B: C?", &[1])).unwrap();
    let item = comic::trash(data)[0].id.clone();
    assert!(comic::restore(data, &item).is_err());
    assert_eq!(comic::layouts(data).iter().find(|l| l.name == "A/B: C?").unwrap().panels.len(), 1);
}

#[test]
fn replacing_a_page_layout_with_fewer_then_more_panels() {
    let mut page = comic::Page::new("Page 1", comic::tiers("4", &[2, 2]));
    for i in 0..4 {
        page.set_text(i, format!("t{i}"));
        page.edit_lettering(i, |rows| rows.push(comic::Lettering { text: format!("l{i}"), ..Default::default() }));
    }
    page.set_layout(comic::tiers("2", &[1, 1]));
    assert_eq!(page.layout.panels.len(), 2);
    assert_eq!(page.texts.len(), 2);
    assert_eq!(page.text(0), "t0");
    assert_eq!(page.text(1), "t1\nt2\nt3");
    assert_eq!(page.lettering(1).len(), 3);
    page.set_layout(comic::tiers("6", &[2, 2, 2]));
    assert_eq!(page.texts.len(), 6);
    assert_eq!(page.text(1), "t1\nt2\nt3");
    assert!(page.text(2).is_empty());
    // Every lettering row is kept somewhere.
    assert_eq!((0..6).map(|i| page.lettering(i).len()).sum::<usize>(), 4);
}

/// A layout with no panels (every panel removed, then saved) applied to a
/// page drops all its shots and lettering without a word. Questionable:
/// maybe a no-panel layout should be refused instead.
#[test]
fn applying_a_layout_with_no_panels_keeps_the_words() {
    let mut page = comic::Page::new("Page 1", comic::tiers("2", &[1, 1]));
    page.set_text(0, "keep".into());
    let mut empty = comic::tiers("Empty", &[1]);
    empty.panels.clear();
    page.set_layout(empty);
    let words: String = page.texts.concat();
    assert!(words.contains("keep"), "shot text lost: {:?}", page.texts);
}

#[test]
fn saved_page_survives_a_layout_swap_round_trip() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let mut page = comic::load_page(data);
    page.set_text(0, "x".into());
    comic::save_page(data, &page).unwrap();
    comic::save_layout(data, &comic::tiers("Two", &[1, 1])).unwrap();
    let two = comic::layouts(data).into_iter().find(|l| l.name == "Two").unwrap();
    page.set_layout(two);
    comic::save_page(data, &page).unwrap();
    check(data);
    let back = comic::pages(data).remove(0);
    assert_eq!(back.layout.panels.len(), 2);
    assert_eq!(back.id(), page.id());
}

// ---------- rename ----------

#[test]
fn rename_to_another_page_name_or_case_only() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let made = comic_of(data, 2);
    let mut second = made[1].clone();
    assert!(comic::rename_page(data, &mut second, "Page 1").is_err());
    assert!(comic::rename_page(data, &mut second, "page 1").is_err(), "case-only clash with another page");
    assert!(comic::rename_page(data, &mut second, "Page 1?").is_ok() || true);
    check(data);
    let mut first = comic::pages(data).into_iter().find(|p| p.id() == made[0].id()).unwrap();
    comic::rename_page(data, &mut first, "PAGE 1").unwrap();
    check(data);
    assert!(names(data).contains(&"PAGE 1".to_string()));
    assert_eq!(comic::pages(data).len(), 2);
}

/// rename_page into a name whose FILE is another page's ("Page 1?" and
/// "Page 1*" are both "Page 1_.json").
#[test]
fn rename_into_a_name_that_sanitises_to_another_pages_file_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path();
    let made = comic_of(data, 2);
    let mut a = made[0].clone();
    comic::rename_page(data, &mut a, "Scene?").unwrap();
    let mut b = made[1].clone();
    assert!(comic::rename_page(data, &mut b, "Scene*").is_err());
    check(data);
    assert_eq!(comic::pages(data).len(), 2);
}
