//! A refresh in the graph view: the comparison, labels only, and the rebuild behind a frozen copy
//! of the visible rows that keeps the user's place. On GPUI's test platform, with histories built
//! in memory: commit `k` of a chain is `oid(k)`, so `chain(first, total)` with a smaller `first`
//! is the same history with new commits on top.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use common::*;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{
    GraphView, MainView, RefreshEvent, Selection, SelectionChanged, Session, StartState,
    open_main_window_with_loader,
};
use gitmedussa_core::{
    CommitBatch, CommitBatchBuilder, CommitGraph, Error, GitRef, LoadEvent, RefKind,
};
use gpui::{Entity, TestAppContext};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

const ROW_H: f32 = 34.;

type Tx = UnboundedSender<LoadEvent<CommitBatch>>;

/// The events of a whole load of the chain `first..total`, cut every `cut` rows, with `refs`.
fn load(first: u32, total: u32, cut: u32, refs: Vec<GitRef>) -> Vec<LoadEvent<CommitBatch>> {
    let mut b = CommitBatchBuilder::new();
    let mut events = vec![LoadEvent::Opened(info(false, CommitGraph::Single))];
    let mut at = first;
    while at < total {
        let n = cut.min(total - at);
        events.push(LoadEvent::Commits(chain_batch(&mut b, at, n, total)));
        at += n;
    }
    events.push(LoadEvent::RefsKnown(refs));
    events.push(LoadEvent::Finished {
        total: total - first,
        stashes_unresolved: false,
    });
    events
}

fn main_at(k: u32) -> Vec<GitRef> {
    vec![branch("main", k, true)]
}

/// A session with `events` queued and its sender kept, for sending more.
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
}

/// A window showing the finished load of the chain `first..total`, with `main` on its top.
fn show(cx: &mut TestAppContext, first: u32, total: u32) -> Shown<'_> {
    cx.update(gitmedussa::bind_graph_keys);
    let (tx, s) = session(load(first, total, total, main_at(first)));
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
    let (r, s) = (refresh.clone(), selections.clone());
    cx.update(|_, cx| {
        cx.subscribe(&graph, move |_, e: &RefreshEvent, _| {
            r.borrow_mut().push(e.clone())
        })
        .detach();
        cx.subscribe(&graph, move |_, e: &SelectionChanged, _| {
            s.borrow_mut().push(e.0)
        })
        .detach();
    });
    Shown {
        graph,
        cx,
        refresh,
        selections,
    }
}

impl Shown<'_> {
    fn select(&mut self, row: u32) {
        let g = self.graph.clone();
        self.cx
            .update(|window, cx| g.update(cx, |g, cx| g.select_commit_row(row, window, cx)));
        self.cx.run_until_parked();
        self.selections.borrow_mut().clear();
    }

    fn scroll_to(&mut self, row: u32) {
        self.graph.update(self.cx, |g, cx| g.scroll_to_row(row, cx));
        self.cx.run_until_parked();
    }

    fn top(&mut self) -> f32 {
        self.graph.read_with(self.cx, |g, _| g.scroll_top())
    }

    fn selected_id(&mut self) -> Option<gitmedussa_core::ObjectId> {
        self.graph.read_with(self.cx, |g, _| g.selected_commit_id())
    }

    fn frozen(&mut self) -> bool {
        self.graph.read_with(self.cx, |g, _| g.is_frozen())
    }

    fn rebuild(&mut self, s: Session) {
        self.graph.update(self.cx, |g, cx| g.rebuild(s, cx));
    }

    fn check(&mut self, s: Session) -> bool {
        let started = self.graph.update(self.cx, |g, cx| g.check(s, cx));
        self.cx.run_until_parked();
        started
    }
}

#[gpui::test]
fn the_same_history_changes_only_the_labels_and_keeps_the_place(cx: &mut TestAppContext) {
    let mut t = show(cx, 0, 300);
    t.scroll_to(40);
    t.select(45);
    let top = t.top();
    let version = t.graph.read_with(t.cx, |g, _| g.refs_version());
    let refs = vec![branch("main", 0, true), branch("feature", 50, false)];
    let (_tx, s) = session(load(0, 300, 100, refs));
    assert!(t.check(s));
    assert_eq!(*t.refresh.borrow(), vec![RefreshEvent::Labels]);
    t.graph.read_with(t.cx, |g, _| {
        assert_eq!(g.row_count(), 300);
        assert_eq!(g.refs().len(), 2);
        assert!(g.refs_version() > version, "the panel sees new refs");
        assert_eq!(g.selection(), Some(Selection::Commit(45)));
    });
    assert_eq!(t.top(), top);
    assert!(t.selections.borrow().is_empty());
    assert!(!t.graph.read_with(t.cx, |g, _| g.is_refreshing()));
}

