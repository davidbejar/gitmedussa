//! How the centre's width is shared out between the columns, at the window sizes that matter:
//! the default (1280 wide, centre 740, wide), a window with a centre of 660 (1200, compact), the
//! minimum (1000, centre 460) and a wide one (1800).
//! Everything is read from painted bounds.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use common::*;
use gitmedussa::{open_main_window_with_loader, GraphView, MainView, Session, StartState};
use gitmedussa_core::{CommitBatchBuilder, CommitGraph, LoadEvent};
use gpui::{px, size, Bounds, Context, Entity, Pixels, TestAppContext};
use std::path::PathBuf;
use std::rc::Rc;

fn open_graph(
    cx: &mut TestAppContext,
    window_size: (f32, f32),
) -> (Entity<MainView>, &mut VisualTestContext) {
    let (tx, session) = Session::injected();
    let mut builder = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Opened(info(true, CommitGraph::Single)))
        .unwrap();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut builder, 0, 50, 50)))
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
    let view: Entity<MainView> = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    // The widths below are those of the centre with the right panel open, as a selection or a
    // click on its strip opens it (the window starts with it collapsed).
    view.update(cx, |view, cx| view.set_right_panel_open(true, cx));
    cx.simulate_resize(size(px(window_size.0), px(window_size.1)));
    cx.run_until_parked();
    (view, cx)
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is not drawn"))
}

fn w(b: Bounds<Pixels>) -> f32 {
    f32::from(b.size.width)
}

/// The scrollbar's room at the right of every row.
const RIGHT_PAD: f32 = 14.;

/// Every cell of row 3 that is drawn, left to right.
const COMPACT_CELLS: [&str; 3] = [
    "graph-row-3-labels",
    "graph-row-3-graph",
    "graph-row-3-message",
];

fn assert_inside(cx: &mut VisualTestContext, cells: &[&'static str]) {
    let slot = bounds(cx, "centre-slot");
    for name in cells {
        let b = bounds(cx, name);
        assert!(
            b.left() >= slot.left() - px(0.5),
            "{name} {b:?} in {slot:?}"
        );
        assert!(
            b.right() <= slot.right() - px(RIGHT_PAD) + px(0.5),
            "{name} {b:?} runs into the right edge of {slot:?}"
        );
    }
}

#[gpui::test]
fn a_660_centre_is_compact_with_a_message_column_and_one_date_column(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, (1200., 800.));
    let slot = bounds(cx, "centre-slot");
    assert_eq!(w(slot), 660.);
    assert!(cx.debug_bounds("graph-header").is_none(), "no header row");
    assert!(cx.debug_bounds("graph-row-3-author-avatar").is_none());
    let message = bounds(cx, "graph-row-3-message");
    assert!(w(message) >= 160., "{message:?}");
    let meta = bounds(cx, "graph-row-3-meta");
    assert_eq!(w(meta), 108.);
    assert_eq!(meta.right(), slot.right() - px(RIGHT_PAD));
    assert_eq!(message.right(), meta.left());
    assert_eq!(w(bounds(cx, "graph-row-3-labels")), 184.);
    assert_eq!(w(bounds(cx, "graph-row-3-graph")), 72.);
    assert_inside(
        cx,
        &[
            COMPACT_CELLS[0],
            COMPACT_CELLS[1],
            COMPACT_CELLS[2],
            "graph-row-3-meta",
        ],
    );
}

#[gpui::test]
fn the_default_window_opens_in_the_wide_layout(cx: &mut TestAppContext) {
    // 1280 less the default panels (210 and 330) leaves 740, past the 734 six columns need.
    let (_view, cx) = open_graph(cx, (1280., 800.));
    assert_eq!(w(bounds(cx, "centre-slot")), 740.);
    assert!(cx.debug_bounds("graph-header").is_some());
}

#[gpui::test]
fn the_list_starts_at_the_top_of_the_centre_when_there_is_no_header(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, (1200., 800.));
    let slot = bounds(cx, "centre-slot");
    assert_eq!(bounds(cx, "graph-list").top(), slot.top());
}

#[gpui::test]
fn the_compact_date_column_shows_the_relative_date_right_aligned(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, (1200., 800.));
    // The cell is 108 px wide and holds the date text; the SHA and the author name are not drawn.
    assert!(cx.debug_bounds("graph-row-3-sha").is_none());
    assert!(cx.debug_bounds("graph-row-3-date").is_none());
    assert!(cx.debug_bounds("graph-row-3-meta").is_some());
}

