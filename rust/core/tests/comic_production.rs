use pw_core::{
    comic::{self, LetteringKind, LetteringPoint, Output, TailSide},
    comic_projects as projects, comic_script as script, comic_styles as styles,
};

#[test]
fn script_preview_keeps_weighted_layout_order_and_exact_words() {
    let source = "\u{feff}Issue: An echo\r\nStyle: Ink\r\n\
        ## Page 1 — Docks\r\nLayout: 65:100;35:40,60\r\n\
        Panel 1: The ship approaches:\r\n| over the dark side.\r\n\
        Lan [left]: Signal: lost.\r\nVexa [right]: I can still hear it.\r\n\
        Panel 2: Close on Lan.\r\nLan [thought]: It knows my name.\r\n\
        Panel 3: The receiver lights.\r\nControl [radio]: DO NOT DOCK\r\n| REPEAT\r\nSFX: KZZZT\r\n\
        Page 2 — Quiet\r\nPanel 1: An empty hangar.";
    let issue = script::parse(source).unwrap();
    assert_eq!(issue.title, "An echo");
    assert_eq!(issue.style, "Ink");
    let page = &issue.pages[0];
    assert_eq!(page.layout.rows(), vec![vec![0], vec![1, 2]]);
    assert!(page.layout.panels[2].w > page.layout.panels[1].w);
    assert_eq!(page.text(0), "The ship approaches:\nover the dark side.");
    assert_eq!(page.lettering(0)[0].text, "Signal: lost.");
    assert_eq!(page.lettering(0)[0].tail, TailSide::Left);
    assert_eq!(page.lettering(0)[1].speaker, "Vexa");
    assert_eq!(page.lettering(1)[0].kind, LetteringKind::Thought);
    assert_eq!(page.lettering(2)[0].text, "DO NOT DOCK\nREPEAT");
    assert_eq!(page.lettering(2)[0].style.fill, "#153b4c");
    assert_eq!(page.lettering(2)[1].kind, LetteringKind::Sfx);
    assert!(issue.pages[1].lettering(0).is_empty());
    assert_eq!(
        script::parse("Issue: Fail\nPage 1\nLayout: 2\nPanel 1: Shot")
            .unwrap_err()
            .line,
        3
    );
    assert_eq!(
        script::parse("Issue: Fail\nPage 1\nPanel 2: Shot")
            .unwrap_err()
            .line,
        3
    );
    assert_eq!(
        script::parse("Issue: Fail\nPage 1\nPanel 1: Shot\nLan [loud: Hi")
            .unwrap_err()
            .line,
        4
    );
}

#[test]
fn a_delivery_note_in_brackets_is_passed_over() {
    // The Assistant wrote "Kenna [laughter]: ..." and the whole script was refused.
    let issue = script::parse("Issue: Notes\nPage 1\nPanel 1: Shot\nKenna [laughter]: Ha!\nKael [right] [whispering]: Shh").unwrap();
    let rows = issue.pages[0].lettering(0);
    assert_eq!((rows[0].speaker.as_str(), rows[0].text.as_str()), ("Kenna", "Ha!"));
    assert_eq!((rows[1].speaker.as_str(), rows[1].tail), ("Kael", TailSide::Right));
}

#[test]
fn project_styles_apply_to_matching_rows_without_moving_lettering() {
    let dir = tempfile::tempdir().unwrap();
    let issue = script::parse(script::EXAMPLE).unwrap();
    let mut page = issue.pages[0].clone();
    let pos = LetteringPoint { x: 0.23, y: 0.8 };
    page.edit_lettering(1, |rows| rows[0].position = Some(pos));
    let mut style = page.lettering(1)[0].style.clone();
    style.font_size = Some(29);
    let saved = styles::add(
        dir.path(),
        "Bridge conversation",
        LetteringKind::Balloon,
        style,
    )
    .unwrap();
    assert_eq!(styles::custom(dir.path()).unwrap(), saved);
    assert!(
        styles::add(
            dir.path(),
            "bridge conversation",
            saved[0].kind,
            saved[0].style.clone()
        )
        .is_err()
    );
    assert!(
        styles::custom(&dir.path().join("other"))
            .unwrap()
            .is_empty()
    );
    page.apply_lettering_style(1, 0, saved[0].kind, &saved[0].style, true);
    assert_eq!(page.lettering(1)[0].position, Some(pos));
    assert_eq!(page.lettering(1)[0].speaker, "Lan");
    assert_eq!(page.lettering(1)[0].tail, TailSide::Left);
    assert_eq!(page.lettering(1)[1].style.font_size, Some(29));
    assert_eq!(page.lettering(2)[0].kind, LetteringKind::Thought);
    assert_eq!(page.lettering(2)[0].style.font_size, None);
}

