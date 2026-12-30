//! The right-click menu on a file of the work tree (the uncommitted-changes panel): the lists
//! are read from a real repository, the history is a hand.

#[path = "file_view_common/mod.rs"]
mod file_view_common;
#[path = "uncommitted_common/mod.rs"]
mod uncommitted_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use file_view_common::*;
use gitmedussa::{
    ContextMenu, FileLayout, RealWorkTree, StartWorkTree, UncommittedList as List,
    UncommittedPanel, UncommittedRow as Row, WorkTreePort,
};
use gitmedussa::{FileWanted, ViewKind};
use gitmedussa_core::ObjectId;
use gpui::TestBackgroundExecutorExt as _;
use gpui::{Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use uncommitted_common::{messy, Repo};

/// Opens the window on `repo`, selects the uncommitted row and arms the history's hand.
fn ready<'a>(
    cx: &'a mut TestAppContext,
    repo: &Repo,
) -> (Rig, Rc<RefCell<Calls>>, &'a mut VisualTestContext) {
    let (rig, calls, cx) = ready_unborn(cx, repo);
    // `HEAD` is the commit `oid(0)` of the graph.
    checked_out(&rig, cx, 0);
    (rig, calls, cx)
}

/// [`ready`] with no branch checked out: the graph does not know `HEAD` (an unborn branch).
fn ready_unborn<'a>(
    cx: &'a mut TestAppContext,
    repo: &Repo,
) -> (Rig, Rc<RefCell<Calls>>, &'a mut VisualTestContext) {
    // The uncommitted row's diff is read on a thread of its own, which wakes the scheduler.
    cx.executor().allow_parking();
    cx.update(|app| {
        gitmedussa::bind_history_keys(app);
        gitmedussa::bind_main_keys(app);
    });
    let root = repo.root.clone();
    let start: StartWorkTree =
        Rc::new(move |_: &Path| Arc::new(RealWorkTree::new(&root)) as Arc<dyn WorkTreePort>);
    let (rig, cx) = open_full(cx, chain(30, 30), Some(start));
    cx.update(|window, _| window.activate_window());
    let calls = arm(&rig, cx);
    click(cx, "wip-row");
    (rig, calls, cx)
}

fn panel(rig: &Rig, cx: &mut VisualTestContext) -> Entity<UncommittedPanel> {
    rig.main.read_with(cx, |m, _| m.uncommitted().unwrap())
}

fn menu(rig: &Rig, cx: &mut VisualTestContext) -> Option<Entity<ContextMenu>> {
    rig.main.read_with(cx, |main, _| main.file_menu())
}

fn enabled(rig: &Rig, cx: &mut VisualTestContext) -> Vec<bool> {
    let menu = menu(rig, cx).expect("a menu is open");
    menu.read_with(cx, |menu, _| {
        menu.state()
            .items()
            .iter()
            .map(|item| item.enabled)
            .collect()
    })
}

/// The row of the tracked entry at `path` in `list`.
fn row_of(rig: &Rig, cx: &mut VisualTestContext, list: List, path: &str) -> &'static str {
    let panel = panel(rig, cx);
    let n = panel.read_with(cx, |panel, _| {
        let snapshot = panel.snapshot().expect("the status was read");
        match list {
            List::Staged => snapshot
                .staged
                .iter()
                .position(|e| e.path() == path.as_bytes()),
            List::Unstaged => snapshot
                .unstaged
                .iter()
                .position(|e| e.path() == path.as_bytes()),
            List::Untracked => snapshot
                .untracked
                .iter()
                .position(|e| &*e.path == path.as_bytes()),
        }
    });
    let n = n.unwrap_or_else(|| panic!("{path} is listed"));
    Box::leak(format!("uncommitted-{}-row-{n}", list.key()).into_boxed_str())
}

fn right_click(cx: &mut VisualTestContext, selector: &'static str) {
    let at: Point<Pixels> = cx
        .debug_bounds(selector)
        .expect("the row is drawn")
        .center();
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    cx.run_until_parked();
}

