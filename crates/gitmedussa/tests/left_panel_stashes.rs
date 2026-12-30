//! The Stashes section of the left panel in the main window: the stashes the loader announced,
//! newest first with their real count, and a click on one selects its row in the graph.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use common::*;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{
    open_main_window_with_loader, GraphView, MainView, PanelBackend, PanelView, Selection, Session,
    StartState, TrackingSink,
};
use gitmedussa_core::panel::{Tracking, TrackingPolicy};
use gitmedussa_core::{CommitBatch, CommitBatchBuilder, CommitGraph, GitRef, LoadEvent, RefKind};
use gpui::{Entity, Modifiers, TestAppContext};
use std::any::Any;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

#[derive(Default)]
struct Fake {
    opened: AtomicUsize,
}

impl PanelBackend for Fake {
    fn open(&self, _folder: &Path) -> Option<Vec<String>> {
        self.opened.fetch_add(1, Ordering::SeqCst);
        Some(vec!["origin".to_string()])
    }

    fn start_tracking(
        &self,
        _: &Path,
        _: Option<String>,
        _: TrackingPolicy,
        sink: TrackingSink,
    ) -> Option<Box<dyn Any>> {
        sink(Ok(Tracking::empty()));
        Some(Box::new(()))
    }
}

fn git_ref(kind: RefKind, name: &str, target: u32, checked_out: bool) -> GitRef {
    GitRef {
        kind,
        name: name.to_string(),
        target: oid(target),
        is_checked_out: checked_out,
    }
}

#[allow(dead_code)]
struct Rig {
    main: Entity<MainView>,
    graph: Entity<GraphView>,
    panel: Entity<PanelView>,
    fake: Arc<Fake>,
    tx: UnboundedSender<LoadEvent<CommitBatch>>,
}

fn open(
    cx: &mut TestAppContext,
    start: StartState,
    events: Vec<LoadEvent<CommitBatch>>,
) -> (Rig, &mut VisualTestContext) {
    cx.update(gitmedussa::bind_graph_keys);
    cx.update(gitmedussa::bind_filter_keys);
    let (tx, session) = Session::injected();
    let window = common::open_now(cx, |cx| {
        open_main_window_with_loader(
            start,
            Some(session),
            Rc::new(|_, _| Session::injected().1),
            cx,
        )
    });
    let main: Entity<MainView> = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    let fake = Arc::new(Fake::default());
    let backend = Arc::clone(&fake);
    main.update(cx, |main, cx| main.set_panel_backend(backend, cx));
    // The load goes on after the stand-in is in place.
    for event in events {
        tx.unbounded_send(event).unwrap();
    }
    cx.run_until_parked();
    let graph = main.read_with(cx, |m, _| m.graph().unwrap());
    let panel = main.read_with(cx, |m, _| m.left_panel().unwrap());
    (
        Rig {
            main,
            graph,
            panel,
            fake,
            tx,
        },
        cx,
    )
}

fn repository() -> StartState {
    StartState::Repository(PathBuf::from("projects").join("lumen-notes"))
}

/// 40 commits; commit 3 is a stash made on commit 6 (stash@{1}), and commit 1 one made on
/// commit 2 (stash@{0}). The order is the loader's: the stashes before the first batch.
fn history(refs: Vec<GitRef>) -> Vec<LoadEvent<CommitBatch>> {
    let mut builder = CommitBatchBuilder::new();
    let parents_of = |k: u32| match k {
        1 => vec![oid(2)],
        3 => vec![oid(6)],
        _ => vec![oid(k + 1)],
    };
    for k in 0..40u32 {
        let parents = parents_of(k);
        builder.push(gitmedussa_core::CommitView {
            id: oid(k),
            parents: &parents,
            author_name: "Ada Lovelace",
            author_email: "ada@example.org",
            author_time: 1_700_000_000 - i64::from(k) * 3600,
            author_utc_offset_minutes: 0,
            subject: "subject",
        });
    }
    vec![
        LoadEvent::Opened(info(true, CommitGraph::Single)),
        LoadEvent::StashesKnown(vec![
            stash(1, 2, 0, "WIP on main: newest"),
            stash(3, 6, 1, "On dev: older"),
        ]),
        LoadEvent::Commits(builder.take_batch()),
        LoadEvent::RefsKnown(refs),
    ]
}

fn labels(rig: &Rig, cx: &mut VisualTestContext) -> Vec<String> {
    rig.panel.read_with(cx, |p, _| {
        p.rows().iter().map(|r| r.label.clone()).collect()
    })
}

