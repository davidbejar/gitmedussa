//! The ways into the file history from what is on screen: the History button of the diff header
//! and the history icon of a changed-file row. The history source is a hand, so the tests read what
//! the screen asked of Git.

mod history_common;
#[path = "uncommitted_common/mod.rs"]
mod uncommitted_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use gitmedussa::{RealWorkTree, StartWorkTree, UncommittedList as List, ViewKind, WorkTreePort};
use gitmedussa_core::{
    CommitBatch, DetailsReply, FileListing, LoadEvent, Result, Stash, StashFiles, UntrackedFolder,
    WorkTreeDiff, WorkTreeFileRequest, WorkTreeStatus, changed_files_from_output,
};
use gpui::{Modifiers, TestAppContext, point, px};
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
    // The window registers a File view; the screen still opens on the Diff side with blame off.
    assert!(!history.read_with(cx, |h, _| h.blame_wanted()));
    let view = rig
        .main
        .read_with(cx, |m, _| m.history_file_view())
        .expect("the File view is registered");
    assert!(!view.read_with(cx, |v, _| v.side_shown()));
    assert!(!view.read_with(cx, |v, _| v.blame_on()));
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

// ---- Uncommitted files: the icon on the rows, the button and where they start ------------------

use gitmedussa_core::{GitRef, RefKind};

/// A commit with `keep.txt`, `edit.txt`, `gone.txt` and `staged-gone.txt`; then `edit.txt` changed
/// (unstaged), `keep.txt` renamed to `kept.txt` (staged), `new.txt` added (staged) and `loose.txt`
/// untracked.
fn wip_repo(label: &str) -> Repo {
    let repo = base(label);
    repo.write("edit.txt", "changed\n");
    repo.git(&["mv", "keep.txt", "kept.txt"]);
    repo.write("new.txt", "n\n");
    repo.git(&["add", "new.txt"]);
    repo.write("loose.txt", "l\n");
    repo
}

fn detached(target: u32) -> GitRef {
    GitRef {
        kind: RefKind::Head,
        name: "HEAD".to_string(),
        target: oid(target),
        is_checked_out: false,
    }
}

/// The window on `repo` with the work tree read for real; `refs` tell the graph where HEAD is
/// (none: HEAD is not known). The work-tree row of the graph is selected, so the panel of the
/// uncommitted files is on screen.
fn open_wip<'a>(
    cx: &'a mut TestAppContext,
    repo: &Repo,
    refs: Option<Vec<GitRef>>,
) -> (
    Rig,
    &'a mut VisualTestContext,
    Rc<std::cell::RefCell<Calls>>,
) {
    let (rig, cx) = open_full(cx, events(), Some(start(repo)));
    cx.update(|_, app| gitmedussa::bind_history_keys(app));
    let calls = arm(&rig, cx);
    if let Some(refs) = refs {
        rig.loads
            .unbounded_send(LoadEvent::RefsKnown(refs))
            .unwrap();
        cx.run_until_parked();
    }
    click(cx, "wip-row");
    (rig, cx, calls)
}

fn head_at_2() -> Vec<GitRef> {
    // Another branch shares the tip (commit 0): HEAD is not the tip.
    vec![branch("main", 2, true), branch("other", 0, false)]
}

#[gpui::test]
fn the_icon_of_an_unstaged_row_opens_the_history_at_head(cx: &mut TestAppContext) {
    let repo = wip_repo("entry-icon-unstaged");
    let (rig, cx, calls) = open_wip(cx, &repo, Some(head_at_2()));
    assert!(
        !drawn(cx, "uncommitted-unstaged-history-0"),
        "not before the pointer"
    );
    hover(cx, "uncommitted-unstaged-row-0");
    assert!(drawn(cx, "uncommitted-unstaged-history-0"));
    click(cx, "uncommitted-unstaged-history-0");
    assert!(rig.main.read_with(cx, |m, _| m.has_history()));
    assert!(
        !rig.has_diff(cx),
        "the row's own click did not open the diff"
    );
    assert_eq!(calls.borrow().logs[0].0.path, b"edit.txt");
    assert_eq!(calls.borrow().logs[0].0.start, oid(2), "HEAD, not the tip");
}

