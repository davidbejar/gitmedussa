//! Where the uncommitted row's marker and its dashed link are drawn: in `HEAD`'s own lane when
//! `HEAD` is the first commit row, otherwise in a column that no line of the rows between the
//! row and `HEAD` uses, joining `HEAD`'s node in `HEAD`'s row. On GPUI's test platform.

mod common;

use common::*;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{
    open_main_window_with_loader, GraphView, MainView, Session, StartState, UncommittedPlace,
};
use gitmedussa_core::{CommitBatch, LoadEvent};
use gpui::{
    point, px, size, Bounds, Entity, Modifiers, MouseButton, Pixels, TestAppContext,
    VisualTestContext,
};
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
    let window = common::open_now(cx, |cx| {
        open_main_window_with_loader(
            StartState::Repository(PathBuf::from("projects").join("lumen-notes")),
            Some(session),
            Rc::new(|_, _| Session::injected().1),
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
    // The marker and the line are in that column, not in HEAD's lane.
    let column = lane_x(cx, 0, 1, 2);
    let marker = centre_x(cx, "wip-node");
    assert!((marker - column).abs() < 1.5, "{marker} {column}");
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
fn the_marker_is_in_heads_own_lane_when_head_is_the_first_commit_row(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, THREE);
    set_head(&graph, cx, Some(0));
    let place = place(&graph, cx);
    assert_eq!((place.column, place.head.unwrap().lane), (0, 0));
    let marker = centre_x(cx, "wip-node");
    let node = centre_x(cx, "graph-row-0-avatar");
    assert!(
        (marker - node).abs() < 1.5,
        "right above HEAD's node: {marker} {node}"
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
    let marker = centre_x(cx, "wip-node");
    assert!((marker - column).abs() < 1.5, "{marker} {column}");
    assert!(present(cx, "graph-row-2-link-across"));
    // The graph column grew to hold it: the marker is inside the cell.
    let cell = bounds(cx, "graph-row-0-graph");
    let marker_box = bounds(cx, "wip-node");
    assert!(
        marker_box.right() <= cell.right(),
        "{marker_box:?} {cell:?}"
    );
}

#[gpui::test]
fn the_marker_colour_is_the_colour_of_heads_node(cx: &mut TestAppContext) {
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
fn while_head_is_not_loaded_the_marker_waits_in_a_column_and_the_line_runs_down(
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
fn a_head_that_moves_moves_the_marker_and_the_link(cx: &mut TestAppContext) {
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

/// Two interleaved branches (rows alternate, lanes 0 and 1) for 700 rows, then 40 tips that
/// widen the graph to 42 lanes below them, then their common parent.
fn two_branches_then_a_crowd() -> Vec<Vec<u32>> {
    let mut parents: Vec<Vec<u32>> = Vec::new();
    for k in 0..700u32 {
        parents.push(if k + 2 < 700 { vec![k + 2] } else { vec![740] });
    }
    for _ in 700..740u32 {
        parents.push(vec![740]);
    }
    parents.push(vec![]);
    parents
}

#[gpui::test]
fn head_at_row_512_or_later_gets_the_exact_column_not_one_from_the_next_checkpoint(
    cx: &mut TestAppContext,
) {
    let parents = two_branches_then_a_crowd();
    let refs: Vec<&[u32]> = parents.iter().map(|p| p.as_slice()).collect();
    let (graph, cx, _tx) = open(cx, &refs);
    // Rows 511 and 512 are on either side of the checkpoint at row 512; HEAD in lane 1 in both.
    for head in [511u32, 513, 601, 699] {
        set_head(&graph, cx, Some(head));
        let place = place(&graph, cx);
        let at = place.head.unwrap();
        assert_eq!(at.row, head);
        assert_eq!(at.lane, 1, "the odd rows are in lane 1");
        assert_eq!(
            place.column, 2,
            "HEAD at row {head}: right of the two lanes above it, not of the crowd below"
        );
    }
    // The line really is in that column.
    let column = lane_x(cx, 0, 1, 2);
    let x = centre_x(cx, "graph-row-0-link-down");
    assert!((x - column).abs() < 1.5, "{x} {column}");
}

// ---- a column beyond the graph cell -----------------------------------------------------------

/// Twelve tips (lanes 0 to 11) that all wait for commit 12, then a chain of commits in lane 0.
fn twelve_tips_then_a_chain() -> Vec<Vec<u32>> {
    let mut parents: Vec<Vec<u32>> = (0..12).map(|_| vec![12]).collect();
    for k in 12..60u32 {
        parents.push(if k < 59 { vec![k + 1] } else { vec![] });
    }
    parents
}

fn open_wide<'a>(
    cx: &'a mut TestAppContext,
    parents: &[Vec<u32>],
) -> (Entity<GraphView>, &'a mut VisualTestContext) {
    let refs: Vec<&[u32]> = parents.iter().map(|p| p.as_slice()).collect();
    let (graph, cx, tx) = open(cx, &refs);
    std::mem::forget(tx);
    cx.simulate_resize(size(px(1800.), px(900.)));
    cx.run_until_parked();
    (graph, cx)
}

fn graph_width(cx: &mut VisualTestContext) -> f32 {
    f32::from(bounds(cx, "graph-row-0-graph").size.width)
}

/// Drags the divider at the right of the graph column by `delta` pixels.
fn drag_graph_by(cx: &mut VisualTestContext, delta: f32) {
    let strip = bounds(cx, "graph-column-resize");
    let y = bounds(cx, "graph-row-3").center().y;
    let from = point(strip.center().x, y);
    let none = Modifiers::none();
    cx.simulate_mouse_down(from, MouseButton::Left, none);
    cx.simulate_mouse_move(from + point(px(4.), px(0.)), MouseButton::Left, none);
    cx.simulate_mouse_move(from + point(px(delta), px(0.)), MouseButton::Left, none);
    cx.simulate_mouse_up(from + point(px(delta), px(0.)), MouseButton::Left, none);
    cx.run_until_parked();
}

/// The lane the marker is drawn in, from its x.
fn marker_lane(cx: &mut VisualTestContext) -> u16 {
    let x0 = centre_x(cx, "graph-row-0-avatar");
    let x1 = centre_x(cx, "graph-row-1-avatar");
    ((centre_x(cx, "wip-node") - x0) / (x1 - x0)).round() as u16
}

/// How many lanes a graph cell this wide shows fully (the padding of 6 and 30 per lane).
fn visible(width: f32) -> u16 {
    (((width - 6.) / 30.).floor() as u16).max(1)
}

#[gpui::test]
fn a_column_beyond_the_cell_is_drawn_in_the_last_visible_lane_and_joins_heads_node(
    cx: &mut TestAppContext,
) {
    let (graph, cx) = open_wide(cx, &twelve_tips_then_a_chain());
    set_head(&graph, cx, Some(13));
    assert_eq!(
        place(&graph, cx).column,
        12,
        "the exact column is beyond the cell"
    );
    let last = visible(graph_width(cx)) - 1;
    assert!(last < 12);
    assert_eq!(marker_lane(cx), last);
    let column = lane_x(cx, 0, 1, last);
    for n in 0..13 {
        let x = centre_x(cx, &format!("graph-row-{n}-link-down"));
        assert!((x - column).abs() < 1.5, "row {n}");
    }
    let x = centre_x(cx, "graph-row-13-link-up");
    assert!((x - column).abs() < 1.5);
    // HEAD's node (lane 0) is visible: the join reaches it.
    let across = bounds(cx, "graph-row-13-link-across");
    let node = centre_x(cx, "graph-row-13-avatar");
    assert!(f32::from(across.left()) <= node + 1.5);
    assert!(f32::from(across.right()) >= column - 1.5);
}

#[gpui::test]
fn when_heads_node_is_beyond_the_cell_too_the_line_ends_at_its_row(cx: &mut TestAppContext) {
    let (graph, cx) = open_wide(cx, &twelve_tips_then_a_chain());
    set_head(&graph, cx, Some(11));
    let place = place(&graph, cx);
    assert_eq!((place.head.unwrap().lane, place.column), (11, 12));
    let last = visible(graph_width(cx)) - 1;
    assert_eq!(marker_lane(cx), last);
    assert!(
        present(cx, "graph-row-11-link-up"),
        "the line ends in HEAD's row"
    );
    assert!(!present(cx, "graph-row-11-link-down"));
    assert!(
        !present(cx, "graph-row-11-link-across"),
        "HEAD's node is not in the cell"
    );
}

#[gpui::test]
fn the_choice_follows_the_width_of_the_cell_below_at_and_above_the_limit_and_after_drags(
    cx: &mut TestAppContext,
) {
    let (graph, cx) = open_wide(cx, &twelve_tips_then_a_chain());
    set_head(&graph, cx, Some(13));
    // The exact column 12 fits from a width of 6 + 13 * 30 = 396.
    for target in [394.5, 397.5, 450.0, 200.0, 396.5, 120.0] {
        let now = graph_width(cx);
        drag_graph_by(cx, target - now);
        let width = graph_width(cx);
        assert!((width - target).abs() < 1.1, "{width} {target}");
        let wanted = (visible(width) - 1).min(12);
        assert_eq!(marker_lane(cx), wanted, "width {width}");
        let column = lane_x(cx, 0, 1, wanted);
        let x = centre_x(cx, "graph-row-5-link-down");
        assert!(
            (x - column).abs() < 1.5,
            "width {width}: the line follows the marker"
        );
        // The join is drawn exactly while it has a distance to cover.
        assert_eq!(present(cx, "graph-row-13-link-across"), wanted != 0);
    }
    // Below the limit the lane is the last one that fits; at and above, the exact column.
    let now = graph_width(cx);
    drag_graph_by(cx, 394.5 - now);
    assert_eq!(marker_lane(cx), 11);
    let now = graph_width(cx);
    drag_graph_by(cx, 397.5 - now);
    assert_eq!(marker_lane(cx), 12);
}
