//! The left panel in the main window: it is fed from the graph's loaded refs only once rows
//! exist, a click on a ref selects the commit in the graph, Escape gives the keyboard back, and
//! with no repository or after an error it is the empty panel.

mod common;
#[path = "common/visual.rs"]
mod visual;

mod divider_common;

use crate::visual::VisualTestContext;
use common::*;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{
    GraphView, MainView, PanelBackend, PanelView, Selection, Session, StartState, TrackingSink,
    open_main_window_with_loader,
};
use gitmedussa_core::panel::{Tracking, TrackingPolicy};
use gitmedussa_core::{
    CommitBatch, CommitBatchBuilder, CommitGraph, Error, GitRef, LoadEvent, RefKind,
};
use gpui::{Entity, Focusable, Modifiers, TestAppContext, px};
use std::any::Any;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Default)]
struct Fake {
    opened: AtomicUsize,
    /// The remote names a second read finds (`None`: the same as the first).
    later: std::sync::Mutex<Option<Vec<String>>>,
    /// The second reads, with their origins.
    reread: std::sync::Mutex<Vec<gitmedussa_core::RunOrigin>>,
}

impl PanelBackend for Fake {
    fn open(&self, _folder: &Path) -> Option<Vec<String>> {
        self.opened.fetch_add(1, Ordering::SeqCst);
        Some(vec!["origin".to_string()])
    }

