//! The File view of the "Uncommitted changes" row: the file on disk, lines not committed yet, and
//! the automatic refresh.

mod file_view_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use file_view_common::*;
use gitmedussa::{
    BlameStatus, FileShown, FileWanted, StatusApplied, ViewKind, REFRESH_SETTLE, SELECTION_SETTLE,
};
use gitmedussa_core::RunOrigin;
use gpui::TestAppContext;
use std::time::Duration;

fn select_extra(fv: &Fv, cx: &mut VisualTestContext) {
    fv.history.update(cx, |h, cx| {
        h.set_extra_row(Some("Uncommitted changes".into()), None, cx)
    });
    cx.update(|window, app| fv.history.update(app, |h, cx| h.select_extra(window, cx)));
    cx.run_until_parked();
}

fn refresh(fv: &Fv, cx: &mut VisualTestContext) {
    let panel = fv
        .rig
        .main
        .read_with(cx, |m, _| m.uncommitted_panel())
        .expect("a page with its panel");
    panel.update(cx, |_, cx| {
        cx.emit(StatusApplied {
            changed: false,
            origin: RunOrigin::Refresh,
        })
    });
    cx.run_until_parked();
}

#[gpui::test]
fn the_extra_row_shows_the_file_on_disk(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    answer(&fv.files, cx, numbered_text(5));
    select_extra(&fv, cx);
    let calls = fv.files.borrow();
    let job = &calls.loads.last().unwrap().0;
    assert_eq!(job.wanted, FileWanted::WorkTree);
    assert_eq!(job.path, b"a.rs");
}

#[gpui::test]
fn lines_not_committed_yet_say_so(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    select_extra(&fv, cx);
    answer(&fv.files, cx, numbered_text(10));
    fv.view.update(cx, |v, cx| {
        v.record_painted(true);
        v.set_blame(true, cx)
    });
    cx.run_until_parked();
    {
        let calls = fv.files.borrow();
        assert_eq!(
            calls.blames[0].0.source,
            gitmedussa_core::blame::BlameSource::WorkTree
        );
    }
    let mut feed = Feed::default();
    send_blame(&fv.files, cx, feed.uncommitted("a.rs", &[(2, 3)]));
    send_blame(
        &fv.files,
        cx,
        feed.commit(5, "Ada", "a.rs", &[(0, 2), (5, 5)]),
    );
    let painted = fv.view.read_with(cx, |v, _| v.painted().clone());
    let first = painted[2]
        .gutter
        .clone()
        .expect("an entry at the first line");
    assert!(first.not_committed);
    assert_eq!(
        fv.view.read_with(cx, |v, _| v.tip_for(3)).as_deref(),
        Some("Not committed yet")
    );
    assert!(painted[0].gutter.as_ref().is_some_and(|g| !g.not_committed));
}

#[gpui::test]
fn the_refresh_reads_the_file_on_disk_only_while_it_is_shown(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    answer(&fv.files, cx, numbered_text(5));
    refresh(&fv, cx);
    assert_eq!(
        fv.files.borrow().loads.len(),
        1,
        "a commit is shown: nothing to read"
    );
    select_extra(&fv, cx);
    answer(&fv.files, cx, numbered_text(5));
    let before = fv.files.borrow().loads.len();
    refresh(&fv, cx);
    assert_eq!(fv.files.borrow().loads.len(), before + 1);
    assert_eq!(
        fv.files.borrow().loads.last().unwrap().0.wanted,
        FileWanted::WorkTree
    );
    // The Diff side shows no File view: nothing is read.
    answer(&fv.files, cx, numbered_text(5));
    fv.history
        .update(cx, |h, cx| h.set_view_kind(ViewKind::Diff, cx));
    cx.run_until_parked();
    let before = fv.files.borrow().loads.len();
    refresh(&fv, cx);
    assert_eq!(fv.files.borrow().loads.len(), before);
}

