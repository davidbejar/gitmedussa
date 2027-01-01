//! The blame controls in the header of the screen: "Show blame", the two switches, the progress
//! sign and the Stop button.

mod file_view_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use file_view_common::*;
use gitmedussa::HistoryChunk;
use gitmedussa::{BlameStatus, SELECTION_SETTLE, ViewKind};
use gitmedussa_core::FileLogStatus;
use gitmedussa_core::blame::BlameFile;
use gitmedussa_core::blame::BlameOptions;
use gpui::{Focusable as _, TestAppContext};

/// Clicks the label end of the control: the right edge of its one hit area, away from the box.
fn click_label(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is drawn"));
    let at = gpui::point(bounds.right() - gpui::px(3.), bounds.center().y);
    cx.simulate_click(at, gpui::Modifiers::none());
    cx.run_until_parked();
}

fn kind_of(fv: &Fv, cx: &mut VisualTestContext) -> ViewKind {
    fv.history.read_with(cx, |h, _| h.view_kind())
}

fn blame_state(fv: &Fv, cx: &mut VisualTestContext) -> (bool, bool, bool) {
    fv.view
        .read_with(cx, |v, _| (v.blame_on(), v.moved(), v.copied()))
}

fn view_is_focused(fv: &Fv, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, app| fv.view.focus_handle(app).is_focused(window))
}

#[gpui::test]
fn show_blame_in_diff_view_reads_nothing_until_the_click(cx: &mut TestAppContext) {
    let (fv, cx) = open_fv(cx, ViewKind::Diff);
    assert!(drawn(cx, "file-blame-switch"));
    assert!(fv.files.borrow().loads.is_empty());
    assert!(fv.files.borrow().blames.is_empty());
    assert_eq!(blame_state(&fv, cx), (false, false, false));
}

#[gpui::test]
fn a_click_on_the_box_in_diff_view_shows_the_file_side_with_blame_on(cx: &mut TestAppContext) {
    let (fv, cx) = open_fv(cx, ViewKind::Diff);
    click(cx, "file-blame-switch");
    assert_eq!(kind_of(&fv, cx), ViewKind::File);
    assert_eq!(blame_state(&fv, cx), (true, false, false));
    assert_eq!(fv.files.borrow().loads.len(), 1, "the text is read");
    assert!(
        fv.files.borrow().blames.is_empty(),
        "blame waits for the text"
    );
    answer(&fv.files, cx, numbered_text(10));
    settle(cx, SELECTION_SETTLE);
    assert_eq!(fv.files.borrow().blames.len(), 1);
}

#[gpui::test]
fn a_click_on_the_label_in_diff_view_does_the_same(cx: &mut TestAppContext) {
    let (fv, cx) = open_fv(cx, ViewKind::Diff);
    click_label(cx, "file-blame-switch");
    assert_eq!(kind_of(&fv, cx), ViewKind::File);
    assert_eq!(blame_state(&fv, cx), (true, false, false));
    answer(&fv.files, cx, numbered_text(10));
    settle(cx, SELECTION_SETTLE);
    assert_eq!(fv.files.borrow().blames.len(), 1);
}

#[gpui::test]
fn the_label_on_the_file_side_toggles_blame_on_and_off(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    answer(&fv.files, cx, numbered_text(10));
    click_label(cx, "file-blame-switch");
    assert!(fv.view.read_with(cx, |v, _| v.blame_on()));
    assert_eq!(fv.files.borrow().blames.len(), 1);
    click_label(cx, "file-blame-switch");
    assert!(!fv.view.read_with(cx, |v, _| v.blame_on()));
    assert_eq!(kind_of(&fv, cx), ViewKind::File);
}

#[gpui::test]
fn blame_turned_on_before_a_trip_to_diff_view_is_started_again_by_a_click(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    answer(&fv.files, cx, numbered_text(10));
    click(cx, "file-blame-switch");
    fv.history
        .update(cx, |h, cx| h.set_view_kind(ViewKind::Diff, cx));
    cx.run_until_parked();
    assert_eq!(kind_of(&fv, cx), ViewKind::Diff);
    click(cx, "file-blame-switch");
    assert_eq!(
        kind_of(&fv, cx),
        ViewKind::File,
        "a click means: show blame"
    );
    assert!(fv.view.read_with(cx, |v, _| v.blame_on()));
}