#[test]
fn approved_export_only_uses_the_reviewed_render_and_refuses_changed_pages() {
    let dir = tempfile::tempdir().unwrap();
    let issue = script::parse(script::EXAMPLE).unwrap();
    let id =
        projects::create_with_pages(dir.path(), &issue.title, &issue.style, &issue.pages, Default::default()).unwrap();
    let scope = projects::data_for(dir.path(), &id).unwrap();
    let mut page = comic::load_page(&scope);
    assert_eq!(page, issue.pages[0]);
    let output = dir.path().join("approved.cbz");
    let rejected = dir.path().join("rejected.cbz");
    let picture = |red| {
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(4, 6, image::Rgb([red, 30, 30])).write_to(&mut png, image::ImageFormat::Png).unwrap();
        png.into_inner()
    };
    let (old, new) = (&picture(10)[..], &picture(20)[..]);
    let take = comic::save_render(&scope, page.id(), Output::Art, "test", 1, None, old).unwrap();
    assert!(pw_core::comic_book::export_approved(&scope, "Issue", &output, pw_core::comic_book::Format::Cbz).is_err());
    assert!(!output.exists());
    page.approve_render(&scope, &take.id).unwrap();
    comic::save_page(&scope, &page).unwrap();
    comic::save_render(&scope, page.id(), Output::Art, "test", 2, None, new).unwrap();
    assert_eq!(
        comic::load_page(&scope).approved_render(),
        Some(take.id.as_str())
    );
    assert_eq!(pw_core::comic_book::export_approved(&scope, "Issue", &output, pw_core::comic_book::Format::Cbz).unwrap(), 1);
    let mut cbz = zip::ZipArchive::new(std::fs::File::open(output).unwrap()).unwrap();
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut cbz.by_name("0001.png").unwrap(), &mut bytes).unwrap();
    assert_eq!(bytes, old);
    let scene = std::mem::replace(&mut page.scene, "A different setting.".into());
    assert_eq!(page.approved_render(), None);
    page.scene = scene;
    page.style_override = "Black and white.".into();
    assert_eq!(page.approved_render(), None);
    page.style_override.clear();
    assert_eq!(page.approved_render(), Some(take.id.as_str()));
    page.edit_lettering(1, |rows| rows[0].text.push('!'));
    assert_eq!(page.approved_render(), None);
    comic::save_page(&scope, &page).unwrap();
    assert!(!comic::load_page(&scope).has_review());
    assert!(pw_core::comic_book::export_approved(&scope, "Issue", &rejected, pw_core::comic_book::Format::Cbz).is_err());
    assert!(!rejected.exists());
    assert_eq!(pw_core::comic_book::export(&scope, "Issue", &rejected, pw_core::comic_book::Format::Cbz).unwrap(), 1);
}

#[test]
fn a_script_in_the_usual_loose_format_is_read() {
    let issue = script::parse(
        "Issue: Loose\n\nPAGE ONE\n\nPANEL 1\nWide shot: the city\nat night.\n\nLAN: Are you\nhearing this?\n\nPANEL TWO\nCAPTION: Later.\n",
    );
    // Panel 2 opens with lettering and never gets a shot.
    assert_eq!(issue.unwrap_err().line, 12);
    let issue = script::parse(
        "Issue: Loose\nPAGE ONE\nPANEL 1\nWide shot: the city\nat night.\nLAN: Are you\nhearing this?\nPanel Two.\nThe door.",
    )
    .unwrap();
    let page = &issue.pages[0];
    assert_eq!(page.text(0), "Wide shot: the city at night.");
    assert_eq!(page.lettering(0)[0].speaker, "LAN");
    assert_eq!(page.lettering(0)[0].text, "Are you hearing this?");
    assert_eq!(page.text(1), "The door.");
    // Still refused: a word that is not a number, and text before any panel.
    assert_eq!(script::parse("Issue: Fail\nPage 1\nPanel first: Shot").unwrap_err().line, 3);
    assert_eq!(script::parse("Issue: Fail\nPage 1\nA stray line").unwrap_err().line, 3);
}

