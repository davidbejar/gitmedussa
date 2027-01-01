//! The edges between the graph's columns can be found and used: a line under the pointer, the
//! held look while a drag lasts, a double-click that puts the columns back, and the widths saved
//! once when the drag ends. On GPUI's test platform; the look is read from the painted quads.

mod common;
#[path = "common/visual.rs"]
mod visual;

mod session_common;

use crate::visual::VisualTestContext;
use common::*;
use gitmedussa::{
    GraphView, MainView, SAVE_PAUSE, Selection, Session, StartState, open_main_window_with_loader,
};
use gitmedussa_core::settings::ColumnWidths;
use gitmedussa_core::{CommitBatchBuilder, CommitGraph, LoadEvent};
use gpui::{
    Bounds, Entity, Hsla, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point,
    ScrollDelta, ScrollEvent, TestAppContext, point, px, size,
};
use session_common::*;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;
use std::time::Duration;

const WIDE: (f32, f32) = (1800., 900.);
/// 1200 less the default panels (210 and 330) leaves a centre of 660, under the 734 that six
/// columns need.
const COMPACT: (f32, f32) = (1200., 800.);

/// The accent colour of the design, `#35d39a`.
const ACCENT: u32 = 0x35d39a;

fn open_graph(
    cx: &mut TestAppContext,
    window_size: (f32, f32),
) -> (Entity<MainView>, &mut VisualTestContext) {
    let (tx, session) = Session::injected();
    let mut builder = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Opened(info(true, CommitGraph::Single)))
        .unwrap();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut builder, 0, 500, 500)))
        .unwrap();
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
    cx.simulate_resize(size(px(window_size.0), px(window_size.1)));
    cx.run_until_parked();
    (view, cx)
}

/// A window with a settings store of its own in a temporary folder and a counted write.
fn open_saving<'a>(
    cx: &'a mut TestAppContext,
    window_size: (f32, f32),
    dir: &TempDir,
) -> (
    Entity<MainView>,
    &'a mut VisualTestContext,
    Arc<AtomicUsize>,
) {
    let (view, cx) = open_graph(cx, window_size);
    let (writer, count) = counting_writer();
    let store = dir.store();
    view.update_in(cx, |m, window, cx| {
        m.attach_settings_with(store, writer, window, cx)
    });
    cx.run_until_parked();
    (view, cx, count)
}

fn pass_the_pause(cx: &mut VisualTestContext) {
    cx.advance_clock(SAVE_PAUSE + Duration::from_millis(1));
    cx.run_until_parked();
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is not drawn"))
}

fn w(b: Bounds<Pixels>) -> f32 {
    f32::from(b.size.width)
}

fn graph(view: &Entity<MainView>, cx: &mut VisualTestContext) -> Entity<GraphView> {
    view.read_with(cx, |m, _| m.graph().unwrap())
}

fn selection(view: &Entity<MainView>, cx: &mut VisualTestContext) -> Option<Selection> {
    let graph = graph(view, cx);
    graph.read_with(cx, |g, _| g.selection())
}

/// The widths a snapshot of the window would write now.
fn saved_columns(view: &Entity<MainView>, cx: &mut VisualTestContext) -> ColumnWidths {
    view.read_with(cx, |m, cx| m.settings_snapshot(cx).view.columns)
}

fn file_columns(dir: &TempDir) -> ColumnWidths {
    gitmedussa_core::settings::Settings::parse(&std::fs::read(dir.file()).unwrap_or_default())
        .settings
        .view
        .columns
}

/// One edge: the strip that grabs it.
#[derive(Clone, Copy)]
struct Edge {
    strip: &'static str,
}

const LABELS_GRAPH: Edge = Edge {
    strip: "graph-divider-labels-graph",
};
const GRAPH_MESSAGE: Edge = Edge {
    strip: "graph-column-resize",
};
const MESSAGE_AUTHOR: Edge = Edge {
    strip: "graph-divider-message-author",
};
const AUTHOR_DATE: Edge = Edge {
    strip: "graph-divider-author-date",
};
const DATE_SHA: Edge = Edge {
    strip: "graph-divider-date-sha",
};
const WIDE_EDGES: [Edge; 5] = [
    LABELS_GRAPH,
    GRAPH_MESSAGE,
    MESSAGE_AUTHOR,
    AUTHOR_DATE,
    DATE_SHA,
];
const WIDE_CELLS: [&str; 6] = [
    "graph-header-branch-tag",
    "graph-header-graph",
    "graph-header-message",
    "graph-header-author",
    "graph-header-date",
    "graph-header-sha",
];
const COMPACT_EDGES: [Edge; 3] = [
    Edge {
        strip: "graph-divider-labels-graph",
    },
    Edge {
        strip: "graph-column-resize",
    },
    Edge {
        strip: "graph-divider-message-meta",
    },
];
const COMPACT_CELLS: [&str; 4] = [
    "graph-row-3-labels",
    "graph-row-3-graph",
    "graph-row-3-message",
    "graph-row-3-meta",
];

