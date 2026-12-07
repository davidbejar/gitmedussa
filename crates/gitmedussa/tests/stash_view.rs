//! The graph with a stash row and the uncommitted-changes row at once (selection, keys and a
//! jump from the panel keep landing on the right row), and the status bar's count with a stash
//! row in the history.

mod common;

use common::*;
use gitmedussa::{
    open_main_window_with_loader, GraphView, MainView, Selection, Session, StartState,
};
use gitmedussa_core::{CommitBatchBuilder, CommitGraph, LoadEvent};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use std::path::PathBuf;
use std::rc::Rc;

/// 50 commits in a chain; commit 5 is a stash made on commit 6.
fn open(cx: &mut TestAppContext) -> (Entity<MainView>, Entity<GraphView>, &mut VisualTestContext) {
    cx.update(gitmedussa::bind_graph_keys);
    let (tx, session) = Session::injected();
    let mut builder = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Opened(info(true, CommitGraph::Single)))
        .unwrap();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut builder, 0, 50, 50)))
        .unwrap();
    tx.unbounded_send(LoadEvent::StashesKnown(vec![stash(
        5,
        6,
        0,
        "WIP on main: half done",
    )]))
    .unwrap();
    tx.unbounded_send(LoadEvent::Finished { total: 50 })
        .unwrap();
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
    (main, graph, cx)
}

fn selection(graph: &Entity<GraphView>, cx: &mut VisualTestContext) -> Option<Selection> {
    graph.read_with(cx, |g, _| g.selection())
}

fn row(n: u32) -> &'static str {
    Box::leak(format!("graph-row-{n}").into_boxed_str())
}

#[gpui::test]
fn the_status_bar_counts_commits_and_leaves_the_stash_row_out(cx: &mut TestAppContext) {
    let (main, graph, cx) = open(cx);
    assert_eq!(
        graph.read_with(cx, |g, _| (g.row_count(), g.commit_count())),
        (50, 49)
    );
    let status = main.read_with(cx, |m, _| m.status_text().to_string());
    assert_eq!(status, "49 commits loaded");
}

#[gpui::test]
fn with_a_stash_row_and_the_uncommitted_row_selection_keys_and_jumps_land_right(
    cx: &mut TestAppContext,
) {
    let (_main, graph, cx) = open(cx);
    graph.update(cx, |g, cx| g.set_uncommitted(Some(dirty(Some(0))), cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("wip-row").is_some());
    assert!(cx.debug_bounds("graph-row-5-stash").is_some());
    // The stash row is where it was among the commits, below the uncommitted row.
    let wip = cx.debug_bounds("wip-row").unwrap();
    let first = cx.debug_bounds(row(0)).unwrap();
    assert_eq!(first.top(), wip.bottom());

    // Keys walk through the stash row like through any commit, and up from the first commit
    // reaches the uncommitted row.
    graph.update_in(cx, |g, window, cx| g.select_commit_row(4, window, cx));
    cx.simulate_keystrokes("down");
    assert_eq!(selection(&graph, cx), Some(Selection::Commit(5)));
    cx.simulate_keystrokes("down");
    assert_eq!(selection(&graph, cx), Some(Selection::Commit(6)));
    cx.simulate_keystrokes("up up");
    assert_eq!(selection(&graph, cx), Some(Selection::Commit(4)));
    graph.update_in(cx, |g, window, cx| g.select_commit_row(0, window, cx));
    cx.simulate_keystrokes("up");
    assert_eq!(selection(&graph, cx), Some(Selection::Wip));

    // A click selects the stash row, and the uncommitted row after it.
    let at = cx.debug_bounds(row(5)).unwrap().center();
    cx.simulate_click(at, Modifiers::none());
    assert_eq!(selection(&graph, cx), Some(Selection::Commit(5)));
    let at = cx.debug_bounds("wip-row").unwrap().center();
    cx.simulate_click(at, Modifiers::none());
    assert_eq!(selection(&graph, cx), Some(Selection::Wip));

    // A jump from the panel to the stash's commit lands on its row.
    let found = graph.update_in(cx, |g, window, cx| g.select_commit_id(&oid(5), window, cx));
    assert!(found);
    cx.run_until_parked();
    assert_eq!(selection(&graph, cx), Some(Selection::Commit(5)));
    assert!(cx.debug_bounds(row(5)).is_some());
    assert!(cx.debug_bounds("graph-row-5-stash").is_some());
}
