//! "File blame" of a changed file when the "Uncommitted changes" row is not known yet: the work
//! tree's status is read in the background, and the screen waits for it before it selects
//! anything, so that HEAD's commit is never selected (and its text and blame never asked for) only
//! to be thrown away. Until the test lets it, the work tree's port answers that it has no status
//! (the panel then holds none); the history and the File view are hands that record what they
//! are asked.

#[path = "file_view_common/mod.rs"]
mod file_view_common;
#[path = "uncommitted_common/mod.rs"]
mod uncommitted_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use file_view_common::*;
use gitmedussa::{FileWanted, HistoryStop, RealWorkTree, StartWorkTree, ViewKind, WorkTreePort};
use gitmedussa_core::blame::BlameSource;
use gitmedussa_core::{
    Result, RunOrigin, UntrackedFolder, WorkTreeDiff, WorkTreeFileRequest, WorkTreeStatus,
};
use gpui::TestAppContext;
use gpui::TestBackgroundExecutorExt as _;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use uncommitted_common::{Repo, base};

/// The real port that has no status to give until the test lets it.
struct Gated {
    real: RealWorkTree,
    open: Arc<AtomicBool>,
}

impl WorkTreePort for Gated {
    fn read_status(&self, origin: RunOrigin) -> Result<Option<WorkTreeStatus>> {
        if !self.open.load(Ordering::SeqCst) {
            return Ok(None);
        }
        self.real.read_status(origin)
    }

    fn untracked_files(
        &self,
        folder: &[u8],
        limit: usize,
        origin: RunOrigin,
    ) -> Result<Option<UntrackedFolder>> {
        self.real.untracked_files(folder, limit, origin)
    }

    fn diff(&self, request: &WorkTreeFileRequest, origin: RunOrigin) -> WorkTreeDiff {
        self.real.diff(request, origin)
    }

    fn diff_stoppable(
        &self,
        request: &WorkTreeFileRequest,
        origin: RunOrigin,
        stop: &HistoryStop,
    ) -> WorkTreeDiff {
        self.real.diff_stoppable(request, origin, stop)
    }
}

type Gate = Arc<AtomicBool>;

/// Lets the port answer, and has the panel read the status again.
fn let_go(rig: &Rig, gate: &Gate, cx: &mut VisualTestContext) {
    gate.store(true, Ordering::SeqCst);
    let panel = rig.main.read_with(cx, |m, _| m.uncommitted().unwrap());
    panel.update(cx, |panel, cx| panel.refresh(cx));
}

/// What a test works with.
struct Shut {
    rig: Rig,
    calls: Rc<RefCell<Calls>>,
    files: Rc<RefCell<FileCalls>>,
    gate: Gate,
}

/// The window on `repo` with the status read held shut; the graph's `HEAD` is commit 0.
fn shut<'a>(cx: &'a mut TestAppContext, repo: &Repo) -> (Shut, &'a mut VisualTestContext) {
    cx.executor().allow_parking();
    cx.update(|app| {
        gitmedussa::bind_history_keys(app);
        gitmedussa::bind_main_keys(app);
    });
    let gate: Gate = Arc::new(AtomicBool::new(false));
    let (root, held) = (repo.root.clone(), Arc::clone(&gate));
    let start: StartWorkTree = Rc::new(move |_: &Path| {
        Arc::new(Gated {
            real: RealWorkTree::new(&root),
            open: Arc::clone(&held),
        }) as Arc<dyn WorkTreePort>
    });
    let (rig, cx) = open_full(cx, chain(30, 30), Some(start));
    cx.update(|window, _| window.activate_window());
    let calls = arm(&rig, cx);
    let files = arm_files(&rig, cx);
    checked_out(&rig, cx, 0);
    (
        Shut {
            rig,
            calls,
            files,
            gate,
        },
        cx,
    )
}

