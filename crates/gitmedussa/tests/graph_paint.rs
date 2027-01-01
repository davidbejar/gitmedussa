//! What the graph view paints in the lane column: straight segments, merge dots, clipping and the
//! device-pixel rules, read back from the quads of the last frame.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use common::*;
use gitmedussa::{GraphView, MainView, Session, StartState, open_main_window_with_loader};
use gitmedussa_core::{CommitBatch, LoadEvent, check_window};
use gpui::{Bounds, Entity, Hsla, Pixels, TestAppContext, rgb};
use std::path::PathBuf;
use std::rc::Rc;

/// The mockup's lane colours (docs/design/mockup/Main.dc.html).
const LANES: [u32; 8] = [
    0x2bc4e0, 0x4c8dff, 0xa56bff, 0xf062b5, 0xff5d5d, 0xff9a3d, 0xf2c94c, 0x4cd964,
];

fn open_graph(
    cx: &mut TestAppContext,
    events: Vec<LoadEvent<CommitBatch>>,
) -> (Entity<MainView>, &mut VisualTestContext) {
    let (tx, session) = Session::injected();
    for event in events {
        tx.unbounded_send(event).unwrap();
    }
    std::mem::forget(tx);
    let window = common::open_now(cx, |cx| {
        open_main_window_with_loader(
            StartState::Repository(PathBuf::from("projects").join("lumen-notes")),
            Some(session),
            Rc::new(|_, _| Session::injected().1),
            cx,
        )
    });
    let view = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    (view, cx)
}

fn graph_of(view: &Entity<MainView>, cx: &mut VisualTestContext) -> Entity<GraphView> {
    view.read_with(cx, |m, _| m.graph().unwrap())
}

/// A painted quad in logical pixels.
#[derive(Debug, Clone, Copy)]
struct Q {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    colour: Option<Hsla>,
    radius: f32,
}

fn quads(cx: &mut VisualTestContext) -> (Vec<Q>, f32) {
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let quads = window
            .painted_quads()
            .into_iter()
            .map(|q| Q {
                x: q.bounds.origin.x.0 / scale,
                y: q.bounds.origin.y.0 / scale,
                w: q.bounds.size.width.0 / scale,
                h: q.bounds.size.height.0 / scale,
                colour: q.background.as_solid(),
                radius: q.corner_radii.top_left.0 / scale,
            })
            .collect();
        (quads, scale)
    })
}

fn cell(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is not drawn"))
}

fn lane_colour(index: u8) -> Hsla {
    Hsla::from(rgb(LANES[usize::from(index) % 8]))
}

