//! Hiding and soloing branches in the graph view: the API, the selection and the scroll position
//! when the rows shown change, the search, a refresh, the lanes and the one-column graph. On
//! GPUI's test platform, with a history built in memory.
//!
//! The history has 200 commits, commit `k` at row `k`. A feature branch of the 20 odd commits
//! `1, 3, .., 39` forks from main at commit 40 and is not merged; main is every other commit and
//! is checked out at commit 0. Commit 150 on main merges commit 199. Hiding the feature leaves 180
//! rows: commit `k` of main is then at row `k / 2` below 40 and at row `k - 20` from 40 on.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use common::*;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{
    open_main_window_with_loader, GraphView, MainView, RefreshEvent, RowMark, Selection,
    SelectionChanged, Session, StartState, VisibilityChanged,
};
use gitmedussa_core::{
    CommitBatch, CommitBatchBuilder, CommitGraph, CommitView, GitRef, LoadEvent, ObjectId, RefKind,
    RowIndex,
};
use gpui::{Entity, TestAppContext};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

const ROW_H: f32 = 34.;
const TOTAL: u32 = 200;
const HIDDEN_ROWS: u32 = 20;

type Tx = UnboundedSender<LoadEvent<CommitBatch>>;

fn is_feature(k: u32) -> bool {
    k % 2 == 1 && k < 40
}

fn parents_of(k: u32, total: u32) -> Vec<u32> {
    if k + 1 >= total {
        return vec![];
    }
    if is_feature(k) {
        return vec![if k + 2 < 40 { k + 2 } else { 40 }];
    }
    if k == 150 && total > 199 {
        return vec![151, 199];
    }
    let mut next = k + 1;
    while is_feature(next) {
        next += 1;
    }
    vec![next]
}

/// The commits `first..total` of the history, as one batch, newest first.
fn commits(first: u32, total: u32) -> Vec<LoadEvent<CommitBatch>> {
    vec![
        LoadEvent::Opened(info(false, CommitGraph::Single)),
        batch(&mut CommitBatchBuilder::new(), first..total, total),
    ]
}

/// The commits `rows` of the history of `total` commits, as one batch. The batches of one load
/// come from one builder.
fn batch(
    builder: &mut CommitBatchBuilder,
    rows: std::ops::Range<u32>,
    total: u32,
) -> LoadEvent<CommitBatch> {
    for k in rows {
        let parents: Vec<ObjectId> = parents_of(k, total).into_iter().map(oid).collect();
        let subject = format!("Commit number {k}");
        builder.push(CommitView {
            id: oid(k),
            parents: &parents,
            author_name: "Ada Lovelace",
            author_email: "ada@example.org",
            author_time: 1_700_000_000 - i64::from(k) * 3600,
            author_utc_offset_minutes: 0,
            subject: &subject,
        });
    }
    LoadEvent::Commits(builder.take_batch())
}

fn feature() -> GitRef {
    branch("feature", 1, false)
}

fn main_branch() -> GitRef {
    branch("main", 0, true)
}

fn load(refs: Vec<GitRef>) -> Vec<LoadEvent<CommitBatch>> {
    let mut events = commits(0, TOTAL);
    events.push(LoadEvent::RefsKnown(refs));
    events.push(LoadEvent::Finished {
        total: TOTAL,
        stashes_unresolved: false,
    });
    events
}

fn session(events: Vec<LoadEvent<CommitBatch>>) -> (Tx, Session) {
    let (tx, s) = Session::injected();
    for e in events {
        tx.unbounded_send(e).unwrap();
    }
    (tx, s)
}

struct Shown<'a> {
    graph: Entity<GraphView>,
    cx: &'a mut VisualTestContext,
    refresh: Rc<RefCell<Vec<RefreshEvent>>>,
    selections: Rc<RefCell<Vec<Option<Selection>>>>,
    changes: Rc<RefCell<u32>>,
}