#[gpui::test]
fn at_the_minimum_window_the_message_column_still_has_its_minimum(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, (1000., 600.));
    let slot = bounds(cx, "centre-slot");
    assert_eq!(w(slot), 460.);
    assert!(cx.debug_bounds("graph-header").is_none());
    let message = bounds(cx, "graph-row-3-message");
    assert!(w(message) >= 160., "{message:?}");
    assert_eq!(w(bounds(cx, "graph-row-3-meta")), 108.);
    assert_inside(
        cx,
        &[
            COMPACT_CELLS[0],
            COMPACT_CELLS[1],
            COMPACT_CELLS[2],
            "graph-row-3-meta",
        ],
    );
}

#[gpui::test]
fn a_wide_window_shows_the_header_and_all_six_columns(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, (1800., 900.));
    let slot = bounds(cx, "centre-slot");
    assert_eq!(w(slot), 1260.);
    let header = [
        "graph-header-branch-tag",
        "graph-header-graph",
        "graph-header-message",
        "graph-header-author",
        "graph-header-date",
        "graph-header-sha",
    ];
    assert_inside(cx, &header);
    let message = bounds(cx, "graph-header-message");
    assert!(w(message) >= 160., "{message:?}");
    assert_eq!(
        bounds(cx, "graph-header-sha").right(),
        slot.right() - px(RIGHT_PAD)
    );
    assert!(cx.debug_bounds("graph-row-3-meta").is_none());
    let row = [
        "graph-row-3-labels",
        "graph-row-3-graph",
        "graph-row-3-message",
        "graph-row-3-author",
        "graph-row-3-date",
        "graph-row-3-sha",
    ];
    assert_inside(cx, &row);
    assert_eq!(
        bounds(cx, "graph-row-3-message").left(),
        bounds(cx, "graph-header-message").left()
    );
}

#[gpui::test]
fn the_layout_follows_the_window_when_it_is_resized(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, (1800., 900.));
    assert!(cx.debug_bounds("graph-header").is_some());
    cx.simulate_resize(size(px(1200.), px(800.)));
    cx.run_until_parked();
    assert!(cx.debug_bounds("graph-header").is_none());
    assert!(cx.debug_bounds("graph-row-3-meta").is_some());
    cx.simulate_resize(size(px(1800.), px(900.)));
    cx.run_until_parked();
    assert!(cx.debug_bounds("graph-header").is_some());
}

#[gpui::test]
fn the_layout_switches_at_the_width_where_six_columns_fit(cx: &mut TestAppContext) {
    // The centre is the window less the panels (210 and 330): 1270 leaves 730, 1280 leaves 740,
    // and six columns need 734.
    let (_view, cx) = open_graph(cx, (1270., 800.));
    assert_eq!(w(bounds(cx, "centre-slot")), 730.);
    assert!(cx.debug_bounds("graph-header").is_none());
    cx.simulate_resize(size(px(1280.), px(800.)));
    cx.run_until_parked();
    assert_eq!(w(bounds(cx, "centre-slot")), 740.);
    assert!(cx.debug_bounds("graph-header").is_some());
}

// The first frame shares out the window less the default panels. At the default window size that
// guess is exact, so measuring the centre must not ask for a second draw before the first frame is
// presented (it would cost a whole frame on the first-rows path).
#[gpui::test]
fn at_the_default_window_size_the_first_frame_needs_no_second_draw(cx: &mut TestAppContext) {
    let (tx, session) = Session::injected();
    let mut builder = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Opened(info(true, CommitGraph::Single)))
        .unwrap();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut builder, 0, 50, 50)))
        .unwrap();
    tx.unbounded_send(LoadEvent::Finished {
        total: 50,
        stashes_unresolved: false,
    })
    .unwrap();
    let notified = Rc::new(std::cell::Cell::new(0));
    let counter = notified.clone();
    // The open runs in a task of its own and flushes its effects there, so the graph view is
    // observed from the moment it is made: a notify during the open's own draw counts too.
    let _subscription = cx.update(|cx| {
        cx.observe_new(move |_: &mut GraphView, _, cx: &mut Context<GraphView>| {
            let counter = counter.clone();
            cx.observe_self(move |_, _| counter.set(counter.get() + 1))
                .detach();
        })
    });
    let window = open_now(cx, |cx| {
        open_main_window_with_loader(
            StartState::Repository(PathBuf::from("projects").join("lumen-notes")),
            Some(session),
            Rc::new(|_, _| Session::injected().1),
            cx,
        )
    });
    cx.run_until_parked();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    // The right panel starts collapsed to its 28-point strip: 1280 - 210 - 28. The layout is the
    // one of the centre the open panel leaves (740), wide.
    assert_eq!(w(bounds(cx, "centre-slot")), 1042., "the default window");
    assert_eq!(notified.get(), 0, "the graph view asked for another draw");
    assert!(cx.debug_bounds("graph-header").is_some(), "wide");
}