/// The quads in the lane colours inside `cell`.
fn lane_quads(all: &[Q], cell: Bounds<Pixels>) -> Vec<Q> {
    let (left, top) = (f32::from(cell.left()), f32::from(cell.top()));
    let (right, bottom) = (f32::from(cell.right()), f32::from(cell.bottom()));
    all.iter()
        .filter(|q| {
            q.x >= left - 0.01 && q.y >= top - 0.01 && q.y < bottom - 0.01 && q.x < right + 400.
        })
        .filter(|q| {
            q.colour
                .is_some_and(|c| (0..8).any(|i| c == lane_colour(i)))
        })
        .copied()
        .collect()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

#[gpui::test]
fn a_straight_history_paints_one_line_in_lane_zero_through_every_row(cx: &mut TestAppContext) {
    let (view, cx) = open_graph(cx, history_from(&[&[1], &[2], &[3], &[4], &[]], true));
    let graph = graph_of(&view, cx);
    let colour = graph.read_with(cx, |g, _| {
        g.painted_rows().window.get(2).unwrap().node_color
    });
    let cell = cell(cx, "graph-row-2-graph");
    let (all, _scale) = quads(cx);
    let mine = lane_quads(&all, cell);
    // Row 2 has a line in from the top and one out to the bottom, in the same lane.
    let (x, y) = (f32::from(cell.left()), f32::from(cell.top()));
    assert_eq!(mine.len(), 2, "{mine:?}");
    let upper = mine
        .iter()
        .find(|q| near(q.y, y))
        .expect("the line from the top");
    let lower = mine
        .iter()
        .find(|q| near(q.y, y + 17.))
        .expect("the line to the bottom");
    for q in [upper, lower] {
        assert!(near(q.x, x + 20.), "centred on lane 0: {q:?}");
        assert!(near(q.w, 2.), "{q:?}");
        assert_eq!(q.colour, Some(lane_colour(colour)));
    }
    assert!(near(upper.h, 17.), "{upper:?}");
    assert!(
        lower.h >= 17. && lower.h <= 17.51,
        "the lower line overlaps the next row by a pixel: {lower:?}"
    );
}

#[gpui::test]
fn a_stash_rows_lane_line_starts_at_the_root_of_its_snake_below_the_middle(
    cx: &mut TestAppContext,
) {
    // Commits 0 and 1 (a stash) both have commit 2 as their parent: the stash is a tip, so it
    // has no line from above, and its line starts where the snake's body leaves it.
    let mut events = history_from(&[&[2], &[2], &[3], &[]], true);
    events.push(LoadEvent::StashesKnown(vec![stash(
        1,
        2,
        0,
        "WIP on main: x",
    )]));
    let (_view, cx) = open_graph(cx, events);
    let stash_cell = cell(cx, "graph-row-1-graph");
    let (all, _) = quads(cx);
    let mine = lane_quads(&all, stash_cell);
    let (x, y) = (f32::from(stash_cell.left()), f32::from(stash_cell.top()));
    // The stash is on lane 1, whose line (2 points wide) starts 50 points from the cell's left edge.
    let lines: Vec<&Q> = mine
        .iter()
        .filter(|q| q.w < 3. && q.h > 4. && near(q.x, x + 50.))
        .collect();
    assert_eq!(lines.len(), 1, "one line out of the stash: {mine:?}");
    assert!(
        lines[0].y >= y + 20. && lines[0].y <= y + 25.,
        "it starts at the body's root, not at the middle: {:?}",
        lines[0]
    );
    // An ordinary row's line still starts at the middle.
    let first = cell(cx, "graph-row-0-graph");
    let first_lines = lane_quads(&all, first);
    assert!(
        first_lines
            .iter()
            .any(|q| near(q.y, f32::from(first.top()) + 17.))
    );
}

#[gpui::test]
fn the_first_row_has_nothing_entering_from_the_top_and_the_last_nothing_leaving(
    cx: &mut TestAppContext,
) {
    let (_view, cx) = open_graph(cx, history_from(&[&[1], &[]], false));
    let first = cell(cx, "graph-row-0-graph");
    let last = cell(cx, "graph-row-1-graph");
    let (all, _) = quads(cx);
    let top = lane_quads(&all, first);
    assert_eq!(
        top.len(),
        1,
        "row 0 only has the line out of its node: {top:?}"
    );
    assert!(near(top[0].y, f32::from(first.top()) + 17.));
    let bottom = lane_quads(&all, last);
    assert_eq!(
        bottom.len(),
        1,
        "the root only has the line into its node: {bottom:?}"
    );
    assert!(near(bottom[0].y, f32::from(last.top())));
}

#[gpui::test]
fn the_rows_the_view_paints_from_join_up(cx: &mut TestAppContext) {
    // A merge and a fork, so lines change lane.
    let history = history_from(&[&[1, 2], &[3], &[3], &[]], true);
    let (view, cx) = open_graph(cx, history);
    let graph = graph_of(&view, cx);
    graph.read_with(cx, |g, _| {
        let painted = g.painted_rows();
        assert_eq!(painted.first, 0);
        assert_eq!(painted.window.len(), 4);
        check_window(&painted.window, painted.first).expect("the layout's rows join up");
    });
}

#[gpui::test]
fn a_merge_commit_paints_a_dot_in_a_ring_of_the_background(cx: &mut TestAppContext) {
    let (view, cx) = open_graph(cx, history_from(&[&[1, 2], &[3], &[3], &[]], true));
    let graph = graph_of(&view, cx);
    let (lane, colour) = graph.read_with(cx, |g, _| {
        let p = g.painted_rows();
        let row = p.window.get(0).unwrap();
        assert!(row.is_merge);
        (row.node_lane, row.node_color)
    });
    assert_eq!(lane, 0);
    let cell = cell(cx, "graph-row-0-graph");
    let (all, _) = quads(cx);
    let (x, y) = (f32::from(cell.left()), f32::from(cell.top()));
    let in_cell: Vec<&Q> = all
        .iter()
        .filter(|q| q.x >= x - 0.01 && q.x < x + 72. && q.y >= y - 0.01 && q.y < y + 34.)
        .collect();
    // GPUI splits a rounded quad into several primitives (an interior and its corner
    // pieces); the ones that carry the radius are the ones to look at.
    let dot = in_cell
        .iter()
        .find(|q| q.colour == Some(lane_colour(colour)) && near(q.w, 10.) && q.radius > 0.)
        .unwrap_or_else(|| panic!("a 10 px dot in the lane colour: {in_cell:?}"));
    assert!(near(dot.radius, 5.), "round: {dot:?}");
    assert!(
        near(dot.x + 5., x + 21.) && near(dot.y + 5., y + 17.),
        "centred on the node: {dot:?}"
    );
    let ring = in_cell
        .iter()
        .find(|q| q.colour == Some(Hsla::from(rgb(0x1a1d23))) && near(q.w, 15.) && q.radius > 0.)
        .unwrap_or_else(|| panic!("a ring of the centre background around the dot: {in_cell:?}"));
    assert!(
        near(ring.x + 7.5, x + 21.) && near(ring.radius, 7.5),
        "{ring:?}"
    );
}

#[gpui::test]
fn lanes_beyond_the_column_are_not_painted(cx: &mut TestAppContext) {
    // 20 branch tips, then their parents: row 12 has 13 lines open, lane 12 is at x = 366, beyond the 360 of the column.
    let mut table: Vec<Vec<u32>> = (0..20).map(|i| vec![20 + i]).collect();
    table.extend((0..20).map(|_| Vec::new()));
    let refs: Vec<&[u32]> = table.iter().map(|v| v.as_slice()).collect();
    let (view, cx) = open_graph(cx, history_from(&refs, true));
    let graph = graph_of(&view, cx);
    let width = graph.read_with(cx, |g, _| g.graph_column_width());
    assert_eq!(width, 360., "the column grows to its cap and no further");
    let cell12 = cell(cx, "graph-row-12-graph");
    let (all, _) = quads(cx);
    let right = f32::from(cell12.right());
    let mine: Vec<Q> = lane_quads(&all, cell12);
    assert!(!mine.is_empty());
    assert!(mine.len() <= 8 * 2 + 2, "{} quads in row 12", mine.len());
    for q in &mine {
        assert!(
            q.x < right,
            "a quad starts beyond the column: {q:?} right edge {right}"
        );
    }
}

#[gpui::test]
fn lines_are_whole_device_pixels_at_fractional_scales(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, history_from(&[&[1], &[2], &[3], &[]], true));
    for scale in [1.0f32, 1.25, 1.5, 1.75, 2.0] {
        cx.simulate_scale_factor_change(scale);
        cx.run_until_parked();
        let cell = cell(cx, "graph-row-1-graph");
        let (all, s) = quads(cx);
        assert!(near(s, scale), "the window is at scale {scale}, not {s}");
        let mine = lane_quads(&all, cell);
        assert_eq!(mine.len(), 2, "scale {scale}: {mine:?}");
        for q in mine {
            let dev_w = q.w * scale;
            assert!(near(dev_w, dev_w.round()), "scale {scale}: width {dev_w}");
            assert_eq!(
                dev_w.round() as i32,
                ((2. * scale).round() as i32).max(1),
                "scale {scale}"
            );
        }
    }
}