fn show(cx: &mut TestAppContext) -> Shown<'_> {
    cx.update(gitmedussa::bind_graph_keys);
    let (tx, s) = session(load(vec![main_branch(), feature()]));
    std::mem::forget(tx);
    let window = common::open_now(cx, |cx| {
        open_main_window_with_loader(
            StartState::Repository(PathBuf::from("projects").join("lumen-notes")),
            Some(s),
            Rc::new(|_, _| Session::injected().1),
            cx,
        )
    });
    let view: Entity<MainView> = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    let graph = view.read_with(cx, |m, _| m.graph().unwrap());
    let refresh = Rc::new(RefCell::new(Vec::new()));
    let selections = Rc::new(RefCell::new(Vec::new()));
    let changes = Rc::new(RefCell::new(0));
    let (r, s, c) = (refresh.clone(), selections.clone(), changes.clone());
    cx.update(|_, cx| {
        cx.subscribe(&graph, move |_, e: &RefreshEvent, _| {
            r.borrow_mut().push(e.clone())
        })
        .detach();
        cx.subscribe(&graph, move |_, e: &SelectionChanged, _| {
            s.borrow_mut().push(e.0)
        })
        .detach();
        cx.subscribe(&graph, move |_, _: &VisibilityChanged, _| {
            *c.borrow_mut() += 1
        })
        .detach();
    });
    Shown {
        graph,
        cx,
        refresh,
        selections,
        changes,
    }
}

impl Shown<'_> {
    fn select(&mut self, row: u32) {
        let g = self.graph.clone();
        self.cx
            .update(|window, cx| g.update(cx, |g, cx| g.select_commit_row(row, window, cx)));
        self.settle();
        self.selections.borrow_mut().clear();
        self.refresh.borrow_mut().clear();
    }

    fn scroll_to(&mut self, row: u32) {
        self.graph.update(self.cx, |g, cx| g.scroll_to_row(row, cx));
        self.settle();
    }

    /// Delivers the frames the window asks for, until it asks for no more.
    fn settle(&mut self) {
        for _ in 0..400 {
            self.cx.run_until_parked();
            if self
                .cx
                .update(|window, app| window.run_next_frame_callbacks(app))
                == 0
            {
                return;
            }
        }
        panic!("the window keeps asking for frames");
    }

    fn top(&mut self) -> f32 {
        self.graph.read_with(self.cx, |g, _| g.scroll_top())
    }

    fn rows(&mut self) -> u32 {
        self.graph.read_with(self.cx, |g, _| g.row_count())
    }

    fn selection(&mut self) -> Option<Selection> {
        self.graph.read_with(self.cx, |g, _| g.selection())
    }

    fn selected_id(&mut self) -> Option<ObjectId> {
        self.graph.read_with(self.cx, |g, _| g.selected_commit_id())
    }

    fn hide(&mut self, branch: &GitRef) -> bool {
        let changed = self.graph.update(self.cx, |g, cx| g.hide(branch, cx));
        self.settle();
        changed
    }

    fn show_all(&mut self) -> bool {
        let changed = self.graph.update(self.cx, |g, cx| g.show_all(cx));
        self.settle();
        changed
    }

    fn changes(&self) -> u32 {
        *self.changes.borrow()
    }
}

/// The row commit `k` of main has once the feature is hidden.
fn shown_row(k: u32) -> RowIndex {
    assert!(!is_feature(k));
    if k < 40 {
        k / 2
    } else {
        k - HIDDEN_ROWS
    }
}