fn choose(cx: &mut VisualTestContext, n: usize) {
    let selector: &'static str = Box::leak(format!("context-menu-item-{n}").into_boxed_str());
    let at = cx
        .debug_bounds(selector)
        .expect("the item is drawn")
        .center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn clipboard(cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|_, app| {
        app.read_clipboard(gpui::ClipboardKind::Standard)
            .and_then(|item| item.text())
    })
}

#[gpui::test]
fn a_changed_file_offers_its_history_and_blame_from_heads_commit(cx: &mut TestAppContext) {
    let repo = messy("menu-wip-history");
    let (rig, calls, cx) = ready(cx, &repo);
    let row = row_of(&rig, cx, List::Unstaged, "edit.txt");
    right_click(cx, row);
    assert_eq!(enabled(&rig, cx), [true, true, true]);
    choose(cx, 0);
    {
        let calls = calls.borrow();
        assert_eq!(calls.logs[0].0.path, b"edit.txt");
        assert_eq!(calls.logs[0].0.start, oid(0));
    }
    assert!(rig.main.read_with(cx, |m, _| m.has_history()));
}

#[gpui::test]
fn blame_of_a_changed_file_starts_at_head_too(cx: &mut TestAppContext) {
    let repo = messy("menu-wip-blame");
    let (rig, calls, cx) = ready(cx, &repo);
    let row = row_of(&rig, cx, List::Staged, "staged-gone.txt");
    right_click(cx, row);
    assert_eq!(
        enabled(&rig, cx),
        [true, true, true],
        "a deleted file is in HEAD"
    );
    choose(cx, 1);
    let history = rig
        .main
        .read_with(cx, |m, _| m.history_view())
        .expect("open");
    assert!(history.read_with(cx, |h, _| h.blame_wanted()));
    assert_eq!(calls.borrow().logs[0].0.path, b"staged-gone.txt");
}

#[gpui::test]
fn an_untracked_file_has_no_history_or_blame_but_can_be_copied(cx: &mut TestAppContext) {
    let repo = messy("menu-wip-untracked");
    let (rig, _calls, cx) = ready(cx, &repo);
    let row = row_of(&rig, cx, List::Untracked, "loose.txt");
    right_click(cx, row);
    assert_eq!(enabled(&rig, cx), [false, false, true]);
    choose(cx, 0);
    assert!(menu(&rig, cx).is_some(), "a disabled item cannot be chosen");
    choose(cx, 2);
    assert_eq!(clipboard(cx).as_deref(), Some("loose.txt"));
    assert!(menu(&rig, cx).is_none());
}

#[gpui::test]
fn a_file_new_to_the_index_has_no_history_either(cx: &mut TestAppContext) {
    let repo = messy("menu-wip-added");
    let (rig, _calls, cx) = ready(cx, &repo);
    let row = row_of(&rig, cx, List::Staged, "new.txt");
    right_click(cx, row);
    assert_eq!(enabled(&rig, cx), [false, false, true]);
}

#[gpui::test]
fn an_untracked_folder_has_no_menu(cx: &mut TestAppContext) {
    let repo = messy("menu-wip-folder");
    let (rig, _calls, cx) = ready(cx, &repo);
    let row = row_of(&rig, cx, List::Untracked, "folder");
    right_click(cx, row);
    assert!(menu(&rig, cx).is_none());
}

#[gpui::test]
fn a_right_click_selects_nothing_and_marks_the_row_as_the_target(cx: &mut TestAppContext) {
    let repo = messy("menu-wip-mark");
    let (rig, _calls, cx) = ready(cx, &repo);
    let row = row_of(&rig, cx, List::Unstaged, "edit.txt");
    assert!(!drawn(cx, "uncommitted-row-target"));
    right_click(cx, row);
    assert!(menu(&rig, cx).is_some());
    assert!(!rig.has_diff(cx), "no diff was opened");
    let panel = panel(&rig, cx);
    assert_eq!(
        panel.read_with(cx, |p, _| p.selected().map(|(l, _)| l)),
        None
    );
    assert_eq!(
        panel.read_with(cx, |p, _| p.menu_mark().map(|(l, path)| (l, path.to_vec()))),
        Some((List::Unstaged, b"edit.txt".to_vec()))
    );
    let target = cx.debug_bounds("uncommitted-row-target").expect("drawn");
    assert_eq!(target, cx.debug_bounds(row).unwrap());
    assert_target_look(cx, "uncommitted-row-target");
    cx.simulate_keystrokes("escape");
    assert!(panel.read_with(cx, |p, _| p.menu_mark().is_none()));
    assert!(!drawn(cx, "uncommitted-row-target"));
}