#[gpui::test]
fn the_click_gives_the_keyboard_to_the_file_view_as_every_switch_to_that_side(
    cx: &mut TestAppContext,
) {
    let (fv, cx) = open_fv(cx, ViewKind::Diff);
    click(cx, "file-blame-switch");
    answer(&fv.files, cx, numbered_text(10));
    assert!(view_is_focused(&fv, cx));
}

#[gpui::test]
fn a_click_on_a_deleted_row_shows_the_notice_and_starts_no_blame(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    cx.update(|_, app| gitmedussa::bind_history_keys(app));
    let history_calls = arm(&rig, cx);
    let files = arm_files(&rig, cx);
    let history = open_history(&rig, cx, "a.rs", 29, ViewKind::Diff);
    let mut chunk = HistoryChunk::default();
    chunk.push(&new_row(30, FileLogStatus::Modified));
    chunk.push(&new_row(29, FileLogStatus::Deleted));
    send_log(&history_calls, cx, gitmedussa::HistoryMessage::Rows(chunk));
    cx.update(|window, app| history.update(app, |h, cx| h.select_commit(oid(29), window, cx)));
    cx.run_until_parked();
    click(cx, "file-blame-switch");
    assert_eq!(history.read_with(cx, |h, _| h.view_kind()), ViewKind::File);
    assert!(drawn(cx, "file-state-deleted"));
    assert!(files.borrow().loads.is_empty(), "nothing to read");
    assert!(files.borrow().blames.is_empty());
}

#[gpui::test]
fn a_click_on_a_binary_file_shows_the_notice_and_starts_no_blame(cx: &mut TestAppContext) {
    let (fv, cx) = open_fv(cx, ViewKind::Diff);
    click(cx, "file-blame-switch");
    answer_other(&fv.files, cx, BlameFile::Binary { size: 10 });
    settle(cx, SELECTION_SETTLE * 3);
    assert!(drawn(cx, "file-state-binary"));
    assert!(fv.files.borrow().blames.is_empty());
}

#[gpui::test]
fn a_click_on_the_uncommitted_changes_row_reads_the_file_on_disk(cx: &mut TestAppContext) {
    let (fv, cx) = open_fv(cx, ViewKind::Diff);
    fv.history.update(cx, |h, cx| {
        h.set_extra_row(Some("Uncommitted changes".into()), None, cx)
    });
    cx.update(|window, app| fv.history.update(app, |h, cx| h.select_extra(window, cx)));
    cx.run_until_parked();
    assert!(fv.files.borrow().loads.is_empty());
    click(cx, "file-blame-switch");
    assert_eq!(kind_of(&fv, cx), ViewKind::File);
    assert_eq!(fv.files.borrow().loads.len(), 1);
    answer(&fv.files, cx, numbered_text(5));
    settle(cx, SELECTION_SETTLE);
    assert_eq!(fv.files.borrow().blames.len(), 1);
}

#[gpui::test]
fn nothing_is_saved_a_new_screen_opens_in_diff_view_with_blame_off(cx: &mut TestAppContext) {
    let (fv, cx) = open_fv(cx, ViewKind::Diff);
    click(cx, "file-blame-switch");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    let history = open_history(&fv.rig, cx, "a.rs", 30, ViewKind::Diff);
    assert_eq!(history.read_with(cx, |h, _| h.view_kind()), ViewKind::Diff);
    let view = fv
        .rig
        .main
        .read_with(cx, |main, _| main.history_file_view())
        .expect("the File view is registered");
    assert!(!view.read_with(cx, |v, _| v.blame_on()));
}

#[gpui::test]
fn show_blame_turns_blame_on_and_off(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    answer(&fv.files, cx, numbered_text(10));
    click(cx, "file-blame-switch");
    assert!(fv.view.read_with(cx, |v, _| v.blame_on()));
    assert_eq!(fv.files.borrow().blames.len(), 1);
    click(cx, "file-blame-switch");
    assert!(!fv.view.read_with(cx, |v, _| v.blame_on()));
}

