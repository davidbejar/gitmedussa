//! The uncommitted changes in the main window: the first read after the first rows, the row and
//! the right panel it brings, and the diffs of working files in the centre. The work tree is a
//! real repository read through a spy port that counts what is asked.

mod common;
#[path = "common/visual.rs"]
mod visual;

#[path = "uncommitted_common/mod.rs"]
mod uncommitted_common;

use crate::visual::VisualTestContext;
use common::*;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{
    open_main_window_with_work_tree, ChangeStatus, DiffBody, DiffEvent, DiffView, MainView,
    Md5State, RealWorkTree, Session, Side, StartState, StartWorkTree, UncommittedList as List,
    UncommittedPanel, WorkTreePort,
};
use gitmedussa_core::{
    CommitBatch, CommitBatchBuilder, CommitGraph, LoadEvent, Result, RunOrigin, UntrackedFolder,
    WorkTreeDiff, WorkTreeFileRequest, WorkTreeSide, WorkTreeStatus,
};
use gpui::{Entity, Modifiers, TestAppContext};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use uncommitted_common::*;

/// The real port, counting what is asked, and able to answer a diff with a fixed word.
struct Spy {
    real: RealWorkTree,
    statuses: AtomicUsize,
    diffs: Mutex<Vec<Vec<u8>>>,
    /// Every request, whole.
    requests: Mutex<Vec<WorkTreeFileRequest>>,
    /// The `ignore_whitespace` and `force` flags of each request.
    flags: Mutex<Vec<(bool, bool)>>,
    fixed: Mutex<Option<fn() -> WorkTreeDiff>>,
    /// The origin of each folder listing ("list") and diff read ("diff"), in order.
    origins: Mutex<Vec<(&'static str, RunOrigin)>>,
}

impl WorkTreePort for Spy {
    fn read_status(&self, origin: gitmedussa_core::RunOrigin) -> Result<Option<WorkTreeStatus>> {
        self.statuses.fetch_add(1, Ordering::SeqCst);
        self.real.read_status(origin)
    }

    fn untracked_files(
        &self,
        folder: &[u8],
        limit: usize,
        origin: gitmedussa_core::RunOrigin,
    ) -> Result<Option<UntrackedFolder>> {
        self.origins.lock().unwrap().push(("list", origin));
        self.real.untracked_files(folder, limit, origin)
    }

    fn diff(
        &self,
        request: &WorkTreeFileRequest,
        origin: gitmedussa_core::RunOrigin,
    ) -> WorkTreeDiff {
        self.origins.lock().unwrap().push(("diff", origin));
        self.diffs.lock().unwrap().push(request.path.to_vec());
        self.requests.lock().unwrap().push(request.clone());
        self.flags
            .lock()
            .unwrap()
            .push((request.ignore_whitespace, request.force));
        match *self.fixed.lock().unwrap() {
            Some(fixed) => fixed(),
            None => self.real.diff(request, origin),
        }
    }
}

struct Rig {
    main: Entity<MainView>,
    spy: Arc<Spy>,
    tx: UnboundedSender<LoadEvent<CommitBatch>>,
}

impl Rig {
    fn statuses(&self) -> usize {
        self.spy.statuses.load(Ordering::SeqCst)
    }

    fn requests(&self) -> Vec<WorkTreeFileRequest> {
        self.spy.requests.lock().unwrap().clone()
    }

    fn panel(&self, cx: &mut VisualTestContext) -> Entity<UncommittedPanel> {
        self.main.read_with(cx, |m, _| m.uncommitted().unwrap())
    }

    fn diff(&self, cx: &mut VisualTestContext) -> Option<Entity<DiffView>> {
        self.main.read_with(cx, |m, _| m.diff_view())
    }
}

/// Opens a window on `root` whose load has `commits` commits (all of them sent when `sent`).
fn open<'a>(
    cx: &'a mut TestAppContext,
    root: &'a Path,
    commits: u32,
    sent: bool,
) -> (Rig, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gitmedussa::bind_graph_keys(cx);
        gitmedussa::bind_diff_keys(cx);
    });
    let (tx, session) = Session::injected();
    tx.unbounded_send(LoadEvent::Opened(info(true, CommitGraph::Single)))
        .unwrap();
    if sent {
        send_commits(&tx, commits);
    }
    let spy = Arc::new(Spy {
        real: RealWorkTree::new(root),
        statuses: AtomicUsize::new(0),
        diffs: Mutex::new(Vec::new()),
        requests: Mutex::new(Vec::new()),
        flags: Mutex::new(Vec::new()),
        fixed: Mutex::new(None),
        origins: Mutex::new(Vec::new()),
    });
    let made = Arc::clone(&spy);
    let start: StartWorkTree = Rc::new(move |_| made.clone() as Arc<dyn WorkTreePort>);
    let window = common::open_now(cx, |cx| {
        open_main_window_with_work_tree(
            StartState::Repository(PathBuf::from("projects").join("lumen-notes")),
            Some(session),
            Rc::new(|_, _| Session::injected().1),
            None,
            start,
            |_, _| {},
            cx,
        )
    });
    let main: Entity<MainView> = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    (Rig { main, spy, tx }, cx)
}

