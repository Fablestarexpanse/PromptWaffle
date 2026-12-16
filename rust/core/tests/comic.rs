//! Comic page layouts: presets, splitting, snapping, reading order, files.

use pw_core::comic::{
    delete_layout, delete_page, is_saved, layouts, load_comic, load_page, new_page, pages, presets,
    rename_page, save_comic, save_layout, save_page, tiers, Comic, Lettering, LetteringKind, Output, Page, Rect, GUTTER, HEIGHT,
    MARGIN, MIN, WIDTH,
};

#[test]
fn a_dual_character_swap_tracks_the_render_cast_and_reference_order() {
    use pw_core::{characters, comic};

    let mut people = ["Ivo", "Lena", "Kade", "Mira"].map(|name| {
        let mut character = characters::new_character();
        character.data.insert("name".into(), serde_json::json!(name));
        character
    });
    people[0].data.insert("hair".into(), serde_json::json!("black hair"));
    let mut page = Page::new("Test", tiers("test", &[1]));
    page.cast = people[..2].iter().map(|person| comic::Cast {
        id: person.id().into(), note: "Keep this role".into(),
    }).collect();
    let draft = [
        comic::CharacterReplacement { from: people[0].id().into(), to: people[2].id().into(), cue: "left".into(), picture: 0 },
        comic::CharacterReplacement { from: people[1].id().into(), to: people[3].id().into(), cue: "right".into(), picture: 0 },
    ];
    let dir = tempfile::tempdir().unwrap();
    save_page(dir.path(), &page).unwrap();
    let png = b"\x89PNG\r\n\x1a\nfixture";
    let original = comic::save_render(dir.path(), page.id(), Output::Art, "original", 1, Some(page.art_pass()), png).unwrap();
    let patch = page.swap_art_pass(&original, &draft, true).unwrap();
    let prompt = comic::character_swap_prompt(&draft, &people).unwrap();
    assert!(prompt.contains("Kade") && prompt.contains("image 2") && prompt.contains("Mira") && prompt.contains("image 3"));
    assert!(prompt.find("image 2").unwrap() < prompt.find("image 3").unwrap());
    let edit = comic::save_render(dir.path(), page.id(), Output::CharacterSwap, &prompt, 2, Some(patch), png).unwrap();
    let cast = edit.cast_snapshot().unwrap();
    assert_eq!(cast.iter().map(|member| member.id.as_str()).collect::<Vec<_>>(), [people[2].id(), people[3].id()]);
    assert_eq!(cast[0].note, page.cast[0].note);
    assert_eq!(edit.character_replacements(), draft);
    assert!(edit.can_apply_replacement_cast());
    let partial = page.swap_art_pass(&original, &draft, false).unwrap();
    let partial = comic::save_render(dir.path(), page.id(), Output::CharacterSwap, &prompt, 3, Some(partial), png).unwrap();
    assert_eq!(partial.cast_snapshot().unwrap().len(), 4);
    assert!(!partial.can_apply_replacement_cast());
    assert_eq!(page.cast[0].id, people[0].id());
    assert!(comic::swapped_cast(&page.cast, &[draft[0].clone(), draft[0].clone()]).is_err());
    assert!(comic::swapped_cast(&page.cast, &[
        comic::CharacterReplacement { from: people[0].id().into(), to: people[1].id().into(), cue: String::new(), picture: 0 }
    ]).is_err());
}

#[test]
fn comic_renders_keep_their_source_page_after_a_rename_and_reopen() {
    use pw_core::comic::{render_image, renders, save_render};
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    let mut page: Page = serde_json::from_value(serde_json::json!({
        "name": "Original", "layout": tiers("test", &[1])
    })).unwrap();
    save_page(data, &page).unwrap();
    page.ensure_id();
    save_page(data, &page).unwrap();
    let id = page.id().to_string();
    let png = b"\x89PNG\r\n\x1a\nfixture";
    let first = save_render(data, &id, Output::Moss, "First prompt", 123, Some(page.art_pass()), png).unwrap();
    rename_page(data, &mut page, "Renamed").unwrap();
    let next = new_page(data, &page).unwrap();
    let second = save_render(data, &id, Output::Art, "Second prompt", 124, Some(page.art_pass()), png).unwrap();
    assert_eq!(pages(data).into_iter().find(|p| p.name == "Renamed").unwrap().id(), id);
    assert!(renders(data, next.id()).is_empty());
    let saved = renders(data, &id);
    assert_eq!(saved, [second.clone(), first.clone()]);
    assert_eq!((saved[1].output, saved[1].prompt.as_str(), saved[1].seed), (Output::Moss, "First prompt", 123));
    let (path, kind) = render_image(data, &id, &first.id).unwrap();
    assert_eq!(kind, "image/png");
    assert_eq!(std::fs::read(path).unwrap(), png);
    assert!(render_image(data, next.id(), &first.id).is_none());
    assert!(render_image(data, &id, "../comics").is_none());

    delete_page(data, "Renamed").unwrap();
    assert!(renders(data, &id).is_empty());
    assert!(save_render(data, &id, Output::Moss, "Late result", 125, None, png).is_err());
    let replacement = Page::new("Renamed", tiers("test", &[1]));
    save_page(data, &replacement).unwrap();
    assert_ne!(replacement.id(), id);
    assert!(renders(data, replacement.id()).is_empty());
    assert!(save_render(data, replacement.id(), Output::Art, "Bad image", 125, None, b"not an image").is_err());
}

#[test]
fn lettering_uses_the_selected_renders_switches_and_original_geometry() {
    use pw_core::comic::save_render;
    let dir = tempfile::tempdir().unwrap();
    let mut page = Page::new("Page 1", tiers("test", &[1]));
    page.art_sfx = true;
    page.edit_lettering(0, |rows| rows.extend([
        Lettering { text: "Original dialogue".into(), ..Lettering::default() },
        Lettering { kind: LetteringKind::Sfx, text: "CLANG".into(), ..Lettering::default() },
    ]));
    save_page(dir.path(), &page).unwrap();
    let art = page.prompt(Output::Moss, "Ink", &[]).unwrap();
    assert!(!art.contains("Original dialogue"));
    assert!(art.contains("CLANG"));
    let png = b"\x89PNG\r\n\x1a\nfixture";
    let render = save_render(dir.path(), page.id(), Output::Moss, &art, 123, Some(page.art_pass()), png).unwrap();
    let legacy = save_render(dir.path(), page.id(), Output::Moss, &art, 123, None, png).unwrap();
    let lettered = save_render(dir.path(), page.id(), Output::LetteringEdit, "Overlay", 123, None, png).unwrap();
    page.art_text = true;
    page.art_sfx = false;
    page.edit_lettering(0, |rows| rows[0].text = "Revised dialogue".into());
    for source in [&legacy, &render] {
        let edit = page.lettering_for_render(source).unwrap();
        assert!(edit.contains("Revised dialogue"));
        assert!(!edit.contains("CLANG"));
    }
    assert!(page.lettering_for_render(&lettered).is_none());
    page.set_layout(tiers("different", &[1, 2]));
    let edit = page.lettering_for_render(&render).unwrap();
    assert!(edit.contains("Original dialogue"));
    assert!(!edit.contains("Revised dialogue"));
}

