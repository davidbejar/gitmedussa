//! The uncommitted-changes row of the graph: it exists only for a dirty work tree, it is the
//! virtual first row (no commit data moves), and selection, keys, jumps and scrolling stay
//! correct when it comes and goes. On GPUI's test platform.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use common::*;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{
    open_main_window_with_loader, GraphView, MainView, Selection, SelectionChanged, Session,
    StartState, UncommittedSummary,
};
use gitmedussa_core::{CommitBatch, CommitBatchBuilder, CommitGraph, LoadEvent, Operation};
use gpui::{Bounds, Entity, Modifiers, Pixels, TestAppContext};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

type Tx = UnboundedSender<LoadEvent<CommitBatch>>;

fn open(cx: &mut TestAppContext, commits: u32) -> (Entity<GraphView>, &mut VisualTestContext, Tx) {
    cx.update(gitmedussa::bind_graph_keys);
    let (tx, session) = Session::injected();
    let mut builder = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Opened(info(true, CommitGraph::Single)))
        .unwrap();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(
        &mut builder,
        0,
        commits,
        commits,
    )))
    .unwrap();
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

fn set(graph: &Entity<GraphView>, cx: &mut VisualTestContext, summary: Option<UncommittedSummary>) {
    graph.update(cx, |g, cx| g.set_uncommitted(summary, cx));
    cx.run_until_parked();
}

fn present(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    cx.debug_bounds(selector).is_some()
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is not drawn"))
}

fn row(n: u32) -> &'static str {
    leak(format!("graph-row-{n}"))
}

fn selection(graph: &Entity<GraphView>, cx: &mut VisualTestContext) -> Option<Selection> {
    graph.read_with(cx, |g, _| g.selection())
}

#[gpui::test]
fn there_is_no_row_until_a_dirty_state_is_set_and_none_when_it_is_clean(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, 50);
    assert!(!present(cx, "wip-row"), "no state read yet");
    assert!(!graph.read_with(cx, |g, _| g.has_wip_row()));
    set(&graph, cx, Some(dirty(Some(0))));
    assert!(present(cx, "wip-row"));
    assert!(graph.read_with(cx, |g, _| g.has_wip_row()));
    set(&graph, cx, Some(clean(Some(0))));
    assert!(!present(cx, "wip-row"), "a clean state has no row");
    set(&graph, cx, Some(dirty(Some(0))));
    set(&graph, cx, None);
    assert!(!present(cx, "wip-row"));
    let list = bounds(cx, "graph-list");
    assert_eq!(bounds(cx, row(0)).top(), list.top());
}

#[gpui::test]
fn the_row_comes_first_and_pushes_the_commits_down_by_one_row(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, 50);
    set(&graph, cx, Some(dirty(Some(0))));
    let wip = bounds(cx, "wip-row");
    let list = bounds(cx, "graph-list");
    assert_eq!(wip.top(), list.top());
    assert_eq!(bounds(cx, row(0)).top(), wip.bottom());
}

#[gpui::test]
fn the_row_says_its_label_and_only_the_counts_that_are_not_zero(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, 50);
    let mut state = dirty(Some(0));
    state.counts.unstaged = 0;
    set(&graph, cx, Some(state));
    assert!(present(cx, "wip-label"));
    assert!(present(cx, "wip-count-staged"));
    assert!(!present(cx, "wip-count-unstaged"));
    assert!(present(cx, "wip-count-untracked"));
    assert!(!present(cx, "wip-notice"));
    state.operation = Some(Operation::Merge);
    set(&graph, cx, Some(state));
    assert!(present(cx, "wip-notice"));
}

#[gpui::test]
fn the_marker_sits_in_the_lane_of_head_and_a_dashed_link_reaches_heads_row(
    cx: &mut TestAppContext,
) {
    let (graph, cx, _tx) = open(cx, 50);
    set(&graph, cx, Some(dirty(Some(2))));
    assert!(present(cx, "wip-node"));
    assert!(present(cx, "wip-link"), "the line below the marker");
    for n in [0, 1] {
        assert!(present(cx, leak(format!("graph-row-{n}-link-up"))), "{n}");
        assert!(present(cx, leak(format!("graph-row-{n}-link-down"))), "{n}");
    }
    assert!(present(cx, "graph-row-2-link-up"), "ends in HEAD's row");
    assert!(!present(cx, "graph-row-2-link-down"));
    assert!(!present(cx, "graph-row-3-link-up"));
    assert!(!present(cx, "graph-row-3-link-down"));
}