#[gpui::test]
fn a_check_is_refused_while_the_shown_load_goes_on(cx: &mut TestAppContext) {
    let mut t = show(cx, 0, 300);
    let (_tx, s) = session(load(0, 300, 100, main_at(0)));
    assert!(t.check(s), "the first is taken");
    // A load still running (a rebuild) refuses a comparison.
    let (_keep, filling) = session(vec![LoadEvent::Commits(chain_batch(
        &mut CommitBatchBuilder::new(),
        0,
        10,
        300,
    ))]);
    t.rebuild(filling);
    let (_tx, s) = session(load(0, 300, 100, main_at(0)));
    assert!(!t.check(s));
}

#[gpui::test]
fn new_commits_on_top_keep_the_selected_commit_and_its_place_on_screen(cx: &mut TestAppContext) {
    let mut t = show(cx, 3, 300);
    t.scroll_to(30);
    t.select(35);
    let id = t.selected_id();
    let top = t.top();
    let (_tx, s) = session(load(0, 300, 64, main_at(0)));
    assert!(t.check(s));
    assert!(
        !t.frozen(),
        "the anchor was in the queued rows: no frozen frame"
    );
    assert_eq!(t.selected_id(), id);
    t.graph.read_with(t.cx, |g, _| {
        assert_eq!(g.selection(), Some(Selection::Commit(38)));
        assert_eq!(g.row_count(), 300);
    });
    assert_eq!(
        t.top(),
        top + 3. * ROW_H,
        "the selected row stays where it was"
    );
    assert!(
        t.selections.borrow().is_empty(),
        "the same commit is not selected again (the details and the diff stay)"
    );
    assert_eq!(
        *t.refresh.borrow(),
        vec![RefreshEvent::RowsMoved, RefreshEvent::Rebuilt]
    );
}

#[gpui::test]
fn the_selected_row_keeps_its_place_on_screen_when_rows_come_between_it_and_the_top(
    cx: &mut TestAppContext,
) {
    let mut t = show(cx, 3, 300);
    t.scroll_to(150);
    // Commit 158, five rows below the top row (commit 153).
    t.select(155);
    let id = t.selected_id();
    let on_screen = 5. * ROW_H;
    // The new graph puts ten other commits between commit 153 and commit 158.
    let mut b = CommitBatchBuilder::new();
    let (_tx, s) = session(vec![
        LoadEvent::Opened(info(false, CommitGraph::Single)),
        LoadEvent::Commits(chain_batch(&mut b, 0, 156, 300)),
        LoadEvent::Commits(chain_batch(&mut b, 1000, 10, 1010)),
        LoadEvent::Commits(chain_batch(&mut b, 156, 144, 300)),
        LoadEvent::RefsKnown(main_at(0)),
        LoadEvent::Finished {
            total: 310,
            stashes_unresolved: false,
        },
    ]);
    t.rebuild(s);
    t.cx.run_until_parked();
    assert_eq!(t.selected_id(), id);
    let row = t.graph.read_with(t.cx, |g, _| match g.selection() {
        Some(Selection::Commit(row)) => row,
        other => panic!("{other:?}"),
    });
    assert_eq!(row, 168);
    assert_eq!(
        row as f32 * ROW_H - t.top(),
        on_screen,
        "the selected row stays where it was on screen"
    );
}

#[gpui::test]
fn without_a_selection_the_top_visible_commit_stays_where_it_was(cx: &mut TestAppContext) {
    let mut t = show(cx, 3, 300);
    t.scroll_to(50);
    let top = t.top();
    let (_tx, s) = session(load(0, 300, 64, main_at(0)));
    t.check(s);
    assert_eq!(t.top(), top + 3. * ROW_H);
    assert_eq!(t.selected_id(), None);
}

/// Freezes the view of `t` behind a rebuild whose first rows do not reach row 150 yet, and
/// returns the sender for the rest of the chain `0..300`.
fn freeze_at_150(t: &mut Shown<'_>) -> Tx {
    let mut b = CommitBatchBuilder::new();
    let (tx, s) = session(vec![
        LoadEvent::Opened(info(false, CommitGraph::Single)),
        LoadEvent::Commits(chain_batch(&mut b, 0, 64, 300)),
    ]);
    t.rebuild(s);
    t.cx.run_until_parked();
    assert!(t.frozen());
    let rest = chain_batch(&mut b, 64, 236, 300);
    // The batch is built with the same builder, so it goes out in the same load.
    tx.unbounded_send(LoadEvent::Commits(rest)).unwrap();
    tx
}

