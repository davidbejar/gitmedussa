//! The ways into the file history from what is on screen: the History button of the diff header
//! and the history icon of a changed-file row. The history source is a hand, so the tests read what
//! the screen asked of Git.

mod history_common;
#[path = "uncommitted_common/mod.rs"]
mod uncommitted_common;

use gitmedussa::{RealWorkTree, StartWorkTree, UncommittedList as List, ViewKind, WorkTreePort};
use gitmedussa_core::{
    changed_files_from_output, CommitBatch, DetailsReply, FileListing, LoadEvent, Result, Stash,
    StashFiles, UntrackedFolder, WorkTreeDiff, WorkTreeFileRequest, WorkTreeStatus,
};
use gpui::{point, px, Modifiers, TestAppContext, VisualTestContext};
use history_common::*;
use std::rc::Rc;
use std::sync::Arc;
use uncommitted_common::*;

fn ready(cx: &mut TestAppContext) -> (Rig, &mut VisualTestContext) {
    let (rig, cx) = history_common::open(cx);
    cx.update(|_, app| gitmedussa::bind_history_keys(app));
    (rig, cx)
}

fn listing(raw: &str) -> FileListing {
    FileListing::new(changed_files_from_output(raw.as_bytes(), None).unwrap())
}

/// Selects commit row 3 and lists the files of `raw`.
fn select_with(rig: &Rig, cx: &mut VisualTestContext, raw: &str) {
    click(cx, "graph-row-3");
    let generation = rig
        .panel
        .read_with(cx, |p, _| p.shown().map(|s| s.generation))
        .expect("a commit is shown");
    rig.details_reply(cx, generation, DetailsReply::Files(listing(raw)));
}

fn hover(cx: &mut VisualTestContext, selector: &'static str) {
    let at = cx.debug_bounds(selector).expect("drawn").center();
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.run_until_parked();
}

fn opened_with(rig: &Rig, cx: &mut VisualTestContext) -> (Vec<u8>, ()) {
    let history = rig
        .main
        .read_with(cx, |m, _| m.history_view())
        .expect("the history is open");
    assert_eq!(history.read_with(cx, |h, _| h.view_kind()), ViewKind::Diff);
    (history.read_with(cx, |h, _| h.path().to_vec()), ())
}

// ---- The button of the diff header -------------------------------------------------------------

#[gpui::test]
fn the_button_opens_the_history_of_the_file_at_the_commit_in_diff_view(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    select_with(&rig, cx, &raw_two());
    click(cx, "details-row-0");
    rig.answer(cx, text("a\n", "b\n"));
    assert!(drawn(cx, "diff-history"), "the header has the button");
    click(cx, "diff-history");
    assert!(rig.main.read_with(cx, |m, _| m.has_history()));
    let (path, _) = opened_with(&rig, cx);
    assert_eq!(path, b"src/lib.rs");
    assert_eq!(calls.borrow().logs.len(), 1);
    assert_eq!(calls.borrow().logs[0].0.start, oid(3));
    assert_eq!(calls.borrow().logs[0].0.path, b"src/lib.rs");
}

#[gpui::test]
fn the_button_of_a_renamed_file_asks_for_the_new_path(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    let raw = format!(
        ":100644 100644 {} {} R090\0old.rs\0new.rs\0",
        "1".repeat(40),
        "2".repeat(40)
    );
    select_with(&rig, cx, &raw);
    click(cx, "details-row-0");
    rig.answer(cx, text("a\n", "b\n"));
    click(cx, "diff-history");
    assert_eq!(calls.borrow().logs[0].0.path, b"new.rs");
    assert_eq!(calls.borrow().logs[0].0.start, oid(3));
}

#[gpui::test]
fn the_button_is_not_in_the_history_screens_own_diff(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    open_history(&rig, cx, "a.rs", 10, ViewKind::Diff);
    send_log(&calls, cx, gitmedussa::HistoryMessage::Rows(rows(10, 2)));
    assert!(drawn(cx, "diff-header"), "the diff pane shows a header");
    assert!(!drawn(cx, "diff-history"));
}