#[test]
fn the_overlay_plan_keeps_two_speakers_and_a_thought_separate() {
    use pw_core::comic::{save_render, LetteringPoint, TailSide};
    let dir = tempfile::tempdir().unwrap();
    let mut page = Page::new("Page 1", tiers("test", &[1, 1]));
    page.edit_lettering(0, |rows| rows.extend([
        Lettering::default(),
        Lettering { text: "Is there room?".into(), tail: TailSide::Left, speaker: "Mara".into(),
            position: Some(LetteringPoint { x: 0.4, y: 0.2 }), ..Lettering::default() },
        Lettering { text: "Always.".into(), tail: TailSide::Right, ..Lettering::default() },
        Lettering { text: "I made it.\nAt last.".into(), kind: LetteringKind::Thought, ..Lettering::default() },
    ]));
    page.edit_lettering(1, |rows| rows.push(Lettering {
        text: "CLANK".into(), kind: LetteringKind::Sfx, ..Lettering::default()
    }));
    save_page(dir.path(), &page).unwrap();
    let png = b"\x89PNG\r\n\x1a\nfixture";
    let render = save_render(dir.path(), page.id(), Output::Moss, "art", 52, Some(page.art_pass()), png).unwrap();
    let mut plan = page.lettering_plan(&render).unwrap();
    assert!(plan.editable);
    assert_eq!(plan.panels[0].rows.len(), 3);
    assert_eq!(plan.panels[0].rows[0].index, 1);
    assert_eq!(plan.panels[0].rows[0].speaker, "Mara");
    assert_eq!(plan.panels[0].rows[0].position, Some(LetteringPoint { x: 0.4, y: 0.2 }));
    assert_eq!(plan.panels[0].rows[0].tail, TailSide::Left);
    assert_eq!(plan.panels[0].rows[1].tail, TailSide::Right);
    assert_eq!(plan.panels[0].rows[2].kind, LetteringKind::Thought);
    assert_eq!(plan.panels[0].rows[2].text, "I made it.\nAt last.");
    assert_eq!(plan.panels[1].rows[0].kind, LetteringKind::Sfx);
    page.set_layout(tiers("different", &[1]));
    plan.editable = false;
    assert_eq!(page.lettering_plan(&render).unwrap(), plan);
}

#[test]
fn moss_compiles_panel_geometry_and_only_the_lettering_enabled_for_art() {
    let mut layout = tiers("test", &[2]);
    layout.panels[0] = Rect { x: 16.25, y: 16.75, w: 480.5, h: 900.5 };
    let mut page = Page::new("Page 1", layout);
    page.set_text(0, "Mara waits at the ferry terminal.".into());
    let wording = "Last ferry?\n‘Oui.’";
    page.edit_lettering(0, |rows| rows.extend([
        Lettering { text: wording.into(), placement: "above Mara".into(), ..Lettering::default() },
        Lettering { text: "MIDNIGHT".into(), kind: LetteringKind::Caption, ..Lettering::default() },
        Lettering { text: "CLANG".into(), kind: LetteringKind::Sfx, ..Lettering::default() },
    ]));
    for (text, sfx) in [(false, false), (true, false), (false, true), (true, true)] {
        page.art_text = text;
        page.art_sfx = sfx;
        let prompt = page.prompt(Output::Moss, "Ink and watercolor", &[]).unwrap();
        assert_eq!(prompt.lines().count(), 1);
        let json: serde_json::Value = serde_json::from_str(&prompt).unwrap();
        assert_eq!(json["bbox_format"], "yxyx");
        assert_eq!(json["bbox_coord_space"], "abs_centralized");
        assert!(json.get("width").is_none() && json.get("height").is_none());
        assert_eq!(json["summary"]["canvas"], "multi_panel");
        assert!(json["summary"]["caption"].as_str().unwrap().contains("Ink and watercolor"));
        let items = json["items"].as_array().unwrap();
        assert_eq!(items[0]["bbox"], serde_json::json!([-752, -496, 150, -15]));
        assert!(items[0]["caption"].as_str().unwrap().contains("Mara waits"));
        assert_eq!(items.iter().filter(|item| item["label"] == "object").count(), 2);
        assert_eq!(items.iter().any(|item| item["text"] == wording), text);
        assert_eq!(items.iter().any(|item| item["text"] == "CLANG"), sfx);
        if text {
            let balloon = items.iter().find(|item| item["text"] == wording).unwrap();
            let caption = items.iter().find(|item| item["text"] == "MIDNIGHT").unwrap();
            assert!(balloon["caption"].as_str().unwrap().contains("above Mara"));
            assert!(balloon["bbox"][2].as_i64().unwrap() < -450);
            assert!(balloon["bbox"][3].as_i64().unwrap() <= caption["bbox"][1].as_i64().unwrap());
        } else {
            assert!(items[0]["caption"].as_str().unwrap().contains("Leave room"));
        }
    }
}

#[test]
fn moss_splash_uses_the_single_canvas_without_asking_for_balloon_shapes() {
    let mut page = Page::new("Opening splash", tiers("Splash", &[1]));
    page.set_text(0, "An orbital station above a gas giant.".into());
    page.edit_lettering(0, |rows| rows.push(Lettering {
        text: "This is the captain.".into(),
        ..Lettering::default()
    }));
    let prompt: serde_json::Value = serde_json::from_str(&page.moss_prompt("Ink", &[]).unwrap()).unwrap();
    assert_eq!(prompt["summary"]["canvas"], "single");
    assert_eq!(prompt["items"].as_array().unwrap().len(), 1);
    let summary = prompt["summary"]["caption"].as_str().unwrap();
    assert!(summary.starts_with("One continuous full-page illustration"));
    assert!(!summary.contains("clear panel borders and gutters"));
    let shot = prompt["items"][0]["caption"].as_str().unwrap();
    assert!(shot.contains("low-detail background"));
    assert!(!shot.contains("balloon"));
}