#[gpui::test]
fn the_icon_of_a_renamed_staged_row_asks_for_the_old_path(cx: &mut TestAppContext) {
    let repo = wip_repo("entry-icon-renamed");
    let (rig, cx, calls) = open_wip(cx, &repo, Some(head_at_2()));
    hover(cx, "uncommitted-staged-row-0");
    click(cx, "uncommitted-staged-history-0");
    assert!(rig.main.read_with(cx, |m, _| m.has_history()));
    assert_eq!(
        calls.borrow().logs[0].0.path,
        b"keep.txt",
        "the name the file has at HEAD"
    );
}

#[gpui::test]
fn no_icon_on_untracked_or_newly_added_rows(cx: &mut TestAppContext) {
    let repo = wip_repo("entry-icon-none");
    let (_rig, cx, _calls) = open_wip(cx, &repo, Some(head_at_2()));
    hover(cx, "uncommitted-staged-row-1");
    assert!(
        !drawn(cx, "uncommitted-staged-history-1"),
        "a staged new file has no history"
    );
    hover(cx, "uncommitted-untracked-row-0");
    assert!(!drawn(cx, "uncommitted-untracked-history-0"));
}

#[gpui::test]
fn no_icon_while_head_is_not_known(cx: &mut TestAppContext) {
    let repo = wip_repo("entry-icon-nohead");
    let (_rig, cx, _calls) = open_wip(cx, &repo, None);
    hover(cx, "uncommitted-unstaged-row-0");
    assert!(!drawn(cx, "uncommitted-unstaged-history-0"));
}

fn choose(rig: &Rig, cx: &mut VisualTestContext, list: List, path: &[u8]) {
    let panel = rig.main.read_with(cx, |m, _| m.uncommitted().unwrap());
    panel.update(cx, |p, cx| p.choose_file(list, path, cx));
    cx.run_until_parked();
}

#[gpui::test]
fn the_button_of_a_working_diff_starts_at_the_commit_head_is_on(cx: &mut TestAppContext) {
    let repo = wip_repo("entry-button-head");
    let (rig, cx, calls) = open_wip(cx, &repo, Some(head_at_2()));
    choose(&rig, cx, List::Unstaged, b"edit.txt");
    click(cx, "diff-history");
    assert_eq!(calls.borrow().logs[0].0.start, oid(2));
    assert_eq!(calls.borrow().logs[0].0.path, b"edit.txt");
}

#[gpui::test]
fn the_button_of_a_working_diff_starts_at_a_detached_head(cx: &mut TestAppContext) {
    let repo = wip_repo("entry-button-detached");
    let (rig, cx, calls) = open_wip(cx, &repo, Some(vec![branch("main", 0, false), detached(1)]));
    choose(&rig, cx, List::Unstaged, b"edit.txt");
    click(cx, "diff-history");
    assert_eq!(calls.borrow().logs[0].0.start, oid(1));
}

#[gpui::test]
fn the_button_of_a_renamed_working_file_asks_for_the_old_path(cx: &mut TestAppContext) {
    let repo = wip_repo("entry-button-renamed");
    let (rig, cx, calls) = open_wip(cx, &repo, Some(head_at_2()));
    choose(&rig, cx, List::Staged, b"kept.txt");
    click(cx, "diff-history");
    assert_eq!(calls.borrow().logs[0].0.path, b"keep.txt");
}

#[gpui::test]
fn no_button_where_a_working_file_has_no_history(cx: &mut TestAppContext) {
    let repo = wip_repo("entry-button-none");
    let (rig, cx, _calls) = open_wip(cx, &repo, Some(head_at_2()));
    choose(&rig, cx, List::Untracked, b"loose.txt");
    assert!(drawn(cx, "diff-header"));
    assert!(!drawn(cx, "diff-history"), "an untracked file");
    choose(&rig, cx, List::Staged, b"new.txt");
    assert!(drawn(cx, "diff-header"));
    assert!(!drawn(cx, "diff-history"), "a staged new file");
}

#[gpui::test]
fn no_button_while_head_is_not_known_and_it_comes_when_it_is(cx: &mut TestAppContext) {
    let repo = wip_repo("entry-button-nohead");
    let (rig, cx, _calls) = open_wip(cx, &repo, None);
    choose(&rig, cx, List::Unstaged, b"edit.txt");
    assert!(drawn(cx, "diff-header"));
    assert!(!drawn(cx, "diff-history"));
    rig.loads
        .unbounded_send(LoadEvent::RefsKnown(head_at_2()))
        .unwrap();
    cx.run_until_parked();
    assert!(drawn(cx, "diff-history"), "HEAD became known");
}