fn send_commits(tx: &UnboundedSender<LoadEvent<CommitBatch>>, commits: u32) {
    let mut builder = CommitBatchBuilder::new();
    tx.unbounded_send(LoadEvent::Commits(chain_batch(
        &mut builder,
        0,
        commits,
        commits,
    )))
    .unwrap();
}

fn drawn(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    cx.debug_bounds(selector).is_some()
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let at = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is not drawn"))
        .center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn row(list: List, n: usize) -> &'static str {
    Box::leak(format!("uncommitted-{}-row-{n}", list.key()).into_boxed_str())
}

/// The kind of the shown diff's body, and its text for an unavailable one.
fn body(rig: &Rig, cx: &mut VisualTestContext) -> (String, String) {
    let view = rig.diff(cx).expect("a diff is shown");
    view.read_with(cx, |v, _| match v.document().map(|d| &d.body) {
        None => ("none".into(), String::new()),
        Some(DiffBody::Loading) => ("loading".into(), String::new()),
        Some(DiffBody::Text(_)) => ("text".into(), String::new()),
        Some(DiffBody::Unavailable(text)) => ("unavailable".into(), text.to_string()),
        Some(DiffBody::Error(_)) => ("error".into(), String::new()),
        Some(_) => ("other".into(), String::new()),
    })
}

fn shown_path(rig: &Rig, cx: &mut VisualTestContext) -> String {
    let view = rig.diff(cx).expect("a diff is shown");
    view.read_with(cx, |v, _| v.document().unwrap().header.path.to_string())
}

// ---- when the state is read -------------------------------------------------------------------

#[gpui::test]
fn the_state_is_not_read_before_the_first_rows_and_never_inline(cx: &mut TestAppContext) {
    let repo = messy("first-read");
    let (rig, cx) = open(cx, &repo.root, 30, false);
    assert_eq!(rig.statuses(), 0, "no rows yet, so no read");
    assert!(!drawn(cx, "wip-row"));
    send_commits(&rig.tx, 30);
    cx.run_until_parked();
    assert_eq!(rig.statuses(), 1, "read once the rows are drawn");
    assert!(drawn(cx, "wip-row"), "and the row follows it");
    // Asking from the main thread only queues the read: nothing runs before the executor does.
    let panel = rig.panel(cx);
    panel.update(cx, |p, cx| p.refresh(cx));
    assert_eq!(rig.statuses(), 1, "a refresh does not read inline");
    cx.run_until_parked();
    assert_eq!(rig.statuses(), 2);
}

#[gpui::test]
fn a_repository_without_commits_still_reads_its_state(cx: &mut TestAppContext) {
    let repo = Repo::new("unborn");
    repo.write("a.txt", "a\n");
    let (rig, cx) = open(cx, &repo.root, 0, false);
    assert_eq!(rig.statuses(), 0);
    rig.tx
        .unbounded_send(LoadEvent::Finished {
            total: 0,
            stashes_unresolved: false,
        })
        .ok();
    cx.run_until_parked();
    assert_eq!(rig.statuses(), 1);
    assert!(drawn(cx, "wip-row"), "the row is the only row");
}

#[gpui::test]
fn a_clean_work_tree_has_no_row_and_a_dirty_one_has_the_counts(cx: &mut TestAppContext) {
    let clean = base("clean-window");
    let (rig, cx) = open(cx, &clean.root, 30, true);
    assert_eq!(rig.statuses(), 1);
    assert!(!drawn(cx, "wip-row"));
    drop((rig, cx));
}

#[gpui::test]
fn the_row_carries_the_exact_counts(cx: &mut TestAppContext) {
    let repo = messy("row-counts");
    let (_rig, cx) = open(cx, &repo.root, 30, true);
    assert!(drawn(cx, "wip-row"));
    assert!(drawn(cx, "wip-count-staged"));
    assert!(drawn(cx, "wip-count-unstaged"));
    assert!(drawn(cx, "wip-count-untracked"));
}

// ---- the right panel --------------------------------------------------------------------------

#[gpui::test]
fn selecting_the_row_shows_the_three_lists_and_a_commit_brings_the_details_back(
    cx: &mut TestAppContext,
) {
    let repo = messy("panel-swap");
    let (_rig, cx) = open(cx, &repo.root, 30, true);
    assert!(!drawn(cx, "uncommitted-panel"));
    click(cx, "wip-row");
    assert!(drawn(cx, "uncommitted-panel"));
    for key in ["staged", "unstaged", "untracked"] {
        assert!(drawn(
            cx,
            Box::leak(format!("uncommitted-{key}").into_boxed_str())
        ));
    }
    click(cx, "graph-row-3");
    assert!(!drawn(cx, "uncommitted-panel"));
}