#[test]
fn moss_refuses_empty_and_out_of_bounds_layouts() {
    let mut page = Page::new("Page 1", tiers("test", &[1]));
    page.layout.panels[0].x = -0.1;
    assert!(page.moss_prompt("", &[]).unwrap_err().contains("Panel 1"));
    page.layout.panels.clear();
    assert!(page.moss_prompt("", &[]).unwrap_err().contains("Add a panel"));
}

#[test]
fn the_art_and_edit_passes_use_complementary_lettering() {
    let mut page = Page::new("Page 1", tiers("test", &[2]));
    page.set_text(0, "A quiet ferry terminal.".into());
    page.edit_lettering(0, |rows| rows.extend([
        Lettering { kind: LetteringKind::Balloon, text: "Is this the last ferry?".into(), placement: "Above Mara".into(), ..Lettering::default() },
        Lettering { kind: LetteringKind::Caption, text: "MIDNIGHT".into(), ..Lettering::default() },
        Lettering { kind: LetteringKind::Caption, text: "  ".into(), placement: "Ignore blank rows".into(), ..Lettering::default() },
    ]));
    page.edit_lettering(1, |rows| rows.push(Lettering {
        kind: LetteringKind::Sfx, text: "CLANG".into(), placement: "At the gangway".into(), ..Lettering::default()
    }));
    let full = page.full_prompt("Ink and watercolor", &[]);
    assert!(full.contains("Speech balloon (Above Mara): \"Is this the last ferry?\""));
    assert!(full.contains("Panel 2, right:\nSFX (At the gangway): \"CLANG\""));
    assert!(!full.contains("Ignore blank rows"));

    for (text, sfx) in [(false, false), (true, false), (false, true), (true, true)] {
        page.art_text = text;
        page.art_sfx = sfx;
        let art = page.prompt(Output::Art, "Ink and watercolor", &[]).unwrap();
        let edit = page.prompt(Output::LetteringEdit, "Ink and watercolor", &[]).unwrap();
        assert_eq!(art.contains("MIDNIGHT"), text);
        assert_eq!(art.contains("Is this the last ferry?"), text);
        assert_eq!(art.contains("Draw no speech balloons, captions, or dialogue text."), !text);
        assert!(!art.contains("mouths closed"));
        assert_eq!(art.contains("CLANG"), sfx);
        assert_eq!(edit.contains("MIDNIGHT"), !text);
        assert_eq!(edit.contains("CLANG"), !sfx);
        assert!(!edit.contains("A quiet ferry terminal"));
        assert!(!edit.contains("Ink and watercolor"));
        assert_eq!(edit.is_empty(), text && sfx);
    }
}

#[test]
fn lettering_stays_with_panels_and_older_pages_open_without_it() {
    let mut page = Page::new("Page 1", tiers("test", &[2]));
    for i in 0..2 {
        page.edit_lettering(i, |rows| rows.push(Lettering { text: format!("Row {i}"), ..Lettering::default() }));
    }
    assert!(page.split(0, false));
    assert!(page.lettering(1).is_empty());
    assert_eq!(page.lettering(2)[0].text, "Row 1");
    page.remove(1);
    page.set_layout(tiers("splash", &[1]));
    assert_eq!(page.lettering(0).iter().map(|row| row.text.as_str()).collect::<Vec<_>>(), ["Row 0", "Row 1"]);
    let library = tempfile::tempdir().unwrap();
    page.art_sfx = true;
    save_page(library.path(), &page).unwrap();
    assert_eq!(load_page(library.path()), page);
    let next = new_page(library.path(), &page).unwrap();
    assert!(next.lettering(0).is_empty());
    assert!(next.art_sfx);

    let old = serde_json::json!({"name":"Old", "layout":page.layout, "texts":["Shot"]});
    let old: Page = serde_json::from_value(old).unwrap();
    assert_eq!(old.text(0), "Shot");
    assert!(old.lettering(0).is_empty());
    assert!(!old.art_text && !old.art_sfx);
}

#[test]
fn a_preset_fills_the_page_inside_the_margin_with_gutters_between() {
    let l = tiers("x", &[1, 2, 2]);
    assert_eq!(l.panels.len(), 5);
    assert_eq!(l.panels[0], Rect { x: MARGIN, y: MARGIN, w: WIDTH - 2.0 * MARGIN, h: 493.0 });
    // Second tier: two panels, a gutter apart, the right one ending at the margin.
    let (a, b) = (l.panels[1], l.panels[2]);
    assert_eq!(a.y, l.panels[0].bottom() + GUTTER);
    assert_eq!(b.x, a.right() + GUTTER);
    assert_eq!(b.right(), WIDTH - MARGIN);
    assert!((l.panels[4].bottom() - (HEIGHT - MARGIN)).abs() <= 1.0);
    // Every preset has a name of its own.
    let mut names: Vec<String> = presets().into_iter().map(|p| p.name).collect();
    names.dedup();
    assert_eq!(names.len(), presets().len());
}

#[test]
fn panels_are_numbered_tier_by_tier_then_left_to_right() {
    let mut l = tiers("x", &[2, 1]);
    // Stored out of order, and the right panel of the top tier a little lower.
    l.panels.swap(0, 2);
    l.panels[1].y += 40.0;
    // panels: [bottom wide, top right (lower), top left]
    assert_eq!(l.reading_order(), [2, 1, 0]);
}

#[test]
fn a_split_makes_two_panels_a_gutter_apart_in_the_same_space() {
    let mut l = tiers("x", &[1]);
    let whole = l.panels[0];
    assert!(l.split(0, true));
    let (a, b) = (l.panels[0], l.panels[1]);
    assert_eq!((a.x, b.right()), (whole.x, whole.right()));
    assert_eq!(b.x - a.right(), GUTTER);
    assert_eq!((a.h, b.h), (whole.h, whole.h));
    assert!(l.split(1, false));
    assert_eq!(l.panels[2].bottom(), whole.bottom());
    assert_eq!(l.panels[2].y - l.panels[1].bottom(), GUTTER);
    // Too small to halve: refused, nothing changes.
    l.panels[0].w = MIN * 2.0;
    let before = l.clone();
    assert!(!l.split(0, true));
    assert!(!l.split(9, true));
    assert_eq!(l, before);
}

