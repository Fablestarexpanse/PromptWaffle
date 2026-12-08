//! Comic page layouts: presets, splitting, snapping, reading order, files.

use pw_core::comic::{
    delete_layout, is_saved, layouts, load_page, presets, save_layout, save_page, tiers, Rect,
    GUTTER, HEIGHT, MARGIN, MIN, WIDTH,
};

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