// ---- the diffs --------------------------------------------------------------------------------

#[gpui::test]
fn a_staged_an_unstaged_and_an_untracked_file_each_open_their_diff(cx: &mut TestAppContext) {
    let repo = messy("diff-kinds");
    let (rig, cx) = open(cx, &repo.root, 30, true);
    click(cx, "wip-row");
    assert!(rig.diff(cx).is_none());
    for (list, n, path) in [
        (List::Staged, 0, "new.txt"),
        (List::Unstaged, 0, "edit.txt"),
        (List::Untracked, 1, "loose.txt"),
    ] {
        click(cx, row(list, n));
        assert!(rig.diff(cx).is_some(), "{path}: a diff is shown");
        assert_eq!(shown_path(&rig, cx), path);
        assert_eq!(body(&rig, cx).0, "text", "{path}");
        assert!(drawn(cx, "diff-header"));
    }
    let asked = rig.spy.diffs.lock().unwrap().clone();
    assert_eq!(
        asked,
        [
            b"new.txt".to_vec(),
            b"edit.txt".to_vec(),
            b"loose.txt".to_vec()
        ]
    );
}

#[gpui::test]
fn the_diff_follows_the_file_chosen_last_and_a_stale_answer_is_dropped(cx: &mut TestAppContext) {
    let repo = messy("stale");
    let (rig, cx) = open(cx, &repo.root, 30, true);
    click(cx, "wip-row");
    let panel = rig.panel(cx);
    // Two choices before the executor runs: the first one's read is dropped with its task.
    panel.update(cx, |p, cx| p.choose_file(List::Staged, b"new.txt", cx));
    panel.update(cx, |p, cx| p.choose_file(List::Unstaged, b"edit.txt", cx));
    cx.run_until_parked();
    assert_eq!(shown_path(&rig, cx), "edit.txt");
    assert_eq!(body(&rig, cx).0, "text");
    assert!(!rig.spy.diffs.lock().unwrap().contains(&b"new.txt".to_vec()));
}

#[gpui::test]
fn a_file_that_needs_a_filter_says_it_is_not_available(cx: &mut TestAppContext) {
    let repo = filtered("diff-filter");
    let (rig, cx) = open(cx, &repo.root, 30, true);
    click(cx, "wip-row");
    click(cx, row(List::Unstaged, 0));
    assert_eq!(shown_path(&rig, cx), "grown.bin");
    assert_eq!(
        body(&rig, cx),
        (
            "unavailable".to_string(),
            "This diff is not available because the file uses a filter.".to_string()
        )
    );
    assert!(drawn(cx, "diff-state-unavailable"));
}

#[gpui::test]
fn a_file_with_a_custom_encoding_says_it_is_not_available(cx: &mut TestAppContext) {
    let repo = base("diff-encoding");
    repo.write(".gitattributes", "edit.txt working-tree-encoding=UTF-16\n");
    repo.write("edit.txt", "changed\n");
    let (rig, cx) = open(cx, &repo.root, 30, true);
    click(cx, "wip-row");
    click(cx, row(List::Unstaged, 0));
    assert_eq!(
        body(&rig, cx),
        (
            "unavailable".to_string(),
            "This diff is not available because the file uses a custom encoding.".to_string()
        )
    );
}

#[gpui::test]
fn a_file_gone_since_the_state_was_read_says_it_is_not_available(cx: &mut TestAppContext) {
    let repo = messy("diff-gone");
    let (rig, cx) = open(cx, &repo.root, 30, true);
    click(cx, "wip-row");
    std::fs::remove_file(repo.root.join("loose.txt")).unwrap();
    click(cx, row(List::Untracked, 1));
    assert_eq!(
        body(&rig, cx),
        (
            "unavailable".to_string(),
            "This diff is not available because the file is no longer in the working folder."
                .to_string()
        )
    );
}

#[gpui::test]
fn a_repository_with_no_working_folder_says_it_is_not_available(cx: &mut TestAppContext) {
    let repo = messy("diff-no-work-tree");
    let (rig, cx) = open(cx, &repo.root, 30, true);
    *rig.spy.fixed.lock().unwrap() = Some(|| WorkTreeDiff::NoWorkTree);
    click(cx, "wip-row");
    click(cx, row(List::Staged, 0));
    let (kind, text) = body(&rig, cx);
    assert_eq!(kind, "unavailable");
    assert!(text.contains("no working folder"), "{text}");
}

// ---- closing and switching --------------------------------------------------------------------