#[gpui::test]
fn the_frozen_rows_are_drawn_until_the_anchor_loads(cx: &mut TestAppContext) {
    let mut t = show(cx, 3, 300);
    t.scroll_to(150);
    t.select(152);
    let top = t.top();
    let mut b = CommitBatchBuilder::new();
    let (tx, s) = session(vec![
        LoadEvent::Opened(info(false, CommitGraph::Single)),
        LoadEvent::Commits(chain_batch(&mut b, 0, 64, 300)),
    ]);
    t.rebuild(s);
    t.cx.run_until_parked();
    assert!(t.frozen());
    assert_eq!(t.top(), top, "nothing moves while frozen");
    // The frozen rows are the old rows 150.. at the old place: row 152 is drawn and selected.
    assert!(t.cx.debug_bounds("graph-row-152").is_some());
    assert!(t.selections.borrow().is_empty());
    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut b, 64, 236, 300)))
        .unwrap();
    t.cx.run_until_parked();
    assert!(!t.frozen());
    assert_eq!(t.top(), top + 3. * ROW_H);
    t.graph.read_with(t.cx, |g, _| {
        assert_eq!(g.selection(), Some(Selection::Commit(155)))
    });
}

#[gpui::test]
fn clicking_a_frozen_row_selects_that_commit_once_it_is_loaded(cx: &mut TestAppContext) {
    let mut t = show(cx, 3, 300);
    t.scroll_to(150);
    let mut b = CommitBatchBuilder::new();
    let (tx, s) = session(vec![
        LoadEvent::Opened(info(false, CommitGraph::Single)),
        LoadEvent::Commits(chain_batch(&mut b, 0, 64, 300)),
    ]);
    t.rebuild(s);
    t.cx.run_until_parked();
    let row = t.cx.debug_bounds("graph-row-154").expect("a frozen row");
    t.cx.simulate_click(row.center(), gpui::Modifiers::none());
    assert!(
        t.selections.borrow().is_empty(),
        "no old row index goes out"
    );
    assert_eq!(t.graph.read_with(t.cx, |g, _| g.selection()), None);
    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut b, 64, 236, 300)))
        .unwrap();
    t.cx.run_until_parked();
    // Old row 154 of the chain 3.. is commit 157, now at row 157.
    assert_eq!(*t.selections.borrow(), vec![Some(Selection::Commit(157))]);
}

#[gpui::test]
fn keys_do_nothing_while_frozen(cx: &mut TestAppContext) {
    let mut t = show(cx, 3, 300);
    t.scroll_to(150);
    t.select(152);
    let mut b = CommitBatchBuilder::new();
    let (tx, s) = session(vec![
        LoadEvent::Opened(info(false, CommitGraph::Single)),
        LoadEvent::Commits(chain_batch(&mut b, 0, 64, 300)),
    ]);
    t.rebuild(s);
    t.cx.run_until_parked();
    t.cx.simulate_keystrokes("down down");
    assert!(t.frozen());
    assert_eq!(
        t.graph.read_with(t.cx, |g, _| g.selection()),
        None,
        "no row of the store is selected while frozen"
    );
    assert!(t.selections.borrow().is_empty(), "no selection goes out");
    // A send to a load that was dropped fails; the assertions below say what went wrong.
    let _ = tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut b, 64, 236, 300)));
    t.cx.run_until_parked();
    t.graph.read_with(t.cx, |g, _| {
        assert_eq!(g.selection(), Some(Selection::Commit(155)))
    });
    // And they work again after.
    t.cx.simulate_keystrokes("down");
    t.graph.read_with(t.cx, |g, _| {
        assert_eq!(g.selection(), Some(Selection::Commit(156)))
    });
}

#[gpui::test]
fn a_jump_while_frozen_selects_its_commit_once_it_is_loaded(cx: &mut TestAppContext) {
    let mut t = show(cx, 3, 300);
    t.scroll_to(150);
    let tx = freeze_at_150_without_rest(&mut t);
    let g = t.graph.clone();
    let taken =
        t.cx.update(|window, cx| g.update(cx, |g, cx| g.select_commit_id(&oid(250), window, cx)));
    assert!(taken, "a jump during the freeze is kept");
    send_rest(&tx);
    t.cx.run_until_parked();
    assert_eq!(t.selected_id(), Some(oid(250)));
    assert_eq!(*t.selections.borrow(), vec![Some(Selection::Commit(250))]);
}

fn freeze_at_150_without_rest(t: &mut Shown<'_>) -> Tx {
    let mut b = CommitBatchBuilder::new();
    let (tx, s) = session(vec![
        LoadEvent::Opened(info(false, CommitGraph::Single)),
        LoadEvent::Commits(chain_batch(&mut b, 0, 64, 300)),
    ]);
    t.rebuild(s);
    t.cx.run_until_parked();
    assert!(t.frozen());
    tx
}