#[gpui::test]
fn the_two_switches_are_there_only_while_blame_is_on(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    answer(&fv.files, cx, numbered_text(10));
    assert!(!drawn(cx, "file-detect-moved"));
    assert!(!drawn(cx, "file-detect-copied"));
    click(cx, "file-blame-switch");
    assert!(drawn(cx, "file-detect-moved"));
    assert!(drawn(cx, "file-detect-copied"));
    click(cx, "file-detect-moved");
    assert!(fv.view.read_with(cx, |v, _| v.moved()));
    assert_eq!(
        fv.files.borrow().blames.last().unwrap().0.options,
        BlameOptions {
            moved: true,
            copied: false
        }
    );
    click(cx, "file-detect-copied");
    assert!(fv.view.read_with(cx, |v, _| v.copied()));
}

#[gpui::test]
fn with_copied_on_the_moved_switch_is_checked_and_does_nothing(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    answer(&fv.files, cx, numbered_text(10));
    click(cx, "file-blame-switch");
    click(cx, "file-detect-copied");
    let runs = fv.files.borrow().blames.len();
    click(cx, "file-detect-moved");
    assert_eq!(fv.files.borrow().blames.len(), runs);
    assert!(
        !fv.view.read_with(cx, |v, _| v.moved()),
        "as the user left it"
    );
}

#[gpui::test]
fn a_running_run_shows_its_progress_and_a_stop_button_that_stops_it(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    answer(&fv.files, cx, numbered_text(100));
    assert!(!drawn(cx, "file-blame-progress"));
    click(cx, "file-blame-switch");
    assert!(drawn(cx, "file-blame-progress"));
    assert!(drawn(cx, "file-blame-stop"));
    let mut feed = Feed::default();
    send_blame(&fv.files, cx, feed.commit(5, "Ada", "a.rs", &[(0, 40)]));
    assert_eq!(
        fv.view.read_with(cx, |v, _| v.blame_status()),
        BlameStatus::Running {
            done: 40,
            total: 100
        }
    );
    click(cx, "file-blame-stop");
    assert_eq!(
        fv.view.read_with(cx, |v, _| v.blame_status()),
        BlameStatus::Stopped
    );
    assert!(!drawn(cx, "file-blame-stop"));
    assert!(drawn(cx, "file-blame-stopped"));
}

#[gpui::test]
fn a_run_that_failed_is_said_and_a_finished_one_shows_no_sign(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    answer(&fv.files, cx, numbered_text(10));
    click(cx, "file-blame-switch");
    let mut feed = Feed::default();
    send_blame(&fv.files, cx, feed.commit(5, "Ada", "a.rs", &[(0, 4)]));
    end_blame(&fv.files, cx, Err(failure()));
    assert!(drawn(cx, "file-blame-failed"));
    assert!(!drawn(cx, "file-blame-progress"));
    click(cx, "file-blame-switch");
    click(cx, "file-blame-switch");
    let mut feed = Feed::default();
    send_blame(&fv.files, cx, feed.commit(5, "Ada", "a.rs", &[(0, 10)]));
    end_blame(&fv.files, cx, Ok(()));
    assert!(!drawn(cx, "file-blame-failed"));
    assert!(!drawn(cx, "file-blame-progress"));
    assert!(!drawn(cx, "file-blame-stop"));
}

#[gpui::test]
fn waiting_for_the_settle_time_shows_the_progress_sign_too(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    fv.view.update(cx, |v, cx| v.set_blame(true, cx));
    answer(&fv.files, cx, numbered_text(10));
    assert_eq!(
        fv.view.read_with(cx, |v, _| v.blame_status()),
        BlameStatus::Waiting
    );
    assert!(drawn(cx, "file-blame-progress"));
    settle(cx, SELECTION_SETTLE);
    assert!(drawn(cx, "file-blame-stop"));
}

// ---- The tick of the box ----------------------------------------------------------------------

#[gpui::test]
fn the_box_is_checked_on_the_file_side_only_while_blame_is_on(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    answer(&fv.files, cx, numbered_text(10));
    assert!(!drawn(cx, "file-blame-switch-checked"));
    click(cx, "file-blame-switch");
    assert!(drawn(cx, "file-blame-switch-checked"));
    click(cx, "file-blame-switch");
    assert!(!drawn(cx, "file-blame-switch-checked"));
}

#[gpui::test]
fn the_box_is_unchecked_on_the_diff_side_although_blame_is_on(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    answer(&fv.files, cx, numbered_text(10));
    click(cx, "file-blame-switch");
    assert!(drawn(cx, "file-blame-switch-checked"));
    fv.history
        .update(cx, |h, cx| h.set_view_kind(ViewKind::Diff, cx));
    cx.run_until_parked();
    assert!(fv.view.read_with(cx, |v, _| v.blame_on()));
    assert!(
        !drawn(cx, "file-blame-switch-checked"),
        "nothing is shown with blame on the Diff side"
    );
}

