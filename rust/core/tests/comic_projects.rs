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
    let picture = |red| {
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(4, 6, image::Rgb([red, 30, 30])).write_to(&mut png, image::ImageFormat::Png).unwrap();
        png.into_inner()
    };
    let (preferred, latest) = (&picture(10)[..], &picture(20)[..]);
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
    assert!(pw_core::comic_book::export(&scope, "Fablestar", &output, pw_core::comic_book::Format::Cbz).is_err());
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
    assert_eq!(pw_core::comic_book::export(&scope, "Fablestar", &output, pw_core::comic_book::Format::Cbz).unwrap(), 2);
    // The save dialog asks before replacing; the export then replaces.
    assert_eq!(pw_core::comic_book::export(&scope, "Fablestar", &output, pw_core::comic_book::Format::Cbz).unwrap(), 2);
    assert!(!output.with_file_name("issue.cbz.part").exists());
    let mut zip = zip::ZipArchive::new(File::open(output).unwrap()).unwrap();
    for (index, expected) in [preferred, latest]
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

#[test]
fn the_book_is_bundled_in_every_format_with_its_details() {
    use pw_core::comic_book::{self, Format};
    use std::io::Read;
    let library = tempfile::tempdir().unwrap();
    let id = projects::create(library.path(), "Working title").unwrap();
    let scope = projects::data_for(library.path(), &id).unwrap();
    let first = comic::load_page(&scope);
    comic::save_page(&scope, &first).unwrap();
    let second = comic::new_page(&scope, &first).unwrap();
    let out = tempfile::tempdir().unwrap();

    // A page with no picture refuses, and names the page.
    let refused = comic_book::export(&scope, "Working title", &out.path().join("no.epub"), Format::Epub).unwrap_err();
    assert!(refused.to_string().contains("has no picture"), "{refused}");
    assert!(!out.path().join("no.epub").exists() && !out.path().join("no.epub.part").exists());

    let picture = |width, height| {
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(width, height, image::Rgb([200, 30, 30]))
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        png.into_inner()
    };
    comic::save_render(&scope, first.id(), comic::Output::Art, "a", 1, None, &picture(30, 40)).unwrap();
    comic::save_render(&scope, second.id(), comic::Output::Art, "b", 2, None, &picture(60, 40)).unwrap();
    let mut shared = comic::load_comic(&scope);
    shared.book = comic::Book {
        title: "Tea & <Thunder>".into(),
        author: "R. Ó".into(),
        series: "Clockwitch".into(),
        issue: "2".into(),
        summary: String::new(),
        rtl: true,
        language: "ja".into(),
        artist: "Mo Ink".into(),
        publisher: "Waffle Press".into(),
        year: "2026".into(),
        genre: "Comedy".into(),
        tags: "cats, , food".into(),
        age_rating: "Teen".into(),
        rights: "© 2026 R. Ó".into(),
        ..Default::default()
    };
    comic::save_comic(&scope, &shared).unwrap();
    // Nothing approved: the pages are exported all the same.
    assert!(comic_book::proof(&scope).iter().all(|page| !page.approved && page.render.is_some()));

    let read = |archive: &mut zip::ZipArchive<std::fs::File>, name: &str| {
        let mut text = String::new();
        archive.by_name(name).unwrap().read_to_string(&mut text).unwrap();
        text
    };
    let epub = out.path().join("book.epub");
    assert_eq!(comic_book::export(&scope, "Working title", &epub, Format::Epub).unwrap(), 2);
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&epub).unwrap()).unwrap();
    {
        let mimetype = archive.by_index(0).unwrap();
        assert_eq!(mimetype.name().unwrap(), "mimetype");
        assert_eq!(mimetype.compression(), zip::CompressionMethod::Stored);
    }
    let opf = read(&mut archive, "OEBPS/content.opf");
    for expected in [
        "<dc:title>Tea &amp; &lt;Thunder&gt;</dc:title>",
        "<dc:creator>R. Ó</dc:creator>",
        "property=\"group-position\">2<",
        "page-progression-direction=\"rtl\"",
        "pre-paginated",
        "href=\"i0002.png\"",
        "<dc:contributor id=\"artist\">Mo Ink</dc:contributor>",
        "<dc:publisher>Waffle Press</dc:publisher>",
        "<dc:date>2026</dc:date>",
        "<dc:subject>Comedy</dc:subject>\n<dc:subject>cats</dc:subject>\n<dc:subject>food</dc:subject>",
        "<dc:rights>© 2026 R. Ó</dc:rights>",
    ] {
        assert!(opf.contains(expected), "{expected} missing from {opf}");
    }
    assert!(!opf.contains("dc:description"));
    assert!(read(&mut archive, "OEBPS/p0002.xhtml").contains("width=60, height=40"));
    assert!(read(&mut archive, "OEBPS/nav.xhtml").contains("p0001.xhtml"));

    let cbz = out.path().join("book.cbz");
    comic_book::export(&scope, "Working title", &cbz, Format::Cbz).unwrap();
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&cbz).unwrap()).unwrap();
    let info = read(&mut archive, "ComicInfo.xml");
    assert!(info.contains("<Series>Clockwitch</Series>") && info.contains("<PageCount>2</PageCount>"));
    assert!(info.contains("<LanguageISO>ja</LanguageISO>"));
    for expected in ["<Notes>© 2026 R. Ó</Notes>", "<Year>2026</Year>", "<Penciller>Mo Ink</Penciller>", "<Publisher>Waffle Press</Publisher>",
        "<Genre>Comedy</Genre>", "<Tags>cats, food</Tags>", "<AgeRating>Teen</AgeRating>"] {
        assert!(info.contains(expected), "{expected} missing from {info}");
    }
    assert!(!info.contains("<Letterer>"), "an empty field is left out");
    assert!(info.contains("<Manga>YesAndRightToLeft</Manga>") && archive.by_name("0002.png").is_ok());

    let pdf = out.path().join("book.pdf");
    comic_book::export(&scope, "Working title", &pdf, Format::Pdf).unwrap();
    let bytes = std::fs::read(&pdf).unwrap();
    let find = |needle: &[u8]| bytes.windows(needle.len()).rposition(|window| window == needle);
    assert!(bytes.starts_with(b"%PDF-1.7") && find(b"/Count 2").is_some() && bytes.ends_with(b"%%EOF\n"));
    // The cross-reference table points at each object.
    let number = |at: usize, len: usize| std::str::from_utf8(&bytes[at..at + len]).unwrap().trim().parse::<usize>().unwrap();
    let start = find(b"startxref\n").unwrap() + 10;
    let table = number(start, bytes.len() - start - 6);
    assert!(bytes[table..].starts_with(b"xref\n0 10\n"));
    // Twenty bytes a row, after the table's two heading lines and the free row.
    let fourth = number(table + 10 + 20 * 4, 10);
    assert!(bytes[fourth..].starts_with(b"4 0 obj\n<< /Type /Page "));

    let folder = out.path().join("pages");
    comic_book::export(&scope, "Working title", &folder, Format::Folder).unwrap();
    assert!(folder.join("0001.png").is_file() && folder.join("0002.png").is_file());
    // A shorter export again: the earlier export's last page does not stay.
    std::fs::write(folder.join("0003.png"), "from a longer export").unwrap();
    assert_eq!(comic_book::export(&scope, "Working title", &folder, Format::Folder).unwrap(), 2);
    assert!(folder.join("0002.png").is_file() && !folder.join("0003.png").exists());
    assert!(!out.path().join("pages.part").exists());
    // A folder holding anything else is refused and left alone.
    std::fs::write(folder.join("notes.txt"), "mine").unwrap();
    assert!(comic_book::export(&scope, "Working title", &folder, Format::Folder).is_err());
    assert!(folder.join("notes.txt").is_file() && folder.join("0001.png").is_file());

    // With no title of its own the book takes the comic's.
    shared.book.title.clear();
    comic::save_comic(&scope, &shared).unwrap();
    comic_book::export(&scope, "Working title", &cbz, Format::Cbz).unwrap();
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&cbz).unwrap()).unwrap();
    assert!(read(&mut archive, "ComicInfo.xml").contains("<Title>Working title</Title>"));
}