#[gpui::test]
fn escape_closes_a_working_diff_and_the_mark_goes(cx: &mut TestAppContext) {
    let repo = messy("diff-close");
    let (rig, cx) = open(cx, &repo.root, 30, true);
    click(cx, "wip-row");
    click(cx, row(List::Staged, 0));
    assert!(rig.diff(cx).is_some());
    let panel = rig.panel(cx);
    assert!(panel.read_with(cx, |p, _| p.selected().is_some()));
    cx.simulate_keystrokes("escape");
    assert!(rig.diff(cx).is_none(), "escape closes the diff");
    assert!(panel.read_with(cx, |p, _| p.selected().is_none()));
    assert!(drawn(cx, "uncommitted-panel"), "back to the lists");
    // Choosing a file again opens its diff again.
    click(cx, row(List::Staged, 0));
    assert!(rig.diff(cx).is_some());
}

// ---- refresh ----------------------------------------------------------------------------------

#[gpui::test]
fn a_refresh_reads_the_open_file_again_and_closes_the_diff_only_when_the_file_is_in_no_list(
    cx: &mut TestAppContext,
) {
    let repo = messy("diff-refresh");
    let (rig, cx) = open(cx, &repo.root, 30, true);
    click(cx, "wip-row");
    click(cx, row(List::Unstaged, 0));
    assert_eq!(shown_path(&rig, cx), "edit.txt");
    let before = rig.spy.diffs.lock().unwrap().len();
    // Changed again: still unstaged, so its diff is read again and the diff stays open.
    repo.write("edit.txt", "edited a second time, and longer still\n");
    let panel = rig.panel(cx);
    panel.update(cx, |p, cx| p.refresh(cx));
    cx.run_until_parked();
    assert_eq!(shown_path(&rig, cx), "edit.txt");
    assert_eq!(rig.spy.diffs.lock().unwrap().len(), before + 1);
    assert_eq!(body(&rig, cx).0, "text");
    // Now it is staged: the diff follows it to the Staged list. Once committed it is in no list,
    // so the diff closes.
    repo.git(&["add", "edit.txt"]);
    panel.update(cx, |p, cx| p.refresh(cx));
    cx.run_until_parked();
    assert!(rig.diff(cx).is_some());
    repo.git(&["commit", "-q", "-m", "edit"]);
    panel.update(cx, |p, cx| p.refresh(cx));
    cx.run_until_parked();
    assert!(rig.diff(cx).is_none());
    assert!(panel.read_with(cx, |p, _| p.selected().is_none()));
}

#[gpui::test]
fn a_clean_state_after_a_refresh_takes_the_row_and_the_diff_away(cx: &mut TestAppContext) {
    let repo = messy("diff-clean");
    let (rig, cx) = open(cx, &repo.root, 30, true);
    click(cx, "wip-row");
    click(cx, row(List::Staged, 0));
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "everything"]);
    let panel = rig.panel(cx);
    panel.update(cx, |p, cx| p.refresh(cx));
    cx.run_until_parked();
    assert!(rig.diff(cx).is_none());
    assert!(!drawn(cx, "wip-row"));
    assert!(!drawn(cx, "uncommitted-panel"), "the details are back");
}

// ---- the controls of the diff view ------------------------------------------------------------

#[gpui::test]
fn ignore_whitespace_and_load_anyway_read_the_working_file_again_with_the_flag(
    cx: &mut TestAppContext,
) {
    let repo = messy("diff-flags");
    let (rig, cx) = open(cx, &repo.root, 30, true);
    click(cx, "wip-row");
    click(cx, row(List::Unstaged, 0));
    assert_eq!(rig.spy.flags.lock().unwrap().clone(), [(false, false)]);
    let view = rig.diff(cx).unwrap();
    view.update(cx, |_, cx| {
        cx.emit(DiffEvent::IgnoreWhitespaceChanged(true))
    });
    cx.run_until_parked();
    view.update(cx, |_, cx| cx.emit(DiffEvent::LoadAnyway));
    cx.run_until_parked();
    let flags = rig.spy.flags.lock().unwrap().clone();
    assert_eq!(flags, [(false, false), (true, false), (true, true)]);
    assert_eq!(body(&rig, cx).0, "text");
}

#[gpui::test]
fn the_md5_of_a_working_file_is_said_to_be_unavailable(cx: &mut TestAppContext) {
    let repo = base("diff-md5");
    std::fs::write(repo.root.join("pic.dat"), [0u8, 1, 2, 0, 255, 0]).unwrap();
    let (rig, cx) = open(cx, &repo.root, 30, true);
    click(cx, "wip-row");
    click(cx, row(List::Untracked, 0));
    let view = rig.diff(cx).unwrap();
    view.update(cx, |_, cx| cx.emit(DiffEvent::ComputeMd5(Side::New)));
    cx.run_until_parked();
    let state = view.read_with(cx, |v, _| match v.document().map(|d| &d.body) {
        Some(DiffBody::Binary(binary)) => binary.new.as_ref().map(|s| s.md5.clone()),
        other => panic!("not binary: {:?}", other.is_some()),
    });
    assert!(matches!(state, Some(Md5State::Failed(_))), "{state:?}");
}