fn widths(cx: &mut VisualTestContext, cells: &[&'static str]) -> Vec<f32> {
    cells.iter().map(|c| w(bounds(cx, c))).collect()
}

/// The middle of the strip, at the height of row 3 of the list.
fn on_strip(cx: &mut VisualTestContext, strip: &'static str) -> Point<Pixels> {
    let strip = bounds(cx, strip);
    point(strip.center().x, bounds(cx, "graph-row-3").center().y)
}

/// Presses at `from` and moves a little and then to `to_x`; no release.
fn hold_and_move(cx: &mut VisualTestContext, from: Point<Pixels>, to_x: Pixels) {
    let none = Modifiers::none();
    cx.simulate_mouse_move(from, None, none);
    cx.simulate_mouse_down(from, MouseButton::Left, none);
    cx.simulate_mouse_move(from + point(px(4.), px(0.)), MouseButton::Left, none);
    cx.simulate_mouse_move(point(to_x, from.y), MouseButton::Left, none);
    cx.run_until_parked();
}

fn release(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

fn drag_to(cx: &mut VisualTestContext, from: Point<Pixels>, to_x: Pixels) {
    hold_and_move(cx, from, to_x);
    release(cx, point(to_x, from.y));
}

/// A double click: a first click that counts one, then a press and a release that count two.
fn double_click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_click(at, Modifiers::none());
    cx.simulate_event(MouseDownEvent {
        position: at,
        modifiers: Modifiers::none(),
        button: MouseButton::Left,
        click_count: 2,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        position: at,
        modifiers: Modifiers::none(),
        button: MouseButton::Left,
        click_count: 2,
    });
    cx.run_until_parked();
}

/// How far to drag `strip` so that something changes: the labels give the lanes room to grow, the
/// lanes sit at their minimum and the columns on the right have room to take.
fn push(strip: &str) -> f32 {
    match strip {
        "graph-divider-labels-graph"
        | "graph-divider-message-author"
        | "graph-divider-message-meta" => -30.,
        _ => 25.,
    }
}

fn single_click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

// ---- how an edge looks: rest, hover, held ---------------------------------------------------------

fn close(a: Hsla, b: Hsla) -> bool {
    (a.h - b.h).abs() < 0.01
        && (a.s - b.s).abs() < 0.01
        && (a.l - b.l).abs() < 0.01
        && (a.a - b.a).abs() < 0.01
}

/// The painted quads of the colour `colour` that are as high as the graph view, with their
/// logical bounds (left, width, top, height).
fn lines_of(cx: &mut VisualTestContext, colour: Hsla) -> Vec<(f32, f32, f32, f32)> {
    let view = bounds(cx, "graph-view");
    cx.update(|window, _| {
        let scale = window.scale_factor();
        window
            .painted_quads()
            .into_iter()
            .filter(|q| q.background.as_solid().is_some_and(|c| close(c, colour)))
            .map(|q| {
                let b = q.bounds;
                (
                    b.origin.x.0 / scale,
                    b.size.width.0 / scale,
                    b.origin.y.0 / scale,
                    b.size.height.0 / scale,
                )
            })
            .filter(|(_, _, _, height)| (height - f32::from(view.size.height)).abs() < 0.6)
            .collect()
    })
}

fn hover_colour() -> Hsla {
    Hsla::from(gpui::rgb(ACCENT)).opacity(0.6)
}

fn held_colour() -> Hsla {
    Hsla::from(gpui::rgb(ACCENT))
}

/// Everything that is a full-height 2 px line of either colour: at rest there is none.
fn edge_lines(cx: &mut VisualTestContext) -> usize {
    let mut found = lines_of(cx, hover_colour());
    found.extend(lines_of(cx, held_colour()));
    found.retain(|(_, width, _, _)| (width - 2.).abs() < 0.01);
    found.len()
}

fn check_look(cx: &mut VisualTestContext, edges: &[Edge], why: &str) {
    let none = Modifiers::none();
    // At rest nothing is drawn.
    cx.simulate_mouse_move(point(px(2.), px(2.)), None, none);
    cx.run_until_parked();
    assert_eq!(edge_lines(cx), 0, "{why}: at rest");
    for edge in edges {
        let strip = bounds(cx, edge.strip);
        let at = on_strip(cx, edge.strip);
        cx.simulate_mouse_move(at, None, none);
        cx.run_until_parked();
        let under = lines_of(cx, hover_colour());
        assert_eq!(under.len(), 1, "{why}: {} under the pointer", edge.strip);
        let (left, width, _, _) = under[0];
        assert!(
            (width - 2.).abs() < 0.01,
            "{why}: {} is {width} wide",
            edge.strip
        );
        let middle = left + width / 2.;
        assert!(
            (middle - f32::from(strip.center().x)).abs() < 0.51,
            "{why}: {} is centred on the strip: {middle} against {:?}",
            edge.strip,
            strip.center().x
        );
        assert!(
            lines_of(cx, held_colour()).is_empty(),
            "{why}: {}",
            edge.strip
        );
        // And it is gone again when the pointer leaves.
        cx.simulate_mouse_move(point(px(2.), px(2.)), None, none);
        cx.run_until_parked();
        assert_eq!(edge_lines(cx), 0, "{why}: {} after leaving", edge.strip);
    }
}

/// The border colour of the design, `#2e333c`.
const BORDER: u32 = 0x2e333c;

/// The resting marks: the full-height 1 px lines in the border colour, as (left, width).
fn resting_marks(cx: &mut VisualTestContext) -> Vec<(f32, f32)> {
    let view = bounds(cx, "graph-view");
    let (left, right) = (f32::from(view.left()), f32::from(view.right()));
    let mut found = lines_of(cx, Hsla::from(gpui::rgb(BORDER)));
    found.retain(|(l, w, _, _)| (w - 1.).abs() < 0.01 && *l >= left && *l <= right);
    found.into_iter().map(|(l, w, _, _)| (l, w)).collect()
}

/// At rest every edge has a 1 px line in the border colour over the full height of the view, on
/// the pixel left of the edge; the one under the pointer shows the accent line instead.
fn check_resting_marks(cx: &mut VisualTestContext, edges: &[Edge], why: &str) {
    let none = Modifiers::none();
    cx.simulate_mouse_move(point(px(2.), px(2.)), None, none);
    cx.run_until_parked();
    let marks = resting_marks(cx);
    assert_eq!(marks.len(), edges.len(), "{why}: {marks:?}");
    for edge in edges {
        let middle = f32::from(bounds(cx, edge.strip).center().x);
        assert!(
            marks.iter().any(|(l, w, ..)| (l + w - middle).abs() < 0.01),
            "{why}: {} has a line left of its edge at {middle}: {marks:?}",
            edge.strip
        );
    }
    let at = on_strip(cx, edges[1].strip);
    cx.simulate_mouse_move(at, None, none);
    cx.run_until_parked();
    assert_eq!(
        resting_marks(cx).len(),
        edges.len() - 1,
        "{why}: the edge under the pointer shows the accent line, not the resting one"
    );
    assert_eq!(lines_of(cx, hover_colour()).len(), 1, "{why}");
}

#[gpui::test]
fn every_edge_of_the_wide_layout_shows_a_one_px_line_at_rest(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, WIDE);
    check_resting_marks(cx, &WIDE_EDGES, "wide");
}

