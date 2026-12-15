//! Hiding and soloing in the main window: what the eye of the left panel, and the other places
//! that offer it, do to the graph, and how the panel follows the graph.

mod common;

use common::*;
use gitmedussa::{
    open_main_window_with_loader, GraphView, MainView, PanelView, Session, StartState,
};
use gitmedussa_core::{CommitBatchBuilder, CommitGraph, GitRef, LoadEvent, RefKind};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use std::path::PathBuf;
use std::rc::Rc;

fn git_ref(kind: RefKind, name: &str, target: u32, checked_out: bool) -> GitRef {
    GitRef {
        kind,
        name: name.to_string(),
        target: oid(target),
        is_checked_out: checked_out,
    }
}

pub struct Rig {
    pub main: Entity<MainView>,
    pub graph: Entity<GraphView>,
    pub panel: Entity<PanelView>,
}

/// A window on a 40-commit history with main (checked out), feature/a, origin/main and a tag.
pub fn open(cx: &mut TestAppContext) -> (Rig, &mut VisualTestContext) {
    cx.update(gitmedussa::bind_graph_keys);
    cx.update(gitmedussa::bind_filter_keys);
    let (tx, session) = Session::injected();
    let mut builder = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Opened(info(true, CommitGraph::Single)))
        .unwrap();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut builder, 0, 40, 40)))
        .unwrap();
    tx.unbounded_send(LoadEvent::RefsKnown(vec![
        git_ref(RefKind::LocalBranch, "main", 0, true),
        git_ref(RefKind::LocalBranch, "feature/a", 5, false),
        git_ref(RefKind::RemoteBranch, "origin/main", 2, false),
        git_ref(RefKind::Tag, "v1.0", 9, false),
    ]))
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
    let main: Entity<MainView> = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    let graph = main.read_with(cx, |m, _| m.graph().unwrap());
    let panel = main.read_with(cx, |m, _| m.left_panel().unwrap());
    (Rig { main, graph, panel }, cx)
}

pub fn row_of(rig: &Rig, cx: &mut VisualTestContext, label: &str) -> usize {
    rig.panel.read_with(cx, |p, _| {
        p.rows()
            .iter()
            .position(|r| r.label == label)
            .unwrap_or_else(|| panic!("no row {label}"))
    })
}

pub fn bounds(cx: &mut VisualTestContext, selector: String) -> gpui::Bounds<gpui::Pixels> {
    cx.debug_bounds(Box::leak(selector.into_boxed_str()))
        .unwrap_or_else(|| panic!("nothing drawn"))
}

#[gpui::test]
fn the_eye_of_a_branch_row_hides_it_in_the_graph_and_the_panel_follows(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    let ix = row_of(&rig, cx, "a");
    let at = bounds(cx, format!("lp-row-{ix}")).center();
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.run_until_parked();
    let eye = bounds(cx, format!("lp-eye-{ix}")).center();
    cx.simulate_click(eye, Modifiers::none());
    cx.run_until_parked();
    let feature = git_ref(RefKind::LocalBranch, "feature/a", 5, false);
    assert!(rig.graph.read_with(cx, |g, _| g.is_hidden(&feature)));
    assert!(rig.panel.read_with(cx, |p, _| p.row_hidden(ix)));
    // The closed eye shows again: a click brings the branch back.
    let eye = bounds(cx, format!("lp-eye-{ix}")).center();
    cx.simulate_click(eye, Modifiers::none());
    cx.run_until_parked();
    assert!(!rig.graph.read_with(cx, |g, _| g.is_hidden(&feature)));
    assert!(!rig.panel.read_with(cx, |p, _| p.row_hidden(ix)));
}

#[gpui::test]
fn a_change_made_in_the_graph_shows_in_the_panel(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    let feature = git_ref(RefKind::LocalBranch, "feature/a", 5, false);
    rig.graph.update(cx, |g, cx| g.hide(&feature, cx));
    cx.run_until_parked();
    let ix = row_of(&rig, cx, "a");
    assert!(rig.panel.read_with(cx, |p, _| p.row_hidden(ix)));
    rig.graph.update(cx, |g, cx| g.show_all(cx));
    cx.run_until_parked();
    assert!(!rig.panel.read_with(cx, |p, _| p.row_hidden(ix)));
    assert_eq!(rig.panel.read_with(cx, |p, _| p.hidden_count()), 0);
}

#[gpui::test]
fn a_whole_remote_is_hidden_and_shown_from_its_row(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    let origin = row_of(&rig, cx, "REMOTE");
    let at = bounds(cx, format!("lp-row-{origin}")).center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    let ix = row_of(&rig, cx, "origin");
    let at = bounds(cx, format!("lp-row-{ix}")).center();
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.run_until_parked();
    let eye = bounds(cx, format!("lp-eye-{ix}")).center();
    cx.simulate_click(eye, Modifiers::none());
    cx.run_until_parked();
    let remote = git_ref(RefKind::RemoteBranch, "origin/main", 2, false);
    assert!(rig.graph.read_with(cx, |g, _| g.is_hidden(&remote)));
    assert!(rig.panel.read_with(cx, |p, _| p.row_hidden(ix)));
    let eye = bounds(cx, format!("lp-eye-{ix}")).center();
    cx.simulate_click(eye, Modifiers::none());
    cx.run_until_parked();
    assert!(!rig.graph.read_with(cx, |g, _| g.is_hidden(&remote)));
}