/// The skill people give their LLM documents this parser. Every script in it
/// must import, so the two cannot drift apart unnoticed.
#[test]
fn every_script_in_the_writing_skill_imports() {
    let skill = include_str!("../../../skills/promptwaffle-comic-script/SKILL.md");
    let scripts: Vec<&str> = skill.split("```text\n").skip(1).filter_map(|block| block.split("```").next()).collect();
    assert_eq!(scripts.len(), 3);
    for text in &scripts {
        if let Err(problem) = script::parse(text) {
            panic!("{problem}\n{text}");
        }
    }
    let issue = script::parse(scripts[0]).unwrap();
    assert_eq!(issue.pages.len(), 2);
    assert_eq!(issue.pages[0].layout.panels.len(), 3);
    assert_eq!(issue.pages[0].lettering(2)[1].style.fill, "#153b4c");
    // The cover: Title and Subtitle lettering, not captions.
    let cover = script::parse(scripts[1]).unwrap();
    let sizes: Vec<_> = cover.pages[0].lettering(0).iter().map(|row| row.style.font_size).collect();
    assert_eq!(sizes, [Some(55), Some(30)]);
    assert_eq!(script::parse(scripts[2]).unwrap().pages[0].lettering(0)[0].text, "DO NOT DOCK\nREPEAT");
    // Claims the skill makes about tags and layouts.
    assert!(script::parse("Issue: T\nPage 1\nPanel 1: Shot\nVexa [radio] [left]: Copy.\nThought: Hm.\nNarration: Later.\nTitle: END").is_ok());
    assert_eq!(script::parse("Issue: T\nPage 1\nLayout: 65:100;35:40,60\nPanel 1: A\nPanel 2: B\nPanel 3: C").unwrap().pages[0].layout.panels.len(), 3);
    assert_eq!(script::parse("Issue: T\nPage 1\nLayout: 1 / 2 / 1\nPanel 1: A").unwrap_err().line, 3);
    assert_eq!(script::parse("Issue: T\nPage 1\nPanel 1: A\nLan:").unwrap_err().line, 4);
    assert_eq!(script::parse("Issue: T\nPage 1\nA note\nPanel 1: A").unwrap_err().line, 3);
}

#[test]
fn a_script_names_its_page_format() {
    let strip = pw_core::comic_script::parse("Issue: Mug Cat\nFormat: strip\nPage 1\nLayout: 4\nPanel 1: a\nPanel 2: b\nPanel 3: c\nPanel 4: d\nPage 2\nPanel 1: a\nPanel 2: b\nPanel 3: c\n").unwrap();
    let first = &strip.pages[0].layout;
    assert_eq!((first.width, first.height), (1536.0, 512.0));
    assert!(first.panels.iter().all(|p| p.h == 480.0 && p.w > 300.0));
    // A page with no Layout line takes the strip's own starting layout.
    assert_eq!(strip.pages[1].layout.name, "3 panels, in a row");
    let tall = pw_core::comic_script::parse("Issue: Scroll\nFormat: webtoon\nPage 1\nPanel 1: a\nPanel 2: b\n").unwrap();
    assert_eq!((tall.pages[0].layout.width, tall.pages[0].layout.height), (768.0, 2304.0));
    let wrong = pw_core::comic_script::parse("Issue: X\nFormat: poster\nPage 1\nPanel 1: a\n").unwrap_err();
    assert_eq!(wrong.line, 2);
    let late = pw_core::comic_script::parse("Issue: X\nPage 1\nFormat: strip\nPanel 1: a\n").unwrap_err();
    assert_eq!(late.line, 3);
}

#[test]
fn a_script_read_right_to_left_puts_panel_one_on_the_right() {
    let script = pw_core::comic_script::parse("Issue: Manga\nReading: right to left\nPage 1\nLayout: 2\nPanel 1: first\nPanel 2: second\n").unwrap();
    let page = &script.pages[0];
    assert!(page.layout.rtl);
    let right = if page.layout.panels[0].x > page.layout.panels[1].x { 0 } else { 1 };
    assert_eq!(page.text(right), "first");
    assert_eq!(pw_core::comic_script::parse("Issue: X\nReading: sideways\nPage 1\nPanel 1: a\n").unwrap_err().line, 2);
    assert_eq!(pw_core::comic_script::parse("Issue: X\nPage 1\nReading: rtl\nPanel 1: a\n").unwrap_err().line, 3);
}

#[test]
fn a_script_starts_chapters_on_pages() {
    let script = pw_core::comic_script::parse("Issue: Long one\nChapter: The mug\nPage 1\nPanel 1: a\nPage 2\nPanel 1: b\nChapter: The reckoning\nPage 3\nPanel 1: c\n").unwrap();
    let chapters: Vec<&str> = script.pages.iter().map(|page| page.chapter.as_str()).collect();
    assert_eq!(chapters, ["The mug", "", "The reckoning"]);
    // A chapter needs the page it starts on, and one page starts one chapter.
    assert_eq!(pw_core::comic_script::parse("Issue: X\nPage 1\nPanel 1: a\nChapter: Lost\n").unwrap_err().line, 4);
    assert_eq!(pw_core::comic_script::parse("Issue: X\nChapter: One\nChapter: Two\nPage 1\nPanel 1: a\n").unwrap_err().line, 3);
    assert_eq!(pw_core::comic_script::parse("Issue: X\nChapter:\nPage 1\nPanel 1: a\n").unwrap_err().line, 2);
}