/// The rest of the chain `0..300` after its first 64 rows, and the end of the load.
fn send_rest(tx: &Tx) {
    // A new builder numbers authors afresh, as a batch of the same load would carry them.
    let mut b = CommitBatchBuilder::new();
    let _ = chain_batch(&mut b, 0, 64, 300);
    tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut b, 64, 236, 300)))
        .unwrap();
    tx.unbounded_send(LoadEvent::RefsKnown(main_at(0))).unwrap();
    tx.unbounded_send(LoadEvent::Finished {
        total: 300,
        stashes_unresolved: false,
    })
    .unwrap();
}

#[gpui::test]
fn a_selected_commit_that_is_gone_moves_the_selection_to_head(cx: &mut TestAppContext) {
    let mut t = show(cx, 0, 300);
    t.select(0);
    // `reset --hard HEAD~1`: commit 0 is gone and main is on commit 1.
    let (_tx, s) = session(load(1, 300, 64, main_at(1)));
    t.check(s);
    assert_eq!(t.selected_id(), Some(oid(1)));
    assert_eq!(*t.selections.borrow(), vec![Some(Selection::Commit(0))]);
    assert_eq!(
        *t.refresh.borrow(),
        vec![RefreshEvent::SelectedGone, RefreshEvent::Rebuilt]
    );
}

/// The window of `t`, to read whether its right panel is open.
fn main_view(t: &mut Shown<'_>) -> Entity<MainView> {
    t.cx.update(|window, _| window.root::<MainView>())
        .flatten()
        .expect("the main window")
}

#[gpui::test]
fn a_selected_commit_that_is_gone_leaves_the_right_panel_open_on_head(cx: &mut TestAppContext) {
    let mut t = show(cx, 0, 300);
    t.select(0);
    let main = main_view(&mut t);
    assert!(main.read_with(t.cx, |m, _| m.right_panel_open()));
    // Closed by hand: the selection that moves to `HEAD` is a change, so the rule applies again.
    main.update(t.cx, |m, cx| m.set_right_panel_open(false, cx));
    let (_tx, s) = session(load(1, 300, 64, main_at(1)));
    t.check(s);
    assert_eq!(t.selected_id(), Some(oid(1)));
    assert!(
        main.read_with(t.cx, |m, _| m.right_panel_open()),
        "the selection moved to HEAD, it did not end"
    );
}

#[gpui::test]
fn escape_and_a_click_on_the_selected_row_do_nothing_while_frozen(cx: &mut TestAppContext) {
    let mut t = show(cx, 3, 300);
    t.scroll_to(150);
    t.select(152);
    let main = main_view(&mut t);
    let mut b = CommitBatchBuilder::new();
    let (tx, s) = session(vec![
        LoadEvent::Opened(info(false, CommitGraph::Single)),
        LoadEvent::Commits(chain_batch(&mut b, 0, 64, 300)),
    ]);
    t.rebuild(s);
    t.cx.run_until_parked();
    assert!(t.frozen());
    t.cx.simulate_keystrokes("escape");
    assert!(t.selections.borrow().is_empty(), "no selection goes out");
    assert!(main.read_with(t.cx, |m, _| m.right_panel_open()));
    let _ = tx.unbounded_send(LoadEvent::Commits(chain_batch(&mut b, 64, 236, 300)));
    t.cx.run_until_parked();
    // The commit that was selected is selected again, and the panel stayed open.
    t.graph.read_with(t.cx, |g, _| {
        assert_eq!(g.selection(), Some(Selection::Commit(155)))
    });
    assert!(main.read_with(t.cx, |m, _| m.right_panel_open()));
}

#[gpui::test]
fn a_deep_difference_asks_for_a_new_load_and_keeps_the_view(cx: &mut TestAppContext) {
    let mut t = show(cx, 0, 300);
    t.select(5);
    // Longer: the last commit has a parent now, past the first batch.
    let (_tx, s) = session(load(0, 400, 64, main_at(0)));
    t.check(s);
    assert_eq!(*t.refresh.borrow(), vec![RefreshEvent::Restart]);
    t.graph.read_with(t.cx, |g, _| {
        assert_eq!(g.row_count(), 300);
        assert_eq!(g.selection(), Some(Selection::Commit(5)));
        assert!(!g.is_refreshing());
    });
}

