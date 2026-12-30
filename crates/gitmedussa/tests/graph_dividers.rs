//! The dividers between the columns of the graph view: every one can be dragged, from the header
//! and from anywhere along its line in the list, and no column can be dragged to nothing. On
//! GPUI's test platform; everything is read from painted bounds.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use common::*;
use gitmedussa::{
    open_main_window_with_loader, GraphView, MainView, Selection, Session, StartState,
};
use gitmedussa_core::{CommitBatchBuilder, CommitGraph, LoadEvent};
use gpui::{
    point, px, size, Bounds, Entity, Modifiers, MouseButton, Pixels, ScrollDelta, ScrollEvent,
    TestAppContext,
};
use std::path::PathBuf;
use std::rc::Rc;

/// The space kept at the right of every row.
const RIGHT_PAD: f32 = 14.;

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

const WIDE: (f32, f32) = (1800., 900.);
/// 1200 less the default panels (210 and 330) leaves a centre of 660, under the 734 that six
/// columns need.
const COMPACT: (f32, f32) = (1200., 800.);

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

/// One divider: the strip that grabs it and the cells on its two sides.
#[derive(Clone, Copy)]
struct Divider {
    strip: &'static str,
    left: &'static str,
    right: &'static str,
}

const LABELS_GRAPH: Divider = Divider {
    strip: "graph-divider-labels-graph",
    left: "graph-header-branch-tag",
    right: "graph-header-graph",
};
const GRAPH_MESSAGE: Divider = Divider {
    strip: "graph-column-resize",
    left: "graph-header-graph",
    right: "graph-header-message",
};
const MESSAGE_AUTHOR: Divider = Divider {
    strip: "graph-divider-message-author",
    left: "graph-header-message",
    right: "graph-header-author",
};
const AUTHOR_DATE: Divider = Divider {
    strip: "graph-divider-author-date",
    left: "graph-header-author",
    right: "graph-header-date",
};
const DATE_SHA: Divider = Divider {
    strip: "graph-divider-date-sha",
    left: "graph-header-date",
    right: "graph-header-sha",
};
const WIDE_DIVIDERS: [Divider; 5] = [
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
/// The least each wide column keeps, in the order of [`WIDE_CELLS`].
const WIDE_MINS: [f32; 6] = [40., 72., 160., 72., 56., 58.];

const C_LABELS_GRAPH: Divider = Divider {
    strip: "graph-divider-labels-graph",
    left: "graph-row-3-labels",
    right: "graph-row-3-graph",
};
const C_GRAPH_MESSAGE: Divider = Divider {
    strip: "graph-column-resize",
    left: "graph-row-3-graph",
    right: "graph-row-3-message",
};
const C_MESSAGE_META: Divider = Divider {
    strip: "graph-divider-message-meta",
    left: "graph-row-3-message",
    right: "graph-row-3-meta",
};
const COMPACT_CELLS: [&str; 4] = [
    "graph-row-3-labels",
    "graph-row-3-graph",
    "graph-row-3-message",
    "graph-row-3-meta",
];

#[derive(Clone, Copy, Debug)]
enum Grab {
    /// A point of the strip at the height of the header (wide layout only).
    Header,
    /// A point of the strip at the height of row 3 of the list.
    Body,
}

fn grab_point(cx: &mut VisualTestContext, strip: &'static str, from: Grab) -> gpui::Point<Pixels> {
    let strip = bounds(cx, strip);
    let y = match from {
        Grab::Header => bounds(cx, "graph-header").center().y,
        Grab::Body => bounds(cx, "graph-row-3").center().y,
    };
    point(strip.center().x, y)
}

/// Presses at `from`, moves a little to start the drag, moves to `to_x` and releases.
fn drag_to(cx: &mut VisualTestContext, from: gpui::Point<Pixels>, to_x: Pixels) {
    let none = Modifiers::none();
    cx.simulate_mouse_down(from, MouseButton::Left, none);
    cx.simulate_mouse_move(from + point(px(4.), px(0.)), MouseButton::Left, none);
    cx.simulate_mouse_move(point(to_x, from.y), MouseButton::Left, none);
    cx.simulate_mouse_up(point(to_x, from.y), MouseButton::Left, none);
    cx.run_until_parked();
}

fn widths(cx: &mut VisualTestContext, cells: &[&'static str]) -> Vec<f32> {
    cells.iter().map(|c| w(bounds(cx, c))).collect()
}

/// Drags `divider` by `delta` pixels and checks that its two neighbours traded `delta` and that
/// no other column moved.
fn check_drag(
    cx: &mut VisualTestContext,
    cells: &[&'static str],
    divider: Divider,
    from: Grab,
    delta: f32,
) {
    let before = widths(cx, cells);
    let at = grab_point(cx, divider.strip, from);
    drag_to(cx, at, at.x + px(delta));
    let after = widths(cx, cells);
    let li = cells.iter().position(|c| *c == divider.left).unwrap();
    let ri = cells.iter().position(|c| *c == divider.right).unwrap();
    for (i, (b, a)) in before.iter().zip(&after).enumerate() {
        let want = if i == li {
            b + delta
        } else if i == ri {
            b - delta
        } else {
            *b
        };
        assert!(
            (a - want).abs() < 0.6,
            "{} dragged {delta} from {from:?}: column {} is {a}, wanted {want} ({before:?} -> {after:?})",
            divider.strip,
            cells[i]
        );
    }
}

// ---- every divider drags, from the header and from the list -------------------------------------

#[gpui::test]
fn each_divider_of_the_wide_layout_drags_from_the_header(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, WIDE);
    check_drag(cx, &WIDE_CELLS, LABELS_GRAPH, Grab::Header, -30.);
    check_drag(cx, &WIDE_CELLS, GRAPH_MESSAGE, Grab::Header, 40.);
    check_drag(cx, &WIDE_CELLS, MESSAGE_AUTHOR, Grab::Header, -40.);
    check_drag(cx, &WIDE_CELLS, AUTHOR_DATE, Grab::Header, 20.);
    check_drag(cx, &WIDE_CELLS, DATE_SHA, Grab::Header, -20.);
}

#[gpui::test]
fn each_divider_of_the_wide_layout_drags_from_a_body_row(cx: &mut TestAppContext) {
    let (view, cx) = open_graph(cx, WIDE);
    check_drag(cx, &WIDE_CELLS, LABELS_GRAPH, Grab::Body, -30.);
    check_drag(cx, &WIDE_CELLS, GRAPH_MESSAGE, Grab::Body, 40.);
    check_drag(cx, &WIDE_CELLS, MESSAGE_AUTHOR, Grab::Body, -40.);
    check_drag(cx, &WIDE_CELLS, AUTHOR_DATE, Grab::Body, 20.);
    check_drag(cx, &WIDE_CELLS, DATE_SHA, Grab::Body, -20.);
    assert_eq!(
        selection(&view, cx),
        None,
        "a drag does not select the row under it"
    );
}

#[gpui::test]
fn each_divider_of_the_compact_layout_drags_from_a_body_row(cx: &mut TestAppContext) {
    let (view, cx) = open_graph(cx, COMPACT);
    assert!(
        cx.debug_bounds("graph-header").is_none(),
        "compact has no header"
    );
    check_drag(cx, &COMPACT_CELLS, C_LABELS_GRAPH, Grab::Body, -30.);
    check_drag(cx, &COMPACT_CELLS, C_GRAPH_MESSAGE, Grab::Body, 40.);
    check_drag(cx, &COMPACT_CELLS, C_MESSAGE_META, Grab::Body, -40.);
    assert_eq!(selection(&view, cx), None);
}

#[gpui::test]
fn the_rows_follow_the_dragged_columns(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, WIDE);
    let at = grab_point(cx, AUTHOR_DATE.strip, Grab::Body);
    drag_to(cx, at, at.x + px(25.));
    assert_eq!(w(bounds(cx, "graph-row-3-author")), 157.);
    assert_eq!(w(bounds(cx, "graph-header-author")), 157.);
    assert_eq!(w(bounds(cx, "graph-row-3-date")), 79.);
}

// ---- the hit areas -----------------------------------------------------------------------------

#[gpui::test]
fn a_strip_spans_the_whole_height_of_the_view_and_is_narrow(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, WIDE);
    let view = bounds(cx, "graph-view");
    for d in WIDE_DIVIDERS {
        let strip = bounds(cx, d.strip);
        assert_eq!(strip.top(), view.top(), "{}", d.strip);
        assert_eq!(strip.bottom(), view.bottom(), "{}", d.strip);
        assert!(w(strip) <= 8., "{} is {} wide", d.strip, w(strip));
        let line = bounds(cx, d.right).left();
        assert!((strip.center().x - line).abs() <= px(1.), "{}", d.strip);
    }
    let (_view, cx) = open_graph(cx, COMPACT);
    let view = bounds(cx, "graph-view");
    for d in [C_LABELS_GRAPH, C_GRAPH_MESSAGE, C_MESSAGE_META] {
        let strip = bounds(cx, d.strip);
        assert_eq!(strip.top(), view.top(), "{}", d.strip);
        assert_eq!(strip.bottom(), view.bottom(), "{}", d.strip);
    }
}

