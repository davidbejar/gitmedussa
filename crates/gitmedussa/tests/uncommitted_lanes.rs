//! Where the uncommitted row's ring and its dashed link are drawn: in `HEAD`'s own lane when
//! `HEAD` is the first commit row, otherwise in a column that no line of the rows between the
//! row and `HEAD` uses, joining `HEAD`'s node in `HEAD`'s row. On GPUI's test platform.

mod common;

use common::*;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{
    open_main_window_with_loader, GraphView, MainView, Session, StartState, UncommittedPlace,
};
use gitmedussa_core::{CommitBatch, LoadEvent};
use gpui::{Bounds, Entity, Pixels, TestAppContext, VisualTestContext};
use std::path::PathBuf;
use std::rc::Rc;

type Tx = UnboundedSender<LoadEvent<CommitBatch>>;

fn open<'a>(
    cx: &'a mut TestAppContext,
    parents: &[&[u32]],
) -> (Entity<GraphView>, &'a mut VisualTestContext, Tx) {
    cx.update(gitmedussa::bind_graph_keys);
    let (tx, session) = Session::injected();
    for event in history_from(parents, true) {
        tx.unbounded_send(event).unwrap();
    }
    let window = cx.update(|cx| {
        open_main_window_with_loader(
            StartState::Repository(PathBuf::from("projects").join("lumen-notes")),
            Some(session),
            Rc::new(|_| Session::injected().1),
            cx,
        )
    });
    let main: Entity<MainView> = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    let graph = main.read_with(cx, |m, _| m.graph().unwrap());
    (graph, cx, tx)
}

fn set_head(graph: &Entity<GraphView>, cx: &mut VisualTestContext, head: Option<u32>) {
    graph.update(cx, |g, cx| g.set_uncommitted(Some(dirty(head)), cx));
    cx.run_until_parked();
}

fn place(graph: &Entity<GraphView>, cx: &mut VisualTestContext) -> UncommittedPlace {
    graph
        .read_with(cx, |g, _| g.uncommitted_place())
        .expect("the row is shown")
}

fn bounds(cx: &mut VisualTestContext, selector: &str) -> Bounds<Pixels> {
    let selector: &'static str = Box::leak(selector.to_string().into_boxed_str());
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is not drawn"))
}

fn present(cx: &mut VisualTestContext, selector: &str) -> bool {
    let selector: &'static str = Box::leak(selector.to_string().into_boxed_str());
    cx.debug_bounds(selector).is_some()
}

fn centre_x(cx: &mut VisualTestContext, selector: &str) -> f32 {
    f32::from(bounds(cx, selector).center().x)
}

/// The x of the centre of lane `lane`, from the nodes of two commits in lanes 0 and 1 (the
/// avatars of the rows `row0` and `row1`).
fn lane_x(cx: &mut VisualTestContext, row0: u32, row1: u32, lane: u16) -> f32 {
    let x0 = centre_x(cx, &format!("graph-row-{row0}-avatar"));
    let x1 = centre_x(cx, &format!("graph-row-{row1}-avatar"));
    x0 + (x1 - x0) * f32::from(lane)
}

// The history of the reviewer's reproduction: two tips (rows 0 and 1, lanes 0 and 1) merge into
// commit 2, then a third tip (commit 3) in lane 1, both onto the root 5.
const REPRO: &[&[u32]] = &[&[2], &[2], &[5], &[5], &[5], &[]];
// Three tips in lanes 0, 1 and 2, and their parent.
const THREE: &[&[u32]] = &[&[3], &[3], &[3], &[]];

#[gpui::test]
fn head_in_lane_one_below_another_tip_gets_a_column_of_its_own(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, REPRO);
    set_head(&graph, cx, Some(3));
    let place = place(&graph, cx);
    let head = place.head.expect("HEAD is loaded");
    assert_eq!((head.row, head.lane), (3, 1));
    assert_eq!(place.column, 2, "right of the two lanes the rows above use");
    assert!(!place.pending);
    // The ring and the line are in that column, not in HEAD's lane.
    let column = lane_x(cx, 0, 1, 2);
    let ring = centre_x(cx, "wip-node");
    assert!((ring - column).abs() < 1.5, "{ring} {column}");
    for n in 0..3 {
        for half in ["up", "down"] {
            let x = centre_x(cx, &format!("graph-row-{n}-link-{half}"));
            assert!((x - column).abs() < 1.5, "row {n} {half}: {x} {column}");
        }
    }
    // HEAD's row: the line comes down to the middle and runs across to the node.
    let x = centre_x(cx, "graph-row-3-link-up");
    assert!((x - column).abs() < 1.5);
    assert!(!present(cx, "graph-row-3-link-down"));
    let across = bounds(cx, "graph-row-3-link-across");
    let node = lane_x(cx, 0, 1, 1);
    assert!(f32::from(across.left()) <= node + 1.5 && f32::from(across.right()) >= column - 1.5);
    assert!(!present(cx, "graph-row-4-link-up"));
    // No line in the lane of the other tip, which sits in row 1.
    let other = centre_x(cx, "graph-row-1-avatar");
    let link = centre_x(cx, "graph-row-1-link-down");
    assert!(
        (other - link).abs() > 4.,
        "the link runs through the tip: {other} {link}"
    );
}