#[gpui::test]
fn a_failed_comparison_keeps_the_view(cx: &mut TestAppContext) {
    let mut t = show(cx, 0, 300);
    let error = Error::GitIo {
        command: "git log".into(),
        detail: "gone".into(),
    };
    let (_tx, s) = session(vec![LoadEvent::Failed(error.clone())]);
    t.check(s);
    assert_eq!(*t.refresh.borrow(), vec![RefreshEvent::Failed(error)]);
    assert_eq!(t.graph.read_with(t.cx, |g, _| g.row_count()), 300);
}

#[gpui::test]
fn a_rebuild_that_fails_keeps_what_it_loaded_and_says_so(cx: &mut TestAppContext) {
    let mut t = show(cx, 3, 300);
    t.scroll_to(150);
    let tx = freeze_at_150(&mut t);
    let error = Error::GitIo {
        command: "git log".into(),
        detail: "gone".into(),
    };
    tx.unbounded_send(LoadEvent::Failed(error.clone())).unwrap();
    t.cx.run_until_parked();
    assert!(!t.frozen());
    assert_eq!(t.graph.read_with(t.cx, |g, _| g.row_count()), 300);
    assert_eq!(*t.refresh.borrow(), vec![RefreshEvent::Failed(error)]);
}

#[gpui::test]
fn a_rebuild_whose_load_left_its_stashes_unresolved_asks_for_another_comparison(
    cx: &mut TestAppContext,
) {
    let mut t = show(cx, 3, 300);
    let mut events = load(0, 300, 64, main_at(0));
    if let Some(LoadEvent::Finished {
        stashes_unresolved, ..
    }) = events.last_mut()
    {
        *stashes_unresolved = true;
    }
    let (_tx, s) = session(events);
    t.check(s);
    assert_eq!(
        *t.refresh.borrow(),
        vec![RefreshEvent::Rebuilt, RefreshEvent::Retry],
        "what was loaded is shown; the next refresh compares again"
    );
}

#[gpui::test]
fn the_stash_list_is_handed_over_again_after_a_rebuild(cx: &mut TestAppContext) {
    let mut t = show(cx, 3, 300);
    let epoch = t.graph.read_with(t.cx, |g, _| g.stashes_epoch());
    let mut events = load(0, 300, 64, main_at(1));
    events.insert(
        1,
        LoadEvent::StashesKnown(vec![stash(0, 1, 0, "WIP on main: top")]),
    );
    let (_tx, s) = session(events);
    t.check(s);
    t.graph.read_with(t.cx, |g, _| {
        assert!(
            g.stashes_epoch() > epoch,
            "the left panel takes the new list"
        );
        assert_eq!(g.stashes().len(), 1);
    });
}

#[gpui::test]
fn the_refs_version_goes_on_growing_across_a_rebuild(cx: &mut TestAppContext) {
    let mut t = show(cx, 3, 300);
    let before = t.graph.read_with(t.cx, |g, _| g.refs_version());
    let (_tx, s) = session(load(0, 300, 64, main_at(0)));
    t.check(s);
    let after = t.graph.read_with(t.cx, |g, _| g.refs_version());
    assert!(
        after > before,
        "{after} > {before}: the left panel takes the new refs"
    );
    assert_eq!(
        t.graph
            .read_with(t.cx, |g, _| g.refs().first().map(|r| r.kind)),
        Some(RefKind::LocalBranch)
    );
}

/// A rebuild with five new commits on top of the chain `5..305` whose first 100 rows are in
/// (the screen's rows, so the freeze ends); the rest of its load is kept back. The commit
/// selected before (row 250, far below the screen) is not loaded yet.
struct Thawed {
    tx: Tx,
    rest: Vec<LoadEvent<CommitBatch>>,
}

fn thawed_before_the_selection_loads(t: &mut Shown<'_>) -> Thawed {
    t.scroll_to(250);
    t.select(250);
    t.scroll_to(0);
    let mut events = load(0, 305, 50, main_at(0));
    let rest = events.split_off(3); // Opened and two batches of 50
    let (tx, s) = session(events);
    t.rebuild(s);
    t.cx.run_until_parked();
    assert!(!t.frozen(), "the screen's rows are in: the freeze ended");
    Thawed { tx, rest }
}

impl Thawed {
    fn send_rest(self, t: &mut Shown<'_>) {
        for e in self.rest {
            self.tx.unbounded_send(e).unwrap();
        }
        t.cx.run_until_parked();
    }
}

#[gpui::test]
fn a_click_after_the_thaw_is_not_undone_by_the_old_selection(cx: &mut TestAppContext) {
    let mut t = show(cx, 5, 305);
    let rest = thawed_before_the_selection_loads(&mut t);
    t.select(10);
    let clicked = t.selected_id();
    rest.send_rest(&mut t);
    assert_eq!(t.selected_id(), clicked, "the user's click stands");
    assert!(t.selections.borrow().is_empty(), "nothing selects again");
}