#[test]
fn a_moved_panel_snaps_to_margins_edges_and_gutters_and_stays_on_the_page() {
    let mut l = tiers("x", &[1]);
    l.panels[0] = Rect { x: 16.0, y: 16.0, w: 400.0, h: 400.0 };
    l.panels.push(Rect { x: 600.0, y: 700.0, w: 300.0, h: 300.0 });
    // Left edge a few px from a gutter right of panel 0; top near its top.
    let r = l.moved(1, 433.0, 21.0, 10.0);
    assert_eq!((r.x, r.y), (428.0, 16.0));
    // Right edge near the page margin: the panel shifts, its size is kept.
    let r = l.moved(1, 705.0, 700.0, 10.0);
    assert_eq!((r.right(), r.w), (WIDTH - MARGIN, 300.0));
    // Far from any line: left where it was put.
    assert_eq!(l.moved(1, 555.0, 777.0, 10.0).x, 555.0);
    // Past the page: held inside it.
    let r = l.moved(1, -500.0, 5000.0, 0.0);
    assert_eq!((r.x, r.bottom()), (0.0, HEIGHT));
}

#[test]
fn a_resize_moves_only_the_dragged_edges_and_stops_at_the_minimum() {
    let mut l = tiers("x", &[1]);
    l.panels[0] = Rect { x: 16.0, y: 16.0, w: 400.0, h: 400.0 };
    l.panels.push(Rect { x: 600.0, y: 16.0, w: 300.0, h: 300.0 });
    let start = l.panels[1];
    // Left edge dragged toward panel 0: stops a gutter from it.
    let r = l.resized(1, start, [true, false, false, false], -168.0, 0.0, 10.0);
    assert_eq!((r.x, r.right(), r.y, r.h), (428.0, 900.0, 16.0, 300.0));
    // Bottom edge to panel 0's bottom line.
    let r = l.resized(1, start, [false, false, false, true], 0.0, 96.0, 10.0);
    assert_eq!(r.bottom(), 416.0);
    // Dragged through itself: MIN is left.
    let r = l.resized(1, start, [false, false, true, true], -900.0, -900.0, 0.0);
    assert_eq!((r.x, r.y, r.w, r.h), (600.0, 16.0, MIN, MIN));
}

#[test]
fn layouts_and_the_page_are_kept_in_the_comics_folder() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    assert_eq!(layouts(data), presets());
    assert_eq!(load_page(data).layout, presets()[0]);
    assert!(!data.join("comics").exists());

    let mut mine = tiers("Tall: left/right?", &[1]);
    mine.split(0, true);
    save_layout(data, &mine).unwrap();
    assert!(data.join("comics/layouts/Tall_ left_right_.json").is_file());
    assert!(is_saved(data, "Tall: left/right?"));
    assert!(!is_saved(data, "Splash"));
    assert_eq!(layouts(data).last(), Some(&mine));
    // A saved layout with a preset's name is listed once, as saved.
    let mut splash = mine.clone();
    splash.name = "Splash".into();
    save_layout(data, &splash).unwrap();
    let all = layouts(data);
    assert_eq!(all.len(), presets().len() + 1);
    assert_eq!(all.iter().filter(|l| l.name == "Splash").count(), 1);
    assert_eq!(all.iter().find(|l| l.name == "Splash").unwrap().panels.len(), 2);
    delete_layout(data, "Splash").unwrap();
    assert_eq!(layouts(data).len(), presets().len() + 1);
    // No name: refused.
    let mut unnamed = mine.clone();
    unnamed.name = "  ".into();
    assert!(save_layout(data, &unnamed).is_err());

    let mut page = load_page(data);
    page.layout = mine;
    save_page(data, &page).unwrap();
    assert_eq!(load_page(data), page);
}

#[test]
fn panels_are_named_by_where_they_are() {
    let l = tiers("x", &[1, 2, 2]);
    assert_eq!(l.places(), ["top wide", "middle-left", "middle-right", "bottom-left", "bottom-right"]);
    assert_eq!(
        l.sentence(),
        "Five panels in three tiers: one wide panel in the top tier, two panels in the middle tier, two panels in the bottom tier."
    );
    assert_eq!(tiers("x", &[1]).places(), ["full page"]);
    assert_eq!(tiers("x", &[1]).sentence(), "One full-page panel.");
    assert_eq!(tiers("x", &[3]).places(), ["left", "centre", "right"]);
    assert_eq!(tiers("x", &[3]).sentence(), "Three panels side by side.");
    assert_eq!(tiers("x", &[2, 1]).places(), ["top-left", "top-right", "bottom wide"]);
    let tall = tiers("x", &[1, 4, 1, 2]);
    assert_eq!(tall.places()[1], "tier 2 1 of 4");
    assert_eq!(tall.places()[7], "tier 4 right");
    assert!(tall.sentence().starts_with("Eight panels in four tiers: one wide panel in tier 1, four panels in tier 2"));
    // A lone narrow panel in a tier is not called wide.
    let mut narrow = tiers("x", &[1, 1]);
    narrow.panels[0].w = 300.0;
    assert_eq!(narrow.places(), ["top", "bottom wide"]);
    assert!(narrow.sentence().contains("one panel in the top tier"));
}

#[test]
fn the_full_prompt_is_the_style_the_layout_and_each_panel_with_text() {
    let mut page = Page::new("Page 1", tiers("x", &[1, 2]));
    page.set_text(0, " Kitchen at night. ".into());
    page.set_text(2, "She looks up.".into());
    page.set_text(9, "nowhere".into());
    assert_eq!(
        page.full_prompt("Bright comic page.\n", &[]),
        "Bright comic page.\n\nThree panels in two tiers: one wide panel in the top tier, two panels in the bottom tier.\n\nPanel 1, top wide: Kitchen at night.\n\nPanel 3, bottom-right: She looks up."
    );
    // No style: the prompt starts with the layout.
    assert!(page.full_prompt("  ", &[]).starts_with("Three panels"));
}

#[test]
fn a_panels_text_follows_it_through_split_remove_and_a_new_layout() {
    let mut page = Page::new("Page 1", tiers("x", &[1, 2]));
    for (i, t) in ["one", "two", "three"].into_iter().enumerate() {
        page.set_text(i, t.into());
    }
    assert!(page.split(0, true));
    assert_eq!(page.texts, ["one", "", "two", "three"]);
    page.remove(1);
    assert_eq!(page.texts, ["one", "two", "three"]);
    let i = page.add();
    assert_eq!((i, page.text(i)), (3, ""));
    page.remove(3);
    // A bigger layout: texts keep their reading-order number.
    page.set_layout(tiers("y", &[2, 2]));
    assert_eq!(page.texts, ["one", "two", "three", ""]);
    // A smaller one: what does not fit is kept on the last panel.
    page.set_layout(tiers("z", &[1, 1]));
    assert_eq!(page.texts, ["one", "two\nthree"]);
}