#[test]
fn a_page_is_dropped_into_any_place_in_the_order() {
    let library = tempfile::tempdir().unwrap();
    let id = projects::create(library.path(), "Order").unwrap();
    let scope = projects::data_for(library.path(), &id).unwrap();
    let first = comic::load_page(&scope);
    comic::save_page(&scope, &first).unwrap();
    comic::new_page(&scope, &first).unwrap();
    comic::new_page(&scope, &first).unwrap();
    let names = |scope: &std::path::Path| comic::pages(scope).into_iter().map(|page| page.name).collect::<Vec<_>>();
    assert_eq!(names(&scope), ["Page 1", "Page 2", "Page 3"]);
    let order = comic::placed_order(&scope, "Page 3", 0).unwrap().unwrap();
    let mut shared = comic::load_comic(&scope);
    shared.order = order;
    comic::save_comic(&scope, &shared).unwrap();
    assert_eq!(names(&scope), ["Page 3", "Page 1", "Page 2"]);
    assert!(comic::placed_order(&scope, "Page 3", 0).unwrap().is_none());
    assert!(comic::placed_order(&scope, "Page 3", 9).unwrap().is_none());
}

#[test]
fn moved_pages_take_the_number_of_their_place() {
    let library = tempfile::tempdir().unwrap();
    let scope = library.path();
    let mut first = comic::load_page(scope);
    first.name = "Page 1 — The hook".into();
    first.set_text(0, "kitchen".into());
    comic::save_page(scope, &first).unwrap();
    let second = comic::new_page(scope, &first).unwrap();
    let mut cover = comic::new_page(scope, &first).unwrap();
    comic::rename_page(scope, &mut cover, "Cover").unwrap();
    let names = |scope: &std::path::Path| comic::pages(scope).into_iter().map(|page| page.name).collect::<Vec<_>>();
    // The cover sorts first by name; then the two pages swapped.
    let mut shared = comic::load_comic(scope);
    shared.order = comic::placed_order(scope, &second.name, 1).unwrap().unwrap();
    comic::save_comic(scope, &shared).unwrap();
    assert_eq!(names(scope), ["Cover", "Page 2", "Page 1 — The hook"]);
    let renamed = comic::renumber_pages(scope).unwrap();
    assert_eq!(renamed, [("Page 1 — The hook".to_string(), "Page 3 — The hook".to_string())]);
    assert_eq!(names(scope), ["Cover", "Page 2", "Page 3 — The hook"]);
    // Its text came along, and no stale file is left behind.
    assert_eq!(comic::pages(scope)[2].text(0), "kitchen");
    assert_eq!(std::fs::read_dir(scope.join("comics").join("pages")).map(|d| d.count()).unwrap(), 3);
    // A swap of two numbered pages.
    shared.order = comic::placed_order(scope, "Page 3 — The hook", 1).unwrap().unwrap();
    comic::save_comic(scope, &shared).unwrap();
    comic::renumber_pages(scope).unwrap();
    assert_eq!(names(scope), ["Cover", "Page 2 — The hook", "Page 3"]);
    assert_eq!(comic::pages(scope).len(), 3);
}