#[gpui::test]
fn escape_returns_to_the_graph_and_the_details_as_they_were(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let _calls = arm(&rig, cx);
    select_with(&rig, cx, &raw_two());
    click(cx, "details-row-0");
    rig.answer(cx, text("a\n", "b\n"));
    click(cx, "diff-history");
    let history = rig.main.read_with(cx, |m, _| m.history_view()).unwrap();
    let focused = cx.update(|window, app| {
        use gpui::Focusable as _;
        history
            .read(app)
            .focus_handle(app)
            .contains_focused(window, app)
    });
    assert!(focused, "the keyboard is in the history");
    cx.simulate_keystrokes("escape");
    assert!(!rig.main.read_with(cx, |m, _| m.has_history()));
    assert_eq!(
        rig.panel
            .read_with(cx, |p, _| p.shown().map(|s| s.summary.id)),
        Some(oid(3)),
        "the details show the same commit"
    );
    assert!(rig.has_diff(cx), "the diff that was open is open again");
    assert_eq!(
        rig.graph.read_with(cx, |g, _| g.selected_commit_id()),
        Some(oid(3)),
        "the graph keeps its selection"
    );
}

// ---- The icon of a changed-file row --------------------------------------------------------------

#[gpui::test]
fn the_icon_shows_on_the_row_under_the_pointer_only(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let _calls = arm(&rig, cx);
    select_with(&rig, cx, &raw_two());
    assert!(!drawn(cx, "details-history-0"));
    assert!(!drawn(cx, "details-history-1"));
    hover(cx, "details-row-0");
    assert!(drawn(cx, "details-history-0"));
    assert!(!drawn(cx, "details-history-1"));
    hover(cx, "details-row-1");
    assert!(!drawn(cx, "details-history-0"));
    assert!(drawn(cx, "details-history-1"));
    cx.simulate_mouse_move(point(px(2.), px(2.)), None, Modifiers::none());
    cx.run_until_parked();
    assert!(!drawn(cx, "details-history-1"), "gone with the pointer");
}

#[gpui::test]
fn the_icon_opens_the_history_and_not_the_diff(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    select_with(&rig, cx, &raw_two());
    hover(cx, "details-row-1");
    click(cx, "details-history-1");
    assert!(rig.main.read_with(cx, |m, _| m.has_history()));
    assert!(!rig.has_diff(cx), "the row's own click did not open a diff");
    assert_eq!(rig.log().file_count(), 0, "no file was asked for");
    let (path, _) = opened_with(&rig, cx);
    assert_eq!(path, b"src/new.rs");
    assert_eq!(calls.borrow().logs[0].0.start, oid(3));
    assert_eq!(rig.selected_file(cx), None, "the row was not selected");
}

#[gpui::test]
fn a_click_elsewhere_on_the_row_still_opens_the_diff(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let _calls = arm(&rig, cx);
    select_with(&rig, cx, &raw_two());
    hover(cx, "details-row-0");
    let row = cx.debug_bounds("details-row-0").unwrap();
    cx.simulate_click(row.origin + point(px(30.), px(14.)), Modifiers::none());
    cx.run_until_parked();
    assert!(rig.has_diff(cx));
    assert!(!rig.main.read_with(cx, |m, _| m.has_history()));
}

#[gpui::test]
fn a_deleted_file_asks_for_the_path_it_removed(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    let raw = format!(
        ":100644 000000 {} {} D\0gone.rs\0",
        "1".repeat(40),
        "0".repeat(40)
    );
    select_with(&rig, cx, &raw);
    hover(cx, "details-row-0");
    click(cx, "details-history-0");
    assert_eq!(calls.borrow().logs[0].0.path, b"gone.rs");
    assert_eq!(calls.borrow().logs[0].0.start, oid(3));
}