#[gpui::test]
fn every_edge_of_the_compact_layout_shows_a_one_px_line_at_rest(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, COMPACT);
    check_resting_marks(cx, &COMPACT_EDGES, "compact");
}

// ---- the uncommitted row's summary has no line through it ---------------------------------------

/// The painted pieces, as (top, bottom), of the line `strip` has: the quads in `colour`, 1 or 2
/// points wide, whose right edge (or middle, for the 2 point line) is on the strip's middle.
fn pieces_of(cx: &mut VisualTestContext, strip: &'static str, colour: Hsla) -> Vec<(f32, f32)> {
    let middle = f32::from(bounds(cx, strip).center().x);
    let view = bounds(cx, "graph-view");
    let (top, bottom) = (f32::from(view.top()), f32::from(view.bottom()));
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let mut found: Vec<(f32, f32)> = window
            .painted_quads()
            .into_iter()
            .filter(|q| q.background.as_solid().is_some_and(|c| close(c, colour)))
            .filter_map(|q| {
                let b = q.bounds;
                let (left, width) = (b.origin.x.0 / scale, b.size.width.0 / scale);
                let (y, h) = (b.origin.y.0 / scale, b.size.height.0 / scale);
                let on_strip = ((left + width) - middle).abs() < 0.01
                    || ((left + width / 2.) - middle).abs() < 0.51;
                (on_strip && width < 2.5 && y >= top - 0.6 && y + h <= bottom + 0.6)
                    .then_some((y, y + h))
            })
            .collect();
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found
    })
}

fn rest_colour() -> Hsla {
    Hsla::from(gpui::rgb(BORDER))
}

const RIGHT_STRIPS: [&str; 3] = [
    "graph-divider-message-author",
    "graph-divider-author-date",
    "graph-divider-date-sha",
];
const LEFT_STRIPS: [&str; 2] = ["graph-divider-labels-graph", "graph-column-resize"];

fn show_the_uncommitted_row(view: &Entity<MainView>, cx: &mut VisualTestContext) {
    let graph = graph(view, cx);
    show_dirty(&graph, cx);
}

#[gpui::test]
fn no_line_runs_through_the_uncommitted_row_right_of_the_graph(cx: &mut TestAppContext) {
    let (view, cx) = open_graph(cx, WIDE);
    show_the_uncommitted_row(&view, cx);
    let wip = bounds(cx, "wip-row");
    let (top, bottom) = (f32::from(wip.top()), f32::from(wip.bottom()));
    for strip in RIGHT_STRIPS {
        let pieces = pieces_of(cx, strip, rest_colour());
        assert_eq!(pieces.len(), 2, "{strip}: {pieces:?}");
        assert!(
            (pieces[0].1 - top).abs() < 0.6,
            "{strip}: ends at the row: {pieces:?}"
        );
        assert!(
            (pieces[1].0 - bottom).abs() < 0.6,
            "{strip}: starts below it: {pieces:?}"
        );
    }
}

#[gpui::test]
fn the_two_edges_that_bound_the_uncommitted_rows_cell_keep_their_whole_line(
    cx: &mut TestAppContext,
) {
    let (view, cx) = open_graph(cx, WIDE);
    show_the_uncommitted_row(&view, cx);
    let height = f32::from(bounds(cx, "graph-view").size.height);
    for strip in LEFT_STRIPS {
        let pieces = pieces_of(cx, strip, rest_colour());
        assert_eq!(pieces.len(), 1, "{strip}: {pieces:?}");
        assert!(
            (pieces[0].1 - pieces[0].0 - height).abs() < 0.6,
            "{strip}: {pieces:?}"
        );
    }
}

#[gpui::test]
fn the_compact_layouts_edge_leaves_the_uncommitted_row_too(cx: &mut TestAppContext) {
    let (view, cx) = open_graph(cx, COMPACT);
    show_the_uncommitted_row(&view, cx);
    let wip = bounds(cx, "wip-row");
    // The compact layout has no header: the row is at the very top, so one piece is left, from
    // the row's bottom down.
    let pieces = pieces_of(cx, "graph-divider-message-meta", rest_colour());
    assert_eq!(pieces.len(), 1, "{pieces:?}");
    assert!(
        (pieces[0].0 - f32::from(wip.bottom())).abs() < 0.6,
        "{pieces:?}"
    );
}