#[test]
fn a_page_is_duplicated_without_its_renders_or_approval() {
    let library = tempfile::tempdir().unwrap();
    let data = library.path();
    let mut first = comic::load_page(data);
    first.set_text(0, "A cat beside a mug".into());
    first.note = "check the tail".into();
    comic::save_page(data, &first).unwrap();
    let render = comic::save_render(data, first.id(), comic::Output::Art, "p", 1, None, &[137, 80, 78, 71, 13, 10, 26, 10, 0]).unwrap();
    first.preferred_render = Some(render.id.clone());
    first.approve_render(data, &render.id).unwrap();
    comic::save_page(data, &first).unwrap();

    let copy = comic::duplicate_page(data, &first).unwrap();
    assert_eq!(copy.name, format!("{} copy", first.name));
    assert_ne!(copy.id(), first.id());
    assert_eq!(copy.text(0), "A cat beside a mug");
    assert_eq!(copy.layout, first.layout);
    assert!(copy.preferred_render.is_none() && copy.approved_render().is_none() && copy.note.is_empty());
    assert!(comic::renders(data, copy.id()).is_empty());
    // A second copy takes the next free name; the first page keeps its render.
    assert_eq!(comic::duplicate_page(data, &first).unwrap().name, format!("{} copy 2", first.name));
    assert_eq!(comic::renders(data, first.id()).len(), 1);
}

#[test]
fn a_damaged_comic_file_is_kept_when_the_comic_is_saved_again() {
    let library = tempfile::tempdir().unwrap();
    let data = library.path();
    std::fs::create_dir_all(data.join("comics")).unwrap();
    std::fs::write(data.join("comics/comic.json"), "{\"style\": \"ink wash\", \"order\": [").unwrap();
    let loaded = comic::load_comic(data);
    assert!(loaded.style.is_empty());
    comic::save_comic(data, &loaded).unwrap();
    let kept = damaged_copies(&data.join("comics/damaged"));
    assert_eq!(kept.len(), 1);
    assert!(std::fs::read_to_string(&kept[0]).unwrap().contains("ink wash"));
    // A readable file is not copied aside.
    comic::save_comic(data, &loaded).unwrap();
    assert_eq!(damaged_copies(&data.join("comics/damaged")).len(), 1);
}