#[gpui::test]
fn a_refresh_that_finds_the_same_bytes_changes_nothing(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    select_extra(&fv, cx);
    answer(&fv.files, cx, numbered_text(10));
    fv.view.update(cx, |v, cx| v.set_blame(true, cx));
    cx.run_until_parked();
    let mut feed = Feed::default();
    send_blame(&fv.files, cx, feed.uncommitted("a.rs", &[(0, 10)]));
    end_blame(&fv.files, cx, Ok(()));
    let stops = fv.files.borrow().blame_stops;
    refresh(&fv, cx);
    answer(&fv.files, cx, numbered_text(10));
    settle(cx, REFRESH_SETTLE);
    assert_eq!(fv.files.borrow().blames.len(), 1);
    assert_eq!(fv.files.borrow().blame_stops, stops);
    assert_eq!(
        fv.view.read_with(cx, |v, _| v.blame_status()),
        BlameStatus::Done
    );
}

#[gpui::test]
fn a_refresh_that_finds_other_bytes_shows_them_keeps_the_place_and_blames_again_after_a_pause(
    cx: &mut TestAppContext,
) {
    let (fv, cx) = open_file_side(cx);
    select_extra(&fv, cx);
    answer(&fv.files, cx, numbered_text(2_000));
    fv.view.update(cx, |v, cx| {
        v.scroll_to_line(300, cx);
        v.set_blame(true, cx)
    });
    cx.run_until_parked();
    let mut feed = Feed::default();
    send_blame(&fv.files, cx, feed.uncommitted("a.rs", &[(0, 2_000)]));
    end_blame(&fv.files, cx, Ok(()));
    refresh(&fv, cx);
    answer(&fv.files, cx, numbered_text(2_001));
    assert_eq!(
        fv.view.read_with(cx, |v, _| v.shown()),
        FileShown::Text { lines: 2_001 }
    );
    assert_eq!(fv.view.read_with(cx, |v, _| v.top_line()), 300);
    assert_eq!(fv.files.borrow().blames.len(), 1, "not at once");
    settle(cx, SELECTION_SETTLE);
    assert_eq!(
        fv.files.borrow().blames.len(),
        1,
        "a refresh waits longer than a selection"
    );
    settle(
        cx,
        REFRESH_SETTLE - SELECTION_SETTLE + Duration::from_millis(1),
    );
    assert_eq!(fv.files.borrow().blames.len(), 2);
}

#[gpui::test]
fn with_blame_off_a_refresh_starts_no_run(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    select_extra(&fv, cx);
    answer(&fv.files, cx, numbered_text(10));
    refresh(&fv, cx);
    answer(&fv.files, cx, numbered_text(11));
    settle(cx, REFRESH_SETTLE * 2);
    assert!(fv.files.borrow().blames.is_empty());
}

#[gpui::test]
fn a_refresh_while_a_read_is_in_flight_reads_once_more_after_it(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    select_extra(&fv, cx);
    let before = fv.files.borrow().loads.len();
    refresh(&fv, cx);
    refresh(&fv, cx);
    assert_eq!(
        fv.files.borrow().loads.len(),
        before,
        "the first read is not answered yet"
    );
    answer(&fv.files, cx, numbered_text(3));
    assert_eq!(
        fv.files.borrow().loads.len(),
        before + 1,
        "one more, not two"
    );
}

#[gpui::test]
fn a_refresh_with_other_bytes_clears_the_gutter_until_the_new_results_arrive(
    cx: &mut TestAppContext,
) {
    let (fv, cx) = open_file_side(cx);
    select_extra(&fv, cx);
    answer(&fv.files, cx, numbered_text(10));
    fv.view.update(cx, |v, cx| {
        v.record_painted(true);
        v.set_blame(true, cx)
    });
    cx.run_until_parked();
    let mut feed = Feed::default();
    send_blame(&fv.files, cx, feed.commit(5, "Ada", "a.rs", &[(0, 10)]));
    end_blame(&fv.files, cx, Ok(()));
    let painted = |fv: &Fv, cx: &mut VisualTestContext| {
        fv.view.read_with(cx, |v, _| {
            v.painted()
                .iter()
                .any(|l| l.band.is_some() || l.gutter.is_some())
        })
    };
    assert!(painted(&fv, cx));
    refresh(&fv, cx);
    answer(&fv.files, cx, numbered_text(11));
    assert!(
        !painted(&fv, cx),
        "the old attributions do not stand beside the new text"
    );
    assert!(fv.view.read_with(cx, |v, _| v.gutter().is_none()));
    settle(cx, REFRESH_SETTLE);
    let mut feed = Feed::default();
    send_blame(&fv.files, cx, feed.commit(6, "Bob", "a.rs", &[(0, 11)]));
    assert!(painted(&fv, cx));
}