#[gpui::test]
fn the_ring_is_in_heads_own_lane_when_head_is_the_first_commit_row(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, THREE);
    set_head(&graph, cx, Some(0));
    let place = place(&graph, cx);
    assert_eq!((place.column, place.head.unwrap().lane), (0, 0));
    let ring = centre_x(cx, "wip-node");
    let node = centre_x(cx, "graph-row-0-avatar");
    assert!(
        (ring - node).abs() < 1.5,
        "right above HEAD's node: {ring} {node}"
    );
    assert!(present(cx, "graph-row-0-link-up"));
    assert!(!present(cx, "graph-row-0-link-down"));
    assert!(!present(cx, "graph-row-0-link-across"));
    assert!(present(cx, "wip-link"));
}

#[gpui::test]
fn head_in_lane_one_and_in_lane_two_each_get_the_column_right_of_the_rows_above(
    cx: &mut TestAppContext,
) {
    let (graph, cx, _tx) = open(cx, THREE);
    set_head(&graph, cx, Some(1));
    let place_one = place(&graph, cx);
    assert_eq!(place_one.head.unwrap().lane, 1);
    assert_eq!(place_one.column, 2);
    set_head(&graph, cx, Some(2));
    let place_two = place(&graph, cx);
    assert_eq!(place_two.head.unwrap().lane, 2);
    assert_eq!(place_two.column, 3);
    let column = lane_x(cx, 0, 1, 3);
    let ring = centre_x(cx, "wip-node");
    assert!((ring - column).abs() < 1.5, "{ring} {column}");
    assert!(present(cx, "graph-row-2-link-across"));
    // The graph column grew to hold it: the ring is inside the cell.
    let cell = bounds(cx, "graph-row-0-graph");
    let ring_box = bounds(cx, "wip-node");
    assert!(ring_box.right() <= cell.right(), "{ring_box:?} {cell:?}");
}

#[gpui::test]
fn the_ring_colour_is_the_colour_of_heads_node(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, THREE);
    set_head(&graph, cx, Some(2));
    let head = place(&graph, cx).head.unwrap();
    let painted = graph.read_with(cx, |g, _| {
        let rows = g.painted_rows();
        let at = (head.row - rows.first) as usize;
        rows.window
            .get(at)
            .map(|row| (row.node_lane, row.node_color))
    });
    assert_eq!(painted, Some((head.lane, head.color)));
}

#[gpui::test]
fn head_far_down_a_long_history_still_has_a_free_column_at_the_top(cx: &mut TestAppContext) {
    // Three tips, then one long chain of 300 commits.
    let mut parents: Vec<Vec<u32>> = vec![vec![3], vec![3], vec![3]];
    for k in 3..300u32 {
        parents.push(if k < 299 { vec![k + 1] } else { vec![] });
    }
    let refs: Vec<&[u32]> = parents.iter().map(|p| p.as_slice()).collect();
    let (graph, cx, _tx) = open(cx, &refs);
    set_head(&graph, cx, Some(290));
    let place = place(&graph, cx);
    assert_eq!(
        (place.head.unwrap().row, place.head.unwrap().lane),
        (290, 0)
    );
    assert_eq!(place.column, 3, "right of the widest row above HEAD");
    let column = lane_x(cx, 0, 1, 3);
    let x = centre_x(cx, "graph-row-0-link-down");
    assert!((x - column).abs() < 1.5, "{x} {column}");
}

#[gpui::test]
fn while_head_is_not_loaded_the_ring_waits_in_a_column_and_the_line_runs_down(
    cx: &mut TestAppContext,
) {
    let (graph, cx, _tx) = open(cx, THREE);
    set_head(&graph, cx, Some(99));
    let place = place(&graph, cx);
    assert!(place.pending && place.head.is_none());
    assert_eq!(place.column, 3, "right of every lane so far");
    assert!(present(cx, "wip-link"), "the line runs down out of view");
    let column = lane_x(cx, 0, 1, 3);
    for n in 0..4 {
        for half in ["up", "down"] {
            let x = centre_x(cx, &format!("graph-row-{n}-link-{half}"));
            assert!((x - column).abs() < 1.5, "row {n} {half}");
        }
    }
    // Without a HEAD at all (an unborn branch) there is no link.
    set_head(&graph, cx, None);
    assert!(!place_pending(&graph, cx));
    assert!(!present(cx, "wip-link"));
}

fn place_pending(graph: &Entity<GraphView>, cx: &mut VisualTestContext) -> bool {
    place(graph, cx).pending
}

#[gpui::test]
fn a_head_that_moves_moves_the_ring_and_the_link(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, REPRO);
    set_head(&graph, cx, Some(3));
    assert_eq!(place(&graph, cx).head.unwrap().row, 3);
    set_head(&graph, cx, Some(0));
    let moved = place(&graph, cx);
    assert_eq!((moved.head.unwrap().row, moved.column), (0, 0));
    assert!(!present(cx, "graph-row-1-link-down"));
}

#[gpui::test]
fn the_lanes_of_the_commits_do_not_move_when_the_row_comes(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, THREE);
    let before = centre_x(cx, "graph-row-2-avatar");
    set_head(&graph, cx, Some(2));
    assert!((before - centre_x(cx, "graph-row-2-avatar")).abs() < 0.5);
}