#[gpui::test]
fn a_click_beside_a_divider_still_selects_the_row_and_one_on_it_does_not(cx: &mut TestAppContext) {
    for window_size in [WIDE, COMPACT] {
        let (view, cx) = open_graph(cx, window_size);
        let strip = bounds(cx, GRAPH_MESSAGE.strip);
        let y = bounds(cx, "graph-row-3").center().y;
        // Just outside the strip, on both sides.
        for x in [strip.left() - px(2.), strip.right() + px(2.)] {
            cx.simulate_click(point(x, y), Modifiers::none());
            cx.run_until_parked();
            assert_eq!(
                selection(&view, cx),
                Some(Selection::Commit(3)),
                "{window_size:?} {x:?}"
            );
            let graph = graph(&view, cx);
            cx.update(|window, cx| {
                graph.update(cx, |g, cx| g.select_commit_row(5, window, cx));
            });
            cx.run_until_parked();
        }
        // On the line itself the press belongs to the divider.
        let graph = graph(&view, cx);
        cx.update(|window, cx| {
            graph.update(cx, |g, cx| g.select_commit_row(7, window, cx));
        });
        cx.run_until_parked();
        cx.simulate_click(point(strip.center().x, y), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(
            selection(&view, cx),
            Some(Selection::Commit(7)),
            "{window_size:?}"
        );
    }
}

#[gpui::test]
fn the_wheel_over_a_divider_still_scrolls_the_list(cx: &mut TestAppContext) {
    let (view, cx) = open_graph(cx, WIDE);
    let at = grab_point(cx, GRAPH_MESSAGE.strip, Grab::Body);
    cx.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(0.), px(-200.))),
        ..Default::default()
    });
    cx.run_until_parked();
    let graph = graph(&view, cx);
    assert!(graph.read_with(cx, |g, _| g.scroll_top()) > 0.);
}

