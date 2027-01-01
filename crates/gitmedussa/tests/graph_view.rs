//! The graph view's frame: header, work-tree row, virtualised commit rows. On GPUI's test
//! platform, with histories built in memory and injected through the session's sender.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use common::*;
use gitmedussa::{
    GraphView, MainView, Session, StartLoad, StartState, open_main_window_with_loader,
};
use gitmedussa_core::{CommitBatchBuilder, CommitGraph, LoadEvent};
use gpui::{Bounds, Entity, Pixels, TestAppContext};
use std::path::PathBuf;
use std::rc::Rc;

const ROW_H: f32 = 34.;

fn nothing_else() -> StartLoad {
    Rc::new(|_, _| Session::injected().1)
}

/// A window with the graph view showing an injected load made of `events`.
fn open_graph(
    cx: &mut TestAppContext,
    events: Vec<LoadEvent<gitmedussa_core::CommitBatch>>,
) -> (Entity<MainView>, &mut VisualTestContext) {
    let (tx, session) = Session::injected();
    let work_tree = has_work_tree(&events);
    for event in events {
        tx.unbounded_send(event).unwrap();
    }
    // Keep the sender alive: a closed channel without a final event is a failure.
    std::mem::forget(tx);
    let window = common::open_now(cx, |cx| {
        open_main_window_with_loader(
            StartState::Repository(PathBuf::from("projects").join("lumen-notes")),
            Some(session),
            nothing_else(),
            cx,
        )
    });
    let view = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    if work_tree {
        let graph = view.read_with(cx, |m, _| m.graph().unwrap());
        show_dirty(&graph, cx);
    }
    (view, cx)
}

/// `commits` commits in one batch, `Opened` first; `work_tree` false makes a bare repository.
fn history(commits: u32, work_tree: bool) -> Vec<LoadEvent<gitmedussa_core::CommitBatch>> {
    let mut builder = CommitBatchBuilder::new();
    vec![
        LoadEvent::Opened(info(work_tree, CommitGraph::Single)),
        LoadEvent::Commits(chain_batch(&mut builder, 0, commits, commits)),
    ]
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is not drawn"))
}

fn row_selector(row: u32) -> &'static str {
    leak(format!("graph-row-{row}"))
}

fn drawn_rows(cx: &mut VisualTestContext, up_to: u32) -> Vec<u32> {
    (0..up_to)
        .filter(|&n| cx.debug_bounds(row_selector(n)).is_some())
        .collect()
}

fn px_of(value: Pixels) -> f32 {
    f32::from(value)
}

#[gpui::test]
fn the_graph_view_fills_the_centre_slot(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, history(50, true));
    let slot = bounds(cx, "centre-slot");
    let graph = bounds(cx, "graph-view");
    assert_eq!(graph, slot);
}

#[gpui::test]
fn the_header_names_the_six_columns_left_to_right(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, history(50, true));
    // The header is drawn only when the centre is wide enough for six columns.
    cx.simulate_resize(gpui::size(gpui::px(1800.), gpui::px(900.)));
    cx.run_until_parked();
    let names = [
        "graph-header-branch-tag",
        "graph-header-graph",
        "graph-header-message",
        "graph-header-author",
        "graph-header-date",
        "graph-header-sha",
    ];
    let cells: Vec<Bounds<Pixels>> = names.iter().map(|n| bounds(cx, n)).collect();
    for pair in cells.windows(2) {
        assert!(
            pair[0].right() <= pair[1].left() + gpui::px(0.5),
            "{pair:?}"
        );
    }
    let header = bounds(cx, "graph-header");
    assert_eq!(px_of(header.size.height), 30.);
    assert_eq!(px_of(cells[0].size.width), 184., "branch and tag column");
    assert_eq!(px_of(cells[3].size.width), 132., "author column");
    assert_eq!(px_of(cells[4].size.width), 104., "date column");
    assert_eq!(px_of(cells[5].size.width), 68., "sha column");
    // The list starts right under the header.
    let list = bounds(cx, "graph-list");
    assert_eq!(list.top(), header.bottom());
}

#[gpui::test]
fn the_work_tree_row_comes_first_and_the_commits_follow_it(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, history(50, true));
    let wip = bounds(cx, "wip-row");
    let first = bounds(cx, "graph-row-0");
    let list = bounds(cx, "graph-list");
    assert_eq!(wip.top(), list.top());
    assert_eq!(px_of(wip.size.height), ROW_H);
    assert_eq!(first.top(), wip.bottom());
    assert_eq!(px_of(first.size.height), ROW_H);
    let second = bounds(cx, "graph-row-1");
    assert_eq!(second.top(), first.bottom());
}

#[gpui::test]
fn a_bare_repository_has_no_work_tree_row(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, history(50, false));
    assert!(cx.debug_bounds("wip-row").is_none());
    let list = bounds(cx, "graph-list");
    assert_eq!(bounds(cx, "graph-row-0").top(), list.top());
}

#[gpui::test]
fn rows_arriving_before_the_repository_is_known_show_no_work_tree_row(cx: &mut TestAppContext) {
    let mut events = history(10, true);
    events.remove(0);
    let (_view, cx) = open_graph(cx, events);
    assert!(cx.debug_bounds("wip-row").is_none());
    assert!(cx.debug_bounds("graph-row-0").is_some());
}

#[gpui::test]
fn only_the_visible_rows_are_built(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, history(20_000, true));
    let drawn = drawn_rows(cx, 20_000);
    assert!(!drawn.is_empty());
    assert_eq!(drawn[0], 0);
    let list = bounds(cx, "graph-list");
    let visible = (px_of(list.size.height) / ROW_H).ceil() as usize;
    assert!(
        drawn.len() <= visible + 1,
        "{} rows for {} visible",
        drawn.len(),
        visible
    );
    assert!(drawn.len() >= visible - 2);
}

#[gpui::test]
fn the_graph_column_is_between_the_label_column_and_the_message(cx: &mut TestAppContext) {
    let (_view, cx) = open_graph(cx, history(50, true));
    let row = bounds(cx, "graph-row-3");
    let graph_cell = bounds(cx, "graph-row-3-graph");
    let message = bounds(cx, "graph-row-3-message");
    assert_eq!(px_of(graph_cell.left() - row.left()), 184.);
    assert_eq!(message.left(), graph_cell.right());
    assert_eq!(px_of(graph_cell.size.height), ROW_H);
    // A straight history has one lane: the column takes its minimum width.
    assert_eq!(px_of(graph_cell.size.width), 72.);
}

#[gpui::test]
fn the_row_count_and_the_load_state_are_readable_from_the_view(cx: &mut TestAppContext) {
    let (view, cx) = open_graph(cx, history(50, true));
    let graph: Entity<GraphView> = view.read_with(cx, |m, _| m.graph().unwrap());
    graph.read_with(cx, |g, _| {
        assert_eq!(g.row_count(), 50);
        assert!(!g.load_finished());
    });
}