fn until(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(120);
    loop {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn open_blame(rig: &Rig, cx: &mut VisualTestContext, path: &str) {
    let opened = cx.update(|window, app| {
        rig.main.update(app, |main, cx| {
            main.open_file_blame_uncommitted(path.as_bytes(), oid(0), window, cx)
        })
    });
    assert!(opened);
    cx.run_until_parked();
}

fn history(rig: &Rig, cx: &mut VisualTestContext) -> gpui::Entity<gitmedussa::HistoryView> {
    rig.main
        .read_with(cx, |m, _| m.history_view())
        .expect("the history is open")
}

#[gpui::test]
fn the_row_is_selected_when_the_check_answers_and_head_is_never_read(cx: &mut TestAppContext) {
    let repo = base("blame-entry-late");
    repo.write("edit.txt", "edited\n");
    let (
        Shut {
            rig,
            calls,
            files,
            gate,
        },
        cx,
    ) = shut(cx, &repo);
    open_blame(&rig, cx, "edit.txt");
    // HEAD's row arrives before the status does.
    send_log(&calls, cx, HistoryMessage::Rows(rows(0, 1)));
    settle(cx, gitmedussa::SELECTION_SETTLE);
    let history = history(&rig, cx);
    assert_eq!(history.read_with(cx, |h, _| h.model().row_count()), 1);
    assert_eq!(
        history.read_with(cx, |h, _| h.selected_commit()),
        None,
        "nothing is selected while the check has not answered"
    );
    {
        let files = files.borrow();
        assert_eq!(files.loads.len(), 0, "no text read for a commit");
        assert_eq!(files.blames.len(), 0, "no blame run for a commit");
        assert!(calls.borrow().sides.is_empty(), "no diff sides read either");
    }
    let_go(&rig, &gate, cx);
    until(cx, "the row", |cx| {
        history.read_with(cx, |h, _| h.model().extra().is_some())
    });
    settle(cx, gitmedussa::SELECTION_SETTLE);
    assert_eq!(history.read_with(cx, |h, _| h.selected_commit()), None);
    assert!(
        calls.borrow().sides.is_empty(),
        "HEAD's diff was never read"
    );
    let files_calls = files.borrow();
    assert_eq!(files_calls.loads.len(), 1);
    assert_eq!(files_calls.loads[0].0.wanted, FileWanted::WorkTree);
    assert!(files_calls.blames.is_empty(), "blame waits for the text");
}

#[gpui::test]
fn a_blame_run_that_starts_after_the_answer_is_the_files_on_disk(cx: &mut TestAppContext) {
    let repo = base("blame-entry-run");
    repo.write("edit.txt", "edited\n");
    let (
        Shut {
            rig,
            calls,
            files,
            gate,
        },
        cx,
    ) = shut(cx, &repo);
    open_blame(&rig, cx, "edit.txt");
    send_log(&calls, cx, HistoryMessage::Rows(rows(0, 1)));
    let_go(&rig, &gate, cx);
    let history = history(&rig, cx);
    until(cx, "the row", |cx| {
        history.read_with(cx, |h, _| h.model().extra().is_some())
    });
    answer(&files, cx, numbered_text(1));
    settle(cx, gitmedussa::SELECTION_SETTLE);
    let files = files.borrow();
    assert_eq!(
        files.blames.len(),
        1,
        "one blame run, and it is the only one"
    );
    assert_eq!(files.blames[0].0.source, BlameSource::WorkTree);
}

#[gpui::test]
fn if_the_file_does_not_differ_after_all_head_is_selected(cx: &mut TestAppContext) {
    // The change was undone before the status was read: the check says nothing differs.
    let repo = base("blame-entry-reverted");
    let (
        Shut {
            rig,
            calls,
            files,
            gate,
        },
        cx,
    ) = shut(cx, &repo);
    open_blame(&rig, cx, "edit.txt");
    send_log(&calls, cx, HistoryMessage::Rows(rows(0, 1)));
    assert_eq!(
        history(&rig, cx).read_with(cx, |h, _| h.selected_commit()),
        None
    );
    let_go(&rig, &gate, cx);
    let history = history(&rig, cx);
    until(cx, "HEAD selected", |cx| {
        history.read_with(cx, |h, _| h.selected_commit().is_some())
    });
    assert_eq!(
        history.read_with(cx, |h, _| h.selected_commit().map(|c| c.id)),
        Some(oid(0))
    );
    assert!(history.read_with(cx, |h, _| h.model().extra().is_none()));
    assert_eq!(history.read_with(cx, |h, _| h.view_kind()), ViewKind::File);
    settle(cx, gitmedussa::SELECTION_SETTLE);
    let files = files.borrow();
    assert_eq!(files.loads.len(), 1);
    assert_eq!(files.loads[0].0.wanted, FileWanted::Commit(oid(0)));
}

#[gpui::test]
fn rows_that_arrive_after_the_answer_do_not_take_the_selection(cx: &mut TestAppContext) {
    let repo = base("blame-entry-rows-late");
    repo.write("edit.txt", "edited\n");
    let (
        Shut {
            rig,
            calls,
            files,
            gate,
        },
        cx,
    ) = shut(cx, &repo);
    open_blame(&rig, cx, "edit.txt");
    let_go(&rig, &gate, cx);
    let history = history(&rig, cx);
    until(cx, "the row", |cx| {
        history.read_with(cx, |h, _| h.model().extra().is_some())
    });
    send_log(&calls, cx, HistoryMessage::Rows(rows(0, 1)));
    settle(cx, gitmedussa::SELECTION_SETTLE);
    assert_eq!(history.read_with(cx, |h, _| h.selected_commit()), None);
    assert!(
        files
            .borrow()
            .loads
            .iter()
            .all(|(job, _)| job.wanted == FileWanted::WorkTree)
    );
}

/// While the answer is awaited, the user picks a row: the answer adds the row and leaves the
/// pick alone, and the File side with blame follows the picked row.
fn assert_the_pick_stays(
    rig: &Rig,
    files: &Rc<RefCell<FileCalls>>,
    cx: &mut VisualTestContext,
    picked: gitmedussa_core::ObjectId,
) {
    let history = history(rig, cx);
    assert_eq!(
        history.read_with(cx, |h, _| h.selected_commit().map(|c| c.id)),
        Some(picked)
    );
    let_go_now(rig, cx);
    until(cx, "the row", |cx| {
        history.read_with(cx, |h, _| h.model().extra().is_some())
    });
    settle(cx, gitmedussa::SELECTION_SETTLE);
    assert_eq!(
        history.read_with(cx, |h, _| h.selected_commit().map(|c| c.id)),
        Some(picked),
        "the user's row was not taken over by the Uncommitted changes row"
    );
    assert_eq!(history.read_with(cx, |h, _| h.view_kind()), ViewKind::File);
    let view = rig
        .main
        .read_with(cx, |main, _| main.history_file_view())
        .expect("the File view");
    assert!(view.read_with(cx, |v, _| v.blame_on()), "blame stays on");
    let files = files.borrow();
    assert!(!files.loads.is_empty());
    // A row passed on the way may have been read; the file on disk never is, and the last read
    // is the picked row's.
    assert!(
        files
            .loads
            .iter()
            .all(|(job, _)| job.wanted != FileWanted::WorkTree)
    );
    assert_eq!(
        files.loads.last().map(|(job, _)| job.wanted),
        Some(FileWanted::Commit(picked))
    );
}

fn let_go_now(rig: &Rig, cx: &mut VisualTestContext) {
    let panel = rig.main.read_with(cx, |m, _| m.uncommitted().unwrap());
    PICK_GATE.with(|gate| {
        gate.borrow()
            .as_ref()
            .unwrap()
            .store(true, Ordering::SeqCst)
    });
    panel.update(cx, |panel, cx| panel.refresh(cx));
}

thread_local! {
    static PICK_GATE: RefCell<Option<Gate>> = const { RefCell::new(None) };
}

#[gpui::test]
fn a_click_while_the_answer_is_awaited_is_not_overridden(cx: &mut TestAppContext) {
    let repo = base("blame-entry-click");
    repo.write("edit.txt", "edited\n");
    let (
        Shut {
            rig,
            calls,
            files,
            gate,
        },
        cx,
    ) = shut(cx, &repo);
    PICK_GATE.with(|g| *g.borrow_mut() = Some(gate));
    open_blame(&rig, cx, "edit.txt");
    send_log(&calls, cx, HistoryMessage::Rows(rows(1, 2)));
    let history_view = history(&rig, cx);
    cx.update(|window, app| history_view.update(app, |h, cx| h.select_commit(oid(0), window, cx)));
    cx.run_until_parked();
    settle(cx, gitmedussa::SELECTION_SETTLE);
    assert_the_pick_stays(&rig, &files, cx, oid(0));
}

#[gpui::test]
fn the_arrow_keys_while_the_answer_is_awaited_are_not_overridden(cx: &mut TestAppContext) {
    let repo = base("blame-entry-keys");
    repo.write("edit.txt", "edited\n");
    let (
        Shut {
            rig,
            calls,
            files,
            gate,
        },
        cx,
    ) = shut(cx, &repo);
    PICK_GATE.with(|g| *g.borrow_mut() = Some(gate));
    open_blame(&rig, cx, "edit.txt");
    send_log(&calls, cx, HistoryMessage::Rows(rows(1, 2)));
    // The list has the keyboard (the user is on it; the File view may have taken it on open).
    let list = history(&rig, cx);
    cx.update(|window, app| {
        use gpui::Focusable as _;
        let handle = list.focus_handle(app);
        window.focus(&handle, app);
    });
    cx.simulate_keystrokes("down down");
    settle(cx, gitmedussa::SELECTION_SETTLE);
    assert_the_pick_stays(&rig, &files, cx, oid(0));
}