// ---- Races: at most one reader and one run, nothing left running -------------------------------

fn alive(fv: &Fv) -> (bool, bool) {
    let calls = fv.files.borrow();
    (calls.text_alive, calls.blame_alive)
}

#[gpui::test]
fn two_quick_clicks_in_diff_view_leave_no_reader_and_no_run(cx: &mut TestAppContext) {
    let (fv, cx) = open_fv(cx, ViewKind::Diff);
    click(cx, "file-blame-switch");
    click(cx, "file-blame-switch");
    assert_eq!(kind_of(&fv, cx), ViewKind::File);
    assert!(
        !fv.view.read_with(cx, |v, _| v.blame_on()),
        "the second click turned it off"
    );
    assert!(fv.files.borrow().loads.len() <= 1, "one text read");
    answer(&fv.files, cx, numbered_text(10));
    settle(cx, SELECTION_SETTLE * 3);
    assert!(
        fv.files.borrow().blames.is_empty(),
        "no blame run with blame off"
    );
    assert_eq!(
        alive(&fv),
        (true, false),
        "the reader of the File side only"
    );
}

#[gpui::test]
fn two_clicks_with_the_text_in_between_start_one_run_and_then_stop_it(cx: &mut TestAppContext) {
    let (fv, cx) = open_fv(cx, ViewKind::Diff);
    click(cx, "file-blame-switch");
    answer(&fv.files, cx, numbered_text(10));
    settle(cx, SELECTION_SETTLE);
    assert_eq!(fv.files.borrow().blames.len(), 1);
    assert_eq!(alive(&fv), (true, true));
    click(cx, "file-blame-switch");
    assert_eq!(alive(&fv), (true, false), "the run is stopped");
    assert_eq!(fv.files.borrow().loads.len(), 1);
}

#[gpui::test]
fn another_row_before_the_text_arrives_leaves_one_reader_and_at_most_one_run(
    cx: &mut TestAppContext,
) {
    let (fv, cx) = open_fv(cx, ViewKind::Diff);
    click(cx, "file-blame-switch");
    assert_eq!(fv.files.borrow().loads.len(), 1);
    select(&fv, cx, 29);
    assert_eq!(fv.files.borrow().loads.len(), 2, "the new row asks again");
    // The old answer comes late and is not used.
    answer_job(&fv.files, cx, 0, numbered_text(10));
    settle(cx, SELECTION_SETTLE * 3);
    assert!(
        fv.files.borrow().blames.is_empty(),
        "a stale text starts no run"
    );
    answer_job(&fv.files, cx, 1, numbered_text(12));
    settle(cx, SELECTION_SETTLE * 3);
    assert_eq!(
        fv.files.borrow().blames.len(),
        1,
        "one run for the row now selected"
    );
    assert_eq!(alive(&fv), (true, true));
}

#[gpui::test]
fn escape_after_the_click_leaves_nothing_running(cx: &mut TestAppContext) {
    let (fv, cx) = open_fv(cx, ViewKind::Diff);
    click(cx, "file-blame-switch");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(alive(&fv), (false, false));
    // An answer that comes after the close starts nothing.
    let runs = fv.files.borrow().blames.len();
    answer_job(&fv.files, cx, 0, numbered_text(10));
    settle(cx, SELECTION_SETTLE * 3);
    assert_eq!(fv.files.borrow().blames.len(), runs);
    assert_eq!(alive(&fv), (false, false));
}

#[gpui::test]
fn back_to_the_diff_side_after_the_click_releases_the_reader_and_the_run(cx: &mut TestAppContext) {
    let (fv, cx) = open_fv(cx, ViewKind::Diff);
    click(cx, "file-blame-switch");
    assert_eq!(alive(&fv), (true, false));
    fv.history
        .update(cx, |h, cx| h.set_view_kind(ViewKind::Diff, cx));
    cx.run_until_parked();
    assert_eq!(alive(&fv), (false, false), "the idle reader is released");
    answer_job(&fv.files, cx, 0, numbered_text(10));
    settle(cx, SELECTION_SETTLE * 3);
    assert!(fv.files.borrow().blames.is_empty());
    assert_eq!(alive(&fv), (false, false));
}
