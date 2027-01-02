//! Soloing a branch in the window of a repository with tags (DES-0161): which rows go, and that
//! nothing else the user sees of Hide and Solo changes: the tags are not counted, listed or drawn
//! as hidden, and everything comes back with the last hidden branch.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use common::*;
use gitmedussa::{GraphView, MainView, Session, StartState, open_main_window_with_loader};
use gitmedussa_core::{GitRef, LoadEvent, RefKind};
use gpui::{Entity, TestAppContext};
use std::path::PathBuf;
use std::rc::Rc;

/// Lines that meet at the root:
///
/// ```text
/// commit 0  feature, tag on-feature
/// commit 1  main
/// commit 2  tag v1, a release line
/// commit 3  no ref
/// commit 4  root
/// ```
const LINES: &[&[u32]] = &[&[4], &[4], &[4], &[4], &[]];

fn tag(name: &str, target: u32) -> GitRef {
    GitRef {
        kind: RefKind::Tag,
        ..branch(name, target, false)
    }
}

fn feature() -> GitRef {
    branch("feature", 0, false)
}

fn main_branch() -> GitRef {
    branch("main", 1, true)
}

fn open(cx: &mut TestAppContext) -> (Entity<GraphView>, &mut VisualTestContext) {
    cx.update(gitmedussa::bind_graph_keys);
    let (tx, session) = Session::injected();
    let mut events = history_from(LINES, true);
    events.push(LoadEvent::RefsKnown(vec![
        feature(),
        main_branch(),
        tag("on-feature", 0),
        tag("v1", 2),
    ]));
    events.push(LoadEvent::Finished {
        total: LINES.len() as u32,
        stashes_unresolved: false,
    });
    for event in events {
        tx.unbounded_send(event).unwrap();
    }
    let window = open_now(cx, |cx| {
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

fn shown(graph: &Entity<GraphView>, cx: &mut VisualTestContext) -> Vec<u32> {
    graph.read_with(cx, |g, _| {
        (0..LINES.len() as u32)
            .filter(|&k| g.is_commit_visible(&oid(k)))
            .collect()
    })
}

#[gpui::test]
fn solo_hides_what_only_tags_or_nothing_reach_and_the_tags_do_not_look_hidden(
    cx: &mut TestAppContext,
) {
    let (graph, cx) = open(cx);
    assert_eq!(shown(&graph, cx), [0, 1, 2, 3, 4]);
    assert!(graph.update(cx, |g, cx| g.solo(&feature(), cx)));
    cx.run_until_parked();
    assert_eq!(shown(&graph, cx), [0, 1, 4]);
    graph.read_with(cx, |g, _| {
        assert_eq!(g.hidden_count(), 1, "main");
        assert_eq!(
            g.hidden_branches(),
            [(RefKind::LocalBranch, "main".to_string())]
        );
        assert!(!g.is_hidden(&tag("v1", 2)));
        assert!(!g.is_hidden(&tag("on-feature", 0)));
    });
    // The feature's label and the tag's are both still drawn on its row.
    assert!(cx.debug_bounds("graph-row-0-label-0").is_some());
    assert!(cx.debug_bounds("graph-row-0-label-1").is_some());

    // The last hidden branch is shown again: so is everything, or "Show all" would be greyed out
    // with commits missing.
    assert!(graph.update(cx, |g, cx| g.unhide(&main_branch(), cx)));
    cx.run_until_parked();
    assert_eq!(shown(&graph, cx), [0, 1, 2, 3, 4]);
    assert_eq!(graph.read_with(cx, |g, _| g.hidden_count()), 0);
}

#[gpui::test]
fn the_uncommitted_changes_row_stays_whatever_is_hidden(cx: &mut TestAppContext) {
    let (graph, cx) = open(cx);
    graph.update(cx, |g, cx| g.set_uncommitted(Some(dirty(Some(1))), cx));
    cx.run_until_parked();
    assert!(graph.read_with(cx, |g, _| g.has_wip_row()));
    graph.update(cx, |g, cx| g.solo(&feature(), cx));
    cx.run_until_parked();
    assert!(graph.read_with(cx, |g, _| g.has_wip_row()));
    graph.update(cx, |g, cx| {
        g.hide(&feature(), cx);
        g.hide(&main_branch(), cx)
    });
    cx.run_until_parked();
    assert!(graph.read_with(cx, |g, _| g.has_wip_row()));
    assert_eq!(shown(&graph, cx), [1, 4], "HEAD and its history");
}