#[gpui::test]
fn hiding_soloing_and_showing_all_change_the_rows_and_say_so(cx: &mut TestAppContext) {
    let mut t = show(cx);
    assert_eq!(t.rows(), TOTAL);
    assert!(t.hide(&feature()));
    assert_eq!(t.changes(), 1);
    assert_eq!(t.rows(), TOTAL - HIDDEN_ROWS);
    t.graph.read_with(t.cx, |g, _| {
        assert!(g.is_hidden(&feature()));
        assert!(!g.is_hidden(&main_branch()));
        assert_eq!(g.hidden_count(), 1);
        assert!(!g.is_commit_visible(&oid(1)));
        assert!(g.is_commit_hidden(&oid(1)));
        assert!(g.is_commit_visible(&oid(2)));
        assert!(!g.is_commit_hidden(&oid(2)));
        assert_eq!(
            g.commit_count(),
            TOTAL,
            "the status bar counts every commit loaded"
        );
    });
    assert!(!t.hide(&feature()), "hidden already");
    assert_eq!(t.changes(), 1, "nothing changed, nothing said");
    // A tag cannot be hidden.
    let tag = GitRef {
        kind: RefKind::Tag,
        name: "v1".into(),
        target: oid(3),
        is_checked_out: false,
    };
    assert!(!t.hide(&tag));

    let unhidden = t.graph.update(t.cx, |g, cx| g.unhide(&feature(), cx));
    t.settle();
    assert!(unhidden);
    assert_eq!(t.rows(), TOTAL);
    assert_eq!(t.changes(), 2);

    // Solo the feature: main is hidden, but it is HEAD, so its commits stay.
    let soloed = t.graph.update(t.cx, |g, cx| g.solo(&feature(), cx));
    t.settle();
    assert!(soloed);
    t.graph.read_with(t.cx, |g, _| {
        assert!(g.is_hidden(&main_branch()));
        assert!(!g.is_hidden(&feature()));
        assert_eq!(g.hidden_count(), 1);
        assert_eq!(g.row_count(), TOTAL);
    });
    assert!(t.show_all());
    assert!(!t.show_all(), "nothing hidden any more");
    assert_eq!(t.graph.read_with(t.cx, |g, _| g.hidden_count()), 0);

    // A whole remote at once.
    let remotes = [
        GitRef {
            kind: RefKind::RemoteBranch,
            name: "origin/a".into(),
            target: oid(1),
            is_checked_out: false,
        },
        GitRef {
            kind: RefKind::RemoteBranch,
            name: "origin/b".into(),
            target: oid(1),
            is_checked_out: false,
        },
    ];
    let hidden = t.graph.update(t.cx, |g, cx| g.hide_all(&remotes, cx));
    t.settle();
    assert!(!hidden, "branches that are not among the refs are not kept");
}

#[gpui::test]
fn a_whole_remote_is_hidden_at_once(cx: &mut TestAppContext) {
    let mut t = show(cx);
    let remotes = [
        branch("origin/feature", 1, false),
        branch("origin/main", 0, false),
    ]
    .map(|mut r| {
        r.kind = RefKind::RemoteBranch;
        r
    });
    let mut refs = vec![main_branch(), feature()];
    refs.extend(remotes.iter().cloned());
    refresh_with(&mut t, refs);
    let hidden = t.graph.update(t.cx, |g, cx| g.hide_all(&remotes, cx));
    t.settle();
    assert!(hidden);
    t.graph.read_with(t.cx, |g, _| {
        assert_eq!(g.hidden_count(), 2);
        assert!(remotes.iter().all(|r| g.is_hidden(r)));
    });
    assert_eq!(t.rows(), TOTAL, "the local branches keep every commit");
    let again = t.graph.update(t.cx, |g, cx| g.hide_all(&remotes, cx));
    assert!(!again);
}

#[gpui::test]
fn a_whole_remote_is_shown_again_at_once_and_the_hidden_names_can_be_read(cx: &mut TestAppContext) {
    let mut t = show(cx);
    let remotes = [
        branch("origin/feature", 1, false),
        branch("origin/main", 0, false),
    ]
    .map(|mut r| {
        r.kind = RefKind::RemoteBranch;
        r
    });
    let mut refs = vec![main_branch(), feature()];
    refs.extend(remotes.iter().cloned());
    refresh_with(&mut t, refs);
    t.graph.update(t.cx, |g, cx| g.hide_all(&remotes, cx));
    t.hide(&feature());
    t.graph.read_with(t.cx, |g, _| {
        assert_eq!(
            g.hidden_branches(),
            vec![
                (RefKind::LocalBranch, "feature".to_string()),
                (RefKind::RemoteBranch, "origin/feature".to_string()),
                (RefKind::RemoteBranch, "origin/main".to_string()),
            ]
        );
    });
    let before = t.changes();
    let shown = t.graph.update(t.cx, |g, cx| g.unhide_all(&remotes, cx));
    t.settle();
    assert!(shown);
    assert_eq!(t.changes(), before + 1, "one change for the whole remote");
    t.graph.read_with(t.cx, |g, _| {
        assert_eq!(g.hidden_count(), 1);
        assert!(g.is_hidden(&feature()));
    });
    let again = t.graph.update(t.cx, |g, cx| g.unhide_all(&remotes, cx));
    assert!(!again);
}