#[test]
fn the_pages_waiting_for_art_are_those_with_no_render() {
    let library = tempfile::tempdir().unwrap();
    let data = library.path();
    let mut first = comic::load_page(data);
    first.name = "Page 1".into();
    first.set_text(0, "A cat beside a mug".into());
    comic::save_page(data, &first).unwrap();
    let second = comic::duplicate_page(data, &first).unwrap();
    let third = comic::duplicate_page(data, &first).unwrap();
    comic::save_render(data, second.id(), comic::Output::Art, "p", 1, None, &[137, 80, 78, 71, 13, 10, 26, 10, 0]).unwrap();

    let (waiting, left_out) = comic::art_queue(data, comic::Output::Art, "ink", &[]);
    let names: Vec<&str> = waiting.iter().map(|(page, _)| page.name.as_str()).collect();
    assert_eq!(names, ["Page 1", third.name.as_str()]);
    assert!(waiting.iter().all(|(_, prompt)| prompt.contains("A cat beside a mug") && prompt.contains("ink")));
    assert!(left_out.is_empty());
    // Moss refuses a page it cannot lay out; that page is named, not sent.
    let (moss, refused) = comic::art_queue(data, comic::Output::Moss, "ink", &[]);
    assert_eq!(moss.len() + refused.len(), 2);
}