#[test]
fn pages_are_listed_in_order_renamed_and_the_last_open_one_comes_back() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    assert_eq!(load_comic(data), Comic::default());
    for _ in 0..11 {
        new_page(data, &Page::new("x", presets().remove(0))).unwrap();
    }
    let names: Vec<String> = pages(data).into_iter().map(|p| p.name).collect();
    assert_eq!(&names[..3], ["Page 1", "Page 2", "Page 3"]);
    assert_eq!(names[10], "Page 11");
    // A new page goes at the end, so it takes the number after the others,
    // not a gap a delete left: the names read in order.
    delete_page(data, "Page 4").unwrap();
    assert_eq!(new_page(data, &Page::new("x", presets().remove(0))).unwrap().name, "Page 12");

    let mut page = pages(data).remove(1);
    page.set_text(0, "kept".into());
    assert!(rename_page(data, &mut page, "Page 3").is_err());
    assert!(rename_page(data, &mut page, "  ").is_err());
    assert_eq!(page.name, "Page 2");
    rename_page(data, &mut page, "Page 2: kitchen").unwrap();
    assert!(!data.join("comics/pages/Page 2.json").exists());
    assert!(data.join("comics/pages/Page 2_ kitchen.json").is_file());
    assert_eq!(pages(data).len(), 11);
    // Its number is still taken: the next new page is not "Page 2".
    assert_eq!(new_page(data, &Page::new("x", presets().remove(0))).unwrap().name, "Page 13");
    delete_page(data, "Page 13").unwrap();

    save_comic(data, &Comic { style: "Bright.".into(), page: "Page 2: kitchen".into(), ..Comic::default() }).unwrap();
    assert_eq!(load_comic(data).style, "Bright.");
    assert_eq!(load_page(data), page);
    // The named page is gone: the first one opens.
    delete_page(data, "Page 2: kitchen").unwrap();
    assert_eq!(load_page(data).name, "Page 1");
}

#[test]
fn the_pages_characters_are_described_after_the_style() {
    use pw_core::characters::Character;
    let person = |id: &str, fields: &[(&str, &str)]| {
        let mut c = Character::default();
        c.data.insert("id".into(), id.into());
        for (k, v) in fields {
            c.data.insert((*k).into(), (*v).into());
        }
        c
    };
    let people = [
        person("a", &[("name", "Kenna"), ("gender", "woman"), ("age", "20"), ("hair", "honey-blonde hair"), ("style", "oil painting"), ("personality", "bright"), ("tags", "x, y")]),
        person("b", &[("name", "Kael"), ("clothing", "dark t-shirt")]),
        person("c", &[("name", "Nobody")]),
    ];
    let mut page = Page::new("Page 1", tiers("x", &[1]));
    assert!(page.cast_add("a"));
    assert!(!page.cast_add("a"));
    assert!(!page.cast_add(""));
    page.cast_add("gone");
    page.cast_add("b");
    page.cast_add("c");
    page.cast[0].note = " black skirt, ears forced upright ".into();
    // Style, personality and tags are not part of the look; a deleted
    // character says nothing; one with no details is just named.
    assert_eq!(
        page.cast_lines(&people),
        ["Kenna: woman, 20, honey-blonde hair. black skirt, ears forced upright", "Kael: dark t-shirt", "Nobody"]
    );
    page.relation = "Her head reaches his chest.".into();
    page.set_text(0, "They meet.".into());
    assert_eq!(
        page.full_prompt("Bright.", &people),
        "Bright.\n\nKenna: woman, 20, honey-blonde hair. black skirt, ears forced upright\n\nKael: dark t-shirt\n\nNobody\n\nHer head reaches his chest.\n\nOne full-page panel.\n\nPanel 1, full page: They meet."
    );
    // A new page starts with the same people and notes, and empty panels.
    let dir = tempfile::tempdir().unwrap();
    page.scene = "A night ferry in dense fog.".into();
    page.style_override = "Pale graphite.".into();
    let next = new_page(dir.path(), &page).unwrap();
    assert!(next.scene.is_empty() && next.style_override.is_empty());
    assert_eq!((next.cast, next.relation, next.texts.len()), (page.cast.clone(), page.relation.clone(), 0));
}

#[test]
fn page_art_direction_keeps_the_shared_default_and_only_sends_selected_cast() {
    use pw_core::characters::Character;
    let character = |id: &str, name: &str| {
        let mut character = Character::default();
        character.data.insert("id".into(), id.into());
        character.data.insert("name".into(), name.into());
        character
    };
    let people = [character("pilot", "Vexa"), character("captain", "Mara")];
    let mut page = Page::new("Arrival", tiers("Splash", &[1]));
    page.scene = "  Empty docking ring in amber fog.  ".into();
    page.cast_add("pilot");
    page.set_text(0, "Distant shuttle at the outer dock.".into());
    page.edit_lettering(0, |rows| rows.push(Lettering { text: "At last.".into(), ..Default::default() }));
    let shared = "Dark ink with watercolor wash.";

    for output in [Output::Art, Output::Full, Output::Moss] {
        let prompt = page.prompt(output, shared, &people).unwrap();
        assert!(prompt.contains(shared) && prompt.contains("Scene direction: Empty docking ring in amber fog."));
        assert!(prompt.contains("Vexa") && !prompt.contains("Mara"));
    }
    page.style_override = "Muted copper and black ink.".into();
    page.cast.clear();
    for output in [Output::Art, Output::Full, Output::Moss] {
        let prompt = page.prompt(output, shared, &people).unwrap();
        assert!(prompt.contains("Muted copper and black ink."));
        assert!(!prompt.contains(shared) && !prompt.contains("Vexa") && !prompt.contains("Mara"));
    }
    let edit = page.prompt(Output::LetteringEdit, shared, &people).unwrap();
    assert!(edit.contains("At last.") && !edit.contains("Empty docking ring") && !edit.contains("Muted copper"));
    page.style_override = "  ".into();
    assert!(page.prompt(Output::Moss, shared, &people).unwrap().contains(shared));

    let dir = tempfile::tempdir().unwrap();
    save_page(dir.path(), &page).unwrap();
    assert_eq!(load_page(dir.path()), page);
}