#[gpui::test]
fn the_view_reuses_one_window_of_rows_for_every_frame(cx: &mut TestAppContext) {
    let (view, cx) = open_graph(cx, history(500));
    let graph = graph_of(&view, cx);
    let first = graph.read_with(cx, |g, _| {
        let p = g.painted_rows();
        (p.window.len(), p.first)
    });
    assert!(first.0 >= 15 && first.0 <= 30, "{first:?}");
    assert_eq!(first.1, 0);
}

fn history(n: u32) -> Vec<LoadEvent<CommitBatch>> {
    let mut builder = gitmedussa_core::CommitBatchBuilder::new();
    vec![
        LoadEvent::Opened(info(true, gitmedussa_core::CommitGraph::Single)),
        LoadEvent::Commits(chain_batch(&mut builder, 0, n, n)),
    ]
}

#[gpui::test]
fn a_row_with_labels_runs_a_line_from_the_column_edge_to_its_node(cx: &mut TestAppContext) {
    let mut events = history_from(&[&[1], &[2], &[]], true);
    events.push(LoadEvent::RefsKnown(vec![gitmedussa_core::GitRef {
        kind: gitmedussa_core::RefKind::LocalBranch,
        name: "main".into(),
        target: oid(1),
        is_checked_out: true,
    }]));
    let (_view, cx) = open_graph(cx, events);
    let labelled = cell(cx, "graph-row-1-graph");
    let plain = cell(cx, "graph-row-0-graph");
    let (all, _) = quads(cx);
    let connector = |c: Bounds<Pixels>| {
        lane_quads(&all, c)
            .into_iter()
            .find(|q| q.w > 3. && q.h < 3. && near(q.x, f32::from(c.left())))
    };
    let line = connector(labelled).expect("a horizontal line from the left edge of the cell");
    // From the edge to the left of the 26 px avatar (lane 0 centre 21, radius 13, minus a gap).
    assert!(
        line.w > 5. && line.x + line.w < f32::from(labelled.left()) + 21.,
        "{line:?}"
    );
    assert!(
        near(line.y + line.h / 2., f32::from(labelled.top()) + 17.),
        "{line:?}"
    );
    assert!(
        connector(plain).is_none(),
        "a row without labels has no connector"
    );
}