// ---- the limits --------------------------------------------------------------------------------

fn assert_limits(cx: &mut VisualTestContext, cells: &[&'static str], mins: &[f32], why: &str) {
    let slot = bounds(cx, "centre-slot");
    let ws = widths(cx, cells);
    for ((cell, width), min) in cells.iter().zip(&ws).zip(mins) {
        assert!(
            *width >= *min - 0.01,
            "{why}: {cell} is {width}, less than {min}"
        );
        let b = bounds(cx, cell);
        assert!(
            b.left() >= slot.left() - px(0.5),
            "{why}: {cell} {b:?} left of {slot:?}"
        );
        assert!(
            b.right() <= slot.right() - px(RIGHT_PAD) + px(0.5),
            "{why}: {cell} {b:?} runs past {slot:?}"
        );
    }
    let total: f32 = ws.iter().sum();
    assert!(
        (total + RIGHT_PAD - w(slot)).abs() < 0.6,
        "{why}: {ws:?} in {}",
        w(slot)
    );
}

#[gpui::test]
fn no_wide_column_can_be_dragged_to_nothing_or_off_the_window(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, WIDE);
    let slot = bounds(cx, "centre-slot");
    for d in WIDE_DIVIDERS {
        for from in [Grab::Header, Grab::Body] {
            for to in [slot.left() - px(500.), slot.right() + px(500.)] {
                let at = grab_point(cx, d.strip, from);
                drag_to(cx, at, to);
                assert_limits(
                    cx,
                    &WIDE_CELLS,
                    &WIDE_MINS,
                    &format!("{} {from:?} to {to:?}", d.strip),
                );
            }
        }
    }
}

