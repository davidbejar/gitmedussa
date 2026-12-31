//! A stash row of the graph is marked by a tiny snake that leans out of its lane (a quarter-arc
//! body ending in the lesser snake head), painted with paths, where it used to be a dashed
//! square. The commit rows and the uncommitted row are unchanged, and the stash row
//! reacts to the pointer as before. The paths are not observable on the test platform; the boxes
//! are.

mod diff_wiring_common;
#[path = "common/visual.rs"]
mod visual;

use diff_wiring_common::*;
use gitmedussa_core::LoadEvent;
use gpui::{Modifiers, MouseButton, TestAppContext};

fn with_stash() -> Vec<LoadEvent<gitmedussa_core::CommitBatch>> {
    let mut events = history_from(&[&[1], &[2], &[3], &[]], true);
    events.push(LoadEvent::StashesKnown(vec![stash(
        1,
        2,
        0,
        "WIP on main: half done",
    )]));
    events
}

#[gpui::test]
fn a_stash_row_has_the_snake_head_and_the_other_rows_do_not(cx: &mut TestAppContext) {
    let (_rig, cx) = open_with(cx, with_stash());
    assert!(drawn(cx, "graph-row-1-stash"), "the marker keeps its box");
    assert!(drawn(cx, "graph-row-1-stash-head"));
    for row in ["graph-row-0", "graph-row-2"] {
        let marker = leak(format!("{row}-stash-head"));
        assert!(!drawn(cx, marker), "{marker}");
        assert!(!drawn(cx, leak(format!("{row}-stash"))));
        assert!(drawn(cx, leak(format!("{row}-avatar"))));
    }
}

#[gpui::test]
fn the_head_is_in_the_row_with_its_tongue_uncut_and_centred_on_the_lane(cx: &mut TestAppContext) {
    let (_rig, cx) = open_with(cx, with_stash());
    let row = cx.debug_bounds("graph-row-1").expect("row");
    let head = cx.debug_bounds("graph-row-1-stash-head").expect("head");
    assert!(head.top() >= row.top() && head.bottom() <= row.bottom());
    // The box holds the head and the body that leaves the lane line below it.
    let height = f32::from(head.size.height);
    assert!((16. ..=22.).contains(&height), "{height}");
    let mid = f32::from((head.top() + head.bottom()) / 2. - (row.top() + row.bottom()) / 2.);
    assert!(mid.abs() < 3.5, "about the middle of the row: {mid}");
}

/// Commit 0 merges 1 and 2, so commit 2 is on lane 1; the stash is commit 2.
fn with_stash_on_lane_one() -> Vec<LoadEvent<gitmedussa_core::CommitBatch>> {
    let mut events = history_from(&[&[1, 2], &[3], &[3], &[]], true);
    events.push(LoadEvent::StashesKnown(vec![stash(
        2,
        3,
        0,
        "WIP on main: half done",
    )]));
    events
}

/// Where the snake's box is, in points from the lane line's middle: how far it reaches to the
/// left and to the right of it.
fn reach(
    cx: &mut TestAppContext,
    events: Vec<LoadEvent<gitmedussa_core::CommitBatch>>,
    row: u32,
    lane: u16,
) -> (f32, f32) {
    let (_rig, cx) = open_with(cx, events);
    let cell = cx
        .debug_bounds(leak(format!("graph-row-{row}-graph")))
        .expect("graph cell");
    let snake = cx
        .debug_bounds(leak(format!("graph-row-{row}-stash")))
        .expect("snake box");
    let lane_x = f32::from(cell.left()) + 6. + 30. * f32::from(lane) + 15.;
    (
        lane_x - f32::from(snake.left()),
        f32::from(snake.right()) - lane_x,
    )
}

/// The box is one-sided: it starts at the lane line's near edge and reaches 15 to 19 points to
/// the side the head leans to.
fn leans(reach: (f32, f32), to_the_right: bool) {
    let (left, right) = reach;
    let (near, far) = if to_the_right {
        (left, right)
    } else {
        (right, left)
    };
    assert!((0.5..=2.5).contains(&near), "near side {near} ({reach:?})");
    assert!((15. ..=19.).contains(&far), "far side {far} ({reach:?})");
}

#[gpui::test]
fn a_stash_with_a_busy_lane_beside_it_leans_away_from_it_to_the_right(cx: &mut TestAppContext) {
    // Lane 0 is in use beside the stash on lane 1.
    leans(reach(cx, with_stash_on_lane_one(), 2, 1), true);
}

#[gpui::test]
fn a_lone_stash_with_n_even_leans_left(cx: &mut TestAppContext) {
    leans(reach(cx, with_stash(), 1, 0), false);
}

#[gpui::test]
fn a_lone_stash_with_n_odd_leans_right(cx: &mut TestAppContext) {
    let mut odd = history_from(&[&[1], &[2], &[3], &[]], true);
    odd.push(LoadEvent::StashesKnown(vec![stash(
        1,
        2,
        1,
        "WIP on main: x",
    )]));
    leans(reach(cx, odd, 1, 0), true);
}

#[gpui::test]
fn the_snake_leaning_left_from_the_first_lane_is_whole_inside_the_cell(cx: &mut TestAppContext) {
    let (_rig, cx) = open_with(cx, with_stash());
    let cell = cx.debug_bounds("graph-row-1-graph").expect("cell");
    let snake = cx.debug_bounds("graph-row-1-stash").expect("box");
    assert!(snake.left() >= cell.left(), "{snake:?} in {cell:?}");
}

#[gpui::test]
fn the_uncommitted_row_keeps_its_own_head(cx: &mut TestAppContext) {
    let (_rig, cx) = open_with(cx, with_stash());
    assert!(drawn(cx, "wip-snake"));
    assert!(!drawn(cx, "wip-stash-head"));
}

#[gpui::test]
fn clicking_the_head_selects_the_stash_row_and_a_right_click_changes_nothing(
    cx: &mut TestAppContext,
) {
    // The graph rows have no right-click handler of their own: the head must not add one.
    let (rig, cx) = open_with(cx, with_stash());
    assert!(rig.graph.read_with(cx, |g, _| g.selection().is_none()));
    let at = cx.debug_bounds("graph-row-1-stash-head").unwrap().center();
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    cx.run_until_parked();
    assert!(rig.graph.read_with(cx, |g, _| g.selection().is_none()));
    click(cx, "graph-row-1-stash-head");
    assert!(rig.graph.read_with(cx, |g, _| g.selection().is_some()));
    assert!(drawn(cx, "graph-row-1-stash-head"));
}