#[gpui::test]
fn the_rows_own_left_click_still_opens_its_diff(cx: &mut TestAppContext) {
    let repo = messy("menu-wip-left");
    let (rig, _calls, cx) = ready(cx, &repo);
    let row = row_of(&rig, cx, List::Unstaged, "edit.txt");
    click(cx, row);
    assert!(rig.has_diff(cx));
    assert!(menu(&rig, cx).is_none());
}

#[gpui::test]
fn escape_gives_the_keyboard_back_to_what_had_it(cx: &mut TestAppContext) {
    let repo = messy("menu-wip-keys");
    let (rig, _calls, cx) = ready(cx, &repo);
    let before = cx.update(|window, app| window.focused(app));
    let row = row_of(&rig, cx, List::Unstaged, "edit.txt");
    right_click(cx, row);
    assert!(menu(&rig, cx).is_some());
    cx.simulate_keystrokes("escape");
    assert!(menu(&rig, cx).is_none());
    let after = cx.update(|window, app| window.focused(app));
    assert_eq!(after, before);
}

/// The place of the row of `list` that `matching` picks, as the selector of that row.
fn row_where(
    rig: &Rig,
    cx: &mut VisualTestContext,
    list: List,
    matching: impl Fn(&Row) -> bool,
) -> &'static str {
    let panel = panel(rig, cx);
    let n = panel
        .read_with(cx, |panel, _| panel.rows(list).iter().position(matching))
        .expect("the row is listed");
    Box::leak(format!("uncommitted-{}-row-{n}", list.key()).into_boxed_str())
}

#[gpui::test]
fn a_file_inside_an_opened_untracked_folder_can_only_be_copied(cx: &mut TestAppContext) {
    let repo = messy("menu-wip-child");
    let (rig, _calls, cx) = ready(cx, &repo);
    panel(&rig, cx).update(cx, |panel, cx| panel.toggle_folder(b"folder", cx));
    cx.run_until_parked();
    let row = row_where(&rig, cx, List::Untracked, |row| {
        matches!(row, Row::Child { .. })
    });
    right_click(cx, row);
    assert_eq!(enabled(&rig, cx), [false, false, true]);
    choose(cx, 0);
    assert!(menu(&rig, cx).is_some(), "history cannot be chosen");
    choose(cx, 2);
    let copied = clipboard(cx).expect("a path was copied");
    assert!(
        copied.starts_with("folder/") && copied.ends_with(".txt"),
        "the path from the top of the work tree: {copied}"
    );
    assert!(menu(&rig, cx).is_none());
}

#[gpui::test]
fn in_the_tree_layout_a_file_keeps_its_whole_path(cx: &mut TestAppContext) {
    let repo = uncommitted_common::base("menu-wip-tree");
    repo.write("src/deep/m.rs", "one\n");
    repo.commit_all("nested");
    repo.write("src/deep/m.rs", "two\n");
    let (rig, calls, cx) = ready(cx, &repo);
    panel(&rig, cx).update(cx, |panel, cx| panel.set_layout(FileLayout::Tree, cx));
    cx.run_until_parked();
    let (flat, folder) = {
        let snapshot_len = panel(&rig, cx).read_with(cx, |p, _| p.rows(List::Unstaged).len());
        assert!(snapshot_len >= 2, "a directory row and the file");
        (
            row_where(&rig, cx, List::Unstaged, |row| matches!(row, Row::Entry(_))),
            row_where(&rig, cx, List::Unstaged, |row| {
                matches!(row, Row::Folder { .. })
            }),
        )
    };
    right_click(cx, folder);
    assert!(menu(&rig, cx).is_none(), "a directory row has no menu");
    right_click(cx, flat);
    assert_eq!(enabled(&rig, cx), [true, true, true]);
    choose(cx, 2);
    assert_eq!(clipboard(cx).as_deref(), Some("src/deep/m.rs"));
    right_click(cx, flat);
    choose(cx, 0);
    assert_eq!(calls.borrow().logs[0].0.path, b"src/deep/m.rs");
}