#[gpui::test]
fn no_compact_column_can_be_dragged_to_nothing_or_off_the_window(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, COMPACT);
    let slot = bounds(cx, "centre-slot");
    let mins = [40., 72., 160., 56.];
    for d in [C_LABELS_GRAPH, C_GRAPH_MESSAGE, C_MESSAGE_META] {
        for to in [slot.left() - px(500.), slot.right() + px(500.)] {
            let at = grab_point(cx, d.strip, Grab::Body);
            drag_to(cx, at, to);
            assert_limits(cx, &COMPACT_CELLS, &mins, &format!("{} to {to:?}", d.strip));
        }
    }
}

#[gpui::test]
fn dragged_widths_are_kept_when_the_layout_changes_and_comes_back(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, WIDE);
    let at = grab_point(cx, AUTHOR_DATE.strip, Grab::Header);
    drag_to(cx, at, at.x + px(25.));
    cx.simulate_resize(size(px(COMPACT.0), px(COMPACT.1)));
    cx.run_until_parked();
    assert!(cx.debug_bounds("graph-header").is_none());
    cx.simulate_resize(size(px(WIDE.0), px(WIDE.1)));
    cx.run_until_parked();
    assert_eq!(w(bounds(cx, "graph-header-author")), 157.);
}

#[gpui::test]
fn dragged_widths_are_kept_when_another_repository_is_opened(cx: &mut TestAppContext) {
    // The second repository's load: its sender is kept to feed it.
    let next = Rc::new(std::cell::RefCell::new(None));
    let kept = next.clone();
    let (tx, session) = Session::injected();
    tx.unbounded_send(LoadEvent::Opened(info(true, CommitGraph::Single)))
        .unwrap();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(
        &mut CommitBatchBuilder::new(),
        0,
        500,
        500,
    )))
    .unwrap();
    let window = common::open_now(cx, |cx| {
        open_main_window_with_loader(
            StartState::Repository(PathBuf::from("projects").join("lumen-notes")),
            Some(session),
            Rc::new(move |_, _| {
                let (tx, session) = Session::injected();
                *kept.borrow_mut() = Some(tx);
                session
            }),
            cx,
        )
    });
    let view = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(size(px(WIDE.0), px(WIDE.1)));
    cx.run_until_parked();
    let at = grab_point(cx, AUTHOR_DATE.strip, Grab::Header);
    drag_to(cx, at, at.x + px(25.));
    assert_eq!(w(bounds(cx, "graph-header-author")), 157.);
    view.update(cx, |m, cx| {
        m.open_repository(PathBuf::from("projects").join("other"), cx)
    });
    cx.run_until_parked();
    let tx2 = next
        .borrow_mut()
        .take()
        .expect("the other repository is loaded");
    tx2.unbounded_send(LoadEvent::Opened(info(true, CommitGraph::Single)))
        .unwrap();
    tx2.unbounded_send(LoadEvent::Commits(chain_batch(
        &mut CommitBatchBuilder::new(),
        0,
        500,
        500,
    )))
    .unwrap();
    cx.run_until_parked();
    assert_eq!(w(bounds(cx, "graph-header-author")), 157.);
    drop((tx, tx2));
}

// ---- the SHA cell never wraps -----------------------------------------------------------------

/// The height of a one-line cell of the row: the date next to the SHA, which is 12 px, never wraps
/// and is at least as tall as one line of the 11.5 px SHA.
fn one_line(cx: &mut VisualTestContext) -> Pixels {
    bounds(cx, "graph-row-3-date").size.height
}

#[gpui::test]
fn the_sha_cell_is_one_line_at_its_default_width(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, WIDE);
    assert_eq!(w(bounds(cx, "graph-row-3-sha")), 68.);
    let line = one_line(cx);
    assert!(bounds(cx, "graph-row-3-sha").size.height <= line);
}

#[gpui::test]
fn a_narrowed_sha_column_is_still_one_line(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, WIDE);
    let at = grab_point(cx, DATE_SHA.strip, Grab::Body);
    drag_to(cx, at, at.x + px(500.));
    assert_eq!(w(bounds(cx, "graph-row-3-sha")), 58.);
    let line = one_line(cx);
    let sha = bounds(cx, "graph-row-3-sha");
    assert!(
        sha.size.height <= line,
        "{sha:?} against a line of {line:?}"
    );
}