fn click_row(rig: &Rig, cx: &mut VisualTestContext, label: &str) {
    let ix = rig.panel.read_with(cx, |p, _| {
        p.rows()
            .iter()
            .position(|r| r.label == label)
            .unwrap_or_else(|| panic!("no row {label}"))
    });
    let selector: &'static str = Box::leak(format!("lp-row-{ix}").into_boxed_str());
    let at = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("row {label} is not drawn"))
        .center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn main_ref() -> Vec<GitRef> {
    vec![git_ref(RefKind::LocalBranch, "main", 0, true)]
}

#[gpui::test]
fn the_stashes_are_listed_newest_first_with_their_real_count(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx, repository(), history(main_ref()));
    assert_eq!(rig.panel.read_with(cx, |p, _| p.counts().stashes), 2);
    click_row(&rig, cx, "STASHES");
    assert_eq!(
        labels(&rig, cx),
        [
            "LOCAL",
            "main",
            "REMOTE",
            "STASHES",
            "WIP on main: newest",
            "On dev: older",
            "TAGS"
        ]
    );
}

#[gpui::test]
fn a_repository_without_stashes_has_a_count_of_zero(cx: &mut TestAppContext) {
    let mut events = history(main_ref());
    events.remove(1);
    let (rig, cx) = open(cx, repository(), events);
    assert_eq!(rig.panel.read_with(cx, |p, _| p.counts().stashes), 0);
}

#[gpui::test]
fn a_click_on_a_stash_selects_its_row_in_the_graph(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx, repository(), history(main_ref()));
    click_row(&rig, cx, "STASHES");
    click_row(&rig, cx, "On dev: older");
    assert_eq!(
        rig.graph.read_with(cx, |g, _| g.selection()),
        Some(Selection::Commit(3))
    );
    assert_eq!(
        rig.panel.read_with(cx, |p, _| p.selected_commit()),
        Some(oid(3))
    );
    click_row(&rig, cx, "WIP on main: newest");
    assert_eq!(
        rig.graph.read_with(cx, |g, _| g.selection()),
        Some(Selection::Commit(1))
    );
}

#[gpui::test]
fn no_stash_is_listed_before_the_graph_has_rows_and_all_are_once_it_has(cx: &mut TestAppContext) {
    let mut events = history(main_ref());
    let rest = events.split_off(2);
    // The load announced the stashes before any commit: the panel has nothing to jump to yet.
    let (rig, cx) = open(cx, repository(), events);
    assert_eq!(rig.panel.read_with(cx, |p, _| p.counts().stashes), 0);
    for event in rest {
        rig.tx.unbounded_send(event).unwrap();
    }
    cx.run_until_parked();
    assert_eq!(rig.panel.read_with(cx, |p, _| p.counts().stashes), 2);
    click_row(&rig, cx, "STASHES");
    click_row(&rig, cx, "On dev: older");
    assert_eq!(
        rig.graph.read_with(cx, |g, _| g.selection()),
        Some(Selection::Commit(3))
    );
}

/// The loader announces the stashes again, longer, when a later batch holds more of their rows:
/// the panel lists them all, the count is the new one, and the stash that was selected stays
/// selected (the second announcement does not move the selection).
#[gpui::test]
fn a_second_longer_announcement_adds_to_the_panel_and_keeps_the_selected_stash(
    cx: &mut TestAppContext,
) {
    let mut events = history(main_ref());
    events[1] = LoadEvent::StashesKnown(vec![stash(1, 2, 0, "WIP on main: newest")]);
    let (rig, cx) = open(cx, repository(), events);
    assert_eq!(rig.panel.read_with(cx, |p, _| p.counts().stashes), 1);
    click_row(&rig, cx, "STASHES");
    click_row(&rig, cx, "WIP on main: newest");
    assert_eq!(
        rig.graph.read_with(cx, |g, _| g.selection()),
        Some(Selection::Commit(1))
    );
    assert!(cx.debug_bounds("graph-row-1-stash").is_some());
    assert!(cx.debug_bounds("graph-row-3-stash").is_none());

    rig.tx
        .unbounded_send(LoadEvent::StashesKnown(vec![
            stash(1, 2, 0, "WIP on main: newest"),
            stash(3, 6, 1, "On dev: older"),
        ]))
        .unwrap();
    cx.run_until_parked();
    assert_eq!(rig.panel.read_with(cx, |p, _| p.counts().stashes), 2);
    assert_eq!(
        labels(&rig, cx),
        [
            "LOCAL",
            "main",
            "REMOTE",
            "STASHES",
            "WIP on main: newest",
            "On dev: older",
            "TAGS"
        ]
    );
    assert_eq!(
        rig.graph.read_with(cx, |g, _| g.selection()),
        Some(Selection::Commit(1)),
        "the selected stash stays selected"
    );
    assert!(cx.debug_bounds("graph-row-3-stash").is_some());
    click_row(&rig, cx, "On dev: older");
    assert_eq!(
        rig.graph.read_with(cx, |g, _| g.selection()),
        Some(Selection::Commit(3))
    );
}
