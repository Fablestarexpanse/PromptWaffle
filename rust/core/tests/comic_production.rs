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
        script::parse("Issue: Fail\nPage 1\nPanel 1: Shot\nLan [loud]: Hi")
            .unwrap_err()
            .line,
        4
    );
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
        projects::create_with_pages(dir.path(), &issue.title, &issue.style, &issue.pages).unwrap();
    let scope = projects::data_for(dir.path(), &id).unwrap();
    let mut page = comic::load_page(&scope);
    assert_eq!(page, issue.pages[0]);
    let output = dir.path().join("approved.cbz");
    let rejected = dir.path().join("rejected.cbz");
    let old = b"\x89PNG\r\n\x1a\nreviewed";
    let new = b"\x89PNG\r\n\x1a\nnew take";
    let take = comic::save_render(&scope, page.id(), Output::Art, "test", 1, None, old).unwrap();
    assert!(projects::export_approved(&scope, &output).is_err());
    assert!(!output.exists());
    page.approve_render(&scope, &take.id).unwrap();
    comic::save_page(&scope, &page).unwrap();
    comic::save_render(&scope, page.id(), Output::Art, "test", 2, None, new).unwrap();
    assert_eq!(
        comic::load_page(&scope).approved_render(),
        Some(take.id.as_str())
    );
    assert_eq!(projects::export_approved(&scope, &output).unwrap(), 1);
    let mut cbz = zip::ZipArchive::new(std::fs::File::open(output).unwrap()).unwrap();
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut cbz.by_name("0001.png").unwrap(), &mut bytes).unwrap();
    assert_eq!(bytes, old);
    page.scene = "A different setting.".into();
    assert_eq!(page.approved_render(), None);
    page.scene.clear();
    page.style_override = "Black and white.".into();
    assert_eq!(page.approved_render(), None);
    page.style_override.clear();
    assert_eq!(page.approved_render(), Some(take.id.as_str()));
    page.edit_lettering(1, |rows| rows[0].text.push('!'));
    assert_eq!(page.approved_render(), None);
    comic::save_page(&scope, &page).unwrap();
    assert!(!comic::load_page(&scope).has_review());
    assert!(projects::export_approved(&scope, &rejected).is_err());
    assert!(!rejected.exists());
    assert_eq!(projects::export(&scope, &rejected).unwrap(), 1);
}