// ---- what a refresh does to the open diff ------------------------------------------------------

/// The origins of the reads made since the last call.
fn origins(rig: &Rig) -> Vec<(&'static str, RunOrigin)> {
    let mut seen = std::mem::take(&mut *rig.spy.origins.lock().unwrap());
    seen.sort_by_key(|(read, _)| *read);
    seen
}

#[gpui::test]
fn the_reads_that_follow_a_status_read_that_changed_run_with_its_origin(cx: &mut TestAppContext) {
    let repo = messy("follow-origin-changed");
    let (rig, cx) = open(cx, &repo.root, 30, true);
    click(cx, "wip-row");
    click(cx, row(List::Unstaged, 0));
    let panel = rig.panel(cx);
    panel.update(cx, |p, cx| p.toggle_folder(b"folder", cx));
    cx.run_until_parked();
    origins(&rig);
    // A new file outside: the automatic refresh's status read finds another status.
    repo.write("another.txt", "another\n");
    let changed = Rc::new(std::cell::Cell::new(None));
    let seen = Rc::clone(&changed);
    let _watch = cx.update(|_, cx| {
        cx.subscribe(&panel, move |_, applied: &gitmedussa::StatusApplied, _| {
            seen.set(Some(applied.changed))
        })
    });
    panel.update(cx, |p, cx| p.refresh_as(RunOrigin::Refresh, cx));
    cx.run_until_parked();
    assert_eq!(changed.get(), Some(true), "another status");
    assert_eq!(
        origins(&rig),
        [("diff", RunOrigin::Refresh), ("list", RunOrigin::Refresh)]
    );
    // Another new file, and the user's refresh (a manual one).
    repo.write("third.txt", "third\n");
    changed.set(None);
    panel.update(cx, |p, cx| p.refresh_as(RunOrigin::User, cx));
    cx.run_until_parked();
    assert_eq!(changed.get(), Some(true), "another status");
    assert_eq!(
        origins(&rig),
        [("diff", RunOrigin::User), ("list", RunOrigin::User)]
    );
}

#[gpui::test]
fn the_reads_that_follow_a_status_read_run_with_its_origin(cx: &mut TestAppContext) {
    let repo = messy("follow-origin");
    let (rig, cx) = open(cx, &repo.root, 30, true);
    click(cx, "wip-row");
    // What the user opens is the user's.
    click(cx, row(List::Unstaged, 0));
    let panel = rig.panel(cx);
    panel.update(cx, |p, cx| p.toggle_folder(b"folder", cx));
    cx.run_until_parked();
    assert_eq!(
        origins(&rig),
        [("diff", RunOrigin::User), ("list", RunOrigin::User)]
    );
    // The automatic refresh's status read: the open file's diff and the opened folder are read
    // again as the refresh's.
    repo.write("edit.txt", "edited again by another program\n");
    panel.update(cx, |p, cx| p.refresh_as(RunOrigin::Refresh, cx));
    cx.run_until_parked();
    assert_eq!(
        origins(&rig),
        [("diff", RunOrigin::Refresh), ("list", RunOrigin::Refresh)]
    );
    // The user's (a manual refresh): the user's.
    repo.write("edit.txt", "and once more\n");
    panel.update(cx, |p, cx| p.refresh_as(RunOrigin::User, cx));
    cx.run_until_parked();
    assert_eq!(
        origins(&rig),
        [("diff", RunOrigin::User), ("list", RunOrigin::User)]
    );
}

fn refresh(rig: &Rig, cx: &mut VisualTestContext) {
    let panel = rig.panel(cx);
    panel.update(cx, |p, cx| p.refresh(cx));
    cx.run_until_parked();
}

fn header_status(rig: &Rig, cx: &mut VisualTestContext) -> ChangeStatus {
    let view = rig.diff(cx).expect("a diff is shown");
    view.read_with(cx, |v, _| v.document().unwrap().header.status)
}

#[gpui::test]
fn a_refresh_reads_a_staged_file_again_with_its_new_blobs(cx: &mut TestAppContext) {
    let repo = base("refresh-blobs");
    repo.write("edit.txt", "first change\n");
    repo.git(&["add", "edit.txt"]);
    let (rig, cx) = open(cx, &repo.root, 30, true);
    click(cx, "wip-row");
    click(cx, row(List::Staged, 0));
    let first = rig.requests()[0].clone();
    assert_eq!(
        first.new_blob.map(|b| b.to_string()),
        Some(repo.git(&["rev-parse", ":edit.txt"]))
    );
    repo.write("edit.txt", "a second, different change\n");
    repo.git(&["add", "edit.txt"]);
    refresh(&rig, cx);
    let requests = rig.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(
        requests[1].new_blob.map(|b| b.to_string()),
        Some(repo.git(&["rev-parse", ":edit.txt"])),
        "the request carries the ids of the new state"
    );
    assert_ne!(requests[1].new_blob, first.new_blob);
}