#[gpui::test]
fn a_label_comes_and_goes_with_its_branch_when_the_rows_stay(cx: &mut TestAppContext) {
    let mut t = show(cx);
    assert!(t.hide(&feature()));
    assert!(t.cx.debug_bounds("graph-row-0-label-0").is_some(), "main");
    // Main is HEAD: hiding it keeps every row, only its label goes.
    assert!(t.hide(&main_branch()));
    assert_eq!(t.rows(), TOTAL - HIDDEN_ROWS);
    assert!(t.cx.debug_bounds("graph-row-0-label-0").is_none());
    let shown = t.graph.update(t.cx, |g, cx| g.unhide(&main_branch(), cx));
    t.settle();
    assert!(shown);
    assert!(t.cx.debug_bounds("graph-row-0-label-0").is_some());
}

#[gpui::test]
fn a_selected_commit_that_stays_shown_stays_selected_at_its_new_row(cx: &mut TestAppContext) {
    let mut t = show(cx);
    t.select(50);
    assert!(t.hide(&feature()));
    assert_eq!(t.selection(), Some(Selection::Commit(shown_row(50))));
    assert_eq!(t.selected_id(), Some(oid(50)));
    assert!(
        t.selections.borrow().is_empty(),
        "the same commit stays selected"
    );
    assert_eq!(*t.refresh.borrow(), [RefreshEvent::RowsMoved]);
    assert!(t.show_all());
    assert_eq!(t.selection(), Some(Selection::Commit(50)));
    assert_eq!(t.selected_id(), Some(oid(50)));
}

#[gpui::test]
fn a_selected_commit_whose_parents_move_tells_the_details_panel(cx: &mut TestAppContext) {
    let mut t = show(cx);
    // Commit 0 stays at row 0; its parent, commit 2, moves from row 2 to row 1.
    t.select(0);
    assert!(t.hide(&feature()));
    assert_eq!(t.selection(), Some(Selection::Commit(0)));
    assert_eq!(*t.refresh.borrow(), [RefreshEvent::RowsMoved]);
    let parent = |t: &mut Shown<'_>| {
        t.graph
            .update(t.cx, |g, _| g.commit_summary(0))
            .and_then(|summary| summary.parents[0].row)
    };
    assert_eq!(parent(&mut t), Some(shown_row(2)));
    t.refresh.borrow_mut().clear();
    assert!(t.show_all());
    assert_eq!(*t.refresh.borrow(), [RefreshEvent::RowsMoved]);
    assert_eq!(parent(&mut t), Some(2));
}

#[gpui::test]
fn two_changes_between_two_frames_keep_the_top_row(cx: &mut TestAppContext) {
    let mut t = show(cx);
    t.scroll_to(100);
    t.graph.update(t.cx, |g, cx| {
        assert!(g.hide(&feature(), cx));
        assert!(g.show_all(cx));
    });
    t.settle();
    assert_eq!(t.top(), 100. * ROW_H);
}

#[gpui::test]
fn a_selected_commit_that_is_hidden_is_deselected(cx: &mut TestAppContext) {
    let mut t = show(cx);
    t.select(5);
    assert!(t.hide(&feature()));
    assert_eq!(t.selection(), None);
    assert_eq!(*t.selections.borrow(), [None]);
}

#[gpui::test]
fn a_jump_to_a_hidden_commit_does_nothing(cx: &mut TestAppContext) {
    let mut t = show(cx);
    t.select(50);
    assert!(t.hide(&feature()));
    let g = t.graph.clone();
    let jumped =
        t.cx.update(|window, cx| g.update(cx, |g, cx| g.select_commit_id(&oid(7), window, cx)));
    assert!(!jumped);
    assert_eq!(t.selected_id(), Some(oid(50)));
    let jumped =
        t.cx.update(|window, cx| g.update(cx, |g, cx| g.select_commit_id(&oid(60), window, cx)));
    assert!(jumped);
    assert_eq!(t.selection(), Some(Selection::Commit(shown_row(60))));
}

#[gpui::test]
fn the_top_row_keeps_its_place_on_screen(cx: &mut TestAppContext) {
    let mut t = show(cx);
    t.scroll_to(100);
    assert_eq!(t.top(), 100. * ROW_H);
    assert!(t.hide(&feature()));
    assert_eq!(t.top(), shown_row(100) as f32 * ROW_H);
    assert!(t.show_all());
    assert_eq!(t.top(), 100. * ROW_H);
}

#[gpui::test]
fn the_selected_row_on_screen_keeps_its_place_on_screen(cx: &mut TestAppContext) {
    let mut t = show(cx);
    t.scroll_to(100);
    t.select(104);
    let top = t.top();
    let on_screen = 104. * ROW_H - top;
    assert!(t.hide(&feature()));
    assert_eq!(shown_row(104) as f32 * ROW_H - t.top(), on_screen);
}