#[gpui::test]
fn a_name_git_would_quote_is_copied_as_the_file_is_called(cx: &mut TestAppContext) {
    // Git shows this name as "caf\303\251/it's \346\227\245.txt" unless told not to; the clipboard
    // gets the real name. (A double quote cannot be in a name on Windows: the unit tests have it.)
    let name = "caf\u{e9}/it's \u{65e5}.txt";
    let repo = uncommitted_common::base("menu-wip-quoted");
    repo.write(name, "one\n");
    repo.commit_all("odd name");
    repo.write(name, "two\n");
    let (rig, calls, cx) = ready(cx, &repo);
    let row = row_of(&rig, cx, List::Unstaged, name);
    right_click(cx, row);
    choose(cx, 2);
    assert_eq!(clipboard(cx).as_deref(), Some(name));
    right_click(cx, row);
    choose(cx, 0);
    assert_eq!(calls.borrow().logs[0].0.path, name.as_bytes());
}

// ---- The one rule of the history of a work tree file --------------------------------------

/// Right-clicks the row of `path` in `list`, and says which of the three items are enabled.
fn items_of(rig: &Rig, cx: &mut VisualTestContext, list: List, path: &str) -> Vec<bool> {
    let row = row_of(rig, cx, list, path);
    right_click(cx, row);
    enabled(rig, cx)
}

/// Chooses "File history" on the open menu and says what the screen asked of Git.
fn asked(calls: &Rc<RefCell<Calls>>, cx: &mut VisualTestContext) -> (Vec<u8>, ObjectId) {
    choose(cx, 0);
    let calls = calls.borrow();
    let request = &calls.logs.last().expect("the history was asked for").0;
    (request.path.clone(), request.start)
}

#[gpui::test]
fn a_file_added_and_then_edited_has_no_history_in_either_row(cx: &mut TestAppContext) {
    // "AM": the staged row is Added, the unstaged row is Modified; HEAD has neither.
    let repo = uncommitted_common::base("menu-wip-am");
    repo.write("added.txt", "one\n");
    repo.git(&["add", "added.txt"]);
    repo.write("added.txt", "two, edited\n");
    let (rig, _calls, cx) = ready(cx, &repo);
    assert_eq!(
        items_of(&rig, cx, List::Staged, "added.txt"),
        [false, false, true]
    );
    assert_eq!(
        items_of(&rig, cx, List::Unstaged, "added.txt"),
        [false, false, true]
    );
}

#[gpui::test]
fn a_staged_rename_asks_under_the_old_name_and_copies_the_new_one(cx: &mut TestAppContext) {
    let repo = uncommitted_common::base("menu-wip-rename");
    repo.git(&["mv", "keep.txt", "renamed.txt"]);
    let (rig, calls, cx) = ready(cx, &repo);
    assert_eq!(
        items_of(&rig, cx, List::Staged, "renamed.txt"),
        [true, true, true]
    );
    assert_eq!(asked(&calls, cx), (b"keep.txt".to_vec(), oid(0)));
    let row = row_of(&rig, cx, List::Staged, "renamed.txt");
    right_click(cx, row);
    choose(cx, 1);
    let history = rig
        .main
        .read_with(cx, |m, _| m.history_view())
        .expect("open");
    assert!(history.read_with(cx, |h, _| h.blame_wanted()));
    assert_eq!(calls.borrow().logs.last().unwrap().0.path, b"keep.txt");
    let row = row_of(&rig, cx, List::Staged, "renamed.txt");
    right_click(cx, row);
    choose(cx, 2);
    assert_eq!(clipboard(cx).as_deref(), Some("renamed.txt"));
}