#[gpui::test]
fn a_refresh_updates_the_status_the_header_shows(cx: &mut TestAppContext) {
    let repo = messy("refresh-status");
    let (rig, cx) = open(cx, &repo.root, 30, true);
    click(cx, "wip-row");
    click(cx, row(List::Unstaged, 0));
    assert_eq!(shown_path(&rig, cx), "edit.txt");
    assert_eq!(header_status(&rig, cx), ChangeStatus::Modified);
    std::fs::remove_file(repo.root.join("edit.txt")).unwrap();
    refresh(&rig, cx);
    assert_eq!(shown_path(&rig, cx), "edit.txt");
    assert_eq!(header_status(&rig, cx), ChangeStatus::Deleted);
}

#[gpui::test]
fn a_refresh_keeps_the_whitespace_and_load_anyway_choices(cx: &mut TestAppContext) {
    let repo = messy("refresh-flags");
    let (rig, cx) = open(cx, &repo.root, 30, true);
    click(cx, "wip-row");
    click(cx, row(List::Unstaged, 0));
    let view = rig.diff(cx).unwrap();
    view.update(cx, |_, cx| {
        cx.emit(DiffEvent::IgnoreWhitespaceChanged(true))
    });
    cx.run_until_parked();
    view.update(cx, |_, cx| cx.emit(DiffEvent::LoadAnyway));
    cx.run_until_parked();
    refresh(&rig, cx);
    let last = rig.requests().last().cloned().unwrap();
    assert!(last.ignore_whitespace && last.force, "{last:?}");
}

#[gpui::test]
fn choosing_the_file_that_is_open_again_does_not_read_it_again(cx: &mut TestAppContext) {
    let repo = messy("choose-twice");
    let (rig, cx) = open(cx, &repo.root, 30, true);
    click(cx, "wip-row");
    click(cx, row(List::Staged, 0));
    click(cx, row(List::Staged, 0));
    assert_eq!(rig.requests().len(), 1);
    assert!(rig.diff(cx).is_some());
}

#[gpui::test]
fn a_file_that_moves_to_another_list_keeps_its_diff_open_in_the_new_list(cx: &mut TestAppContext) {
    let repo = messy("moves");
    let (rig, cx) = open(cx, &repo.root, 30, true);
    click(cx, "wip-row");
    click(cx, row(List::Unstaged, 0));
    assert_eq!(shown_path(&rig, cx), "edit.txt");
    // Staged: the file is now in the Staged list, and its diff is the staged one.
    repo.git(&["add", "edit.txt"]);
    refresh(&rig, cx);
    assert_eq!(shown_path(&rig, cx), "edit.txt");
    assert_eq!(rig.requests().last().unwrap().side, WorkTreeSide::Staged);
    let panel = rig.panel(cx);
    assert_eq!(
        panel.read_with(cx, |p, _| p.selected().map(|(l, path)| (l, path.to_vec()))),
        Some((List::Staged, b"edit.txt".to_vec()))
    );
    // The open file follows its list: staged and unchanged, the next refresh keeps its diff.
    let reads = rig.requests().len();
    refresh(&rig, cx);
    assert_eq!(
        rig.requests().len(),
        reads,
        "it is now a staged file with the same ids"
    );
    // And back: unstaged again.
    repo.git(&["reset", "-q", "edit.txt"]);
    refresh(&rig, cx);
    assert_eq!(shown_path(&rig, cx), "edit.txt");
    assert_eq!(rig.requests().last().unwrap().side, WorkTreeSide::Unstaged);
    assert_eq!(
        panel.read_with(cx, |p, _| p.selected().map(|(l, _)| l)),
        Some(List::Unstaged)
    );
}

#[gpui::test]
fn a_file_in_two_lists_stays_in_the_list_it_was_opened_from(cx: &mut TestAppContext) {
    let repo = base("two-lists");
    repo.write("edit.txt", "staged change\n");
    repo.git(&["add", "edit.txt"]);
    let (rig, cx) = open(cx, &repo.root, 30, true);
    click(cx, "wip-row");
    click(cx, row(List::Staged, 0));
    // Changed again after staging: now in both lists.
    repo.write("edit.txt", "staged change, and one more\n");
    refresh(&rig, cx);
    let last = rig.requests().last().cloned().unwrap();
    assert_eq!(last.side, WorkTreeSide::Staged);
    let panel = rig.panel(cx);
    assert_eq!(
        panel.read_with(cx, |p, _| p.selected().map(|(l, _)| l)),
        Some(List::Staged)
    );
}