#[gpui::test]
fn the_gap_follows_the_row_as_the_list_scrolls_and_is_gone_with_it(cx: &mut TestAppContext) {
    let (view, cx) = open_graph(cx, WIDE);
    show_the_uncommitted_row(&view, cx);
    let graph = graph(&view, cx);
    let strip = "graph-divider-message-author";
    let height = f32::from(bounds(cx, "graph-view").size.height);
    // Half a row up: the visible half of the row is the gap.
    graph.update(cx, |g, cx| g.scroll_by(17., cx));
    cx.run_until_parked();
    let wip = bounds(cx, "wip-row");
    let list_top = f32::from(bounds(cx, "graph-list").top());
    let pieces = pieces_of(cx, strip, rest_colour());
    assert_eq!(pieces.len(), 2, "{pieces:?}");
    assert!((pieces[0].1 - list_top).abs() < 0.6, "{pieces:?}");
    assert!(
        (pieces[1].0 - f32::from(wip.bottom())).abs() < 0.6,
        "{pieces:?}"
    );
    // Scrolled out of the list: the line is whole again.
    graph.update(cx, |g, cx| g.scroll_by(200., cx));
    cx.run_until_parked();
    let pieces = pieces_of(cx, strip, rest_colour());
    assert_eq!(pieces.len(), 1, "{pieces:?}");
    assert!(
        (pieces[0].1 - pieces[0].0 - height).abs() < 0.6,
        "{pieces:?}"
    );
}

/// The painted pieces of a rest line, as (top, bottom) in whole device pixels.
fn device_pieces(cx: &mut VisualTestContext, strip: &'static str) -> Vec<(f32, f32)> {
    let middle = f32::from(bounds(cx, strip).center().x);
    let colour = rest_colour();
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let mut found: Vec<(f32, f32)> = window
            .painted_quads()
            .into_iter()
            .filter(|q| q.background.as_solid().is_some_and(|c| close(c, colour)))
            .filter(|q| {
                let b = q.bounds;
                let right = (b.origin.x.0 + b.size.width.0) / scale;
                (right - middle).abs() < 0.6 && b.size.width.0 / scale < 2.5
            })
            .map(|q| {
                (
                    q.bounds.origin.y.0,
                    q.bounds.origin.y.0 + q.bounds.size.height.0,
                )
            })
            .collect();
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found
    })
}

#[gpui::test]
fn the_gap_is_exactly_the_uncommitted_row_at_every_scale_and_scroll(cx: &mut TestAppContext) {
    let (view, cx) = open_graph(cx, WIDE);
    show_the_uncommitted_row(&view, cx);
    let graph = graph(&view, cx);
    let strip = "graph-divider-message-author";
    for scale in [1., 1.25, 1.5, 1.75, 2., 2.25] {
        cx.simulate_scale_factor_change(scale);
        graph.update(cx, |g, cx| g.scroll_by(-100000., cx));
        cx.run_until_parked();
        for scrolled in (0..14).map(|i| i as f32 * 2.5) {
            graph.update(cx, |g, cx| g.scroll_by(-100000., cx));
            graph.update(cx, |g, cx| g.scroll_by(scrolled, cx));
            cx.run_until_parked();
            let wip = bounds(cx, "wip-row");
            let list_top = f32::from(bounds(cx, "graph-list").top()) * scale;
            let top = (f32::from(wip.top()) * scale).max(list_top);
            let bottom = f32::from(wip.bottom()) * scale;
            let pieces = device_pieces(cx, strip);
            let why =
                format!("scale {scale}, scrolled {scrolled}: row {top}..{bottom}, {pieces:?}");
            // At rest the line meets the row's edges exactly. Scrolled, a row's edge falls on a
            // half device pixel at some offsets, and the layout and the painting break that tie
            // by different rules, so a piece may end a device pixel off: no more than that.
            let slack = if scrolled == 0. { 0.01 } else { 1.01 };
            // Below the row the line is back at once; above it, it ends where the row starts.
            let below = pieces.iter().find(|p| p.0 >= top - 1.5).expect(&why);
            assert!((below.0 - bottom).abs() < slack, "{why}");
            if let Some(above) = pieces.iter().find(|p| p.1 <= bottom + 1.5 && p.0 < top) {
                assert!((above.1 - top).abs() < slack, "{why}");
            }
        }
    }
}

#[gpui::test]
fn the_line_under_the_pointer_and_the_held_line_leave_the_row_too(cx: &mut TestAppContext) {
    let (view, cx) = open_graph(cx, WIDE);
    show_the_uncommitted_row(&view, cx);
    let wip = bounds(cx, "wip-row");
    let at = on_strip(cx, "graph-divider-author-date");
    // Away from the row, on the same strip.
    let at = point(at.x, wip.bottom() + px(200.));
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.run_until_parked();
    let hover = pieces_of(cx, "graph-divider-author-date", hover_colour());
    assert_eq!(hover.len(), 2, "{hover:?}");
    assert!((hover[0].1 - f32::from(wip.top())).abs() < 0.6, "{hover:?}");
    assert!(
        (hover[1].0 - f32::from(wip.bottom())).abs() < 0.6,
        "{hover:?}"
    );
    // The edge that bounds the cell is whole.
    let at = on_strip(cx, "graph-column-resize");
    let at = point(at.x, wip.bottom() + px(200.));
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(
        pieces_of(cx, "graph-column-resize", hover_colour()).len(),
        1
    );
}

#[gpui::test]
fn the_resting_lines_take_no_layout_width(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, WIDE);
    let cells = widths(cx, &WIDE_CELLS);
    // The same widths as before this feature: the six columns share the centre as they did.
    let slot = w(bounds(cx, "centre-slot"));
    assert!(
        (cells.iter().sum::<f32>() + 14. - slot).abs() < 0.6,
        "{cells:?}"
    );
}