#[gpui::test]
fn a_renamed_file_edited_afterwards_asks_under_the_old_name_in_both_rows(cx: &mut TestAppContext) {
    // "RM": the unstaged row has no old path of its own; it takes it from its staged twin.
    let repo = uncommitted_common::base("menu-wip-rm");
    repo.git(&["mv", "keep.txt", "moved.txt"]);
    repo.write("moved.txt", "edited after the move\n");
    let (rig, calls, cx) = ready(cx, &repo);
    for list in [List::Staged, List::Unstaged] {
        assert_eq!(
            items_of(&rig, cx, list, "moved.txt"),
            [true, true, true],
            "{list:?}"
        );
        assert_eq!(
            asked(&calls, cx),
            (b"keep.txt".to_vec(), oid(0)),
            "{list:?}"
        );
    }
    let row = row_of(&rig, cx, List::Unstaged, "moved.txt");
    right_click(cx, row);
    choose(cx, 2);
    assert_eq!(clipboard(cx).as_deref(), Some("moved.txt"));
}

#[gpui::test]
fn a_conflict_in_a_file_head_has_asks_for_it_and_one_head_lacks_does_not(cx: &mut TestAppContext) {
    let both = uncommitted_common::conflicted("menu-wip-uu");
    {
        let (rig, calls, cx) = ready(cx, &both);
        assert_eq!(
            items_of(&rig, cx, List::Unstaged, "both.txt"),
            [true, true, true]
        );
        assert_eq!(asked(&calls, cx), (b"both.txt".to_vec(), oid(0)));
    }
}

#[gpui::test]
fn a_conflict_deleted_by_us_has_no_history_here(cx: &mut TestAppContext) {
    let repo = uncommitted_common::Repo::new("menu-wip-du");
    repo.write("gone.txt", "base\n");
    repo.write("keep.txt", "keep\n");
    repo.commit_all("base");
    repo.git(&["checkout", "-q", "-b", "other"]);
    repo.write("gone.txt", "theirs\n");
    repo.commit_all("theirs");
    repo.git(&["checkout", "-q", "main"]);
    repo.git(&["rm", "-q", "gone.txt"]);
    repo.commit_all("ours deletes it");
    assert!(
        !uncommitted_common::git_lenient(&repo.root, &["merge", "other"]),
        "a conflict"
    );
    let (rig, _calls, cx) = ready(cx, &repo);
    assert_eq!(
        items_of(&rig, cx, List::Unstaged, "gone.txt"),
        [false, false, true]
    );
}

#[gpui::test]
fn before_the_first_commit_nothing_has_a_history(cx: &mut TestAppContext) {
    let repo = messy("menu-wip-unborn");
    let (rig, _calls, cx) = ready_unborn(cx, &repo);
    assert_eq!(
        items_of(&rig, cx, List::Unstaged, "edit.txt"),
        [false, false, true]
    );
}

#[gpui::test]
fn file_blame_of_a_work_tree_file_shows_the_file_side_with_blame_of_the_file_on_disk(
    cx: &mut TestAppContext,
) {
    let repo = messy("menu-wip-blame-side");
    let (rig, calls, cx) = ready(cx, &repo);
    let files = arm_files(&rig, cx);
    let row = row_of(&rig, cx, List::Unstaged, "edit.txt");
    right_click(cx, row);
    choose(cx, 1);
    send_log(&calls, cx, HistoryMessage::Rows(rows(0, 1)));
    let history = rig
        .main
        .read_with(cx, |m, _| m.history_view())
        .expect("open");
    assert_eq!(history.read_with(cx, |h, _| h.view_kind()), ViewKind::File);
    let view = rig
        .main
        .read_with(cx, |main, _| main.history_file_view())
        .expect("the File view is registered");
    assert!(view.read_with(cx, |v, _| v.blame_on()));
    {
        let calls = files.borrow();
        assert_eq!(calls.loads.len(), 1);
        assert_eq!(
            calls.loads[0].0.wanted,
            FileWanted::WorkTree,
            "the file on disk"
        );
        assert!(calls.blames.is_empty());
    }
    answer(&files, cx, numbered_text(4));
    settle(cx, gitmedussa::SELECTION_SETTLE);
    let calls = files.borrow();
    assert_eq!(calls.blames.len(), 1);
    assert_eq!(
        calls.blames[0].0.source,
        gitmedussa_core::blame::BlameSource::WorkTree
    );
}