#[gpui::test]
fn a_click_while_the_diff_waits_for_another_commit_opens_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let _calls = arm(&rig, cx);
    select_with(&rig, cx, &raw_two());
    click(cx, "details-row-0");
    rig.answer(cx, text("a\n", "b\n"));
    // Another commit is selected in the graph: the diff stays, loading, and waits for its list.
    cx.update(|window, app| {
        rig.graph.update(app, |graph, cx| {
            graph.select_commit_id(&oid(4), window, cx);
        })
    });
    cx.run_until_parked();
    assert!(rig.has_diff(cx), "the diff waits");
    if drawn(cx, "diff-history") {
        click(cx, "diff-history");
    }
    assert!(!rig.main.read_with(cx, |m, _| m.has_history()));
}

// ---- Gaps of the first round -------------------------------------------------------------------

#[gpui::test]
fn the_icon_of_the_tree_layout_sends_the_right_file(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    select_with(&rig, cx, &raw_two());
    click(cx, "details-layout-tree");
    // Row 0 is the folder `src`, rows 1 and 2 are its files.
    hover(cx, "details-row-2");
    click(cx, "details-history-2");
    assert_eq!(calls.borrow().logs[0].0.path, b"src/new.rs");
}

#[gpui::test]
fn escape_after_the_icon_returns_to_where_the_user_was(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let _calls = arm(&rig, cx);
    select_with(&rig, cx, &raw_two());
    hover(cx, "details-row-1");
    click(cx, "details-history-1");
    assert!(rig.main.read_with(cx, |m, _| m.has_history()));
    cx.simulate_keystrokes("escape");
    assert!(!rig.main.read_with(cx, |m, _| m.has_history()));
    assert!(drawn(cx, "graph-row-3"), "the graph is back");
    assert_eq!(
        rig.graph.read_with(cx, |g, _| g.selected_commit_id()),
        Some(oid(3))
    );
    assert_eq!(
        rig.panel
            .read_with(cx, |p, _| p.shown().map(|s| s.summary.id)),
        Some(oid(3))
    );
}

#[gpui::test]
fn the_icon_of_a_committed_rename_asks_for_the_new_path_only(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let calls = arm(&rig, cx);
    let raw = format!(
        ":100644 100644 {} {} R090\0old.rs\0new.rs\0",
        "1".repeat(40),
        "2".repeat(40)
    );
    select_with(&rig, cx, &raw);
    hover(cx, "details-row-0");
    click(cx, "details-history-0");
    assert_eq!(calls.borrow().logs[0].0.path, b"new.rs");
    assert_ne!(calls.borrow().logs[0].0.path, b"old.rs");
}

#[gpui::test]
fn the_hovered_row_is_forgotten_when_the_list_is_replaced(cx: &mut TestAppContext) {
    let (rig, cx) = ready(cx);
    let _calls = arm(&rig, cx);
    select_with(&rig, cx, &raw_two());
    hover(cx, "details-row-0");
    assert_eq!(rig.panel.read_with(cx, |p, _| p.hovered_row()), Some(0));
    // A new commit is shown (the pointer did not move): its rows are other rows.
    let (summary, generation) = rig.panel.read_with(cx, |p, _| {
        let shown = p.shown().expect("a commit is shown");
        (shown.summary.clone(), shown.generation)
    });
    rig.panel
        .update(cx, |p, cx| p.show(summary, generation + 1, 0, cx));
    assert_eq!(rig.panel.read_with(cx, |p, _| p.hovered_row()), None);
    // And when the panel is cleared.
    rig.details_reply(cx, generation + 1, DetailsReply::Files(listing(&raw_two())));
    hover(cx, "details-row-1");
    assert_eq!(rig.panel.read_with(cx, |p, _| p.hovered_row()), Some(1));
    rig.panel.update(cx, |p, cx| p.clear(cx));
    assert_eq!(rig.panel.read_with(cx, |p, _| p.hovered_row()), None);
}

// ---- One file, two rows: both ask for the same name -------------------------------------------