#[gpui::test]
fn each_edge_of_the_wide_layout_shows_a_two_px_accent_line_at_60_percent_under_the_pointer(
    cx: &mut TestAppContext,
) {
    let (_view, cx) = open_graph(cx, WIDE);
    check_look(cx, &WIDE_EDGES, "wide");
}

#[gpui::test]
fn each_edge_of_the_compact_layout_shows_the_same_line_under_the_pointer(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, COMPACT);
    assert!(cx.debug_bounds("graph-header").is_none());
    check_look(cx, &COMPACT_EDGES, "compact");
}

#[gpui::test]
fn while_an_edge_is_dragged_its_line_is_the_accent_colour_at_full_opacity(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, WIDE);
    for edge in WIDE_EDGES {
        let from = on_strip(cx, edge.strip);
        // Out to where the pointer is far from any strip: the line stays, on the moved edge.
        hold_and_move(cx, from, from.x + px(30.));
        let held = lines_of(cx, held_colour());
        assert_eq!(held.len(), 1, "{} held", edge.strip);
        assert!((held[0].1 - 2.).abs() < 0.01, "{}", edge.strip);
        assert!(
            lines_of(cx, hover_colour()).is_empty(),
            "{}: only one look at a time",
            edge.strip
        );
        let strip = bounds(cx, edge.strip);
        assert!(
            (held[0].0 + 1. - f32::from(strip.center().x)).abs() < 0.51,
            "{}: the line follows the edge",
            edge.strip
        );
        // Released far away from the strip: the line is gone.
        release(cx, point(from.x + px(30.), px(2.)));
        cx.simulate_mouse_move(point(px(2.), px(2.)), None, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(edge_lines(cx), 0, "{} after the release", edge.strip);
    }
}

// ---- a double-click puts the columns back -----------------------------------------------------------

/// Drags every edge in `edges`, double-clicks it, and checks that the column to its left is back at
/// its starting width and that no other column changed because of the double-click. The edge
/// between the message and what follows has no resettable column on its left (the message column
/// has no width of its own), so a double-click on it changes nothing.
fn check_double_clicks(
    cx: &mut VisualTestContext,
    edges: &[Edge],
    cells: &[&'static str],
    left_of: &[Option<usize>],
) {
    let start = widths(cx, cells);
    for (edge, left) in edges.iter().zip(left_of) {
        let at = on_strip(cx, edge.strip);
        drag_to(cx, at, at.x + px(push(edge.strip)));
        let dragged = widths(cx, cells);
        assert_ne!(dragged, start, "{} moved", edge.strip);
        let at = on_strip(cx, edge.strip);
        double_click(cx, at);
        let after = widths(cx, cells);
        match left {
            Some(i) => assert!(
                (after[*i] - start[*i]).abs() < 0.6,
                "{}: {} is {}, was {} at the start",
                edge.strip,
                cells[*i],
                after[*i],
                start[*i]
            ),
            None => assert_eq!(after, dragged, "{}: nothing is put back", edge.strip),
        }
        // Put everything back for the next edge: every column but the SHA has an edge on its
        // right, and the message column has no width.
        for other in edges {
            let at = on_strip(cx, other.strip);
            double_click(cx, at);
        }
    }
}

#[gpui::test]
fn a_double_click_on_an_edge_of_the_wide_layout_puts_back_the_column_left_of_it(
    cx: &mut TestAppContext,
) {
    let (_view, cx) = open_graph(cx, WIDE);
    // Cells: branch-tag, graph, message, author, date, sha; edges sit after the first five.
    check_double_clicks(
        cx,
        &WIDE_EDGES,
        &WIDE_CELLS,
        &[Some(0), Some(1), None, Some(3), Some(4)],
    );
}

#[gpui::test]
fn a_double_click_in_the_compact_layout_puts_back_the_column_left_of_the_edge(
    cx: &mut TestAppContext,
) {
    let (_view, cx) = open_graph(cx, COMPACT);
    check_double_clicks(
        cx,
        &COMPACT_EDGES,
        &COMPACT_CELLS,
        &[Some(0), Some(1), None],
    );
}

#[gpui::test]
fn a_double_click_on_an_edge_leaves_the_column_on_its_right_as_dragged(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, WIDE);
    // Drag the edge after the author column: the author and the date change.
    let at = on_strip(cx, AUTHOR_DATE.strip);
    drag_to(cx, at, at.x + px(25.));
    let dragged = widths(cx, &WIDE_CELLS);
    let at = on_strip(cx, AUTHOR_DATE.strip);
    double_click(cx, at);
    let after = widths(cx, &WIDE_CELLS);
    assert_ne!(after[3], dragged[3], "the author went back");
    assert_eq!(after[4], dragged[4], "the date, on its right, stays");
}

#[gpui::test]
fn a_second_press_that_goes_on_to_drag_moves_the_edge_and_does_not_reset_it(
    cx: &mut TestAppContext,
) {
    let (view, cx) = open_graph(cx, WIDE);
    let start = widths(cx, &WIDE_CELLS);
    let at = on_strip(cx, AUTHOR_DATE.strip);
    let none = Modifiers::none();
    cx.simulate_click(at, none);
    cx.simulate_event(MouseDownEvent {
        position: at,
        modifiers: none,
        button: MouseButton::Left,
        click_count: 2,
        first_mouse: false,
    });
    cx.simulate_mouse_move(at + point(px(4.), px(0.)), MouseButton::Left, none);
    let to = at + point(px(25.), px(0.));
    cx.simulate_mouse_move(to, MouseButton::Left, none);
    cx.simulate_event(MouseUpEvent {
        position: to,
        modifiers: none,
        button: MouseButton::Left,
        click_count: 2,
    });
    cx.run_until_parked();
    let after = widths(cx, &WIDE_CELLS);
    assert!(
        (after[3] - start[3] - 25.).abs() < 0.6,
        "{start:?} -> {after:?}"
    );
    assert!(saved_columns(&view, cx).author.is_some());
}