// ---- "File blame" of a changed file opens on the "Uncommitted changes" row ----------------

/// Chooses "File blame" on the row of `path` in `list`, sends HEAD's row of the history, lets the
/// File view settle, and gives the screen and what the File view asked of Git.
fn blame_from(
    rig: &Rig,
    calls: &Rc<RefCell<Calls>>,
    cx: &mut VisualTestContext,
    list: List,
    path: &str,
) -> (Entity<gitmedussa::HistoryView>, Rc<RefCell<FileCalls>>) {
    let files = arm_files(rig, cx);
    let row = row_of(rig, cx, list, path);
    right_click(cx, row);
    choose(cx, 1);
    send_log(calls, cx, HistoryMessage::Rows(rows(0, 1)));
    settle(cx, gitmedussa::SELECTION_SETTLE);
    let history = rig
        .main
        .read_with(cx, |m, _| m.history_view())
        .expect("open");
    (history, files)
}

/// The screen shows the uncommitted row selected, on the File side with blame on, and the File
/// view never asked for a commit's text or a commit's blame.
fn assert_on_the_uncommitted_row(
    rig: &Rig,
    history: &Entity<gitmedussa::HistoryView>,
    files: &Rc<RefCell<FileCalls>>,
    cx: &mut VisualTestContext,
) {
    assert!(history.read_with(cx, |h, _| h.model().extra().is_some()));
    assert_eq!(
        history.read_with(cx, |h, _| h.selected_commit()),
        None,
        "the Uncommitted changes row is selected, not a commit"
    );
    assert_eq!(history.read_with(cx, |h, _| h.view_kind()), ViewKind::File);
    let view = rig
        .main
        .read_with(cx, |main, _| main.history_file_view())
        .expect("the File view is registered");
    assert!(view.read_with(cx, |v, _| v.blame_on()), "Show blame is on");
    let calls = files.borrow();
    assert!(!calls.loads.is_empty(), "the file on disk was asked for");
    for (job, _) in &calls.loads {
        assert_eq!(job.wanted, FileWanted::WorkTree, "no commit's text is read");
    }
}

#[gpui::test]
fn file_blame_of_a_modified_file_selects_the_uncommitted_row(cx: &mut TestAppContext) {
    let repo = messy("menu-wip-blame-modified");
    let (rig, calls, cx) = ready(cx, &repo);
    let (history, files) = blame_from(&rig, &calls, cx, List::Unstaged, "edit.txt");
    assert_on_the_uncommitted_row(&rig, &history, &files, cx);
    // HEAD's own row is in the list, and it was the start of the log.
    assert_eq!(calls.borrow().logs[0].0.start, oid(0));
    assert_eq!(history.read_with(cx, |h, _| h.model().row_count()), 1);
}

#[gpui::test]
fn file_blame_of_a_staged_only_change_selects_the_uncommitted_row(cx: &mut TestAppContext) {
    let repo = uncommitted_common::base("menu-wip-blame-staged");
    repo.write("keep.txt", "staged edit\n");
    repo.git(&["add", "keep.txt"]);
    let (rig, calls, cx) = ready(cx, &repo);
    let (history, files) = blame_from(&rig, &calls, cx, List::Staged, "keep.txt");
    assert_on_the_uncommitted_row(&rig, &history, &files, cx);
}

#[gpui::test]
fn file_blame_of_a_staged_deletion_selects_the_uncommitted_row(cx: &mut TestAppContext) {
    let repo = messy("menu-wip-blame-staged-gone");
    let (rig, calls, cx) = ready(cx, &repo);
    let (history, files) = blame_from(&rig, &calls, cx, List::Staged, "staged-gone.txt");
    assert!(history.read_with(cx, |h, _| h.model().extra().is_some()));
    assert_eq!(history.read_with(cx, |h, _| h.selected_commit()), None);
    for (job, _) in &files.borrow().loads {
        assert_eq!(job.wanted, FileWanted::WorkTree);
    }
}