#[test]
fn deleted_pages_renders_layouts_and_comics_wait_in_the_trash() {
    let png = [137, 80, 78, 71, 13, 10, 26, 10, 0];
    let library = tempfile::tempdir().unwrap();
    let data = library.path();
    let mut page = comic::load_page(data);
    page.name = "Page 1".into();
    page.set_text(0, "A cat beside a mug".into());
    comic::save_page(data, &page).unwrap();
    let kept = comic::save_render(data, page.id(), comic::Output::Art, "p", 1, None, &png).unwrap();
    let gone = comic::save_render(data, page.id(), comic::Output::Art, "p", 2, None, &png).unwrap();

    // A render: out of the page's list, back again with its picture.
    comic::delete_render(data, page.id(), &gone.id).unwrap();
    assert_eq!(comic::renders(data, page.id()).len(), 1);
    let bin = comic::trash(data);
    assert_eq!((bin.len(), bin[0].kind, bin[0].name.as_str()), (1, comic::TrashKind::Render, "Render of Page 1"));
    comic::restore(data, &bin[0].id).unwrap();
    assert_eq!(comic::renders(data, page.id()).len(), 2);
    assert!(comic::render_image(data, page.id(), &gone.id).is_some());
    assert!(comic::trash(data).is_empty());

    // A page takes its renders with it and brings them back.
    comic::delete_page(data, "Page 1").unwrap();
    assert!(comic::pages(data).is_empty() && comic::renders(data, page.id()).is_empty());
    let bin = comic::trash(data);
    assert_eq!((bin[0].kind, bin[0].name.as_str()), (comic::TrashKind::Page, "Page 1"));
    // Another page took the name: nothing is moved until it is renamed.
    let mut squatter = comic::Page::new("Page 1", comic::presets().remove(0));
    squatter.ensure_id();
    comic::save_page(data, &squatter).unwrap();
    assert_eq!(comic::restore(data, &bin[0].id).unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
    assert_eq!(comic::trash(data).len(), 1);
    comic::delete_page(data, "Page 1").unwrap();
    let older = comic::trash(data).into_iter().find(|item| item.id == bin[0].id).unwrap();
    comic::restore(data, &older.id).unwrap();
    let back = comic::pages(data);
    assert_eq!((back.len(), back[0].id(), back[0].text(0)), (1, page.id(), "A cat beside a mug"));
    assert_eq!(comic::renders(data, page.id()).len(), 2);
    assert!(comic::render_image(data, page.id(), &kept.id).is_some());

    // A render whose page is in the trash waits for the page.
    comic::delete_render(data, page.id(), &kept.id).unwrap();
    comic::delete_page(data, "Page 1").unwrap();
    let render = comic::trash(data).into_iter().find(|item| item.kind == comic::TrashKind::Render).unwrap();
    assert_eq!(comic::restore(data, &render.id).unwrap_err().kind(), std::io::ErrorKind::NotFound);

    // A saved layout and a whole comic.
    comic::save_layout(data, &comic::tiers("Mine", &[1, 2])).unwrap();
    comic::delete_layout(data, "Mine").unwrap();
    assert!(!comic::layouts(data).iter().any(|layout| layout.name == "Mine"));
    let layout = comic::trash(data).into_iter().find(|item| item.kind == comic::TrashKind::Layout).unwrap();
    comic::restore(data, &layout.id).unwrap();
    assert!(comic::layouts(data).iter().any(|layout| layout.name == "Mine"));
    let id = projects::create(data, "Side story").unwrap();
    projects::delete(data, &id).unwrap();
    assert!(projects::data_for(data, &id).is_none());
    let book = comic::trash(data).into_iter().find(|item| item.kind == comic::TrashKind::Comic).unwrap();
    assert_eq!(book.name, "Side story");
    comic::restore(data, &book.id).unwrap();
    assert_eq!(comic::pages(&projects::data_for(data, &id).unwrap()).len(), 1);

    // Emptying is for good, and a backup never carries the trash.
    let waiting = comic::trash(data).len();
    assert!(waiting >= 3);
    let zip = library.path().join("b.zip");
    pw_core::backup::export(data, &zip, 0, "test").unwrap();
    let mut archive = zip::ZipArchive::new(File::open(&zip).unwrap()).unwrap();
    assert!((0..archive.len()).all(|i| !archive.by_index(i).unwrap().name().unwrap().contains("comics/trash")));
    assert_eq!(comic::empty_trash(data).unwrap(), waiting);
    assert!(comic::trash(data).is_empty());
    assert_eq!(comic::empty_trash(data).unwrap(), 0);
}

#[test]
fn a_put_back_that_half_fails_leaves_everything_in_the_trash() {
    let png = [137, 80, 78, 71, 13, 10, 26, 10, 0];
    let library = tempfile::tempdir().unwrap();
    let data = library.path();
    let mut page = comic::load_page(data);
    page.name = "Page 1".into();
    comic::save_page(data, &page).unwrap();
    let render = comic::save_render(data, page.id(), comic::Output::Art, "p", 1, None, &png).unwrap();
    comic::delete_page(data, "Page 1").unwrap();
    let item = comic::trash(data).remove(0);

    // The renders cannot go back (a file sits where their folder must be):
    // the page goes back into the trash too, so Empty trash cannot strand it.
    std::fs::remove_dir_all(data.join("comics/renders")).unwrap();
    std::fs::write(data.join("comics/renders"), "in the way").unwrap();
    assert!(comic::restore(data, &item.id).is_err());
    assert!(comic::pages(data).is_empty());
    assert_eq!(comic::trash(data).len(), 1);

    // Once the way is clear, both come back.
    std::fs::remove_file(data.join("comics/renders")).unwrap();
    comic::restore(data, &item.id).unwrap();
    assert_eq!(comic::pages(data).len(), 1);
    assert!(comic::render_image(data, page.id(), &render.id).is_some());
    assert!(comic::trash(data).is_empty());

    // A comic whose title was taken while it sat in the trash waits.
    let id = projects::create(data, "Side story").unwrap();
    projects::delete(data, &id).unwrap();
    let other = projects::create(data, "side story").unwrap();
    let book = comic::trash(data).remove(0);
    assert_eq!(comic::restore(data, &book.id).unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
    projects::rename(data, &other, "Another story").unwrap();
    comic::restore(data, &book.id).unwrap();
    assert!(projects::data_for(data, &id).is_some());
}

#[test]
fn a_rename_whose_old_file_stays_is_refused_and_leaves_one_page() {
    let library = tempfile::tempdir().unwrap();
    let data = library.path();
    let mut page = comic::new_page(data, &comic::load_page(data)).unwrap();
    // The old file cannot be removed: stand in a folder that will not go.
    let old = data.join("comics/pages/Page 1.json");
    std::fs::remove_file(&old).unwrap();
    std::fs::create_dir_all(old.join("held")).unwrap();
    assert!(comic::rename_page(data, &mut page, "The kitchen").is_err());
    assert_eq!(page.name, "Page 1");
    assert!(!data.join("comics/pages/The kitchen.json").exists());
}

#[test]
fn chapters_head_the_exported_books_contents() {
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(8, 12, image::Rgb([200, 30, 30])).write_to(&mut png, image::ImageFormat::Png).unwrap();
    let png = png.into_inner();
    let library = tempfile::tempdir().unwrap();
    let data = library.path();
    let mut first = comic::load_page(data);
    first.name = "Page 1".into();
    first.set_text(0, "a".into());
    comic::save_page(data, &first).unwrap();
    let mut second = comic::new_page(data, &first).unwrap();
    second.chapter = "The <reckoning>".into();
    comic::save_page(data, &second).unwrap();
    // A copy does not start the chapter again.
    assert!(comic::duplicate_page(data, &second).unwrap().chapter.is_empty());
    for page in comic::pages(data) {
        comic::save_render(data, page.id(), comic::Output::Art, "p", 1, None, &png).unwrap();
    }
    assert_eq!(pw_core::comic_book::proof(data)[1].chapter, "The <reckoning>");
    let out = library.path().join("book.epub");
    pw_core::comic_book::export(data, "Book", &out, pw_core::comic_book::Format::Epub).unwrap();
    let mut nav = String::new();
    zip::ZipArchive::new(File::open(&out).unwrap()).unwrap().by_name("OEBPS/nav.xhtml").unwrap().read_to_string(&mut nav).unwrap();
    // Pages before the first chapter sit under "Opening"; each chapter holds its pages.
    assert!(nav.contains("<li><a href=\"p0001.xhtml\">Opening</a><ol>"), "{nav}");
    assert!(nav.contains("<li><a href=\"p0002.xhtml\">The &lt;reckoning&gt;</a><ol>"));
    assert_eq!(nav.matches("</ol></li>").count(), 2);
    // The PDF carries the same two bookmarks, and every object the
    // cross-reference table names is where the table says.
    let out = library.path().join("book.pdf");
    pw_core::comic_book::export(data, "Book", &out, pw_core::comic_book::Format::Pdf).unwrap();
    let pdf = std::fs::read(&out).unwrap();
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.contains("/Outlines 13 0 R /PageMode /UseOutlines"), "catalog");
    assert!(text.contains("13 0 obj\n<< /Type /Outlines /First 14 0 R /Last 15 0 R /Count 2 >>"));
    assert!(text.contains("/Parent 13 0 R /Dest [4 0 R /Fit] /Next 15 0 R >>"));
    assert!(text.contains("/Parent 13 0 R /Dest [7 0 R /Fit] /Prev 14 0 R >>"));
    let find = |needle: &[u8]| pdf.windows(needle.len()).rposition(|w| w == needle).unwrap();
    let xref = find(b"xref\n0 16\n");
    for number in 1..=15usize {
        let row = xref + 10 + number * 20;
        let offset: usize = std::str::from_utf8(&pdf[row..row + 10]).unwrap().parse().unwrap();
        assert!(pdf[offset..].starts_with(format!("{number} 0 obj\n").as_bytes()), "object {number}");
    }
}

#[test]
fn a_book_says_what_language_it_is_in() {
    let mut book = comic::Book::default();
    assert_eq!(book.language_tag(), "en");
    for (typed, written) in [("ja", "ja"), (" pt-BR ", "pt-BR"), ("Japanese", "en"), ("e", "en"), ("en_US", "en"), ("zh-Hant-TW", "zh-Hant-TW")] {
        book.language = typed.into();
        assert_eq!(book.language_tag(), written, "{typed}");
    }
}

#[test]
fn a_copy_of_a_copy_is_numbered_not_named_copy_copy() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    let first = comic::new_page(data, &comic::load_page(data)).unwrap();
    let copy = comic::duplicate_page(data, &first).unwrap();
    assert_eq!(copy.name, "Page 1 copy");
    assert_eq!(comic::duplicate_page(data, &copy).unwrap().name, "Page 1 copy 2");
    let third = comic::duplicate_page(data, &comic::duplicate_page(data, &copy).unwrap()).unwrap();
    assert_eq!(third.name, "Page 1 copy 4");
    // A page whose own name ends in a number or is just "copy" keeps it.
    let mut named = first.clone();
    comic::rename_page(data, &mut named, "Chapter 2").unwrap();
    assert_eq!(comic::duplicate_page(data, &named).unwrap().name, "Chapter 2 copy");
}