/// A second press of a double-click at `down` and its release at `up`, both counting two, after a
/// first click at `down`.
fn second_click_between(cx: &mut VisualTestContext, down: Point<Pixels>, up: Point<Pixels>) {
    let none = Modifiers::none();
    cx.simulate_click(down, none);
    cx.simulate_event(MouseDownEvent {
        position: down,
        modifiers: none,
        button: MouseButton::Left,
        click_count: 2,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        position: up,
        modifiers: none,
        button: MouseButton::Left,
        click_count: 2,
    });
    cx.run_until_parked();
}

#[gpui::test]
fn a_double_click_that_began_beside_the_strip_or_on_another_one_resets_nothing(
    cx: &mut TestAppContext,
) {
    let (view, cx) = open_graph(cx, WIDE);
    for edge in [LABELS_GRAPH, MESSAGE_AUTHOR, DATE_SHA] {
        let at = on_strip(cx, edge.strip);
        drag_to(cx, at, at.x + px(push(edge.strip)));
    }
    let moved = saved_columns(&view, cx);
    let widths_now = widths(cx, &WIDE_CELLS);
    let strip = bounds(cx, AUTHOR_DATE.strip);
    let header = bounds(cx, "graph-header");
    let y_row = bounds(cx, "graph-row-3").center().y;
    let on_strip = point(strip.center().x, y_row);
    let other = point(bounds(cx, DATE_SHA.strip).center().x, y_row);
    // Pressed on the header just right of the strip, released over the strip.
    let beside = point(strip.right() + px(6.), header.center().y);
    second_click_between(cx, beside, on_strip);
    assert_eq!(saved_columns(&view, cx), moved, "pressed beside the strip");
    // Pressed over another edge.
    second_click_between(cx, other, on_strip);
    assert_eq!(saved_columns(&view, cx), moved, "pressed on another edge");
    assert_eq!(widths(cx, &WIDE_CELLS), widths_now);
    // The control: pressed and released on the same strip resets it.
    second_click_between(cx, on_strip, on_strip);
    let after = saved_columns(&view, cx);
    assert_ne!(
        after, moved,
        "the control: a double-click on the strip resets"
    );
    // Only the column left of the edge goes back: the author, not the date.
    assert_eq!(after.author, None);
    assert_eq!(
        (after.labels, after.date, after.sha),
        (moved.labels, moved.date, moved.sha)
    );
}

#[gpui::test]
fn with_the_left_panel_collapsed_the_edges_sit_on_their_strips_and_a_drag_saves_once(
    cx: &mut TestAppContext,
) {
    for window_size in [WIDE, COMPACT] {
        let dir = TempDir::new("edges-left-collapsed");
        let (view, cx, count) = open_saving(cx, window_size, &dir);
        let before = bounds(cx, "graph-view");
        view.update(cx, |m, cx| m.set_left_panel_open(false, cx));
        cx.run_until_parked();
        let after = bounds(cx, "graph-view");
        assert!(
            after.size.width > before.size.width,
            "{window_size:?}: the centre got the room"
        );
        let edges: &[Edge] = if window_size == WIDE {
            &WIDE_EDGES
        } else {
            &COMPACT_EDGES
        };
        // The collapse itself is saved: count from there.
        pass_the_pause(cx);
        let base = writes(&count);
        // The hover line is at each strip's own x, in the wider view.
        check_look(cx, edges, "left panel collapsed");
        // And a drag still saves once, when it ends.
        let at = on_strip(cx, edges[1].strip);
        hold_and_move(cx, at, at.x + px(20.));
        pass_the_pause(cx);
        assert_eq!(writes(&count), base, "{window_size:?}: not while it moves");
        release(cx, point(at.x + px(20.), at.y));
        pass_the_pause(cx);
        assert_eq!(writes(&count), base + 1, "{window_size:?}");
        assert!(file_columns(&dir).graph.is_some(), "{window_size:?}");
    }
}

#[gpui::test]
fn a_single_click_on_an_edge_changes_nothing(cx: &mut TestAppContext) {
    let dir = TempDir::new("edges-single");
    let (view, cx, count) = open_saving(cx, WIDE, &dir);
    for edge in WIDE_EDGES {
        let at = on_strip(cx, edge.strip);
        drag_to(cx, at, at.x + px(push(edge.strip)));
    }
    pass_the_pause(cx);
    let before = widths(cx, &WIDE_CELLS);
    let saved = saved_columns(&view, cx);
    let writes_before = writes(&count);
    for edge in WIDE_EDGES {
        // One click, and two single clicks in a row (the second counts one as well).
        let at = on_strip(cx, edge.strip);
        single_click(cx, at);
        single_click(cx, at);
        assert_eq!(widths(cx, &WIDE_CELLS), before, "{}", edge.strip);
    }
    pass_the_pause(cx);
    assert_eq!(saved_columns(&view, cx), saved);
    assert_eq!(writes(&count), writes_before, "a click writes nothing");
    assert_eq!(selection(&view, cx), None, "and selects nothing");
}

// ---- what is saved, and when ------------------------------------------------------------------------