/// The edges of the painted row `index` of the window that change lane, with their kind.
fn elbows(
    graph: &Entity<GraphView>,
    cx: &mut VisualTestContext,
    index: usize,
) -> Vec<(gitmedussa_core::EdgeKind, u16, u16, u8)> {
    graph.read_with(cx, |g, _| {
        let painted = g.painted_rows();
        let row = painted.window.get(index).expect("the row is painted");
        row.edges
            .iter()
            .filter(|e| e.from_lane != e.to_lane)
            .map(|e| (e.kind, e.from_lane, e.to_lane, e.color))
            .collect()
    })
}

fn centre_of(lane: u16) -> f32 {
    6. + f32::from(lane) * 30. + 15.
}

#[gpui::test]
fn the_straight_runs_of_an_elbow_are_quads_and_only_the_arc_is_a_path(cx: &mut TestAppContext) {
    use gitmedussa_core::EdgeKind;
    // Commit 0 merges 1 and 2: its second parent's line leaves sideways (an "out" elbow); commit 3
    // is reached by both lanes, so one line bends into it (an "in" elbow).
    let (view, cx) = open_graph(cx, history_from(&[&[1, 2], &[3], &[3], &[]], true));
    let graph = graph_of(&view, cx);
    let (all, _) = quads(cx);

    let out = elbows(&graph, cx, 0);
    let &(kind, from, to, colour) = out.first().expect("row 0 has an elbow");
    assert_eq!(kind, EdgeKind::FromNode);
    let cell0 = cell(cx, "graph-row-0-graph");
    let mine = lane_quads(&all, cell0);
    let (x, y) = (f32::from(cell0.left()), f32::from(cell0.top()));
    let along = mine
        .iter()
        .find(|q| {
            near(q.y, y + 16.) && near(q.h, 2.) && q.w > 5. && q.colour == Some(lane_colour(colour))
        })
        .unwrap_or_else(|| panic!("the run along the middle of the row: {mine:?}"));
    assert!(near(along.x, x + centre_of(from)), "{along:?}");
    assert!(
        near(along.w, centre_of(to) - 8. - centre_of(from)),
        "{along:?}"
    );
    let down = mine
        .iter()
        .find(|q| near(q.x, x + centre_of(to) - 1.) && near(q.y, y + 25.))
        .unwrap_or_else(|| panic!("the run down the new lane: {mine:?}"));
    assert!(
        near(down.w, 2.) && down.h >= 9. && down.h <= 9.51,
        "{down:?}"
    );
    assert_eq!(down.colour, Some(lane_colour(colour)));

    let into = elbows(&graph, cx, 3);
    let &(kind, from, to, colour) = into.first().expect("row 3 has an elbow");
    assert_eq!(kind, EdgeKind::ToNode);
    let cell3 = cell(cx, "graph-row-3-graph");
    let mine = lane_quads(&all, cell3);
    let (x, y) = (f32::from(cell3.left()), f32::from(cell3.top()));
    let up = mine
        .iter()
        .find(|q| near(q.x, x + centre_of(from) - 1.) && near(q.y, y) && near(q.h, 9.))
        .unwrap_or_else(|| panic!("the run down the old lane: {mine:?}"));
    assert_eq!(up.colour, Some(lane_colour(colour)));
    let along = mine
        .iter()
        .find(|q| {
            near(q.y, y + 16.) && near(q.h, 2.) && q.w > 5. && q.colour == Some(lane_colour(colour))
        })
        .unwrap_or_else(|| panic!("the run along to the node: {mine:?}"));
    assert!(near(along.x, x + centre_of(to)), "{along:?}");
    assert!(
        near(along.w, centre_of(from) - 8. - centre_of(to)),
        "{along:?}"
    );
}