#[test]
fn a_page_file_that_cannot_be_read_is_listed_and_never_written_over() {
    let library = tempfile::tempdir().unwrap();
    let data = library.path();
    let first = comic::Page::new("Page 1", comic::first_layout(data));
    comic::save_page(data, &first).unwrap();
    // "Page 2" was cut off mid-write.
    std::fs::write(data.join("comics/pages/Page 2.json"), "{\"name\": \"Page 2\", \"scene\": \"the storm\"").unwrap();
    std::fs::create_dir_all(data.join("comics/layouts")).unwrap();
    std::fs::write(data.join("comics/layouts/Mine.json"), "not json").unwrap();

    // It is not among the pages, and it is reported.
    assert_eq!(comic::pages(data).len(), 1);
    assert_eq!(comic::unreadable(data), ["pages/Page 2.json", "layouts/Mine.json"]);

    // A new page skips its number, and a copy or an import cannot take its file.
    assert_eq!(comic::new_page(data, &first).unwrap().name, "Page 3");
    let kept = std::fs::read_to_string(data.join("comics/pages/Page 2.json")).unwrap();
    assert!(kept.contains("the storm"));

    // Saving a page under that very name keeps the old file in comics/damaged/,
    // where the "cannot be read" list does not keep naming it.
    comic::save_page(data, &comic::Page::new("Page 2", comic::first_layout(data))).unwrap();
    let aside = damaged_copies(&data.join("comics/damaged"));
    assert_eq!(aside.len(), 1);
    assert!(std::fs::read_to_string(&aside[0]).unwrap().contains("the storm"));
    assert!(aside[0].file_name().unwrap().to_str().unwrap().starts_with("Page 2 (damaged "));
    assert_eq!(comic::pages(data).len(), 3);
    assert_eq!(comic::unreadable(data), ["layouts/Mine.json"]);
    // A second damage of the same page keeps both copies.
    std::fs::write(data.join("comics/pages/Page 2.json"), "{ again").unwrap();
    comic::save_page(data, &comic::Page::new("Page 2", comic::first_layout(data))).unwrap();
    assert_eq!(damaged_copies(&data.join("comics/damaged")).len(), 2);
}