#[gpui::test]
fn without_a_head_commit_there_is_no_link(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, 50);
    set(&graph, cx, Some(dirty(None)));
    assert!(present(cx, "wip-row"));
    assert!(present(cx, "wip-node"));
    assert!(!present(cx, "wip-link"));
    assert!(!present(cx, "graph-row-0-link-up"));
}

#[gpui::test]
fn the_link_appears_when_heads_commit_is_loaded_later(cx: &mut TestAppContext) {
    let (graph, cx, tx) = open(cx, 5);
    set(&graph, cx, Some(dirty(Some(7))));
    assert!(
        present(cx, "wip-link"),
        "the line runs down while HEAD is not loaded"
    );
    assert!(present(cx, "graph-row-4-link-down"));
    let mut builder = CommitBatchBuilder::new();
    let _ = chain_batch(&mut builder, 0, 5, 20);
    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut builder, 5, 15, 20)))
        .unwrap();
    cx.run_until_parked();
    assert!(present(cx, "wip-link"));
    assert!(
        present(cx, "graph-row-7-link-up"),
        "it ends in HEAD's row once loaded"
    );
    assert!(!present(cx, "graph-row-7-link-down"));
    assert!(!present(cx, "graph-row-8-link-up"));
}

#[gpui::test]
fn a_jump_to_a_commit_still_lands_on_it_with_the_row_present(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, 400);
    set(&graph, cx, Some(dirty(Some(0))));
    let found = graph.update_in(cx, |g, window, cx| {
        g.select_commit_id(&oid(250), window, cx)
    });
    assert!(found);
    cx.run_until_parked();
    assert_eq!(selection(&graph, cx), Some(Selection::Commit(250)));
    let list = bounds(cx, "graph-list");
    let selected = bounds(cx, row(250));
    assert!(selected.top() >= list.top() && selected.bottom() <= list.bottom());
    graph.update(cx, |g, cx| g.scroll_to_row(300, cx));
    cx.run_until_parked();
    assert_eq!(bounds(cx, row(300)).top(), bounds(cx, "graph-list").top());
}

#[gpui::test]
fn the_keys_reach_the_row_only_while_it_exists(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, 50);
    graph.update_in(cx, |g, window, cx| g.select_commit_row(0, window, cx));
    cx.simulate_keystrokes("up");
    assert_eq!(selection(&graph, cx), Some(Selection::Commit(0)));
    set(&graph, cx, Some(dirty(Some(0))));
    cx.simulate_keystrokes("up");
    assert_eq!(selection(&graph, cx), Some(Selection::Wip));
    cx.simulate_keystrokes("down");
    assert_eq!(selection(&graph, cx), Some(Selection::Commit(0)));
}

#[gpui::test]
fn commits_stay_where_they_are_on_screen_when_the_row_comes_and_goes(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, 400);
    graph.update(cx, |g, cx| g.scroll_by(34. * 20., cx));
    cx.run_until_parked();
    let before = bounds(cx, row(25)).top();
    set(&graph, cx, Some(dirty(Some(0))));
    assert_eq!(bounds(cx, row(25)).top(), before, "the row appeared above");
    set(&graph, cx, None);
    assert_eq!(bounds(cx, row(25)).top(), before, "the row went");
}

#[gpui::test]
fn at_the_top_the_row_pushes_the_commits_down_and_the_scroll_stays_at_the_top(
    cx: &mut TestAppContext,
) {
    let (graph, cx, _tx) = open(cx, 400);
    set(&graph, cx, Some(dirty(Some(0))));
    assert_eq!(graph.read_with(cx, |g, _| g.scroll_top()), 0.);
}

#[gpui::test]
fn a_selected_commit_stays_selected_when_the_row_comes_and_goes(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, 50);
    graph.update_in(cx, |g, window, cx| g.select_commit_row(7, window, cx));
    set(&graph, cx, Some(dirty(Some(0))));
    assert_eq!(selection(&graph, cx), Some(Selection::Commit(7)));
    set(&graph, cx, None);
    assert_eq!(selection(&graph, cx), Some(Selection::Commit(7)));
}