#[test]
fn a_page_takes_another_format_and_its_panels_stretch_with_it() {
    use pw_core::comic::{format_named, presets_for, FORMATS, MIN};
    for (name, width, height) in FORMATS {
        assert!(width % 16.0 == 0.0 && height % 16.0 == 0.0, "{name}");
        assert_eq!(format_named(name), Some((width, height)));
        // Every starting layout fits its page, and its names are its own.
        let stock = presets_for(width, height);
        for layout in &stock {
            assert_eq!((layout.width, layout.height), (width, height));
            assert!(layout.panels.iter().all(|p| p.w >= MIN && p.h >= MIN && p.x + p.w <= width && p.y + p.h <= height), "{name}: {}", layout.name);
        }
        let mut names: Vec<&str> = stock.iter().map(|l| l.name.as_str()).collect();
        names.dedup();
        assert_eq!(names.len(), stock.len());
    }
    assert_eq!(format_named("webtoon"), Some((768.0, 2304.0)));
    assert_eq!(format_named("Comic strip"), Some((1536.0, 512.0)));
    assert_eq!(format_named("manga"), Some((1024.0, 1536.0)));
    assert_eq!(format_named("poster"), None);
    // A strip starts with panels in a row, a tall scroll with a stack.
    assert_eq!(presets_for(1536.0, 512.0)[0].rows(), [[0, 1, 2, 3]]);
    assert_eq!(presets_for(768.0, 2304.0)[0].rows().len(), 4);

    // Page to landscape: the same panels stretched, margins kept.
    let page = tiers("x", &[1, 2, 2]);
    let wide = page.on_page(1536.0, 1024.0);
    assert_eq!((wide.width, wide.height, wide.panels.len()), (1536.0, 1024.0, 5));
    assert_eq!(wide.reading_order(), page.reading_order());
    assert_eq!((wide.panels[0].x, wide.panels[0].y, wide.panels[0].w), (16.0, 16.0, 1504.0));
    // Page to strip: the strip's own layout with as many panels.
    let strip = page.on_page(1536.0, 512.0);
    assert_eq!((strip.name.as_str(), strip.rows().len(), strip.panels.len()), ("5 panels, in a row", 1, 5));
    // No starting layout has eight panels: they are set side by side.
    let squeezed = tiers("x", &[2, 2, 2, 2]).on_page(1536.0, 512.0);
    assert_eq!((squeezed.rows().len(), squeezed.panels.len()), (1, 8));
    assert_eq!(tiers("x", &[2, 2, 2, 2]).on_page(768.0, 2304.0).rows().len(), 8);
    // Moss takes the strip's own size.
    let mut on_strip = Page::new("Strip", presets_for(1536.0, 512.0).remove(0));
    for panel in 0..4 {
        on_strip.set_text(panel, "A cat".into());
    }
    assert!(on_strip.moss_prompt("ink", &[]).is_ok());
}

#[test]
fn a_page_read_right_to_left_numbers_each_tier_from_the_right() {
    let mut page = Page::new("Manga", tiers("x", &[1, 2, 3]));
    let ltr = page.layout.reading_order();
    for (n, &panel) in ltr.iter().enumerate() {
        page.set_text(panel, format!("shot {}", n + 1));
    }
    let places = page.layout.places();
    page.layout.rtl = true;
    let rtl = page.layout.reading_order();
    // Tiers still run top to bottom; inside a tier the right panel is first.
    assert_eq!(rtl, [ltr[0], ltr[2], ltr[1], ltr[5], ltr[4], ltr[3]]);
    // Where a panel is does not change, and neither does its text.
    assert_eq!(page.layout.places(), places);
    assert_eq!(page.text(ltr[2]), "shot 3");
    let prompt = page.prompt(Output::Art, "ink", &[]).unwrap();
    assert!(prompt.contains("Panel 2, middle-right: shot 3"), "{prompt}");
    assert!(prompt.contains("reads right to left"));
    // Another layout or another format keeps the direction, and the texts
    // follow their numbers.
    page.set_layout(tiers("y", &[2, 2, 2]));
    assert!(page.layout.rtl);
    assert_eq!(page.text(page.layout.reading_order()[1]), "shot 3");
    assert!(page.layout.on_page(1536.0, 512.0).rtl && page.layout.on_page(1536.0, 1024.0).rtl);
    // A left-to-right page is stored as before.
    assert!(!serde_json::to_string(&tiers("x", &[2])).unwrap().contains("rtl"));
}

#[test]
fn every_page_takes_one_size_and_reading_direction() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    let mut first = Page::new("Page 1", tiers("test", &[2]));
    first.texts = vec!["the cat".into(), "the dog".into()];
    save_page(data, &first).unwrap();
    save_page(data, &Page::new("Page 2", tiers("test", &[1]))).unwrap();
    let (width, height) = (1024.0, 1024.0);
    let change = |p: &mut Page| {
        if (p.layout.width, p.layout.height) != (width, height) {
            p.layout = p.layout.on_page(width, height);
        }
        p.layout.rtl = true;
    };
    assert_eq!(pw_core::comic::change_every_page(data, change).unwrap(), 2);
    let pages = pages(data);
    assert!(pages.iter().all(|p| (p.layout.width, p.layout.height, p.layout.rtl) == (width, height, true)));
    let one = pages.iter().find(|p| p.name == "Page 1").unwrap();
    assert_eq!(one.texts, vec!["the cat".to_string(), "the dog".to_string()], "the panels keep their words");
    assert!(one.layout.panels.iter().all(|r| r.x + r.w <= width && r.y + r.h <= height), "panels fit the new page");
    // Already that way: nothing is written again.
    assert_eq!(pw_core::comic::change_every_page(data, change).unwrap(), 0);
}