fn damaged_copies(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    out.sort();
    out
}

#[test]
fn script_pages_replace_a_chosen_page_or_are_added_at_the_end() {
    let library = tempfile::tempdir().unwrap();
    let scope = library.path();
    let mut first = comic::load_page(scope);
    first.set_text(0, "old shot".into());
    first.chapter = "Part One".into();
    comic::save_page(scope, &first).unwrap();
    let render = comic::save_render(scope, first.id(), comic::Output::Art, "p", 1, None, &[137, 80, 78, 71, 13, 10, 26, 10, 0]).unwrap();
    first.preferred_render = Some(render.id.clone());
    first.approve_render(scope, &render.id).unwrap();
    comic::save_page(scope, &first).unwrap();
    let mut cover = comic::new_page(scope, &first).unwrap();
    comic::rename_page(scope, &mut cover, "Cover").unwrap();
    let script = pw_core::comic_script::parse("Issue: Cat\n\nPage 1\nPanel 1\nNew shot\n\nPage 2\nPanel 1\nAnother\n\nPage 3\nPanel 1\nThird\n").unwrap();
    // Script page 1 replaces Page 1; pages 2 and 3 are new.
    comic::put_pages(scope, &script.pages, &[Some(first.id().to_string()), None, None]).unwrap();
    let pages = comic::pages(scope);
    let names: Vec<_> = pages.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Cover", "Page 2", "Page 3", "Page 4"]);
    let replaced = pages.iter().find(|p| p.id() == first.id()).unwrap();
    assert_eq!(replaced.text(0), "New shot");
    assert_eq!(replaced.chapter, "Part One");
    assert_eq!(replaced.preferred_render.as_deref(), Some(render.id.as_str()));
    assert!(!replaced.has_review());
    assert_eq!(comic::renders(scope, first.id()).len(), 1);
    assert_eq!(pages[2].text(0), "Another");
    assert_eq!(pages[3].text(0), "Third");
    assert_eq!(std::fs::read_dir(scope.join("comics").join("pages")).unwrap().count(), 4);
}

