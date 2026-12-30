//! The uncommitted-changes row is marked by a snake head with its tongue out (the head of the
//! logo), in the full graph and in the one-column graph, and by nothing else of the kind: stash
//! rows keep their dashed squares. The paths are not observable on the test platform; the boxes
//! and where the tail meets them are (the tail's bands are read in `wip_tail.rs`).

mod diff_wiring_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use diff_wiring_common::*;
use gitmedussa_core::{GitRef, LoadEvent, RefKind};
use gpui::{Bounds, Pixels, TestAppContext};

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is not drawn"))
}

fn centre_x(b: Bounds<Pixels>) -> f32 {
    f32::from(b.left() + b.right()) / 2.
}

fn px_of(value: Pixels) -> f32 {
    f32::from(value)
}

/// Commit 1 is a stash; the work tree is dirty.
fn with_stash() -> Vec<LoadEvent<gitmedussa_core::CommitBatch>> {
    let mut events = history_from(&[&[1], &[2], &[3], &[4], &[]], true);
    events.push(LoadEvent::RefsKnown(vec![GitRef {
        kind: RefKind::Stash,
        name: "stash@{0}".into(),
        target: oid(1),
        is_checked_out: false,
    }]));
    events
}

#[gpui::test]
fn the_full_graph_marks_the_work_tree_row_with_a_snake_head_and_the_tail_leaves_its_flat_bottom(
    cx: &mut TestAppContext,
) {
    let (_rig, cx) = open_with(cx, with_stash());
    let row = bounds(cx, "wip-row");
    let head = bounds(cx, "wip-snake");
    let link = bounds(cx, "wip-link");
    assert!(
        head.top() >= row.top(),
        "the tongue is cut by the row above"
    );
    assert!(head.bottom() <= row.bottom());
    assert!(
        (px_of(link.top()) - px_of(head.bottom())).abs() < 0.01,
        "the tail starts at the flat bottom: {link:?} {head:?}"
    );
    assert_eq!(link.bottom(), row.bottom(), "and runs on to the commit");
    assert!((centre_x(head) - centre_x(link)).abs() < 0.6, "on the lane");
    assert!(px_of(head.size.height) <= 26. && px_of(head.size.width) <= 26.);
    assert!(
        cx.debug_bounds("wip-node").is_some(),
        "the marker box keeps its name"
    );
}

#[gpui::test]
fn a_stash_row_keeps_its_dashed_square_and_gets_no_snake(cx: &mut TestAppContext) {
    let (_rig, cx) = open_with(cx, with_stash());
    assert!(drawn(cx, "wip-snake"));
    assert!(drawn(cx, "graph-row-1-stash"));
    assert!(!drawn(cx, "graph-row-1-snake"));
    assert!(!drawn(cx, "graph-row-1-avatar"));
    assert!(drawn(cx, "graph-row-0-avatar"));
    assert!(!drawn(cx, "graph-row-0-snake"));
}

#[gpui::test]
fn the_one_column_graph_has_the_snake_head_on_its_line(cx: &mut TestAppContext) {
    let (rig, cx) = open_with(cx, with_stash());
    rig.graph.update(cx, |g, cx| g.set_narrow(true, cx));
    cx.run_until_parked();
    let row = bounds(cx, "narrow-wip-row");
    let head = bounds(cx, "narrow-wip-snake");
    let link = bounds(cx, "narrow-wip-link-down");
    assert!(head.top() >= row.top() && head.bottom() <= row.bottom());
    assert!(
        (px_of(link.top()) - px_of(head.bottom())).abs() < 0.01,
        "the tail starts at the flat bottom: {link:?} {head:?}"
    );
    assert_eq!(link.bottom(), row.bottom());
    assert!((centre_x(head) - centre_x(link)).abs() < 0.6, "on the line");
    assert!(
        px_of(head.right() - row.left()) < 44.,
        "inside the strip: {head:?}"
    );
}

#[gpui::test]
fn in_the_one_column_graph_stash_and_commit_nodes_stay_as_they_were(cx: &mut TestAppContext) {
    let (rig, cx) = open_with(cx, with_stash());
    rig.graph.update(cx, |g, cx| g.set_narrow(true, cx));
    cx.run_until_parked();
    assert!(drawn(cx, "narrow-wip-snake"));
    assert!(drawn(cx, "narrow-row-1-stash"));
    assert!(!drawn(cx, "narrow-row-1-snake"));
    assert!(drawn(cx, "narrow-row-0-avatar"));
    assert!(!drawn(cx, "narrow-row-0-snake"));
}