#[gpui::test]
fn a_hidden_top_row_gives_its_place_to_the_next_row_shown(cx: &mut TestAppContext) {
    let mut t = show(cx);
    t.scroll_to(5);
    assert!(t.hide(&feature()));
    // Commit 5 is hidden; commit 6 is the first shown after it.
    assert_eq!(t.top(), shown_row(6) as f32 * ROW_H);
}

fn query(t: &mut Shown<'_>, text: &str) {
    t.graph.update(t.cx, |g, cx| {
        g.set_search_query(text, cx);
    });
    t.settle();
}

fn count_text(t: &mut Shown<'_>) -> Option<String> {
    t.graph
        .update(t.cx, |g, _| g.search_count_text().map(|s| s.to_string()))
}

#[gpui::test]
fn the_search_looks_only_at_the_commits_shown(cx: &mut TestAppContext) {
    let mut t = show(cx);
    // "Commit number 3" is in commits 3 and 30 to 39; of those 3, 31, 33, .., 39 are the
    // feature's.
    query(&mut t, "Commit number 3");
    assert_eq!(count_text(&mut t).as_deref(), Some("11 matches"));
    assert!(t.hide(&feature()));
    assert_eq!(count_text(&mut t).as_deref(), Some("5 matches"));
    let first = t.graph.update(t.cx, |g, cx| g.step_search(false, cx));
    assert_eq!(first, Some(shown_row(30)));
    assert_eq!(t.selected_id(), Some(oid(30)));
    let next = t.graph.update(t.cx, |g, cx| g.step_search(false, cx));
    assert_eq!(next, Some(shown_row(32)));
    assert_eq!(count_text(&mut t).as_deref(), Some("2 of 5"));
    t.scroll_to(shown_row(30));
    let marks = t.graph.read_with(t.cx, |g, _| g.search_marks());
    let mark = |row: RowIndex| marks.iter().find(|(r, _)| *r == row).map(|(_, m)| *m);
    assert_eq!(mark(shown_row(34)), Some(RowMark::Match));
    assert_eq!(mark(shown_row(40)), Some(RowMark::Dim));
    assert!(t.show_all());
    // Commit 32 is still selected: the fourth of 3, 30, 31, 32, ..
    assert_eq!(count_text(&mut t).as_deref(), Some("4 of 11"));
}

#[gpui::test]
fn the_lanes_are_laid_out_for_the_rows_shown(cx: &mut TestAppContext) {
    let mut t = show(cx);
    let widest = |t: &mut Shown<'_>| {
        t.graph
            .read_with(t.cx, |g, _| g.painted_rows().window.max_width())
    };
    assert_eq!(widest(&mut t), 2, "main and the feature");
    assert!(t.hide(&feature()));
    assert_eq!(widest(&mut t), 1, "no lane left where the feature was");
    let first = t.graph.read_with(t.cx, |g, _| g.painted_rows().first);
    assert_eq!(first, 0);
}

#[gpui::test]
fn the_one_column_graph_draws_the_rows_shown(cx: &mut TestAppContext) {
    let mut t = show(cx);
    t.graph.update(t.cx, |g, cx| g.set_narrow(true, cx));
    t.settle();
    assert!(t.hide(&feature()));
    // Commit 150 is a merge: drawn as one at its new row, which is a plain commit's row number
    // in the whole history.
    t.scroll_to(shown_row(150) - 2);
    let at = shown_row(150);
    assert!(t
        .cx
        .debug_bounds(leak(format!("narrow-row-{at}-merge")))
        .is_some());
    assert!(t
        .cx
        .debug_bounds(leak(format!("narrow-row-{}-merge", at + 1)))
        .is_none());
}

fn refresh_with(t: &mut Shown<'_>, refs: Vec<GitRef>) {
    let (tx, s) = session(load(refs));
    std::mem::forget(tx);
    let started = t.graph.update(t.cx, |g, cx| g.check(s, cx));
    assert!(started);
    t.settle();
}