#[gpui::test]
fn a_key_after_the_thaw_is_not_undone_by_the_old_selection(cx: &mut TestAppContext) {
    let mut t = show(cx, 5, 305);
    let rest = thawed_before_the_selection_loads(&mut t);
    t.cx.simulate_keystrokes("down");
    let moved = t.selected_id();
    assert!(moved.is_some());
    t.selections.borrow_mut().clear();
    rest.send_rest(&mut t);
    assert_eq!(t.selected_id(), moved, "the user's key stands");
    assert!(t.selections.borrow().is_empty(), "nothing selects again");
}

#[gpui::test]
fn a_jump_after_the_thaw_is_not_undone_by_the_old_selection(cx: &mut TestAppContext) {
    let mut t = show(cx, 5, 305);
    let rest = thawed_before_the_selection_loads(&mut t);
    let g = t.graph.clone();
    let taken =
        t.cx.update(|window, cx| g.update(cx, |g, cx| g.select_commit_id(&oid(20), window, cx)));
    assert!(taken);
    t.cx.run_until_parked();
    t.selections.borrow_mut().clear();
    rest.send_rest(&mut t);
    assert_eq!(t.selected_id(), Some(oid(20)), "the user's jump stands");
    assert!(t.selections.borrow().is_empty(), "nothing selects again");
}

#[gpui::test]
fn a_rebuild_that_fails_before_the_selected_commit_says_nothing_gone_and_keeps_it_wanted(
    cx: &mut TestAppContext,
) {
    let mut t = show(cx, 5, 305);
    let thawed = thawed_before_the_selection_loads(&mut t);
    let error = Error::GitIo {
        command: "git log".into(),
        detail: "gone".into(),
    };
    thawed
        .tx
        .unbounded_send(LoadEvent::Failed(error.clone()))
        .unwrap();
    t.cx.run_until_parked();
    assert_eq!(
        *t.refresh.borrow(),
        vec![RefreshEvent::Failed(error)],
        "nothing is said to be gone"
    );
    assert!(
        t.selections.borrow().is_empty(),
        "the selection does not move"
    );
    assert_eq!(t.graph.read_with(t.cx, |g, _| g.selection()), None);
    // The next refresh's rebuild finds it, as it was.
    let (_tx, s) = session(load(0, 305, 50, main_at(0)));
    t.rebuild(s);
    t.cx.run_until_parked();
    // Row 250 of the chain 5.. was commit 255.
    assert_eq!(t.selected_id(), Some(oid(255)));
    assert!(
        t.selections.borrow().is_empty(),
        "the same commit, not a new selection"
    );
}

// ---- a selection of several commits ------------------------------------------------------------