#[gpui::test]
fn nothing_is_written_while_the_pointer_moves_and_one_write_follows_the_release(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("edges-once");
    let (_view, cx, count) = open_saving(cx, WIDE, &dir);
    let from = on_strip(cx, LABELS_GRAPH.strip);
    hold_and_move(cx, from, from.x - px(30.));
    pass_the_pause(cx);
    assert_eq!(writes(&count), 0, "mid-drag, after one pause");
    cx.simulate_mouse_move(
        point(from.x - px(50.), from.y),
        MouseButton::Left,
        Modifiers::none(),
    );
    pass_the_pause(cx);
    assert_eq!(writes(&count), 0, "mid-drag, after two pauses");
    assert!(!dir.file().exists());
    // Released far from the strip.
    release(cx, point(px(900.), px(300.)));
    assert_eq!(writes(&count), 0, "the pause follows the release");
    pass_the_pause(cx);
    assert_eq!(writes(&count), 1, "once, for the whole drag");
    let columns = file_columns(&dir);
    let labels = columns.labels.expect("a saved width for the labels");
    assert!((labels - 134.).abs() < 0.6, "{labels}");
    assert!(
        columns.graph.is_some(),
        "the graph column traded width with it"
    );
}

#[gpui::test]
fn a_drag_that_changes_nothing_writes_nothing(cx: &mut TestAppContext) {
    let dir = TempDir::new("edges-nothing");
    let (_view, cx, count) = open_saving(cx, WIDE, &dir);
    let from = on_strip(cx, DATE_SHA.strip);
    // Out and back to the same place.
    hold_and_move(cx, from, from.x);
    release(cx, from);
    pass_the_pause(cx);
    assert_eq!(writes(&count), 0);
    assert!(!dir.file().exists());
}

#[gpui::test]
fn a_drag_of_the_lanes_that_ends_where_it_began_leaves_the_lanes_automatic(
    cx: &mut TestAppContext,
) {
    for edge in [LABELS_GRAPH, GRAPH_MESSAGE] {
        let dir = TempDir::new("edges-auto");
        let (view, cx, count) = open_saving(cx, WIDE, &dir);
        let from = on_strip(cx, edge.strip);
        // Out and back to the same place.
        hold_and_move(cx, from, from.x);
        release(cx, from);
        pass_the_pause(cx);
        assert_eq!(
            saved_columns(&view, cx),
            ColumnWidths::default(),
            "{}",
            edge.strip
        );
        assert_eq!(writes(&count), 0, "{}", edge.strip);
        assert!(!dir.file().exists(), "{}", edge.strip);
    }
}

#[gpui::test]
fn a_drag_that_really_moves_an_edge_and_back_to_its_start_ends_with_defaults_and_no_write(
    cx: &mut TestAppContext,
) {
    for edge in WIDE_EDGES {
        let dir = TempDir::new("edges-there-and-back");
        let (view, cx, count) = open_saving(cx, WIDE, &dir);
        let start = widths(cx, &WIDE_CELLS);
        let from = on_strip(cx, edge.strip);
        hold_and_move(cx, from, from.x + px(push(edge.strip)));
        assert_ne!(
            widths(cx, &WIDE_CELLS),
            start,
            "{}: the edge really moved",
            edge.strip
        );
        // Back to where it started, in two moves, and release there.
        let none = Modifiers::none();
        cx.simulate_mouse_move(
            point(from.x + px(push(edge.strip) / 2.), from.y),
            MouseButton::Left,
            none,
        );
        cx.simulate_mouse_move(from, MouseButton::Left, none);
        release(cx, from);
        pass_the_pause(cx);
        for (a, s) in widths(cx, &WIDE_CELLS).iter().zip(&start) {
            assert!((a - s).abs() < 0.6, "{}", edge.strip);
        }
        assert_eq!(
            saved_columns(&view, cx),
            ColumnWidths::default(),
            "{}",
            edge.strip
        );
        assert_eq!(writes(&count), 0, "{}", edge.strip);
        assert!(!dir.file().exists(), "{}", edge.strip);
    }
}

/// Where a release can be, to end a drag: over the strip that was dragged, over a row, over the
/// header, and outside the window.
fn release_places(
    cx: &mut VisualTestContext,
    strip: &'static str,
) -> Vec<(&'static str, Point<Pixels>)> {
    let strip = bounds(cx, strip);
    let row = bounds(cx, "graph-row-6");
    let window = bounds(cx, "graph-view");
    vec![
        ("over the strip", point(strip.center().x, row.center().y)),
        ("over a row", point(row.left() + px(200.), row.center().y)),
        (
            "over the header",
            point(window.left() + px(300.), window.top() + px(10.)),
        ),
        (
            "outside the window",
            point(window.right() + px(500.), window.bottom() + px(500.)),
        ),
    ]
}