#[test]
fn a_script_may_start_at_a_later_page_and_a_new_comic_starts_it_at_page_1() {
    // The Assistant asked for "page 3" of a comic with two pages writes
    // only Page 3: once refused ("Expected Page 1"), it wrote Pages 1-3.
    let next = script::parse("Issue: A\nPage 3 — Alley\nPanel 1: Rain.\nPanel 2: A cat.\nPage 4\nPanel 1: Dawn.\n").unwrap();
    let names: Vec<_> = next.pages.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Page 3 — Alley", "Page 4"]);
    // After the first page, the numbers still follow on.
    let gap = script::parse("Issue: A\nPage 3\nPanel 1: Rain.\nPage 5\nPanel 1: Dawn.\n").unwrap_err();
    assert!(gap.to_string().contains("Expected Page 4"), "{gap}");
    let dir = tempfile::tempdir().unwrap();
    let id = projects::create_with_pages(dir.path(), &next.title, &next.style, &next.pages, Default::default()).unwrap();
    let scope = projects::data_for(dir.path(), &id).unwrap();
    let names: Vec<_> = comic::pages(&scope).into_iter().map(|p| p.name).collect();
    assert_eq!(names, ["Page 1 — Alley", "Page 2"]);
    assert_eq!(comic::load_page(&scope).layout.panels.len(), 2);
}

#[test]
fn a_page_sends_its_own_prompt_words_until_they_are_cleared() {
    let mut page = script::parse("Issue: A\nPage 1\nPanel 1: A cat on a fence.\n").unwrap().pages.remove(0);
    let made = page.prompt(Output::Art, "Ink", &[]).unwrap();
    assert!(made.contains("A cat on a fence."));
    page.art_prompt = "A dog on a roof, my words.".into();
    assert_eq!(page.prompt(Output::Art, "Ink", &[]).unwrap(), "A dog on a roof, my words.");
    assert_eq!(page.made_prompt(Output::Art, "Ink", &[]).unwrap(), made);
    // The lettering prompt is not the art prompt.
    assert_ne!(page.prompt(Output::LetteringEdit, "Ink", &[]).unwrap(), "A dog on a roof, my words.");
    // Kept with the page, and gone when cleared.
    let saved: comic::Page = serde_json::from_value(serde_json::to_value(&page).unwrap()).unwrap();
    assert_eq!(saved.art_prompt, page.art_prompt);
    page.art_prompt.clear();
    assert_eq!(page.prompt(Output::Art, "Ink", &[]).unwrap(), made);
    assert!(!serde_json::to_string(&page).unwrap().contains("art_prompt"));
}

#[test]
fn script_scene_genre_rating_and_described_sounds() {
    let issue = script::parse("Issue: Dead Signal\nGenre: Sci-fi horror\nRating: 18+\nPage 1\nScene: Cargo deck of a derelict, red emergency light\nPanel 1: Rosa steps in.\nSFX: an unholy chorus of dead voices\nSFX: KRAKK\nPanel 2: Dex follows.").unwrap();
    assert_eq!(issue.book.genre, "Sci-fi horror");
    assert_eq!(issue.book.age_rating, "Adults Only 18+");
    let page = &issue.pages[0];
    assert_eq!(page.scene, "Cargo deck of a derelict, red emergency light");
    let first = page.layout.reading_order()[0];
    // A described sound joins the shot; a sound word is lettering.
    assert!(page.text(first).ends_with("Sound: an unholy chorus of dead voices."));
    assert_eq!(page.lettering(first).len(), 1);
    assert_eq!(page.lettering(first)[0].text, "KRAKK");
    assert!(script::parse("Issue: A\nRating: whatever\nPage 1\nPanel 1: x").is_err());
    assert!(script::parse("Issue: A\nPage 1\nPanel 1: x\nScene: late").is_err());
    // Written back for a revision, the scene comes too.
    assert!(script::write_page("A", "", page).contains("Scene: Cargo deck of a derelict"));
}

#[test]
fn two_panels_with_no_layout_stack_on_a_portrait_page() {
    let script = pw_core::comic_script::parse("Issue: Two\nPage 1\nPanel 1: a wide shot\nPanel 2: a close-up\n").unwrap();
    let panels = &script.pages[0].layout.panels;
    assert_eq!(panels.len(), 2);
    // One above the other, each the page's width.
    assert!(panels[1].y > panels[0].y + panels[0].h - 1.0);
    assert!(panels.iter().all(|p| p.w > 900.0));
    // A strip still puts them side by side.
    let strip = pw_core::comic_script::parse("Issue: Two\nFormat: strip\nPage 1\nPanel 1: a\nPanel 2: b\n").unwrap();
    assert_eq!(strip.pages[0].layout.panels[0].y, strip.pages[0].layout.panels[1].y);
}