#[test]
fn script_pages_go_first_after_a_page_or_replace_one_by_their_place_lines() {
    use pw_core::comic_script::Place;
    let library = tempfile::tempdir().unwrap();
    let scope = library.path();
    let first = comic::load_page(scope);
    comic::save_page(scope, &first).unwrap();
    let second = comic::new_page(scope, &first).unwrap();
    let third = comic::new_page(scope, &second).unwrap();
    let script = pw_core::comic_script::parse("Issue: Extras\nPage 1 — Cover\nPlace: first\nLayout: 1\nPanel 1: The hero on a cliff.\nTitle: THE LONG DARK\nSubtitle: Issue 1\nCredits: Written by Ana\nPage 2 — Inset\nPlace: after Page 2\nPanel 1: A map.\nPage 3 — Redo\nPlace: replaces Page 3\nPanel 1: Rain.\nPage 4\nPanel 1: The end.\n").unwrap();
    assert_eq!(script.places, [Place::First, Place::After("Page 2".into()), Place::Replaces("Page 3".into()), Place::End]);
    let cover = &script.pages[0];
    let kinds: Vec<_> = cover.lettering(0).iter().map(|l| l.style.font_size).collect();
    assert_eq!(kinds, [Some(55), Some(30), Some(20)]);
    let spots = [comic::Spot::First, comic::Spot::After(second.id().into()), comic::Spot::Replace(third.id().into()), comic::Spot::End];
    comic::place_pages(scope, &script.pages, &spots).unwrap();
    let pages = comic::pages(scope);
    let names: Vec<_> = pages.iter().map(|p| p.name.as_str()).collect();
    // The cover went first, the inset after the old Page 2, Page 3 kept its
    // place and took Rain, and the last page went to the end; then numbered.
    assert_eq!(names, ["Page 1 — Cover", "Page 2", "Page 3", "Page 4 — Inset", "Page 5", "Page 6"]);
    assert_eq!(pages[3].text(0), "A map.");
    assert_eq!(pages[4].id(), third.id());
    assert_eq!(pages[4].text(0), "Rain.");
    assert_eq!(pages[5].text(0), "The end.");
    assert_eq!(std::fs::read_dir(scope.join("comics").join("pages")).unwrap().count(), 6);
    // The comic opens on the first page put in, by its renumbered name, not
    // on the page that was open before.
    assert_eq!(comic::load_page(scope).text(0), "The hero on a cliff.");
    // Two script pages onto one page are refused, and nothing is written.
    let two = pw_core::comic_script::parse("Issue: X\nPage 1\nPanel 1: A.\nPage 2\nPanel 1: B.\n").unwrap();
    let same = [comic::Spot::Replace(third.id().into()), comic::Spot::Replace(third.id().into())];
    assert!(comic::place_pages(scope, &two.pages, &same).is_err());
    assert_eq!(comic::pages(scope).len(), 6);
    // A page added at the end is the one opened, with its own two panels.
    let more = pw_core::comic_script::parse("Issue: X\nPage 1 — Kitchen\nPanel 1: A table.\nPanel 2: A cat.\n").unwrap();
    comic::place_pages(scope, &more.pages, &[comic::Spot::End]).unwrap();
    let open = comic::load_page(scope);
    assert_eq!((open.name.as_str(), open.layout.panels.len()), ("Page 7 — Kitchen", 2));
}

#[test]
fn an_earlier_assistant_chat_goes_to_the_trash_and_comes_back() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    let chats = data.join("comics/assistant-chats");
    std::fs::create_dir_all(&chats).unwrap();
    std::fs::write(chats.join("1765000000000.json"), "[]").unwrap();
    // Only a chat file's own name is taken: nothing outside the folder.
    assert!(comic::delete_assistant_chat(data, "../comic.json", "x").is_err());
    assert!(comic::delete_assistant_chat(data, "notes.json", "x").is_err());
    comic::delete_assistant_chat(data, "1765000000000.json", "Chat: a cat comic").unwrap();
    assert!(!chats.join("1765000000000.json").exists());
    let bin = comic::trash(data);
    assert_eq!((bin.len(), bin[0].kind, bin[0].name.as_str()), (1, comic::TrashKind::Chat, "Chat: a cat comic"));
    comic::restore(data, &bin[0].id).unwrap();
    assert_eq!(std::fs::read_to_string(chats.join("1765000000000.json")).unwrap(), "[]");
}

#[test]
fn a_style_lab_test_goes_to_the_comic_trash_and_comes_back() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    let lab = data.join("style-lab");
    let page = comic::Page::new("Style test", comic::presets().remove(0));
    comic::save_page(&lab, &page).unwrap();
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(30, 40, image::Rgb([1, 2, 3])).write_to(&mut png, image::ImageFormat::Png).unwrap();
    comic::save_render(&lab, page.id(), comic::Output::Art, "a cat", 7, None, &png.into_inner()).unwrap();
    let id = comic::renders(&lab, page.id())[0].id.clone();
    assert_eq!(comic::render_size(&lab, page.id(), &id), Some((30, 40)));
    assert!(comic::delete_style_test(data, page.id(), "../x").is_err());
    comic::delete_style_test(data, page.id(), &id).unwrap();
    assert!(comic::renders(&lab, page.id()).is_empty());
    // It waits in the comic's own trash, not one inside style-lab.
    let bin = comic::trash(data);
    assert_eq!((bin.len(), bin[0].kind), (1, comic::TrashKind::StyleTest));
    comic::restore(data, &bin[0].id).unwrap();
    assert_eq!(comic::renders(&lab, page.id()).len(), 1);
}