#[gpui::test]
fn a_refresh_with_the_same_history_keeps_the_hidden_branches(cx: &mut TestAppContext) {
    let mut t = show(cx);
    assert!(t.hide(&feature()));
    // A new tag: only the labels change.
    let mut refs = vec![main_branch(), feature()];
    refs.push(GitRef {
        kind: RefKind::Tag,
        name: "v1".into(),
        target: oid(40),
        is_checked_out: false,
    });
    refresh_with(&mut t, refs);
    assert_eq!(*t.refresh.borrow(), [RefreshEvent::Labels]);
    assert_eq!(t.rows(), TOTAL - HIDDEN_ROWS);
    assert!(t.graph.read_with(t.cx, |g, _| g.is_hidden(&feature())));
}

#[gpui::test]
fn a_deleted_hidden_branch_drops_out_on_a_refresh(cx: &mut TestAppContext) {
    let mut t = show(cx);
    t.select(50);
    assert!(t.hide(&feature()));
    let before = t.changes();
    refresh_with(&mut t, vec![main_branch()]);
    assert_eq!(t.graph.read_with(t.cx, |g, _| g.hidden_count()), 0);
    assert_eq!(
        t.rows(),
        TOTAL,
        "no ref reaches the feature's commits: they are shown"
    );
    assert!(t.changes() > before);
    assert_eq!(t.selected_id(), Some(oid(50)));
    assert_eq!(t.selection(), Some(Selection::Commit(50)));
}

#[gpui::test]
fn a_rebuild_keeps_the_hidden_branches(cx: &mut TestAppContext) {
    let mut t = show(cx);
    assert!(t.hide(&feature()));
    t.select(shown_row(60));
    assert_eq!(t.selected_id(), Some(oid(60)));
    // The history differs (one commit less at the bottom): a rebuild from a new load.
    let total = TOTAL - 1;
    let mut events = commits(0, total);
    events.push(LoadEvent::RefsKnown(vec![main_branch(), feature()]));
    events.push(LoadEvent::Finished {
        total,
        stashes_unresolved: false,
    });
    let (tx, s) = session(events);
    std::mem::forget(tx);
    t.graph.update(t.cx, |g, cx| g.rebuild(s, cx));
    t.settle();
    assert!(!t.graph.read_with(t.cx, |g, _| g.is_frozen()));
    assert!(t.graph.read_with(t.cx, |g, _| g.is_hidden(&feature())));
    assert_eq!(t.rows(), total - HIDDEN_ROWS);
    assert_eq!(t.selected_id(), Some(oid(60)));
    assert_eq!(t.selection(), Some(Selection::Commit(shown_row(60))));
}

#[gpui::test]
fn a_rebuild_whose_refs_come_late_stays_frozen_until_they_come(cx: &mut TestAppContext) {
    let mut t = show(cx);
    assert!(t.hide(&feature()));
    t.select(shown_row(60));
    let top = t.top();
    // The loader sends the batches and the refs in either order: here the batches first.
    let total = TOTAL - 1;
    let (tx, s) = session(commits(0, total));
    t.graph.update(t.cx, |g, cx| g.rebuild(s, cx));
    t.settle();
    assert!(
        t.graph.read_with(t.cx, |g, _| g.is_frozen()),
        "without the refs the rows shown are not known"
    );
    tx.unbounded_send(LoadEvent::RefsKnown(vec![main_branch(), feature()]))
        .unwrap();
    tx.unbounded_send(LoadEvent::Finished {
        total,
        stashes_unresolved: false,
    })
    .unwrap();
    t.settle();
    assert!(!t.graph.read_with(t.cx, |g, _| g.is_frozen()));
    assert_eq!(t.rows(), total - HIDDEN_ROWS);
    assert_eq!(t.selected_id(), Some(oid(60)));
    assert_eq!(t.selection(), Some(Selection::Commit(shown_row(60))));
    assert_eq!(t.top(), top);
}