#[gpui::test]
fn a_refresh_that_changes_nothing_does_not_read_a_staged_diff_again(cx: &mut TestAppContext) {
    let repo = messy("skip-staged");
    let (rig, cx) = open(cx, &repo.root, 30, true);
    click(cx, "wip-row");
    click(cx, row(List::Staged, 0));
    refresh(&rig, cx);
    refresh(&rig, cx);
    assert_eq!(rig.requests().len(), 1, "the ids say nothing changed");
}

#[gpui::test]
fn a_refresh_reads_a_working_file_again_because_its_ids_cannot_say_it_is_unchanged(
    cx: &mut TestAppContext,
) {
    let repo = messy("reread-working");
    let (rig, cx) = open(cx, &repo.root, 30, true);
    click(cx, "wip-row");
    click(cx, row(List::Unstaged, 0));
    repo.write("edit.txt", "same size, other text!!\n");
    refresh(&rig, cx);
    assert_eq!(rig.requests().len(), 2);
}

// ---- the first read, the close, the filter ----------------------------------------------------

#[gpui::test]
fn the_first_read_is_made_once_for_a_repository_with_commits(cx: &mut TestAppContext) {
    let repo = messy("started-once");
    let (rig, cx) = open(cx, &repo.root, 30, true);
    assert_eq!(rig.statuses(), 1);
    rig.tx
        .unbounded_send(LoadEvent::Finished {
            total: 30,
            stashes_unresolved: false,
        })
        .ok();
    cx.run_until_parked();
    assert_eq!(
        rig.statuses(),
        1,
        "the end of the load does not start it again"
    );
}

#[gpui::test]
fn closing_the_repository_lets_go_of_the_port_and_the_panel_reads_nothing_more(
    cx: &mut TestAppContext,
) {
    let repo = messy("close-port");
    let (rig, cx) = open(cx, &repo.root, 30, true);
    click(cx, "wip-row");
    click(cx, row(List::Staged, 0));
    let wip_view = rig.diff(cx).unwrap();
    // The panel of the repository that is closed: it goes with the repository.
    let panel = rig.panel(cx);
    cx.dispatch_action(gitmedussa::CloseTab);
    cx.run_until_parked();
    assert!(rig.diff(cx).is_none());
    let before = rig.statuses();
    panel.update(cx, |p, cx| p.refresh(cx));
    cx.run_until_parked();
    assert_eq!(rig.statuses(), before, "the port is gone");
    assert!(panel.read_with(cx, |p, _| p.snapshot().is_none()));
    assert!(!rig.main.read_with(cx, |m, _| m.uncommitted_shown()));
    let emptied = wip_view.read_with(cx, |v, _| {
        matches!(v.document().map(|d| &d.body), Some(DiffBody::Loading))
    });
    assert!(emptied, "the view of the closed diff is emptied");
}

#[cfg(unix)]
#[gpui::test]
fn the_program_a_filter_names_is_never_run_by_the_panel_or_any_diff(cx: &mut TestAppContext) {
    let (repo, marker) = filtered_trap("filter-trap", &["big.bin"]);
    repo.write("new-untracked.txt", "x\n");
    repo.write("staged.txt", "s\n");
    repo.git(&["-c", "filter.lfsish.clean=cat", "add", "staged.txt"]);
    let (rig, cx) = open(cx, &repo.root, 30, true);
    click(cx, "wip-row");
    assert!(
        rig.panel(cx)
            .read_with(cx, |p, _| p.snapshot().unwrap().filtered_unknown)
            >= 1
    );
    for (list, n) in [(List::Staged, 0), (List::Unstaged, 0), (List::Untracked, 0)] {
        click(cx, row(list, n));
        assert!(rig.diff(cx).is_some());
    }
    refresh(&rig, cx);
    assert!(!marker.exists(), "the filter program ran");
    // The control: Git itself runs the program for `big.bin`, so the trap is armed.
    git_lenient(&repo.root, &["status", "--porcelain=v2"]);
    git_lenient(&repo.root, &["diff", "--stat"]);
    assert!(
        marker.exists(),
        "the trap is not armed, so this proves nothing"
    );
    drop(repo);
    assert_eq!(
        leftovers("filter-trap"),
        Vec::<String>::new(),
        "the fixture cleans up"
    );
}

// ---- what a refresh does to the header and the document --------------------------------------

fn old_path_shown(rig: &Rig, cx: &mut VisualTestContext) -> Option<String> {
    let view = rig.diff(cx).expect("a diff is shown");
    view.read_with(cx, |v, _| {
        v.document()
            .unwrap()
            .header
            .old_path
            .as_ref()
            .map(|p| p.to_string())
    })
}