#[test]
fn panels_drawn_on_their_own_are_sized_placed_and_joined_into_a_page() {
    // He asked for "panel by panel ... know the dimension of the panel it is
    // generating or allow user to set size ... and crop or zoom to fit it".
    use pw_core::comic::{compose_panels, panel_try_file, save_panel_try, PanelFit};
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    let mut page = Page::new("Panels", tiers("test", &[1, 1]));
    page.texts = vec!["A cat at a microwave".into(), "The cat eats".into()];
    save_page(data, &page).unwrap();
    let wide = page.layout.panels[0];
    // Drawn at the frame's shape, about a megapixel, in sixteens.
    let (w, h) = page.panel_draw_size(0).unwrap();
    assert!(w % 16 == 0 && h % 16 == 0 && w > h);
    assert!(((w as f64 / h as f64) - wide.w / wide.h).abs() < 0.05);
    assert!((w * h) as f64 > 900_000.0 && ((w * h) as f64) < 1_200_000.0);
    // A set size is the long side; the other follows the frame, also after
    // the frame is resized ("the generation size doesnt scale to match").
    page.panel_size = Some((1536, 1536));
    let (w, h) = page.panel_draw_size(1).unwrap();
    assert_eq!(w, 1536);
    assert!(((w as f64 / h as f64) - page.layout.panels[1].w / page.layout.panels[1].h).abs() < 0.05);
    page.layout.panels[1].h = page.layout.panels[1].w;
    assert_eq!(page.panel_draw_size(1), Some((1536, 1536)));
    page.layout.panels[1].w /= 2.0;
    assert_eq!(page.panel_draw_size(1), Some((768, 1536)));
    // One panel's prompt has its shot, not the other's, and says it is one panel.
    let prompt = page.panel_prompt(0, "ink comic", &[]);
    assert!(prompt.contains("A cat at a microwave") && !prompt.contains("The cat eats") && prompt.contains("ink comic"));
    assert!(prompt.contains("single comic panel"));
    // A red square in the first frame, filled: it covers the frame.
    let mut red = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(64, 64, image::Rgba([255, 0, 0, 255])))
        .write_to(&mut red, image::ImageFormat::Png).unwrap();
    assert!(compose_panels(data, &page, None).is_err(), "no panel art yet");
    let (id, iw, ih) = save_panel_try(data, page.id(), red.get_ref()).unwrap();
    assert!(panel_try_file(data, page.id(), &id).is_some());
    let art = page.panel_art_mut(0);
    art.tries.push(id.clone());
    art.chosen = Some((id, iw, ih));
    let (x, y, pw, ph) = art.place(wide.w, wide.h).unwrap();
    assert!(x <= 0.0 && y <= 0.0 && pw >= wide.w && ph >= wide.h);
    art.fit = PanelFit::Whole;
    let (_, _, pw, ph) = art.place(wide.w, wide.h).unwrap();
    assert!(pw <= wide.w + 0.01 && ph <= wide.h + 0.01);
    art.fit = PanelFit::Fill;
    let joined = image::load_from_memory(&compose_panels(data, &page, None).unwrap()).unwrap().to_rgba8();
    assert_eq!((joined.width(), joined.height()), (page.layout.width as u32, page.layout.height as u32));
    let middle = |r: Rect| joined.get_pixel((r.x + r.w / 2.0) as u32, (r.y + r.h / 2.0) as u32).0;
    assert_eq!(middle(wide), [255, 0, 0, 255]);
    assert_eq!(middle(page.layout.panels[1]), [255, 255, 255, 255]);
    // Taking a panel off moves the others' art with them.
    page.panel_art_mut(1).dx = 0.5;
    page.remove(0);
    assert_eq!(page.panel_art.len(), 1);
    assert_eq!(page.panel_art[0].panel, 0);
    assert_eq!(page.panel_art[0].dx, 0.5);
}

