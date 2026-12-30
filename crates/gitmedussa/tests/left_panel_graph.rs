//! What the graph view gives the left panel: the refs it loaded, and selecting a commit by id.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use common::*;
use gitmedussa::{
    open_main_window_with_loader, GraphView, MainView, Selection, Session, StartState,
};
use gitmedussa_core::{CommitBatchBuilder, CommitGraph, GitRef, LoadEvent, RefKind};
use gpui::{Entity, TestAppContext};
use std::path::PathBuf;
use std::rc::Rc;

fn tag(name: &str, target: u32) -> GitRef {
    GitRef {
        kind: RefKind::Tag,
        name: name.to_string(),
        target: oid(target),
        is_checked_out: false,
    }
}

fn open(cx: &mut TestAppContext, refs: Vec<GitRef>) -> (Entity<GraphView>, &mut VisualTestContext) {
    cx.update(gitmedussa::bind_graph_keys);
    let (tx, session) = Session::injected();
    let mut builder = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Opened(info(true, CommitGraph::Single)))
        .unwrap();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut builder, 0, 40, 40)))
        .unwrap();
    tx.unbounded_send(LoadEvent::RefsKnown(refs)).unwrap();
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
    (graph, cx)
}

#[gpui::test]
fn the_graph_gives_the_refs_it_loaded_and_their_version(cx: &mut TestAppContext) {
    let (graph, cx) = open(cx, vec![tag("v1", 5), branch("main", 0, true)]);
    graph.read_with(cx, |g, _| {
        assert_eq!(g.refs().len(), 2);
        assert_eq!(g.refs_version(), 1);
    });
}

#[gpui::test]
fn selecting_a_commit_by_id_selects_its_row_and_reports_the_id(cx: &mut TestAppContext) {
    let (graph, cx) = open(cx, vec![tag("v1", 25)]);
    assert!(graph.read_with(cx, |g, _| g.selected_commit_id().is_none()));
    let found = graph.update_in(cx, |g, window, cx| g.select_commit_id(&oid(25), window, cx));
    assert!(found);
    graph.read_with(cx, |g, _| {
        assert_eq!(g.selection(), Some(Selection::Commit(25)));
        assert_eq!(g.selected_commit_id(), Some(oid(25)));
    });
}

#[gpui::test]
fn selecting_a_commit_that_is_not_loaded_changes_nothing(cx: &mut TestAppContext) {
    let (graph, cx) = open(cx, vec![tag("v1", 25), tag("far", 900)]);
    graph.update_in(cx, |g, window, cx| g.select_commit_id(&oid(3), window, cx));
    let found = graph.update_in(cx, |g, window, cx| {
        g.select_commit_id(&oid(900), window, cx)
    });
    assert!(!found);
    graph.read_with(cx, |g, _| {
        assert_eq!(g.selection(), Some(Selection::Commit(3)))
    });
}
