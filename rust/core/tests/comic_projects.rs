use pw_core::{comic, comic_projects as projects};
use std::{fs::File, io::Read};

#[test]
fn projects_keep_legacy_pages_and_export_preferred_takes_in_page_order() {
    let temp = tempfile::tempdir().unwrap();
    let library = temp.path();
    let legacy = comic::Page::new("Legacy", comic::tiers("Splash", &[1]));
    comic::save_page(library, &legacy).unwrap();
    let id = projects::create(library, "Fablestar").unwrap();
    let scope = projects::data_for(library, &id).unwrap();
    projects::set_active(library, &id).unwrap();
    assert_eq!(projects::active(library), id);
    assert!(projects::data_for(library, "../outside").is_none());
    assert!(projects::create(library, "fablestar").is_err());
    assert_eq!(comic::pages(library)[0].name, "Legacy");
    let mut first = comic::load_page(&scope);
    let later = comic::Page::new("Page 10", comic::tiers("Splash", &[1]));
    comic::save_page(&scope, &later).unwrap();
    let preferred = b"\x89PNG\r\n\x1a\npreferred";
    let latest = b"\x89PNG\r\n\x1a\nlatest";
    let output = library.join("issue.cbz");
    let take = comic::save_render_with_workflow(
        &scope,
        first.id(),
        comic::Output::Art,
        "art",
        17,
        None,
        Some("Moss".into()),
        preferred,
    )
    .unwrap();
    assert_eq!(
        comic::renders(&scope, first.id())[0].workflow.as_deref(),
        Some("Moss")
    );
    comic::save_render(
        &scope,
        first.id(),
        comic::Output::Art,
        "art",
        18,
        None,
        latest,
    )
    .unwrap();
    first.preferred_render = Some(take.id);
    comic::save_page(&scope, &first).unwrap();
    assert!(projects::export(&scope, &output).is_err());
    assert!(!output.exists());
    comic::save_render(
        &scope,
        later.id(),
        comic::Output::Art,
        "art",
        19,
        None,
        latest,
    )
    .unwrap();
    assert_eq!(projects::export(&scope, &output).unwrap(), 2);
    // The save dialog asks before replacing; the export then replaces.
    assert_eq!(projects::export(&scope, &output).unwrap(), 2);
    assert!(!output.with_file_name("issue.cbz.part").exists());
    let mut zip = zip::ZipArchive::new(File::open(output).unwrap()).unwrap();
    for (index, expected) in [preferred.as_slice(), latest.as_slice()]
        .into_iter()
        .enumerate()
    {
        let mut entry = zip.by_index(index).unwrap();
        assert_eq!(entry.name().unwrap(), format!("{:04}.png", index + 1));
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes, expected);
    }
}

#[test]
fn a_comic_is_renamed_and_deleted_but_not_the_original() {
    let library = tempfile::tempdir().unwrap();
    let library = library.path();
    let a = projects::create(library, "First").unwrap();
    let b = projects::create(library, "Second").unwrap();
    // Its own title in another case is fine; another comic's is refused.
    projects::rename(library, &a, "FIRST").unwrap();
    assert!(projects::rename(library, &a, "second").is_err());
    assert!(projects::rename(library, &a, "  ").is_err());
    projects::rename(library, &a, "Opening").unwrap();
    let titles: Vec<_> = projects::list(library).into_iter().map(|(_, t)| t).collect();
    assert_eq!(titles, ["Original comic", "Opening", "Second"]);
    projects::set_active(library, &b).unwrap();
    projects::delete(library, &b).unwrap();
    assert!(projects::data_for(library, &b).is_none());
    assert_eq!(projects::active(library), projects::DEFAULT);
    assert!(projects::rename(library, projects::DEFAULT, "Mine").is_err());
    assert!(projects::delete(library, projects::DEFAULT).is_err());
    assert!(library.join("comics").exists());
}

#[test]
fn a_render_is_deleted_and_the_rest_stay() {
    let library = tempfile::tempdir().unwrap();
    let id = projects::create(library.path(), "Takes").unwrap();
    let scope = projects::data_for(library.path(), &id).unwrap();
    let page = comic::load_page(&scope);
    let png = [137, 80, 78, 71, 13, 10, 26, 10, 0];
    let first = comic::save_render(&scope, page.id(), comic::Output::Art, "a", 1, None, &png).unwrap();
    let second = comic::save_render(&scope, page.id(), comic::Output::Art, "b", 2, None, &png).unwrap();
    comic::delete_render(&scope, page.id(), &first.id).unwrap();
    let left: Vec<_> = comic::renders(&scope, page.id()).into_iter().map(|r| r.id).collect();
    assert_eq!(left, [second.id.clone()]);
    assert!(comic::render_image(&scope, page.id(), &first.id).is_none());
    // Gone already, a made-up id, a path: all refused.
    assert!(comic::delete_render(&scope, page.id(), &first.id).is_err());
    assert!(comic::delete_render(&scope, page.id(), "../pages").is_err());
    // The next render does not take the deleted number of a later one.
    let third = comic::save_render(&scope, page.id(), comic::Output::Art, "c", 3, None, &png).unwrap();
    assert!(third.id > second.id);
}