fn blame_of_staged_and_edited(cx: &mut TestAppContext, list: List, label: &str) {
    let repo = uncommitted_common::base(label);
    repo.write("keep.txt", "staged edit\n");
    repo.git(&["add", "keep.txt"]);
    repo.write("keep.txt", "staged edit\nand more\n");
    let (rig, calls, cx) = ready(cx, &repo);
    let (history, files) = blame_from(&rig, &calls, cx, list, "keep.txt");
    assert_on_the_uncommitted_row(&rig, &history, &files, cx);
    assert_eq!(calls.borrow().logs.last().unwrap().0.path, b"keep.txt");
}

#[gpui::test]
fn file_blame_of_a_file_staged_and_edited_again_from_its_staged_row(cx: &mut TestAppContext) {
    blame_of_staged_and_edited(cx, List::Staged, "menu-wip-blame-both-staged");
}

#[gpui::test]
fn file_blame_of_a_file_staged_and_edited_again_from_its_unstaged_row(cx: &mut TestAppContext) {
    blame_of_staged_and_edited(cx, List::Unstaged, "menu-wip-blame-both-unstaged");
}

fn blame_of_renamed_and_edited(cx: &mut TestAppContext, list: List, label: &str) {
    let repo = uncommitted_common::base(label);
    repo.git(&["mv", "keep.txt", "moved.txt"]);
    repo.write("moved.txt", "edited after the move\n");
    let (rig, calls, cx) = ready(cx, &repo);
    let (history, files) = blame_from(&rig, &calls, cx, list, "moved.txt");
    assert_on_the_uncommitted_row(&rig, &history, &files, cx);
    assert_eq!(
        calls.borrow().logs.last().unwrap().0.path,
        b"keep.txt",
        "the history is asked under the old name"
    );
}

#[gpui::test]
fn file_blame_of_a_renamed_and_edited_file_from_its_staged_row(cx: &mut TestAppContext) {
    blame_of_renamed_and_edited(cx, List::Staged, "menu-wip-blame-rm-staged");
}

#[gpui::test]
fn file_blame_of_a_renamed_and_edited_file_from_its_unstaged_row(cx: &mut TestAppContext) {
    blame_of_renamed_and_edited(cx, List::Unstaged, "menu-wip-blame-rm-unstaged");
}

#[gpui::test]
fn file_history_of_a_changed_file_still_selects_the_start_commit(cx: &mut TestAppContext) {
    // Not changed by "File blame": "File history" keeps HEAD's commit selected, with the
    // Uncommitted changes row above it.
    let repo = messy("menu-wip-history-row");
    let (rig, calls, cx) = ready(cx, &repo);
    let row = row_of(&rig, cx, List::Unstaged, "edit.txt");
    right_click(cx, row);
    choose(cx, 0);
    send_log(&calls, cx, HistoryMessage::Rows(rows(0, 1)));
    let history = rig
        .main
        .read_with(cx, |m, _| m.history_view())
        .expect("open");
    assert!(history.read_with(cx, |h, _| h.model().extra().is_some()));
    assert_eq!(
        history.read_with(cx, |h, _| h.selected_commit().map(|c| c.id)),
        Some(oid(0))
    );
    assert_eq!(history.read_with(cx, |h, _| h.view_kind()), ViewKind::Diff);
}

#[gpui::test]
fn a_file_with_no_history_keeps_file_blame_off_and_opens_nothing(cx: &mut TestAppContext) {
    let repo = messy("menu-wip-blame-off");
    let (rig, _calls, cx) = ready(cx, &repo);
    let row = row_of(&rig, cx, List::Untracked, "loose.txt");
    right_click(cx, row);
    assert_eq!(enabled(&rig, cx), [false, false, true]);
    choose(cx, 1);
    assert!(menu(&rig, cx).is_some(), "a disabled item cannot be chosen");
    assert!(!rig.main.read_with(cx, |m, _| m.has_history()));
}