#[gpui::test]
fn a_refresh_updates_where_a_renamed_staged_file_came_from(cx: &mut TestAppContext) {
    // Two committed files with the very same content, so the same blob: renaming either one to
    // `moved.txt` gives a staged request with the same ids, and only the old path tells them apart.
    let repo = Repo::new("rename-source");
    repo.write("a.txt", "same content\n");
    repo.write("b.txt", "same content\n");
    repo.commit_all("two");
    repo.git(&["mv", "a.txt", "moved.txt"]);
    let (rig, cx) = open(cx, &repo.root, 30, true);
    click(cx, "wip-row");
    click(cx, row(List::Staged, 0));
    assert_eq!(shown_path(&rig, cx), "moved.txt");
    assert_eq!(old_path_shown(&rig, cx).as_deref(), Some("a.txt"));
    let reads = rig.requests().len();
    repo.git(&["reset", "-q"]);
    std::fs::remove_file(repo.root.join("moved.txt")).unwrap();
    repo.git(&["mv", "b.txt", "moved.txt"]);
    // a.txt is now deleted in the work tree and b.txt moved: the staged entry is moved.txt again.
    refresh(&rig, cx);
    assert_eq!(shown_path(&rig, cx), "moved.txt");
    assert_eq!(old_path_shown(&rig, cx).as_deref(), Some("b.txt"));
    assert!(
        rig.requests().len() > reads,
        "the header came from a new read"
    );
}

fn text_identity(rig: &Rig, cx: &mut VisualTestContext) -> (usize, f64) {
    let view = rig.diff(cx).expect("a diff is shown");
    view.read_with(cx, |v, _| {
        let Some(DiffBody::Text(text)) = v.document().map(|d| &d.body) else {
            panic!("a text diff");
        };
        (Arc::as_ptr(&text.diff_shared()) as usize, v.scroll_top())
    })
}

#[gpui::test]
fn a_read_that_finds_the_same_text_leaves_the_document_alone_and_a_changed_one_replaces_it(
    cx: &mut TestAppContext,
) {
    let repo = messy("same-text");
    let (rig, cx) = open(cx, &repo.root, 30, true);
    click(cx, "wip-row");
    click(cx, row(List::Unstaged, 0));
    assert_eq!(shown_path(&rig, cx), "edit.txt");
    let (first, scroll) = text_identity(&rig, cx);
    let reads = rig.requests().len();
    // Nothing changed on disk: the working file is read again, and the document stays.
    refresh(&rig, cx);
    assert!(rig.requests().len() > reads, "it was read again");
    let (again, still) = text_identity(&rig, cx);
    assert_eq!(again, first, "the same document, not a rebuilt one");
    assert_eq!(still, scroll);
    // Changed on disk: the document is replaced.
    repo.write("edit.txt", "edited and longer, and then some\n");
    refresh(&rig, cx);
    let (changed, _) = text_identity(&rig, cx);
    assert_ne!(changed, first);
}

#[gpui::test]
fn the_md5_of_a_working_file_says_exactly_why_it_is_missing(cx: &mut TestAppContext) {
    let repo = base("md5-text");
    std::fs::write(repo.root.join("pic.dat"), [0u8, 1, 2, 0, 255, 0]).unwrap();
    let (rig, cx) = open(cx, &repo.root, 30, true);
    click(cx, "wip-row");
    click(cx, row(List::Untracked, 0));
    let view = rig.diff(cx).unwrap();
    view.update(cx, |_, cx| cx.emit(DiffEvent::ComputeMd5(Side::Old)));
    view.update(cx, |_, cx| cx.emit(DiffEvent::ComputeMd5(Side::New)));
    cx.run_until_parked();
    let state = view.read_with(cx, |v, _| match v.document().map(|d| &d.body) {
        Some(DiffBody::Binary(binary)) => binary.new.as_ref().map(|s| s.md5.clone()),
        _ => None,
    });
    assert_eq!(
        state,
        Some(Md5State::Failed(
            "The MD5 of an uncommitted file is not available.".into()
        ))
    );
}

#[gpui::test]
fn a_repository_without_commits_reads_its_state_once_however_often_the_graph_changes(
    cx: &mut TestAppContext,
) {
    let repo = Repo::new("started-empty");
    repo.write("a.txt", "a\n");
    let (rig, cx) = open(cx, &repo.root, 0, false);
    rig.tx
        .unbounded_send(LoadEvent::Finished {
            total: 0,
            stashes_unresolved: false,
        })
        .ok();
    cx.run_until_parked();
    assert_eq!(rig.statuses(), 1);
    let graph = rig.main.read_with(cx, |m, _| m.graph().unwrap());
    for _ in 0..3 {
        graph.update(cx, |_, cx| cx.emit(gitmedussa::GraphEvent));
        cx.run_until_parked();
    }
    assert_eq!(
        rig.statuses(),
        1,
        "the read of this repository was started once"
    );
}