#[gpui::test]
fn a_frozen_graph_keeps_its_lanes_when_the_refs_of_the_rebuild_come(cx: &mut TestAppContext) {
    let mut t = show(cx);
    assert!(t.hide(&feature()));
    t.select(shown_row(60));
    let painted = |t: &mut Shown<'_>| {
        t.graph.read_with(t.cx, |g, _| {
            let painted = g.painted_rows();
            (
                painted.first,
                painted.window.len(),
                painted.window.max_width(),
            )
        })
    };
    let before = painted(&mut t);
    assert!(before.1 > 0);
    // The refs come after the first rows, which do not reach the selected commit yet: they
    // change the rows shown while the graph is frozen.
    let total = TOTAL - 1;
    let mut builder = CommitBatchBuilder::new();
    let (tx, s) = session(vec![
        LoadEvent::Opened(info(false, CommitGraph::Single)),
        batch(&mut builder, 0..30, total),
    ]);
    t.graph.update(t.cx, |g, cx| g.rebuild(s, cx));
    t.settle();
    assert!(t.graph.read_with(t.cx, |g, _| g.is_frozen()));
    assert_eq!(painted(&mut t), before);
    tx.unbounded_send(LoadEvent::RefsKnown(vec![main_branch(), feature()]))
        .unwrap();
    t.settle();
    assert!(t.graph.read_with(t.cx, |g, _| g.is_frozen()));
    assert_eq!(painted(&mut t), before, "the frozen rows keep their lanes");
    tx.unbounded_send(batch(&mut builder, 30..total, total))
        .unwrap();
    tx.unbounded_send(LoadEvent::Finished {
        total,
        stashes_unresolved: false,
    })
    .unwrap();
    t.settle();
    assert!(!t.graph.read_with(t.cx, |g, _| g.is_frozen()));
    assert_eq!(t.selected_id(), Some(oid(60)));
    assert_eq!(t.selection(), Some(Selection::Commit(shown_row(60))));
}

#[gpui::test]
fn a_new_load_starts_with_nothing_hidden(cx: &mut TestAppContext) {
    let mut t = show(cx);
    assert!(t.hide(&feature()));
    let (tx, s) = session(load(vec![main_branch(), feature()]));
    std::mem::forget(tx);
    t.graph.update(t.cx, |g, cx| g.start(s, cx));
    t.settle();
    assert_eq!(t.graph.read_with(t.cx, |g, _| g.hidden_count()), 0);
    assert_eq!(t.rows(), TOTAL);
}

#[gpui::test]
fn a_rebuild_that_drops_a_deleted_hidden_branch_says_so(cx: &mut TestAppContext) {
    let mut t = show(cx);
    assert!(t.hide(&feature()));
    let before = t.changes();
    // The history differs and the feature is gone from the refs: a rebuild whose load forgets
    // the hidden branch. The left panel's eyes must hear of it.
    let total = TOTAL - 1;
    let mut events = commits(0, total);
    events.push(LoadEvent::RefsKnown(vec![main_branch()]));
    events.push(LoadEvent::Finished {
        total,
        stashes_unresolved: false,
    });
    let (tx, s) = session(events);
    std::mem::forget(tx);
    t.graph.update(t.cx, |g, cx| g.rebuild(s, cx));
    t.settle();
    assert_eq!(t.graph.read_with(t.cx, |g, _| g.hidden_count()), 0);
    assert_eq!(t.rows(), total);
    assert!(
        t.changes() > before,
        "no VisibilityChanged for the dropped branch"
    );
}

#[gpui::test]
fn a_rebuild_whose_refs_come_late_and_drop_the_hidden_branch_says_so(cx: &mut TestAppContext) {
    let mut t = show(cx);
    assert!(t.hide(&feature()));
    let before = t.changes();
    let total = TOTAL - 1;
    let (tx, s) = session(commits(0, total));
    t.graph.update(t.cx, |g, cx| g.rebuild(s, cx));
    t.settle();
    assert_eq!(t.graph.read_with(t.cx, |g, _| g.hidden_count()), 1);
    tx.unbounded_send(LoadEvent::RefsKnown(vec![main_branch()]))
        .unwrap();
    tx.unbounded_send(LoadEvent::Finished {
        total,
        stashes_unresolved: false,
    })
    .unwrap();
    t.settle();
    assert_eq!(t.graph.read_with(t.cx, |g, _| g.hidden_count()), 0);
    assert!(
        t.changes() > before,
        "no VisibilityChanged for the dropped branch"
    );
}

// ---- a selection of several commits ------------------------------------------------------------

impl Shown<'_> {
    /// A click on row `row` with `modifiers`: none, Cmd (Ctrl) or Shift.
    fn click_row(&mut self, row: u32, modifiers: gpui::Modifiers) {
        let at = self
            .cx
            .debug_bounds(leak(format!("graph-row-{row}")))
            .expect("the row is drawn")
            .center();
        self.cx.simulate_click(at, modifiers);
        self.settle();
    }

    fn cmd_click_row(&mut self, row: u32) {
        let m = self.cx.update(|_, cx| gpui::Modifiers::secondary_key(cx));
        self.click_row(row, m);
    }

    fn picked(&mut self, rows: std::ops::Range<u32>) -> Vec<u32> {
        self.graph.read_with(self.cx, |g, _| {
            rows.filter(|&r| g.is_row_selected(r)).collect()
        })
    }
}

