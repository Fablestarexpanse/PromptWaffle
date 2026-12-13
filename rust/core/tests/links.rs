//! Snapping cards together: a link (`linkedTo`) that makes the cards one
//! phrase of the prompt, and goes when the cards part or one is removed.

use pw_core::board::{cards, chain_after, drag_group, compiled_text, joints, snap_target, Boards, Card};
use serde_json::{json, Value};

fn card(v: Value) -> Card {
    Card::from_value(&v)
}

#[test]
fn snaps_to_the_nearest_right_end_with_enough_overlap() {
    let a = card(json!({"id": "a", "x": 100, "y": 100, "width": 200, "height": 140}));
    let b = card(json!({"id": "b", "x": 100, "y": 400, "width": 300, "height": 140}));
    // 20px right of a's end, 30px lower: snaps flush, tops aligned.
    let m = card(json!({"id": "m", "x": 320, "y": 130, "width": 220, "height": 140}));
    let all = [a.clone(), b.clone(), m.clone()];
    assert_eq!(snap_target(&all, &m), Some(("a".into(), 300.0, 100.0)));

    // Too far right, or too little overlap: no snap.
    let far = card(json!({"id": "m", "x": 330, "y": 100, "width": 220, "height": 140}));
    assert_eq!(snap_target(&[a.clone(), far.clone()], &far), None);
    let low = card(json!({"id": "m", "x": 300, "y": 180, "width": 220, "height": 140}));
    assert_eq!(snap_target(&[a.clone(), low.clone()], &low), None);

    // a already has c snapped to it: m cannot take its place.
    let c = card(json!({"id": "c", "x": 300, "y": 100, "width": 220, "height": 140, "linkedTo": "a"}));
    assert_eq!(snap_target(&[a.clone(), c.clone(), m.clone()], &m), None);
    // But c itself, dragged a little, still finds a.
    let c2 = card(json!({"id": "c", "x": 310, "y": 105, "width": 220, "height": 140, "linkedTo": "a"}));
    assert_eq!(snap_target(&[a, c2.clone()], &c2), Some(("a".into(), 300.0, 100.0)));
}

#[test]
fn joints_hold_only_while_flush() {
    let a = card(json!({"id": "a", "x": 100, "y": 100, "width": 200, "height": 140}));
    let b = card(json!({"id": "b", "x": 300, "y": 100, "width": 200, "height": 140, "linkedTo": "a"}));
    assert_eq!(joints(&[a.clone(), b]), [("a".to_string(), "b".to_string())]);
    let apart = card(json!({"id": "b", "x": 330, "y": 100, "width": 200, "height": 140, "linkedTo": "a"}));
    assert!(joints(&[a, apart]).is_empty());
}

fn board_with(cards: Value) -> Boards {
    let dir = tempfile::tempdir().unwrap();
    let mut boards = Boards::load(dir.path(), &[]);
    boards.boards.clear();
    boards
        .boards
        .push(json!({"id": "b1", "cards": cards}).as_object().unwrap().clone());
    boards
}

#[test]
fn removing_a_card_clears_links_to_it() {
    let mut boards = board_with(json!([
        {"id": "a", "x": 100, "y": 100, "width": 200, "height": 140},
        {"id": "b", "x": 300, "y": 100, "width": 200, "height": 140, "linkedTo": "a"},
        {"id": "c", "x": 500, "y": 100, "width": 200, "height": 140, "linkedTo": "b"}
    ]));
    assert!(boards.take_card("b1", "a").is_some());
    let left = cards(&boards.boards[0]);
    assert_eq!(left[0].linked_to, None, "b's link to the removed a goes");
    assert_eq!(left[1].linked_to.as_deref(), Some("b"), "c stays on b");
    assert!(boards.boards[0]["cards"][0].get("linkedTo").is_none());

    boards.take_card("b1", "b").unwrap();
    assert_eq!(cards(&boards.boards[0])[0].linked_to, None);
}

#[test]
fn pulled_apart_links_are_pruned() {
    let mut boards = board_with(json!([
        {"id": "a", "x": 100, "y": 100, "width": 200, "height": 140},
        {"id": "b", "x": 360, "y": 100, "width": 200, "height": 140, "linkedTo": "a"}
    ]));
    assert!(boards.prune_links());
    assert!(!boards.prune_links());
    assert!(boards.boards[0]["cards"][1].get("linkedTo").is_none());
}