#[gpui::test]
fn when_the_row_goes_while_selected_the_selection_moves_to_head(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, 50);
    set(&graph, cx, Some(dirty(Some(4))));
    let seen = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&seen);
    let _subscription = cx.update(|_, cx| {
        cx.subscribe(&graph, move |_, event: &SelectionChanged, _| {
            log.borrow_mut().push(event.0)
        })
    });
    graph.update_in(cx, |g, window, cx| {
        g.select_commit_row(1, window, cx);
    });
    let click_at = bounds(cx, "wip-row").center();
    cx.simulate_click(click_at, Modifiers::none());
    assert_eq!(selection(&graph, cx), Some(Selection::Wip));
    seen.borrow_mut().clear();
    set(&graph, cx, None);
    assert_eq!(selection(&graph, cx), Some(Selection::Commit(4)));
    assert_eq!(*seen.borrow(), [Some(Selection::Commit(4))]);
}

#[gpui::test]
fn when_the_row_goes_while_selected_and_there_is_no_head_nothing_is_selected(
    cx: &mut TestAppContext,
) {
    let (graph, cx, _tx) = open(cx, 50);
    set(&graph, cx, Some(dirty(None)));
    let click_at = bounds(cx, "wip-row").center();
    cx.simulate_click(click_at, Modifiers::none());
    assert_eq!(selection(&graph, cx), Some(Selection::Wip));
    set(&graph, cx, None);
    assert_eq!(selection(&graph, cx), None);
}

#[gpui::test]
fn only_the_visible_rows_are_built_with_the_row_present(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, 20_000);
    set(&graph, cx, Some(dirty(Some(0))));
    let drawn = (0..20_000u32)
        .filter(|&n| cx.debug_bounds(leak(format!("graph-row-{n}"))).is_some())
        .count();
    assert!(drawn > 0 && drawn < 100, "{drawn}");
}

// ---- the one-column graph beside a diff ----------------------------------------------------------

#[gpui::test]
fn the_one_column_graph_has_the_snake_head_and_the_link_down_to_head(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, 50);
    graph.update(cx, |g, cx| g.set_narrow(true, cx));
    set(&graph, cx, Some(dirty(Some(2))));
    assert!(present(cx, "narrow-wip-row"));
    assert!(present(cx, "narrow-wip-node"));
    assert!(present(cx, "narrow-wip-link-down"));
    for n in [0, 1] {
        assert!(present(cx, leak(format!("narrow-row-{n}-link-up"))), "{n}");
        assert!(
            present(cx, leak(format!("narrow-row-{n}-link-down"))),
            "{n}"
        );
    }
    assert!(present(cx, "narrow-row-2-link-up"));
    assert!(!present(cx, "narrow-row-2-link-down"));
    assert!(!present(cx, "narrow-row-3-link-up"));
}

#[gpui::test]
fn the_one_column_graph_has_no_row_for_a_clean_work_tree_and_no_link_without_head(
    cx: &mut TestAppContext,
) {
    let (graph, cx, _tx) = open(cx, 50);
    graph.update(cx, |g, cx| g.set_narrow(true, cx));
    cx.run_until_parked();
    assert!(!present(cx, "narrow-wip-row"));
    set(&graph, cx, Some(dirty(None)));
    assert!(present(cx, "narrow-wip-row"));
    assert!(!present(cx, "narrow-wip-link-down"));
    assert!(!present(cx, "narrow-row-0-link-up"));
}

#[gpui::test]
fn select_wip_selects_the_row_and_scrolls_to_the_top(cx: &mut TestAppContext) {
    let (graph, cx, _tx) = open(cx, 200);
    let selected = |graph: &Entity<GraphView>, cx: &mut VisualTestContext| {
        graph.read_with(cx, |g, _| g.selection())
    };
    let refused = cx.update(|window, app| graph.update(app, |g, cx| g.select_wip(window, cx)));
    assert!(!refused, "no row: nothing happens");
    assert_eq!(selected(&graph, cx), None);
    set(&graph, cx, Some(dirty(Some(0))));
    graph.update(cx, |g, cx| g.scroll_by(900., cx));
    cx.run_until_parked();
    assert!(graph.read_with(cx, |g, _| g.scroll_top()) > 0.);
    let done = cx.update(|window, app| graph.update(app, |g, cx| g.select_wip(window, cx)));
    cx.run_until_parked();
    assert!(done);
    assert_eq!(selected(&graph, cx), Some(Selection::Wip));
    assert_eq!(graph.read_with(cx, |g, _| g.scroll_top()), 0.);
    assert!(present(cx, "wip-row"), "the row is in view");
}
