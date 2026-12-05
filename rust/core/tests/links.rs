//! Snapping cards together: a visual link (`linkedTo`) that never touches
//! the compiled prompt, and goes when the cards part or one is removed.

use pw_core::board::{cards, joints, snap_target, Boards, Card};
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
    assert!(boards.remove_card("b1", "a"));
    let left = cards(&boards.boards[0]);
    assert_eq!(left[0].linked_to, None, "b's link to the removed a goes");
    assert_eq!(left[1].linked_to.as_deref(), Some("b"), "c stays on b");
    assert!(boards.boards[0]["cards"][0].get("linkedTo").is_none());

    boards.take_card("b1", "b").unwrap();
    assert_eq!(cards(&boards.boards[0])[0].linked_to, None);
}

#[test]
fn pulled_apart_links_are_pruned_and_the_prompt_ignores_links() {
    let mut boards = board_with(json!([
        {"id": "a", "x": 100, "y": 100, "width": 200, "height": 140},
        {"id": "b", "x": 360, "y": 100, "width": 200, "height": 140, "linkedTo": "a"}
    ]));
    let before = boards.compile_order(&boards.boards[0].clone());
    assert!(boards.prune_links());
    assert!(!boards.prune_links());
    assert!(boards.boards[0]["cards"][1].get("linkedTo").is_none());
    assert_eq!(boards.compile_order(&boards.boards[0].clone()), before);
}