impl Shown<'_> {
    fn click_row(&mut self, row: u32, cmd: bool) {
        let at = self
            .cx
            .debug_bounds(leak(format!("graph-row-{row}")))
            .expect("the row is drawn")
            .center();
        let m = if cmd {
            self.cx.update(|_, cx| gpui::Modifiers::secondary_key(cx))
        } else {
            gpui::Modifiers::none()
        };
        self.cx.simulate_click(at, m);
        self.cx.run_until_parked();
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
fn a_rebuild_keeps_a_selection_of_several_by_its_commits(cx: &mut TestAppContext) {
    let mut t = show(cx, 3, 300);
    // Commits 5, 10 and 7.
    t.click_row(2, false);
    t.click_row(7, true);
    t.click_row(4, true);
    assert_eq!(
        t.graph.read_with(t.cx, |g, _| g.selection()),
        several(7, 2, 3)
    );
    let (_tx, s) = session(load(0, 300, 64, main_at(0)));
    assert!(t.check(s));
    assert_eq!(
        t.graph.read_with(t.cx, |g, _| g.selection()),
        several(10, 5, 3)
    );
    assert_eq!(t.picked(0..300), vec![5, 7, 10]);
    assert_eq!(
        t.selections.borrow().last().copied(),
        Some(several(10, 5, 3))
    );
}

#[gpui::test]
fn a_rebuild_drops_the_commits_of_a_selection_that_are_gone(cx: &mut TestAppContext) {
    let mut t = show(cx, 3, 300);
    // Commits 3, 5 and 7; `reset --hard HEAD~1` takes commit 3 away.
    t.click_row(0, false);
    t.click_row(2, true);
    t.click_row(4, true);
    let (_tx, s) = session(load(4, 300, 64, main_at(4)));
    t.check(s);
    assert_eq!(
        t.graph.read_with(t.cx, |g, _| g.selection()),
        several(3, 1, 2)
    );
    assert_eq!(t.picked(0..296), vec![1, 3]);
}

#[gpui::test]
fn a_shift_click_after_a_rebuild_starts_from_the_selected_commit_at_its_new_row(
    cx: &mut TestAppContext,
) {
    let mut t = show(cx, 3, 300);
    t.click_row(2, false);
    let (_tx, s) = session(load(0, 300, 64, main_at(0)));
    assert!(t.check(s));
    assert_eq!(
        t.graph.read_with(t.cx, |g, _| g.selection()),
        Some(Selection::Commit(5))
    );
    let at =
        t.cx.debug_bounds(leak("graph-row-8".to_string()))
            .expect("drawn")
            .center();
    t.cx.simulate_click(at, gpui::Modifiers::shift());
    t.cx.run_until_parked();
    assert_eq!(
        t.graph.read_with(t.cx, |g, _| g.selection()),
        several(8, 5, 4)
    );
}

#[gpui::test]
fn a_click_on_a_frozen_row_wins_over_the_selection_of_several_from_before(cx: &mut TestAppContext) {
    let mut t = show(cx, 3, 300);
    t.scroll_to(150);
    t.click_row(152, false);
    t.click_row(155, true);
    assert_eq!(
        t.graph.read_with(t.cx, |g, _| g.selection()),
        several(155, 152, 2)
    );
    let tx = freeze_at_150_without_rest(&mut t);
    let row = t.cx.debug_bounds("graph-row-154").expect("a frozen row");
    t.cx.simulate_click(row.center(), gpui::Modifiers::none());
    t.cx.run_until_parked();
    send_rest(&tx);
    t.cx.run_until_parked();
    // Old row 154 of the chain 3.. is commit 157, now at row 157.
    assert_eq!(
        t.graph.read_with(t.cx, |g, _| g.selection()),
        Some(Selection::Commit(157))
    );
}

#[gpui::test]
fn a_jump_while_frozen_wins_over_the_selection_of_several_from_before(cx: &mut TestAppContext) {
    let mut t = show(cx, 3, 300);
    t.scroll_to(150);
    t.click_row(152, false);
    t.click_row(155, true);
    let tx = freeze_at_150_without_rest(&mut t);
    let g = t.graph.clone();
    t.cx.update(|window, cx| g.update(cx, |g, cx| g.select_commit_id(&oid(250), window, cx)));
    send_rest(&tx);
    t.cx.run_until_parked();
    assert_eq!(
        t.graph.read_with(t.cx, |g, _| g.selection()),
        Some(Selection::Commit(250))
    );
}

/// Commits 7 and 9 of the chain `5..305` (rows 2 and 4, the anchor on row 4), then a rebuild with
/// five new commits on top, thawed but with its load kept open: the selection of several waits
/// for the load's end.
fn several_then_thawed(t: &mut Shown<'_>) -> Thawed {
    t.click_row(2, false);
    t.click_row(4, true);
    assert_eq!(
        t.graph.read_with(t.cx, |g, _| g.selection()),
        several(4, 2, 2)
    );
    let mut events = load(0, 305, 50, main_at(0));
    let rest = events.split_off(3); // Opened and two batches of 50
    let (tx, s) = session(events);
    t.rebuild(s);
    t.cx.run_until_parked();
    assert!(!t.frozen(), "the screen's rows are in: the freeze ended");
    Thawed { tx, rest }
}

#[gpui::test]
fn a_shift_click_while_a_rebuild_loads_never_starts_from_a_row_of_the_old_graph(
    cx: &mut TestAppContext,
) {
    let mut t = show(cx, 5, 305);
    let rest = several_then_thawed(&mut t);
    // Row 4 was commit 9 in the old graph; in the new one it is commit 4, which nobody picked.
    let at =
        t.cx.debug_bounds(leak("graph-row-12".to_string()))
            .expect("drawn")
            .center();
    t.cx.simulate_click(at, gpui::Modifiers::shift());
    t.cx.run_until_parked();
    let picked = t.picked(0..305);
    assert!(
        picked.iter().all(|&row| row >= 9),
        "rows {picked:?}: no commit above the anchor's (commit 9, now row 9) is picked"
    );
    // The click stands once the load ends.
    let now = t.graph.read_with(t.cx, |g, _| g.selection());
    rest.send_rest(&mut t);
    assert_eq!(t.graph.read_with(t.cx, |g, _| g.selection()), now);
}

#[gpui::test]
fn a_repository_started_during_a_rebuild_does_not_select_the_old_selection_of_several(
    cx: &mut TestAppContext,
) {
    let mut t = show(cx, 5, 305);
    let _rest = several_then_thawed(&mut t);
    t.selections.borrow_mut().clear();
    // The same history, opened anew in the same view (its ids are the old selection's), its
    // load ending after the start.
    let mut events = load(0, 305, 50, main_at(0));
    let rest = events.split_off(3);
    let (tx, s) = session(events);
    t.graph.update(t.cx, |g, cx| g.start(s, cx));
    t.cx.run_until_parked();
    Thawed { tx, rest }.send_rest(&mut t);
    assert!(t.graph.read_with(t.cx, |g, _| g.load_finished()));
    // And the new repository's own first rebuild (a refresh) finds nothing from before either.
    let (_tx2, s) = session(load(0, 305, 50, main_at(0)));
    t.rebuild(s);
    t.cx.run_until_parked();
    assert_eq!(t.graph.read_with(t.cx, |g, _| g.selection()), None);
    assert!(
        t.selections.borrow().is_empty(),
        "nothing from before is selected: {:?}",
        t.selections.borrow()
    );
}

#[gpui::test]
fn a_rebuild_that_fails_before_a_selection_of_several_keeps_it_wanted(cx: &mut TestAppContext) {
    let mut t = show(cx, 5, 305);
    // Commits 255 and 258: far below the rows the failing load reaches.
    t.scroll_to(250);
    t.click_row(250, false);
    t.click_row(253, true);
    t.scroll_to(0);
    let mut events = load(0, 305, 50, main_at(0));
    let _rest = events.split_off(3);
    let (tx, s) = session(events);
    t.rebuild(s);
    t.cx.run_until_parked();
    assert!(!t.frozen());
    t.selections.borrow_mut().clear();
    let error = Error::GitIo {
        command: "git log".into(),
        detail: "gone".into(),
    };
    tx.unbounded_send(LoadEvent::Failed(error)).unwrap();
    t.cx.run_until_parked();
    assert!(
        t.selections.borrow().is_empty(),
        "a failed load drops nothing: {:?}",
        t.selections.borrow()
    );
    // The next refresh's rebuild finds both, as they were.
    let (_tx, s) = session(load(0, 305, 50, main_at(0)));
    t.rebuild(s);
    t.cx.run_until_parked();
    assert_eq!(
        t.graph.read_with(t.cx, |g, _| g.selection()),
        several(258, 255, 2)
    );
}

/// Commits 155 and 158 (rows 152 and 155 of the chain `3..300`), frozen by a rebuild, then a
/// click with `shift` or Cmd (Ctrl) on frozen row 154, then the rest of the load.
fn modified_click_on_a_frozen_row(cx: &mut TestAppContext, shift: bool) -> Option<Selection> {
    let mut t = show(cx, 3, 300);
    t.scroll_to(150);
    t.click_row(152, false);
    t.click_row(155, true);
    let tx = freeze_at_150_without_rest(&mut t);
    let row = t.cx.debug_bounds("graph-row-154").expect("a frozen row");
    let m = if shift {
        gpui::Modifiers::shift()
    } else {
        t.cx.update(|_, cx| gpui::Modifiers::secondary_key(cx))
    };
    t.cx.simulate_click(row.center(), m);
    t.cx.run_until_parked();
    send_rest(&tx);
    t.cx.run_until_parked();
    t.graph.read_with(t.cx, |g, _| g.selection())
}

// The modified click on a picture of the old rows does nothing: the commits stay picked, at
// their new rows.
#[gpui::test]
fn a_cmd_click_on_a_frozen_row_keeps_the_selection_of_several(cx: &mut TestAppContext) {
    assert_eq!(
        modified_click_on_a_frozen_row(cx, false),
        several(158, 155, 2)
    );
}

#[gpui::test]
fn a_shift_click_on_a_frozen_row_keeps_the_selection_of_several(cx: &mut TestAppContext) {
    assert_eq!(
        modified_click_on_a_frozen_row(cx, true),
        several(158, 155, 2)
    );
}

#[gpui::test]
fn a_rebuild_that_drops_every_commit_of_a_selection_of_several_says_nothing_is_selected(
    cx: &mut TestAppContext,
) {
    let mut t = show(cx, 3, 300);
    // Commits 3 and 4; `reset --hard HEAD~2` takes both away.
    t.click_row(0, false);
    t.click_row(1, true);
    t.selections.borrow_mut().clear();
    let (_tx, s) = session(load(5, 300, 64, main_at(5)));
    assert!(t.check(s));
    assert_eq!(t.graph.read_with(t.cx, |g, _| g.selection()), None);
    assert_eq!(
        t.selections.borrow().last().copied(),
        Some(None),
        "the details panel is told"
    );
}