#[test]
fn chain_after_follows_links_to_the_right() {
    let all: Vec<Card> = [
        json!({"id": "a", "x": 10, "y": 10, "width": 100, "height": 100}),
        json!({"id": "b", "x": 110, "y": 10, "width": 100, "height": 100, "linkedTo": "a"}),
        json!({"id": "c", "x": 210, "y": 10, "width": 100, "height": 100, "linkedTo": "b"}),
        json!({"id": "d", "x": 500, "y": 10, "width": 100, "height": 100}),
    ]
    .into_iter()
    .map(card)
    .collect();
    assert_eq!(chain_after(&all, "a"), ["b", "c"]);
    assert_eq!(chain_after(&all, "b"), ["c"]);
    assert!(chain_after(&all, "c").is_empty());
    assert!(chain_after(&all, "d").is_empty());
}

fn board_in(dir: &std::path::Path, cards: Value) -> Boards {
    for t in ["red", "dress", "blue", "sky", "night"] {
        std::fs::create_dir_all(dir.join("snippets")).unwrap();
        std::fs::write(
            dir.join(format!("snippets/{t}.json")),
            json!({"id": t, "text": t, "tags": []}).to_string(),
        )
        .unwrap();
    }
    std::fs::create_dir_all(dir.join("boards")).unwrap();
    std::fs::write(
        dir.join("boards/app-state.json"),
        json!({"boards": [{"id": "b", "name": "B", "tags": [], "cards": cards}]}).to_string(),
    )
    .unwrap();
    let mut errors = Vec::new();
    let tree = pw_core::tree::build_tree(&dir.join("snippets"), &mut errors);
    Boards::load(dir, &tree)
}

#[test]
fn a_snapped_chain_is_one_phrase_placed_by_its_first_card() {
    let dir = tempfile::tempdir().unwrap();
    // "red dress" is a chain whose right card sits lower on the board than
    // "blue" would put it; the chain is read where its first card is.
    let b = board_in(
        dir.path(),
        json!([
            {"id": "c1", "snippetPath": "red.json", "x": 10, "y": 100, "width": 100, "height": 100},
            {"id": "c2", "snippetPath": "dress.json", "x": 110, "y": 100, "width": 100, "height": 100, "linkedTo": "c1"},
            {"id": "c3", "snippetPath": "blue.json", "x": 50, "y": 10, "width": 100, "height": 100},
            {"id": "c4", "snippetPath": "sky.json", "x": 150, "y": 10, "width": 100, "height": 100, "linkedTo": "c3"},
            {"id": "c5", "snippetPath": "night.json", "x": 400, "y": 300, "width": 100, "height": 100}
        ]),
    );
    let board = b.get("b").unwrap();
    let parts = b.compiled(board);
    assert_eq!(compiled_text(&parts), "blue sky,red dress,night");
    let joined: Vec<bool> = parts.iter().map(|p| p.2).collect();
    assert_eq!(joined, [false, true, false, true, false]);
    assert_eq!(b.compile_order(board), ["c3", "c4", "c1", "c2", "c5"]);
}

#[test]
fn rows_do_not_depend_on_which_cards_are_compared() {
    let dir = tempfile::tempdir().unwrap();
    // Tops 10, 35 and 60: pairwise "within 30px" would put 10 and 60 in
    // different rows but both in a row with 35. Rows start at their
    // highest card: 10 and 35 are a row, 60 starts the next.
    let b = board_in(
        dir.path(),
        json!([
            {"id": "low", "snippetPath": "red.json", "x": 10, "y": 60, "width": 50, "height": 50},
            {"id": "mid", "snippetPath": "dress.json", "x": 200, "y": 35, "width": 50, "height": 50},
            {"id": "top", "snippetPath": "blue.json", "x": 400, "y": 10, "width": 50, "height": 50}
        ]),
    );
    assert_eq!(b.compile_order(b.get("b").unwrap()), ["mid", "top", "low"]);
}

#[test]
fn a_locked_joint_makes_the_cards_move_together() {
    let all = |b_locked: bool, a_pinned: bool| -> Vec<Card> {
        [
            json!({"id": "a", "x": 10, "y": 10, "width": 100, "height": 100, "locked": a_pinned}),
            json!({"id": "b", "x": 110, "y": 10, "width": 100, "height": 100, "linkedTo": "a", "linkLocked": b_locked}),
            json!({"id": "c", "x": 210, "y": 10, "width": 100, "height": 100, "linkedTo": "b"}),
        ]
        .into_iter()
        .map(card)
        .collect()
    };
    // Unlocked: b leaves a behind and carries c, as before.
    assert_eq!(drag_group(&all(false, false), "b"), ["c"]);
    // Locked: dragging b takes a and c; dragging a takes b and c.
    assert_eq!(drag_group(&all(true, false), "b"), ["a", "c"]);
    assert_eq!(drag_group(&all(true, false), "a"), ["b", "c"]);
    // c's own joint is not locked: it comes away alone.
    assert!(drag_group(&all(true, false), "c").is_empty());
    // A position-locked card is never dragged along.
    assert_eq!(drag_group(&all(true, true), "b"), ["c"]);
}