#[gpui::test]
fn a_release_anywhere_ends_the_drag_and_writes_once(cx: &mut TestAppContext) {
    for place in 0..4 {
        let dir = TempDir::new("edges-release");
        let (_view, cx, count) = open_saving(cx, WIDE, &dir);
        let from = on_strip(cx, AUTHOR_DATE.strip);
        hold_and_move(cx, from, from.x + px(30.));
        let (why, at) = release_places(cx, AUTHOR_DATE.strip)[place];
        cx.simulate_mouse_move(at, MouseButton::Left, Modifiers::none());
        release(cx, at);
        assert_eq!(writes(&count), 0, "{why}: the pause comes first");
        pass_the_pause(cx);
        assert_eq!(writes(&count), 1, "{why}");
        assert!(file_columns(&dir).author.is_some(), "{why}");
        // Held no more: no full-opacity line is left.
        cx.simulate_mouse_move(point(px(2.), px(2.)), None, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(edge_lines(cx), 0, "{why}");
        // And the next drag, of another edge, starts clean and ends with one more write.
        let from = on_strip(cx, DATE_SHA.strip);
        drag_to(cx, from, from.x + px(8.));
        pass_the_pause(cx);
        assert_eq!(writes(&count), 2, "{why}");
    }
}

#[gpui::test]
fn a_double_click_saves_the_defaults_once(cx: &mut TestAppContext) {
    let dir = TempDir::new("edges-reset");
    let (view, cx, count) = open_saving(cx, WIDE, &dir);
    // The edge after the message column changes the author column alone.
    let at = on_strip(cx, MESSAGE_AUTHOR.strip);
    drag_to(cx, at, at.x - px(40.));
    pass_the_pause(cx);
    assert_eq!(writes(&count), 1);
    assert!(file_columns(&dir).author.is_some());
    let at = on_strip(cx, AUTHOR_DATE.strip);
    double_click(cx, at);
    assert_eq!(writes(&count), 1, "the pause comes first");
    pass_the_pause(cx);
    assert_eq!(writes(&count), 2, "one write for the reset");
    assert_eq!(file_columns(&dir), ColumnWidths::default());
    assert_eq!(saved_columns(&view, cx), ColumnWidths::default());
}

#[gpui::test]
fn a_width_dragged_back_to_the_default_is_saved_as_nothing(cx: &mut TestAppContext) {
    let dir = TempDir::new("edges-default");
    let (view, cx, _count) = open_saving(cx, WIDE, &dir);
    let from = on_strip(cx, DATE_SHA.strip);
    hold_and_move(cx, from, from.x + px(30.));
    // Back to where it started, then release.
    cx.simulate_mouse_move(from, MouseButton::Left, Modifiers::none());
    release(cx, from);
    let columns = saved_columns(&view, cx);
    assert_eq!(columns.date, None, "{columns:?}");
    assert_eq!(columns.sha, None, "{columns:?}");
}

#[gpui::test]
fn the_widths_are_in_the_snapshot_the_quit_writes_right_after_a_drag(cx: &mut TestAppContext) {
    let dir = TempDir::new("edges-quit");
    let (view, cx, count) = open_saving(cx, WIDE, &dir);
    let at = on_strip(cx, AUTHOR_DATE.strip);
    drag_to(cx, at, at.x + px(25.));
    // No pause has passed: the quit writes the file now.
    let outcome = view.update(cx, |m, cx| m.save_settings_now(cx));
    assert!(outcome.is_some());
    let columns = file_columns(&dir);
    assert!(
        columns.author.is_some() && columns.date.is_some(),
        "{columns:?}"
    );
    let _ = count;
}

#[gpui::test]
fn the_compact_and_the_wide_layout_keep_their_own_widths(cx: &mut TestAppContext) {
    let (view, cx) = open_graph(cx, WIDE);
    let at = on_strip(cx, DATE_SHA.strip);
    drag_to(cx, at, at.x - px(20.));
    let wide = saved_columns(&view, cx);
    assert!(wide.date.is_some() && wide.sha.is_some());
    assert_eq!(wide.meta, None);
    cx.simulate_resize(size(px(COMPACT.0), px(COMPACT.1)));
    cx.run_until_parked();
    let at = on_strip(cx, COMPACT_EDGES[2].strip);
    drag_to(cx, at, at.x - px(30.));
    let both = saved_columns(&view, cx);
    assert!(both.meta.is_some());
    assert_eq!(
        (both.date, both.sha),
        (wide.date, wide.sha),
        "the wide widths stay"
    );
    // The edge before the compact date column has no column of its own on its left (the message
    // column), so a double-click there puts nothing back.
    let at = on_strip(cx, COMPACT_EDGES[2].strip);
    double_click(cx, at);
    assert_eq!(saved_columns(&view, cx), both);
    // And a reset in the wide layout puts back the date column (left of the edge) and leaves the
    // SHA and the compact one.
    cx.simulate_resize(size(px(WIDE.0), px(WIDE.1)));
    cx.run_until_parked();
    let at = on_strip(cx, DATE_SHA.strip);
    double_click(cx, at);
    let last = saved_columns(&view, cx);
    assert_eq!((last.date, last.sha), (None, wide.sha));
    assert!(last.meta.is_some(), "the compact width stays");
}

// ---- what a strip does to what lies under it ---------------------------------------------------------

#[gpui::test]
fn a_click_on_an_edge_selects_no_row_and_the_wheel_over_it_scrolls(cx: &mut TestAppContext) {
    for window_size in [WIDE, COMPACT] {
        let (view, cx) = open_graph(cx, window_size);
        let at = on_strip(cx, GRAPH_MESSAGE.strip);
        single_click(cx, at);
        double_click(cx, at);
        assert_eq!(selection(&view, cx), None, "{window_size:?}");
        let over = on_strip(cx, GRAPH_MESSAGE.strip);
        cx.simulate_event(ScrollEvent {
            position: over,
            delta: ScrollDelta::Pixels(point(px(0.), px(-200.))),
            ..Default::default()
        });
        cx.run_until_parked();
        let graph = graph(&view, cx);
        assert!(
            graph.read_with(cx, |g, _| g.scroll_top()) > 0.,
            "{window_size:?}"
        );
    }
}

#[gpui::test]
fn the_drag_goes_on_outside_the_strip_and_the_window(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, WIDE);
    let slot = bounds(cx, "centre-slot");
    let from = on_strip(cx, GRAPH_MESSAGE.strip);
    let before = widths(cx, &WIDE_CELLS);
    // Far to the right of the window, and off the bottom of it.
    drag_to(cx, from, slot.right() + px(900.));
    let after = widths(cx, &WIDE_CELLS);
    assert!(after[1] > before[1], "{before:?} -> {after:?}");
    assert_eq!(edge_lines(cx), 0);
}