    fn remotes(&self, _folder: &Path, origin: gitmedussa_core::RunOrigin) -> Option<Vec<String>> {
        self.reread.lock().unwrap().push(origin);
        Some(
            self.later
                .lock()
                .unwrap()
                .clone()
                .unwrap_or_else(|| vec!["origin".to_string()]),
        )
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

struct Rig {
    main: Entity<MainView>,
    /// None on the welcome screen: each repository has a graph view of its own.
    graph: Option<Entity<GraphView>>,
    /// None on the welcome screen: each repository has a left panel of its own.
    panel: Option<Entity<PanelView>>,
    fake: Arc<Fake>,
    tx: UnboundedSender<LoadEvent<CommitBatch>>,
}

impl Rig {
    fn graph(&self) -> &Entity<GraphView> {
        self.graph.as_ref().expect("a repository is open")
    }

    fn panel(&self) -> &Entity<PanelView> {
        self.panel.as_ref().expect("a repository is open")
    }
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
    let graph = main.read_with(cx, |m, _| m.graph());
    let panel = main.read_with(cx, |m, _| m.left_panel());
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

fn history(refs: Vec<GitRef>) -> Vec<LoadEvent<CommitBatch>> {
    let mut builder = CommitBatchBuilder::new();
    vec![
        LoadEvent::Opened(info(true, CommitGraph::Single)),
        LoadEvent::Commits(chain_batch(&mut builder, 0, 40, 40)),
        LoadEvent::RefsKnown(refs),
    ]
}

fn labels(rig: &Rig, cx: &mut VisualTestContext) -> Vec<String> {
    rig.panel().read_with(cx, |p, _| {
        p.rows().iter().map(|r| r.label.clone()).collect()
    })
}

fn click_row(rig: &Rig, cx: &mut VisualTestContext, label: &str) {
    let ix = rig.panel().read_with(cx, |p, _| {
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

#[gpui::test]
fn remote_names_read_again_regroup_the_remote_branches(cx: &mut TestAppContext) {
    let refs = vec![
        git_ref(RefKind::LocalBranch, "main", 0, true),
        git_ref(RefKind::RemoteBranch, "team/one/main", 3, false),
    ];
    let (rig, cx) = open(cx, repository(), history(refs));
    click_row(&rig, cx, "REMOTE");
    let before = labels(&rig, cx);
    // A remote whose name has a slash was added: its branches group under it.
    *rig.fake.later.lock().unwrap() = Some(vec!["origin".into(), "team/one".into()]);
    rig.panel().update(cx, |p, cx| {
        p.read_remotes_again(gitmedussa_core::RunOrigin::Refresh, cx)
    });
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let after = labels(&rig, cx);
    assert!(before.iter().any(|l| l == "team"), "{before:?}");
    assert!(after.iter().any(|l| l == "team/one"), "{after:?}");
    assert_eq!(
        *rig.fake.reread.lock().unwrap(),
        [gitmedussa_core::RunOrigin::Refresh]
    );
    let builds = rig.panel().read_with(cx, |p, _| p.model_builds());
    // The same names again: nothing is built again.
    rig.panel().update(cx, |p, cx| {
        p.read_remotes_again(gitmedussa_core::RunOrigin::Refresh, cx)
    });
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert_eq!(rig.panel().read_with(cx, |p, _| p.model_builds()), builds);
}

#[gpui::test]
fn the_panel_shows_the_refs_the_graph_loaded(cx: &mut TestAppContext) {
    let refs = vec![
        git_ref(RefKind::LocalBranch, "main", 0, true),
        git_ref(RefKind::Tag, "v1", 25, false),
    ];
    let (rig, cx) = open(cx, repository(), history(refs));
    assert_eq!(
        labels(&rig, cx),
        ["LOCAL", "main", "REMOTE", "STASHES", "TAGS"]
    );
    assert_eq!(rig.fake.opened.load(Ordering::SeqCst), 1);
}

#[gpui::test]
fn a_click_on_a_tag_selects_its_commit_in_the_graph_and_marks_the_row(cx: &mut TestAppContext) {
    let refs = vec![
        git_ref(RefKind::LocalBranch, "main", 0, true),
        git_ref(RefKind::Tag, "v1", 25, false),
    ];
    let (rig, cx) = open(cx, repository(), history(refs));
    click_row(&rig, cx, "TAGS");
    click_row(&rig, cx, "v1");
    assert_eq!(
        rig.graph().read_with(cx, |g, _| g.selection()),
        Some(Selection::Commit(25))
    );
    assert_eq!(
        rig.panel().read_with(cx, |p, _| p.selected_commit()),
        Some(oid(25))
    );
    // The graph has the keyboard, as after a click in the graph.
    let focused = cx.update(|window, app| rig.graph().focus_handle(app).is_focused(window));
    assert!(focused);
    click_row(&rig, cx, "main");
    assert_eq!(
        rig.graph().read_with(cx, |g, _| g.selection()),
        Some(Selection::Commit(0))
    );
}

#[gpui::test]
fn a_click_on_a_ref_opens_the_collapsed_right_panel(cx: &mut TestAppContext) {
    let refs = vec![
        git_ref(RefKind::LocalBranch, "main", 0, true),
        git_ref(RefKind::Tag, "v1", 25, false),
    ];
    let (rig, cx) = open(cx, repository(), history(refs));
    let open = |cx: &mut VisualTestContext| rig.main.read_with(cx, |m, _| m.right_panel_open());
    assert!(!open(cx), "nothing is selected at start");
    click_row(&rig, cx, "TAGS");
    click_row(&rig, cx, "v1");
    assert!(open(cx));
    // Closed by hand, a jump to another ref opens it again.
    rig.main
        .update(cx, |m, cx| m.set_right_panel_open(false, cx));
    click_row(&rig, cx, "main");
    assert!(open(cx));
}

#[gpui::test]
fn escape_in_the_filter_box_never_clears_the_selection(cx: &mut TestAppContext) {
    let (rig, cx) = open(
        cx,
        repository(),
        history(vec![git_ref(RefKind::LocalBranch, "main", 0, true)]),
    );
    click_row(&rig, cx, "main");
    let state = |cx: &mut VisualTestContext| {
        (
            rig.graph().read_with(cx, |g, _| g.selection()),
            rig.main.read_with(cx, |m, _| m.right_panel_open()),
        )
    };
    assert_eq!(state(cx), (Some(Selection::Commit(0)), true));
    let at = cx.debug_bounds("lp-filter").expect("the box").center();
    cx.simulate_click(at, Modifiers::none());
    cx.simulate_input("ma");
    cx.simulate_keystrokes("escape");
    assert_eq!(
        state(cx),
        (Some(Selection::Commit(0)), true),
        "the box was emptied"
    );
    cx.simulate_keystrokes("escape");
    assert_eq!(
        state(cx),
        (Some(Selection::Commit(0)), true),
        "the keys went back"
    );
    // The graph has the keys now: the next Escape is the graph's.
    cx.simulate_keystrokes("escape");
    assert_eq!(state(cx), (None, false));
}

#[gpui::test]
fn a_click_on_a_ref_whose_commit_is_not_loaded_changes_nothing(cx: &mut TestAppContext) {
    let refs = vec![
        git_ref(RefKind::LocalBranch, "main", 0, true),
        git_ref(RefKind::Tag, "v1", 25, false),
        git_ref(RefKind::Tag, "far", 900, false),
    ];
    let (rig, cx) = open(cx, repository(), history(refs));
    click_row(&rig, cx, "TAGS");
    click_row(&rig, cx, "v1");
    click_row(&rig, cx, "far");
    assert_eq!(
        rig.graph().read_with(cx, |g, _| g.selection()),
        Some(Selection::Commit(25))
    );
}

#[gpui::test]
fn nothing_of_the_panel_runs_before_the_graph_has_rows(cx: &mut TestAppContext) {
    let mut events = history(vec![git_ref(RefKind::LocalBranch, "main", 0, true)]);
    let commits = events.remove(1);
    let (rig, cx) = open(cx, repository(), events);
    // The refs are known, the first rows are not: the panel has not been asked for anything.
    assert_eq!(rig.fake.opened.load(Ordering::SeqCst), 0);
    assert_eq!(labels(&rig, cx), ["LOCAL", "REMOTE", "STASHES", "TAGS"]);
    rig.tx.unbounded_send(commits).unwrap();
    cx.run_until_parked();
    assert_eq!(rig.fake.opened.load(Ordering::SeqCst), 1);
    assert_eq!(
        labels(&rig, cx),
        ["LOCAL", "main", "REMOTE", "STASHES", "TAGS"]
    );
}

#[gpui::test]
fn escape_in_the_empty_filter_box_gives_the_keyboard_back_to_the_graph(cx: &mut TestAppContext) {
    let (rig, cx) = open(
        cx,
        repository(),
        history(vec![git_ref(RefKind::LocalBranch, "main", 0, true)]),
    );
    let at = cx.debug_bounds("lp-filter").expect("the box").center();
    cx.simulate_click(at, Modifiers::none());
    cx.simulate_input("ma");
    let graph_focused = |cx: &mut VisualTestContext| {
        cx.update(|window, app| rig.graph().focus_handle(app).is_focused(window))
    };
    assert!(!graph_focused(cx));
    cx.simulate_keystrokes("escape");
    assert!(!graph_focused(cx), "the first Escape only empties the box");
    cx.simulate_keystrokes("escape");
    assert!(graph_focused(cx));
}

#[gpui::test]
fn with_no_repository_the_panel_is_the_empty_one(cx: &mut TestAppContext) {
    let (_rig, cx) = open(cx, StartState::Welcome, Vec::new());
    assert!(cx.debug_bounds("left-panel").is_some());
    assert!(cx.debug_bounds("lp-filter").is_none());
    assert!(cx.debug_bounds("lp-row-0").is_none());
}

#[gpui::test]
fn after_an_error_the_panel_is_the_empty_one(cx: &mut TestAppContext) {
    let (rig, cx) = open(
        cx,
        repository(),
        history(vec![git_ref(RefKind::LocalBranch, "main", 0, true)]),
    );
    assert!(cx.debug_bounds("lp-filter").is_some());
    rig.main.update(cx, |main, cx| {
        main.show_error(
            Error::NotARepository {
                path: PathBuf::from("projects"),
            },
            cx,
        )
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("lp-filter").is_none());
    assert!(cx.debug_bounds("lp-row-0").is_none());
    assert!(cx.debug_bounds("left-panel").is_some());
}

#[gpui::test]
fn closing_the_repository_empties_the_panel_and_reopening_shows_it_again(cx: &mut TestAppContext) {
    let (rig, cx) = open(
        cx,
        repository(),
        history(vec![git_ref(RefKind::LocalBranch, "main", 0, true)]),
    );
    rig.main.update(cx, |main, cx| main.close_repository(cx));
    cx.run_until_parked();
    assert_eq!(labels(&rig, cx), ["LOCAL", "REMOTE", "STASHES", "TAGS"]);
    assert!(cx.debug_bounds("lp-filter").is_none());
}

#[gpui::test]
fn in_the_window_the_list_is_as_tall_as_the_panel_and_draws_only_the_visible_rows(
    cx: &mut TestAppContext,
) {
    let refs: Vec<GitRef> = (0..3000)
        .map(|n| {
            git_ref(
                RefKind::LocalBranch,
                &format!("branch-{n:04}"),
                n % 40,
                n == 7,
            )
        })
        .collect();
    let (rig, cx) = open(cx, repository(), history(refs));
    assert_eq!(rig.panel().read_with(cx, |p, _| p.rows().len()), 3000 + 4);
    let panel = cx.debug_bounds("left-panel").expect("the panel");
    let list = cx.debug_bounds("lp-list").expect("the list");
    assert!(list.bottom() <= panel.bottom(), "{list:?} in {panel:?}");
    assert!(list.size.height > px(300.), "{list:?}");
    let drawn = (0..3004)
        .filter(|ix| {
            let selector: &'static str = Box::leak(format!("lp-row-{ix}").into_boxed_str());
            cx.debug_bounds(selector).is_some()
        })
        .count();
    assert!((10..=60).contains(&drawn), "{drawn} rows drawn");
}

#[gpui::test]
fn more_batches_with_the_same_refs_do_not_restart_the_ahead_and_behind_step(
    cx: &mut TestAppContext,
) {
    let mut builder = CommitBatchBuilder::new();
    let first = chain_batch(&mut builder, 0, 10, 40);
    let later: Vec<CommitBatch> = (1..4)
        .map(|n| chain_batch(&mut builder, n * 10, 10, 40))
        .collect();
    let events = vec![
        LoadEvent::Opened(info(true, CommitGraph::Single)),
        LoadEvent::Commits(first),
        LoadEvent::RefsKnown(vec![git_ref(RefKind::LocalBranch, "main", 0, true)]),
    ];
    let (rig, cx) = open(cx, repository(), events);
    let started = rig.panel().read_with(cx, |p, _| p.tracking_log().len());
    assert_eq!(started, 1);
    // Built when the refs came, and again when `origin`, which has no branch here, was known.
    let builds = rig.panel().read_with(cx, |p, _| p.model_builds());
    assert_eq!(builds, 2);
    for batch in later {
        rig.tx.unbounded_send(LoadEvent::Commits(batch)).unwrap();
        cx.run_until_parked();
    }
    assert!(rig.graph().read_with(cx, |g, _| g.row_count()) >= 40);
    // The refs did not change, so nothing was built again and no second step started.
    assert_eq!(rig.panel().read_with(cx, |p, _| p.tracking_log().len()), 1);
    assert_eq!(rig.panel().read_with(cx, |p, _| p.model_builds()), builds);
}

// ---- the left edge's strip is not see-through ----------------------------------------------

/// The middle of the row `label` at the x of the left edge's strip.
fn on_the_strip_over_row(
    rig: &Rig,
    cx: &mut VisualTestContext,
    label: &str,
) -> gpui::Point<gpui::Pixels> {
    let ix = rig.panel().read_with(cx, |p, _| {
        p.rows()
            .iter()
            .position(|r| r.label == label)
            .expect("a row")
    });
    let selector: &'static str = Box::leak(format!("lp-row-{ix}").into_boxed_str());
    let row = cx.debug_bounds(selector).expect("the row is drawn");
    let strip = cx
        .debug_bounds("left-panel-resize")
        .expect("the strip is drawn");
    assert!(
        row.left() < strip.center().x && strip.center().x < row.right(),
        "the row lies under the strip: {row:?} {strip:?}"
    );
    gpui::point(strip.center().x, row.center().y)
}

#[gpui::test]
fn a_click_on_the_left_edge_does_not_click_the_row_under_it(cx: &mut TestAppContext) {
    let refs = vec![
        git_ref(RefKind::LocalBranch, "main", 0, true),
        git_ref(RefKind::Tag, "v1", 25, false),
    ];
    let (rig, cx) = open(cx, repository(), history(refs));
    let at = on_the_strip_over_row(&rig, cx, "main");
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(
        rig.graph().read_with(cx, |g, _| g.selection()),
        None,
        "a plain click"
    );
    divider_common::double_click(cx, at);
    assert_eq!(
        rig.graph().read_with(cx, |g, _| g.selection()),
        None,
        "a double-click"
    );
    assert!(!rig.main.read_with(cx, |m, _| m.right_panel_open()));
    // Control: the same row, away from the strip, is clickable.
    click_row(&rig, cx, "main");
    assert_eq!(
        rig.graph().read_with(cx, |g, _| g.selection()),
        Some(Selection::Commit(0))
    );
}

#[gpui::test]
fn the_filter_text_and_the_scroll_position_survive_a_collapse_and_an_open(cx: &mut TestAppContext) {
    // Enough branches that the list scrolls.
    let refs: Vec<GitRef> = (0..80u32)
        .map(|n| {
            git_ref(
                RefKind::LocalBranch,
                &format!("feature/{n:02}"),
                n % 40,
                n == 0,
            )
        })
        .collect();
    let (rig, cx) = open(cx, repository(), history(refs));
    let at = cx.debug_bounds("lp-filter").expect("the box").center();
    cx.simulate_click(at, Modifiers::none());
    cx.simulate_input("feature");
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert_eq!(
        rig.panel()
            .read_with(cx, |p, _| p.filter_text().to_string()),
        "feature"
    );
    rig.panel().update(cx, |p, cx| {
        let base = p.scroll_handle().0.borrow().base_handle.clone();
        base.set_offset(gpui::point(px(0.), px(-300.)));
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let offset = |rig: &Rig, cx: &mut VisualTestContext| {
        rig.panel().read_with(cx, |p, _| {
            p.scroll_handle().0.borrow().base_handle.offset().y
        })
    };
    let before = offset(&rig, cx);
    assert!(before <= px(-299.), "{before:?}");
    // Collapsed: nothing of the panel is drawn, and nothing of its state is lost.
    rig.main
        .update(cx, |m, cx| m.set_left_panel_open(false, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("lp-list").is_none());
    assert_eq!(
        rig.panel()
            .read_with(cx, |p, _| p.filter_text().to_string()),
        "feature"
    );
    rig.main.update(cx, |m, cx| m.set_left_panel_open(true, cx));
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert!(cx.debug_bounds("lp-list").is_some());
    assert_eq!(
        rig.panel()
            .read_with(cx, |p, _| p.filter_text().to_string()),
        "feature"
    );
    let shown = rig
        .panel()
        .read_with(cx, |p, cx| p.input().read(cx).text().to_string());
    assert_eq!(shown, "feature", "the box still holds it");
    assert_eq!(offset(&rig, cx), before, "the list is where it was");
}

#[gpui::test]
fn refs_that_change_while_the_panel_is_collapsed_are_right_on_the_first_frame_after_it_opens(
    cx: &mut TestAppContext,
) {
    let before = vec![
        git_ref(RefKind::LocalBranch, "main", 0, true),
        git_ref(RefKind::LocalBranch, "old", 5, false),
    ];
    let (rig, cx) = open(cx, repository(), history(before));
    assert_eq!(
        labels(&rig, cx),
        ["LOCAL", "main", "old", "REMOTE", "STASHES", "TAGS"]
    );
    rig.main
        .update(cx, |m, cx| m.set_left_panel_open(false, cx));
    cx.run_until_parked();
    let steps = rig.panel().read_with(cx, |p, _| p.tracking_log().len());
    // A checkout of another branch and a new branch, while the panel is away.
    let after = vec![
        git_ref(RefKind::LocalBranch, "main", 0, false),
        git_ref(RefKind::LocalBranch, "feature", 7, true),
        git_ref(RefKind::LocalBranch, "old", 5, false),
    ];
    rig.tx.unbounded_send(LoadEvent::RefsKnown(after)).unwrap();
    cx.run_until_parked();
    // Nothing of the panel is drawn, and no ahead and behind step ran for these refs.
    assert!(cx.debug_bounds("lp-list").is_none());
    assert_eq!(
        rig.panel().read_with(cx, |p, _| p.tracking_log().len()),
        steps,
        "no ahead and behind step ran while the panel was away"
    );
    // Opening, inside one update so that no frame is drawn before the check: the rows are the
    // new ones at once, not after the first frame.
    let main = rig.main.clone();
    let panel = rig.panel().clone();
    let (rows, ticks) = cx.update(|_, app| {
        main.update(app, |m, cx| m.set_left_panel_open(true, cx));
        let panel = panel.read(app);
        let rows: Vec<String> = panel.rows().iter().map(|r| r.label.clone()).collect();
        let ticks: Vec<String> = panel
            .rows()
            .iter()
            .filter(|r| r.is_checked_out)
            .map(|r| r.label.clone())
            .collect();
        (rows, ticks)
    });
    assert_eq!(
        rows,
        [
            "LOCAL", "feature", "main", "old", "REMOTE", "STASHES", "TAGS"
        ],
        "the first frame after the panel opens shows the new refs"
    );
    assert_eq!(ticks, ["feature"], "the tick is on the new branch");
    cx.run_until_parked();
    assert_eq!(
        labels(&rig, cx),
        [
            "LOCAL", "feature", "main", "old", "REMOTE", "STASHES", "TAGS"
        ]
    );
}