#[test]
fn a_page_is_moved_and_the_order_is_kept() {
    let library = tempfile::tempdir().unwrap();
    let id = projects::create(library.path(), "Order").unwrap();
    let scope = projects::data_for(library.path(), &id).unwrap();
    let first = comic::load_page(&scope);
    comic::save_page(&scope, &first).unwrap();
    let second = comic::new_page(&scope, &first).unwrap();
    let third = comic::new_page(&scope, &second).unwrap();
    let names = |scope: &std::path::Path| comic::pages(scope).into_iter().map(|p| p.name).collect::<Vec<_>>();
    assert_eq!(names(&scope), ["Page 1", "Page 2", "Page 3"]);
    // Nothing to do at either end, or for a page that does not exist.
    assert!(comic::moved_order(&scope, "Page 1", true).unwrap().is_none());
    assert!(comic::moved_order(&scope, "Page 3", false).unwrap().is_none());
    assert!(comic::moved_order(&scope, "Page 9", true).unwrap().is_none());
    let mut shared = comic::load_comic(&scope);
    shared.order = comic::moved_order(&scope, "Page 3", true).unwrap().unwrap();
    comic::save_comic(&scope, &shared).unwrap();
    assert_eq!(names(&scope), ["Page 1", "Page 3", "Page 2"]);
    // A page added later goes to the end; a renamed page keeps its place.
    let fourth = comic::new_page(&scope, &third).unwrap();
    let mut moved = comic::pages(&scope).remove(1);
    comic::rename_page(&scope, &mut moved, "Aardvark").unwrap();
    assert_eq!(names(&scope), ["Page 1", "Aardvark", "Page 2", fourth.name.as_str()]);
}

#[test]
fn finished_images_become_pages_after_the_ones_already_there() {
    let library = tempfile::tempdir().unwrap();
    let id = projects::create(library.path(), "Scans").unwrap();
    let scope = projects::data_for(library.path(), &id).unwrap();
    let first = comic::load_page(&scope);
    comic::save_page(&scope, &first).unwrap();
    let folder = tempfile::tempdir().unwrap();
    // A PNG header saying 800 x 600, and a JPEG whose frame header says 500 x 1000.
    let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, b'I', b'H', b'D', b'R'];
    png.extend([0, 0, 3, 32, 0, 0, 2, 88, 8, 6, 0, 0, 0]);
    let jpeg = [0xff, 0xd8, 0xff, 0xe0, 0, 4, 0, 0, 0xff, 0xc0, 0, 11, 8, 3, 232, 1, 244, 3];
    let file = |name: &str, bytes: &[u8]| {
        let path = folder.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    };
    let files = [file("scan 10.png", &png), file("scan 2.jpg", &jpeg), file("notes.txt", b"hello"), file("Page 1.png", &png)];
    let (made, skipped) = comic::import_images(&scope, &files).unwrap();
    // File-name order, "2" before "10"; a name already taken gets a number.
    assert_eq!(made, ["Page 1 2", "scan 2", "scan 10"]);
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped[0].0, "notes.txt");
    let pages = comic::pages(&scope);
    assert_eq!(pages.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Page 1", "Page 1 2", "scan 2", "scan 10"]);
    // One panel shaped like the picture, and the picture is the preferred render.
    let tall = &pages[2];
    assert_eq!((tall.layout.width, tall.layout.height, tall.layout.panels.len()), (1024.0, 2048.0, 1));
    assert_eq!(pages[3].layout.height, 768.0);
    let renders = comic::renders(&scope, tall.id());
    assert_eq!(renders.len(), 1);
    assert_eq!(renders[0].output, comic::Output::Imported);
    assert_eq!(tall.preferred_render.as_ref(), Some(&renders[0].id));
    assert_eq!(std::fs::read(comic::render_image(&scope, tall.id(), &renders[0].id).unwrap().0).unwrap(), jpeg);
    // With no lettering yet there is still somewhere to put the first piece.
    let empty = tall.lettering_plan(&renders[0]).unwrap();
    assert!(empty.editable && empty.panels.is_empty() && empty.frames.len() == 1);
    assert!(!empty.text_in_art && !empty.sfx_in_art);
    // Lettering written later is all still to be drawn on the picture.
    let mut lettered = tall.clone();
    lettered.edit_lettering(0, |rows| rows.push(comic::Lettering { text: "Hello".into(), ..Default::default() }));
    let plan = lettered.lettering_plan(&renders[0]).unwrap();
    assert_eq!(plan.panels[0].rows.len(), 1);
    // Nothing usable: no pages, no order written.
    let (made, skipped) = comic::import_images(&scope, &[folder.path().join("missing.png")]).unwrap();
    assert!(made.is_empty() && skipped.len() == 1);
}
