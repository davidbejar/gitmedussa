//! The blame controls in the header of the screen: "Show blame", the two switches, the progress
//! sign and the Stop button.

mod file_view_common;

use file_view_common::*;
use gitmedussa::{BlameStatus, ViewKind, SELECTION_SETTLE};
use gitmedussa_core::blame::BlameOptions;
use gpui::TestAppContext;

#[gpui::test]
fn show_blame_is_drawn_and_dimmed_in_diff_view_where_it_does_nothing(cx: &mut TestAppContext) {
    let (fv, cx) = open_fv(cx, ViewKind::Diff);
    assert!(drawn(cx, "file-blame-switch"));
    click(cx, "file-blame-switch");
    assert!(!fv.view.read_with(cx, |v, _| v.blame_on()));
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