#[test]
fn panels_are_found_in_a_page_picture_by_their_gutters_and_the_frames_moved_onto_them() {
    // A white page with three panels the model drew where it liked: one wide
    // on top, two below with an offset gutter.
    let dir = std::env::temp_dir().join(format!("pw-find-panels-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("page.png");
    let drawn = [(30u32, 40u32, 960u32, 700u32), (30, 790, 470, 700), (530, 790, 460, 700)];
    let picture = image::RgbImage::from_fn(1024, 1536, |x, y| {
        let inside = drawn.iter().any(|&(px, py, pw, ph)| x >= px && x < px + pw && y >= py && y < py + ph);
        if inside { image::Rgb([40, 90, (x % 200) as u8]) } else { image::Rgb([245, 245, 245]) }
    });
    picture.save(&file).unwrap();
    let (w, h, found) = pw_core::comic::find_panels(&file).unwrap();
    assert_eq!((w, h, found.len()), (1024, 1536, 3));
    let page = Page::new("Fit", tiers("Fit", &[1, 2]));
    let fitted = page.layout.fitted_to(&found, f64::from(w), f64::from(h)).unwrap();
    // The bottom-left frame went to the bottom-left panel, at its place.
    let bottom_left = page.layout.panels.iter().position(|p| p.y > 500.0 && p.x < 100.0).unwrap();
    assert_eq!(fitted[bottom_left], Rect { x: 30.0, y: 790.0, w: 470.0, h: 700.0 });
    // Not as many panels found as frames: nothing to fit.
    assert!(page.layout.fitted_to(&found[..2], 1024.0, 1536.0).is_none());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_new_page_size_moves_the_frames_reset_goes_back_to() {
    let dir = tempfile::tempdir().unwrap();
    let mut page = Page::new("Page 1", tiers("Script layout", &[2, 1]));
    page.put_on_page(1024.0, 1024.0);
    // Nothing moved since: Reset has nothing to do, and no frame runs off the square page.
    assert_eq!(page.original_panels(dir.path()), None);
    page.layout.panels[0].h -= 40.0;
    let back = page.original_panels(dir.path()).unwrap();
    assert!(back.iter().all(|r| r.y + r.h <= 1024.0), "{back:?}");
}

#[test]
fn a_mask_gives_one_box_per_head_and_drops_specks() {
    let mut mask = image::GrayImage::new(400, 600);
    for (x0, y0, w, h) in [(40, 60, 80, 100), (250, 300, 120, 90), (390, 590, 3, 3)] {
        for y in y0..y0 + h { for x in x0..x0 + w { mask.put_pixel(x, y, image::Luma([255])); } }
    }
    let mut png = Vec::new();
    mask.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    let boxes = pw_core::comic::mask_boxes(&png);
    assert_eq!(boxes.len(), 2, "{boxes:?}");
    let near = |a: f64, b: f64| (a - b).abs() < 0.02;
    assert!(boxes.iter().any(|b| near(b.x, 0.1) && near(b.y, 0.1) && near(b.w, 0.2) && near(b.h, 1.0 / 6.0)), "{boxes:?}");
    assert!(boxes.iter().any(|b| near(b.x, 0.625) && near(b.y, 0.5) && near(b.w, 0.3) && near(b.h, 0.15)), "{boxes:?}");
    assert!(pw_core::comic::mask_boxes(b"not a picture").is_empty());
}

#[test]
fn each_head_goes_to_the_character_whose_mask_covers_it() {
    let png = |x0: u32, w: u32| {
        let mut mask = image::GrayImage::new(160, 240);
        for y in 0..240 { for x in x0..x0 + w { mask.put_pixel(x, y, image::Luma([255])); } }
        let mut out = Vec::new();
        mask.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
        out
    };
    let rect = |x: f64| pw_core::comic::Rect { x, y: 0.1, w: 0.2, h: 0.1 };
    let page = pw_core::comic::Rect { x: 0.0, y: 0.0, w: 1.0, h: 1.0 };
    let masks = [("Rosa".to_string(), page, png(0, 80)), ("Dex".to_string(), page, png(80, 80))];
    let faces = pw_core::comic::whose_heads(vec![rect(0.1), rect(0.7), rect(0.75)], &masks);
    assert_eq!(faces[0].who, "Rosa");
    // Dex has one head in this part: the one his mask covers better.
    assert_eq!([faces[1].who.as_str(), faces[2].who.as_str()].iter().filter(|w| **w == "Dex").count(), 1);
    assert!(pw_core::comic::whose_heads(vec![rect(0.1)], &[])[0].who.is_empty());
    // A mask of the left half of the picture does not name a head on the right.
    let left = pw_core::comic::Rect { x: 0.0, y: 0.0, w: 0.5, h: 1.0 };
    let faces = pw_core::comic::whose_heads(vec![rect(0.7)], &[("Rosa".to_string(), left, png(0, 160))]);
    assert!(faces[0].who.is_empty());
}

#[test]
fn a_style_test_s_subject_is_not_part_of_its_look() {
    use pw_core::comic::test_look;
    let sent = "a scarred captain in a dim airlock. Gritty ink, cold blue light";
    assert_eq!(test_look(sent, "a scarred captain in a dim airlock"), "Gritty ink, cold blue light");
    assert_eq!(test_look(sent, " a scarred captain in a dim airlock "), "Gritty ink, cold blue light");
    // No subject, or a changed one: nothing is cut.
    assert_eq!(test_look("Gritty ink", ""), "Gritty ink");
    assert_eq!(test_look(sent, "a cat"), sent);
}

#[test]
fn panels_are_found_in_a_small_picture_with_thin_gutters() {
    // A 500-wide import: gutters 2 px wide, a cream page.
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("small.png");
    let drawn = [(6u32, 6u32, 488u32, 242u32), (6, 250, 243, 244), (251, 250, 243, 244)];
    let picture = image::RgbImage::from_fn(500, 500, |x, y| {
        let inside = drawn.iter().any(|&(px, py, pw, ph)| x >= px && x < px + pw && y >= py && y < py + ph);
        if inside { image::Rgb([40, 90, (x % 200) as u8]) } else { image::Rgb([235, 225, 200]) }
    });
    picture.save(&file).unwrap();
    let (_, _, found) = pw_core::comic::find_panels(&file).unwrap();
    assert_eq!(found.len(), 3);
    // An imported page has one frame: the panels found become its frames.
    let mut page = Page::new("Imported", tiers("Imported", &[1]));
    page.put_on_page(500.0, 500.0);
    let fitted = page.layout.fitted_to(&found, 500.0, 500.0).unwrap();
    assert_eq!(fitted.len(), 3);
    assert_eq!(fitted[1], Rect { x: 6.0, y: 250.0, w: 243.0, h: 244.0 });
}

#[test]
fn a_panel_prompt_names_only_the_cast_its_shot_names() {
    use pw_core::{characters, comic};
    let people = ["Rosa Quintero", "Dex Okafor", "Mira Hale"].map(|name| {
        let mut character = characters::new_character();
        character.data.insert("name".into(), serde_json::json!(name));
        character
    });
    let mut page = Page::new("Test", tiers("test", &[1, 1]));
    page.cast = people.iter().map(|person| comic::Cast { id: person.id().into(), note: String::new() }).collect();
    page.relation = "Rosa is a head taller than Mira.".into();
    page.texts = vec!["Close-up on a frozen face; Dex's hand reaches for the visor.".into(), "The crew walks on.".into()];
    let close = page.panel_prompt(0, "ink comic", &people);
    assert!(close.contains("Dex Okafor") && !close.contains("Rosa Quintero") && !close.contains("Mira Hale"));
    assert!(!close.contains("head taller"), "one person alone gets no comparison");
    // A shot that names nobody keeps the whole cast.
    let all = page.panel_prompt(1, "ink comic", &people);
    assert!(all.contains("Rosa Quintero") && all.contains("Dex Okafor") && all.contains("Mira Hale") && all.contains("head taller"));
}

#[test]
fn a_page_with_at_names_draws_only_the_people_named_with_at() {
    use pw_core::{characters, comic};
    let people = ["Rosa Quintero", "Dex Okafor", "Mira Hale"].map(|name| {
        let mut character = characters::new_character();
        character.data.insert("name".into(), serde_json::json!(name));
        character.data.insert("hair".into(), serde_json::json!(format!("{name}'s hair")));
        character
    });
    let mut page = Page::new("Test", tiers("test", &[1, 1]));
    page.cast = people.iter().map(|person| comic::Cast { id: person.id().into(), note: String::new() }).collect();
    page.texts = vec!["Close-up on a dead miner's frozen face; Dex's metal hand reaches in.".into(), "@rosa and @mira walk on.".into()];
    assert!(page.uses_mentions());
    // Dex is only named, not @-named: his look is not sent.
    let close = page.panel_prompt(0, "ink comic", &people);
    assert!(!close.contains("Dex Okafor's hair") && !close.contains("Rosa Quintero"));
    let walk = page.panel_prompt(1, "ink comic", &people);
    assert!(walk.contains("Rosa Quintero: ") && walk.contains("Mira Hale: ") && !walk.contains("Dex Okafor"));
    // The model reads names, never @ names.
    assert!(walk.contains("Rosa Quintero and Mira Hale walk on.") && !walk.contains('@'));
    let full = page.prompt(Output::Art, "ink comic", &people).unwrap();
    assert!(full.contains("Rosa Quintero and Mira Hale walk on.") && !full.contains("@rosa"));
    // Lettering still finds who speaks in an @-named shot.
    assert!(pw_core::assistant::named_in(page.text(1), "Mira Hale"));
}
