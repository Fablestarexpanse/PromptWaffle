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