fn several(oldest: u32, newest: u32, count: u32) -> Option<Selection> {
    Some(Selection::Several(gitmedussa::Comparison {
        oldest,
        newest,
        count,
    }))
}

#[gpui::test]
fn hidden_commits_leave_a_selection_of_several_and_the_rest_keep_their_commits(
    cx: &mut TestAppContext,
) {
    let mut t = show(cx);
    t.click_row(0, gpui::Modifiers::none());
    t.cmd_click_row(1);
    t.cmd_click_row(4);
    t.cmd_click_row(10);
    assert_eq!(t.selection(), several(10, 0, 4));
    assert!(t.hide(&feature()));
    // Commit 1 is hidden; commits 0, 4 and 10 are now at rows 0, 2 and 5.
    assert_eq!(t.selection(), several(shown_row(10), 0, 3));
    assert_eq!(
        t.picked(0..TOTAL - HIDDEN_ROWS),
        vec![0, shown_row(4), shown_row(10)]
    );
    assert_eq!(
        t.selections.borrow().last().copied(),
        Some(several(5, 0, 3))
    );
}

#[gpui::test]
fn a_shift_range_loses_its_hidden_rows(cx: &mut TestAppContext) {
    let mut t = show(cx);
    t.click_row(0, gpui::Modifiers::none());
    t.click_row(6, gpui::Modifiers::shift());
    assert_eq!(t.selection(), several(6, 0, 7));
    assert!(t.hide(&feature()));
    // Commits 0, 2, 4 and 6 stay, at rows 0 to 3.
    assert_eq!(t.selection(), several(3, 0, 4));
    assert_eq!(t.picked(0..TOTAL - HIDDEN_ROWS), vec![0, 1, 2, 3]);
}

#[gpui::test]
fn one_commit_left_of_several_is_a_single_selection(cx: &mut TestAppContext) {
    let mut t = show(cx);
    t.click_row(4, gpui::Modifiers::none());
    t.cmd_click_row(1);
    t.cmd_click_row(3);
    assert!(t.hide(&feature()));
    assert_eq!(t.selection(), Some(Selection::Commit(shown_row(4))));
    assert_eq!(t.picked(0..TOTAL - HIDDEN_ROWS), vec![shown_row(4)]);
    assert_eq!(
        t.selections.borrow().last().copied(),
        Some(Some(Selection::Commit(shown_row(4))))
    );
}

#[gpui::test]
fn a_selection_of_only_hidden_commits_is_none(cx: &mut TestAppContext) {
    let mut t = show(cx);
    t.click_row(1, gpui::Modifiers::none());
    t.cmd_click_row(3);
    assert!(t.hide(&feature()));
    assert_eq!(t.selection(), None);
    assert_eq!(t.selections.borrow().last().copied(), Some(None));
}

#[gpui::test]
fn a_shift_click_after_the_selected_commit_was_hidden_starts_from_no_old_row(
    cx: &mut TestAppContext,
) {
    let mut t = show(cx);
    // Feature commit 3, at row 3, is selected and then hidden.
    t.click_row(3, gpui::Modifiers::none());
    assert!(t.hide(&feature()));
    assert_eq!(t.selection(), None);
    // Row 3 is now main's commit 6, which nobody picked: no range starts there.
    t.click_row(10, gpui::Modifiers::shift());
    assert_eq!(t.selection(), Some(Selection::Commit(10)));
}

#[gpui::test]
fn the_first_and_the_last_row_keys_go_over_the_rows_shown_only(cx: &mut TestAppContext) {
    let mut t = show(cx);
    assert!(t.hide(&feature()));
    t.select(shown_row(100));
    t.cx.simulate_keystrokes("end");
    assert_eq!(
        t.selection(),
        Some(Selection::Commit(TOTAL - HIDDEN_ROWS - 1))
    );
    t.cx.simulate_keystrokes("home");
    assert_eq!(t.selection(), Some(Selection::Commit(0)));
    t.cx.simulate_keystrokes("j");
    assert_eq!(t.selection(), Some(Selection::Commit(1)));
}