#[gpui::test]
fn a_binary_or_submodule_row_has_the_icon_too(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    // A submodule is mode 160000.
    let raw = format!(
        ":160000 160000 {} {} M\0vendor/lumen\0",
        "1".repeat(40),
        "2".repeat(40)
    );
    select_with(&rig, cx, &raw);
    hover(cx, "details-row-0");
    click(cx, "details-history-0");
    assert_eq!(calls.borrow().logs[0].0.path, b"vendor/lumen");
}

fn raw_two() -> String {
    format!(
        ":100644 100644 {} {} M\0src/lib.rs\0:000000 100644 {} {} A\0src/new.rs\0",
        "1".repeat(40),
        "2".repeat(40),
        "0".repeat(40),
        "3".repeat(40)
    )
}

// ---- Working files and stashes ---------------------------------------------------------------------

struct Mixed {
    real: RealWorkTree,
}

impl WorkTreePort for Mixed {
    fn read_status(&self, origin: gitmedussa_core::RunOrigin) -> Result<Option<WorkTreeStatus>> {
        self.real.read_status(origin)
    }
    fn untracked_files(
        &self,
        folder: &[u8],
        limit: usize,
        origin: gitmedussa_core::RunOrigin,
    ) -> Result<Option<UntrackedFolder>> {
        self.real.untracked_files(folder, limit, origin)
    }
    fn diff(
        &self,
        request: &WorkTreeFileRequest,
        origin: gitmedussa_core::RunOrigin,
    ) -> WorkTreeDiff {
        self.real.diff(request, origin)
    }
    fn stash_files(&self, _: &Stash) -> Result<StashFiles> {
        let blob = "3".repeat(40);
        let raw = format!(":100644 100644 {blob} {} M\0a.txt\0", "4".repeat(40),);
        Ok(StashFiles {
            tracked: changed_files_from_output(raw.as_bytes(), None).unwrap(),
            untracked: None,
        })
    }
}

fn start(repo: &Repo) -> StartWorkTree {
    let root = repo.root.clone();
    Rc::new(move |_| {
        Arc::new(Mixed {
            real: RealWorkTree::new(&root),
        }) as Arc<dyn WorkTreePort>
    })
}

fn events() -> Vec<LoadEvent<CommitBatch>> {
    let mut events = history_from(&[&[1], &[2], &[3], &[]], true);
    events.push(LoadEvent::StashesKnown(vec![stash(
        1,
        2,
        0,
        "WIP on main: half done",
    )]));
    events
}

#[gpui::test]
fn the_button_of_a_working_diff_starts_at_head(cx: &mut TestAppContext) {
    let repo = messy("history-entry-wip");
    let (rig, cx) = open_full(cx, events(), Some(start(&repo)));
    cx.update(|_, app| gitmedussa::bind_history_keys(app));
    let calls = arm(&rig, cx);
    checked_out(&rig, cx, 0);
    click(cx, "graph-row-1");
    let uncommitted = rig.main.read_with(cx, |m, _| m.uncommitted().unwrap());
    uncommitted.update(cx, |p, cx| p.choose_file(List::Unstaged, b"edit.txt", cx));
    cx.run_until_parked();
    assert!(drawn(cx, "diff-history"));
    click(cx, "diff-history");
    assert!(rig.main.read_with(cx, |m, _| m.has_history()));
    assert_eq!(calls.borrow().logs[0].0.start, oid(0), "HEAD's commit");
    assert_eq!(calls.borrow().logs[0].0.path, b"edit.txt");
}

#[gpui::test]
fn a_stash_diff_has_no_button(cx: &mut TestAppContext) {
    let repo = messy("history-entry-stash");
    let (rig, cx) = open_full(cx, events(), Some(start(&repo)));
    let _calls = arm(&rig, cx);
    checked_out(&rig, cx, 0);
    click(cx, "graph-row-1");
    click(cx, "stash-row-0");
    assert!(rig.has_diff(cx));
    assert!(drawn(cx, "diff-header"));
    assert!(!drawn(cx, "diff-history"));
}