/// [`wip_repo`], then the renamed `kept.txt` and the added `new.txt` edited on disk too: each is
/// in the staged list and in the unstaged list (`edit.txt`, `kept.txt`, `new.txt` there).
fn edited_after_staging(label: &str) -> Repo {
    let repo = wip_repo(label);
    repo.write("kept.txt", "edited on disk\n");
    repo.write("new.txt", "edited on disk\n");
    repo
}

#[gpui::test]
fn the_unstaged_row_of_a_renamed_file_asks_for_the_name_at_head(cx: &mut TestAppContext) {
    let repo = edited_after_staging("entry-both-icon");
    let (rig, cx, calls) = open_wip(cx, &repo, Some(head_at_2()));
    hover(cx, "uncommitted-unstaged-row-1");
    click(cx, "uncommitted-unstaged-history-1");
    assert!(rig.main.read_with(cx, |m, _| m.has_history()));
    assert_eq!(calls.borrow().logs[0].0.path, b"keep.txt");
    assert_eq!(calls.borrow().logs[0].0.start, oid(2));
}

#[gpui::test]
fn the_button_of_the_unstaged_diff_of_a_renamed_file_asks_for_the_name_at_head(
    cx: &mut TestAppContext,
) {
    let repo = edited_after_staging("entry-both-button");
    let (rig, cx, calls) = open_wip(cx, &repo, Some(head_at_2()));
    choose(&rig, cx, List::Unstaged, b"kept.txt");
    click(cx, "diff-history");
    assert_eq!(calls.borrow().logs[0].0.path, b"keep.txt");
}

#[gpui::test]
fn the_unstaged_row_of_a_new_file_edited_after_staging_has_no_history(cx: &mut TestAppContext) {
    let repo = edited_after_staging("entry-both-new");
    let (rig, cx, _calls) = open_wip(cx, &repo, Some(head_at_2()));
    hover(cx, "uncommitted-unstaged-row-2");
    assert!(
        !drawn(cx, "uncommitted-unstaged-history-2"),
        "new.txt is new to the index: no commit has it"
    );
    choose(&rig, cx, List::Unstaged, b"new.txt");
    assert!(drawn(cx, "diff-header"));
    assert!(!drawn(cx, "diff-history"));
}

// ---- Two spots that were not pinned ------------------------------------------------------------

#[gpui::test]
fn the_hovered_row_of_the_uncommitted_panel_is_forgotten_when_its_rows_are_rebuilt(
    cx: &mut TestAppContext,
) {
    let repo = wip_repo("entry-rebuild");
    let (rig, cx, _calls) = open_wip(cx, &repo, Some(head_at_2()));
    hover(cx, "uncommitted-unstaged-row-0");
    let panel = rig.main.read_with(cx, |m, _| m.uncommitted().unwrap());
    assert_eq!(
        panel.read_with(cx, |p, _| p.hovered_row()),
        Some((List::Unstaged, 0))
    );
    // The layout changes the rows under a pointer that did not move.
    panel.update(cx, |p, cx| p.set_layout(gitmedussa::FileLayout::Tree, cx));
    assert_eq!(panel.read_with(cx, |p, _| p.hovered_row()), None);
}

fn refresh_panel(rig: &Rig, cx: &mut VisualTestContext) {
    let panel = rig.main.read_with(cx, |m, _| m.uncommitted().unwrap());
    panel.update(cx, |p, cx| p.refresh(cx));
    cx.run_until_parked();
}

#[gpui::test]
fn the_button_follows_the_file_when_its_status_changes_under_the_open_diff(
    cx: &mut TestAppContext,
) {
    let repo = wip_repo("entry-status-change");
    let (rig, cx, _calls) = open_wip(cx, &repo, Some(head_at_2()));
    choose(&rig, cx, List::Staged, b"kept.txt");
    assert!(drawn(cx, "diff-history"), "a staged rename has a history");
    // Unstaged again, the file is an untracked one: no history.
    repo.git(&["reset", "-q", "--", "kept.txt", "keep.txt"]);
    refresh_panel(&rig, cx);
    assert!(rig.has_diff(cx), "the diff follows the file");
    assert!(drawn(cx, "diff-header"));
    assert!(!drawn(cx, "diff-history"), "the file is untracked now");
    // Staged again, it is a rename again.
    repo.git(&["add", "kept.txt", "keep.txt"]);
    refresh_panel(&rig, cx);
    assert!(drawn(cx, "diff-history"), "a staged rename again");
}
