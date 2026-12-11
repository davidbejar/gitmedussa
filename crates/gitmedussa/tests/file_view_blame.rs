//! The blame of the File view: when it starts, how results are applied as they arrive, the
//! gutter, the two switches, and everything that stops a run.

mod file_view_common;

use file_view_common::*;
use gitmedussa::{
    BlameStatus, FilePoint, FileShown, HistoryEvent, ViewKind, REFRESH_SETTLE, SELECTION_SETTLE,
};
use gitmedussa_core::blame::{BlameOptions, BlameSource};
use gitmedussa_core::ObjectId;
use gpui::{TestAppContext, VisualTestContext};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// The File side shown, the text of `lines` lines answered, the blame switched on and started.
fn blaming(cx: &mut TestAppContext, lines: u32) -> (Fv, &mut VisualTestContext, Feed) {
    let (fv, cx) = open_file_side(cx);
    fv.view.update(cx, |v, cx| {
        v.record_painted(true);
        cx.notify()
    });
    answer(&fv.files, cx, numbered_text(lines));
    fv.view.update(cx, |v, cx| v.set_blame(true, cx));
    cx.run_until_parked();
    (fv, cx, Feed::default())
}

fn blames(fv: &Fv) -> usize {
    fv.files.borrow().blames.len()
}

fn status(fv: &Fv, cx: &mut VisualTestContext) -> BlameStatus {
    fv.view.read_with(cx, |v, _| v.blame_status())
}

fn attributed(fv: &Fv, cx: &mut VisualTestContext) -> u32 {
    fv.view
        .read_with(cx, |v, _| v.gutter().map_or(0, |g| g.attributed_lines()))
}

/// What the last frame drew: `(line, gutter author, band)`.
fn drawn_lines(fv: &Fv, cx: &mut VisualTestContext) -> Vec<(u32, Option<String>, Option<u32>)> {
    fv.view.read_with(cx, |v, _| {
        v.painted()
            .iter()
            .map(|l| {
                (
                    l.line,
                    l.gutter.as_ref().map(|g| g.author.to_string()),
                    l.band,
                )
            })
            .collect()
    })
}

// ---- When blame starts -----------------------------------------------------------------------

#[gpui::test]
fn blame_is_off_and_both_switches_are_off_at_every_open(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    answer(&fv.files, cx, numbered_text(10));
    settle(cx, SELECTION_SETTLE);
    assert!(!fv.view.read_with(cx, |v, _| v.blame_on()));
    assert!(!fv.view.read_with(cx, |v, _| v.moved()));
    assert!(!fv.view.read_with(cx, |v, _| v.copied()));
    assert_eq!(blames(&fv), 0);
    assert_eq!(status(&fv, cx), BlameStatus::Off);
}

#[gpui::test]
fn blame_starts_only_after_the_text_is_shown(cx: &mut TestAppContext) {
    let seen: Rc<RefCell<Vec<(FilePoint, usize)>>> = Rc::default();
    let files_seen: Rc<RefCell<Option<Rc<RefCell<FileCalls>>>>> = Rc::default();
    let (log, calls) = (Rc::clone(&seen), Rc::clone(&files_seen));
    let sink: gitmedussa::FileSink = Rc::new(move |point, _| {
        let runs = calls
            .borrow()
            .as_ref()
            .map_or(0, |files| files.borrow().blames.len());
        log.borrow_mut().push((point, runs));
    });
    let (fv, cx) = open_fv_with(cx, ViewKind::File, Some(sink));
    *files_seen.borrow_mut() = Some(Rc::clone(&fv.files));
    // Blame is wanted from the start: it waits for the text.
    fv.view.update(cx, |v, cx| v.set_blame(true, cx));
    cx.run_until_parked();
    assert_eq!(blames(&fv), 0, "no text yet, no blame");
    assert_eq!(status(&fv, cx), BlameStatus::Waiting);
    answer(&fv.files, cx, numbered_text(10));
    assert_eq!(seen.borrow().as_slice(), [(FilePoint::TextShown, 0)]);
    assert_eq!(blames(&fv), 0, "the settle time has not passed");
    settle(cx, SELECTION_SETTLE);
    assert_eq!(blames(&fv), 1);
    let calls = fv.files.borrow();
    let job = &calls.blames[0].0;
    assert_eq!(job.source, BlameSource::Commit(oid(30)));
    assert_eq!(job.path, b"src/sync/socket.ts");
    assert_eq!(job.options, BlameOptions::default());
}

#[gpui::test]
fn turning_blame_on_with_the_text_shown_starts_a_run_at_once(cx: &mut TestAppContext) {
    let (fv, cx, _) = blaming(cx, 10);
    assert_eq!(blames(&fv), 1);
    assert_eq!(status(&fv, cx), BlameStatus::Running { done: 0, total: 10 });
}

#[gpui::test]
fn moving_down_the_list_starts_one_run_for_the_row_it_stops_at(cx: &mut TestAppContext) {
    let (fv, cx, _) = blaming(cx, 10);
    assert_eq!(blames(&fv), 1);
    let stops = fv.files.borrow().blame_stops;
    select(&fv, cx, 29);
    assert!(
        fv.files.borrow().blame_stops > stops,
        "the run of the row left is stopped"
    );
    answer(&fv.files, cx, numbered_text(10));
    select(&fv, cx, 28);
    answer(&fv.files, cx, numbered_text(10));
    settle(cx, SELECTION_SETTLE);
    assert_eq!(blames(&fv), 2, "one run for the row it stopped at");
    assert_eq!(
        fv.files.borrow().blames[1].0.source,
        BlameSource::Commit(oid(28))
    );
}

// ---- Results as they arrive -------------------------------------------------------------------

#[gpui::test]
fn results_are_shown_as_they_arrive_out_of_order_and_in_odd_chunks(cx: &mut TestAppContext) {
    let (fv, cx, mut feed) = blaming(cx, 100);
    // Newest commits come first and the lines are all over the file.
    send_blame(&fv.files, cx, feed.commit(5, "Ada", "a.rs", &[(40, 60)]));
    assert_eq!(attributed(&fv, cx), 60);
    assert_eq!(
        status(&fv, cx),
        BlameStatus::Running {
            done: 60,
            total: 100
        }
    );
    let lines = drawn_lines(&fv, cx);
    assert!(
        lines
            .iter()
            .all(|(_, gutter, band)| gutter.is_none() && band.is_none()),
        "{lines:?}"
    );
    send_blame(
        &fv.files,
        cx,
        feed.commit(6, "Bob", "a.rs", &[(0, 10), (20, 20)]),
    );
    send_blame(&fv.files, cx, feed.commit(7, "Cy", "a.rs", &[(10, 10)]));
    assert_eq!(attributed(&fv, cx), 100);
    let lines = drawn_lines(&fv, cx);
    let at = |n: u32| {
        lines
            .iter()
            .find(|l| l.0 == n)
            .unwrap_or_else(|| panic!("line {n}"))
    };
    assert_eq!(at(0).1.as_deref(), Some("Bob"));
    assert!(at(0).2.is_some(), "a blamed line has the band");
    assert_eq!(
        at(1).1,
        None,
        "the entry is at the first line of the run only"
    );
    assert!(at(1).2.is_some());
    assert_eq!(at(10).1.as_deref(), Some("Cy"));
    assert_eq!(at(20).1.as_deref(), Some("Bob"));
    // The text did not move while the gutter filled.
    assert_eq!(fv.view.read_with(cx, |v, _| v.top_line()), 0);
}

#[gpui::test]
fn lines_not_blamed_yet_are_left_blank(cx: &mut TestAppContext) {
    let (fv, cx, mut feed) = blaming(cx, 100);
    send_blame(&fv.files, cx, feed.commit(5, "Ada", "a.rs", &[(3, 2)]));
    let lines = drawn_lines(&fv, cx);
    for (line, gutter, band) in &lines {
        if (3..5).contains(line) {
            assert!(band.is_some());
        } else {
            assert!((gutter.is_none() && band.is_none()), "line {line}");
        }
    }
}

#[gpui::test]
fn many_batches_between_two_frames_are_one_update(cx: &mut TestAppContext) {
    let (fv, cx, mut feed) = blaming(cx, 100);
    let before = fv.view.read_with(cx, |v, _| v.draws());
    for n in 0..60u32 {
        push_blame(&fv.files, feed.commit(n + 1, "Ada", "a.rs", &[(n, 1)]));
    }
    cx.run_until_parked();
    let drawn_since = fv.view.read_with(cx, |v, _| v.draws()) - before;
    assert_eq!(attributed(&fv, cx), 60);
    assert!(drawn_since <= 1, "{drawn_since} draws for 60 batches");
}

#[gpui::test]
fn an_entry_that_does_not_fit_the_text_stops_the_run_and_says_so(cx: &mut TestAppContext) {
    let (fv, cx, mut feed) = blaming(cx, 10);
    let stops = fv.files.borrow().blame_stops;
    send_blame(&fv.files, cx, feed.commit(5, "Ada", "a.rs", &[(5, 50)]));
    assert!(fv.files.borrow().blame_stops > stops);
    assert!(matches!(status(&fv, cx), BlameStatus::Failed(_)));
}

#[gpui::test]
fn a_finished_run_that_covers_every_line_is_done_and_one_that_does_not_is_a_failure(
    cx: &mut TestAppContext,
) {
    let (fv, cx, mut feed) = blaming(cx, 10);
    send_blame(&fv.files, cx, feed.commit(5, "Ada", "a.rs", &[(0, 10)]));
    end_blame(&fv.files, cx, Ok(()));
    assert_eq!(status(&fv, cx), BlameStatus::Done);
    // Another run that ends short: the file is not the one that was blamed.
    fv.view.update(cx, |v, cx| {
        v.set_blame(false, cx);
        v.set_blame(true, cx)
    });
    cx.run_until_parked();
    let mut feed = Feed::default();
    send_blame(&fv.files, cx, feed.commit(5, "Ada", "a.rs", &[(0, 4)]));
    end_blame(&fv.files, cx, Ok(()));
    assert!(matches!(status(&fv, cx), BlameStatus::Failed(_)));
    assert_eq!(attributed(&fv, cx), 4, "what arrived stays");
}

#[gpui::test]
fn a_failed_run_keeps_what_arrived_and_says_why(cx: &mut TestAppContext) {
    let (fv, cx, mut feed) = blaming(cx, 10);
    send_blame(&fv.files, cx, feed.commit(5, "Ada", "a.rs", &[(0, 4)]));
    end_blame(&fv.files, cx, Err(failure()));
    let BlameStatus::Failed(why) = status(&fv, cx) else {
        panic!("failed");
    };
    assert!(!why.is_empty());
    assert_eq!(attributed(&fv, cx), 4);
}

// ---- Stopping ---------------------------------------------------------------------------------

#[gpui::test]
fn the_user_can_stop_a_run_and_what_arrived_stays(cx: &mut TestAppContext) {
    let (fv, cx, mut feed) = blaming(cx, 100);
    send_blame(&fv.files, cx, feed.commit(5, "Ada", "a.rs", &[(0, 30)]));
    let stops = fv.files.borrow().blame_stops;
    fv.view.update(cx, |v, cx| v.stop_blame(cx));
    cx.run_until_parked();
    assert_eq!(fv.files.borrow().blame_stops, stops + 1);
    assert_eq!(status(&fv, cx), BlameStatus::Stopped);
    assert_eq!(attributed(&fv, cx), 30);
    // What the stopped run still sent is not applied.
    push_blame(&fv.files, feed.commit(6, "Bob", "a.rs", &[(30, 30)]));
    cx.run_until_parked();
    assert_eq!(attributed(&fv, cx), 30);
    // No run starts by itself, but the switch starts a new one.
    settle(cx, REFRESH_SETTLE);
    assert_eq!(blames(&fv), 1);
    fv.view.update(cx, |v, cx| {
        v.set_blame(false, cx);
        v.set_blame(true, cx)
    });
    cx.run_until_parked();
    assert_eq!(blames(&fv), 2);
}

#[gpui::test]
fn turning_blame_off_stops_the_run_and_clears_the_gutter(cx: &mut TestAppContext) {
    let (fv, cx, mut feed) = blaming(cx, 10);
    send_blame(&fv.files, cx, feed.commit(5, "Ada", "a.rs", &[(0, 10)]));
    let stops = fv.files.borrow().blame_stops;
    fv.view.update(cx, |v, cx| v.set_blame(false, cx));
    cx.run_until_parked();
    assert!(fv.files.borrow().blame_stops > stops);
    assert!(fv.view.read_with(cx, |v, _| v.gutter().is_none()));
    assert_eq!(status(&fv, cx), BlameStatus::Off);
    let lines = drawn_lines(&fv, cx);
    assert!(lines.iter().all(|l| l.1.is_none() && l.2.is_none()));
}

#[gpui::test]
fn switching_to_the_diff_view_stops_the_run(cx: &mut TestAppContext) {
    let (fv, cx, mut feed) = blaming(cx, 10);
    send_blame(&fv.files, cx, feed.commit(5, "Ada", "a.rs", &[(0, 5)]));
    let stops = fv.files.borrow().blame_stops;
    fv.history
        .update(cx, |h, cx| h.set_view_kind(ViewKind::Diff, cx));
    cx.run_until_parked();
    assert!(fv.files.borrow().blame_stops > stops);
    assert!(fv.view.read_with(cx, |v, _| v.gutter().is_none()));
    // Blame stays switched on for the screen: back on the File side, it runs again.
    assert!(fv.view.read_with(cx, |v, _| v.blame_on()));
    fv.history
        .update(cx, |h, cx| h.set_view_kind(ViewKind::File, cx));
    cx.run_until_parked();
    answer(&fv.files, cx, numbered_text(10));
    settle(cx, SELECTION_SETTLE);
    assert_eq!(blames(&fv), 2);
}

#[gpui::test]
fn closing_the_screen_stops_the_source(cx: &mut TestAppContext) {
    let (fv, cx, _) = blaming(cx, 10);
    let stops = fv.files.borrow().stops;
    cx.simulate_keystrokes("escape");
    assert!(!fv.rig.main.read_with(cx, |m, _| m.has_history()));
    assert!(
        fv.files.borrow().stops > stops,
        "the hook of the screen's stop ran"
    );
}

// ---- The two switches -------------------------------------------------------------------------

#[gpui::test]
fn changing_a_switch_restarts_the_run_and_keeps_the_gutter_until_the_new_one_is_complete(
    cx: &mut TestAppContext,
) {
    let (fv, cx, mut feed) = blaming(cx, 10);
    send_blame(&fv.files, cx, feed.commit(5, "Ada", "a.rs", &[(0, 10)]));
    end_blame(&fv.files, cx, Ok(()));
    assert_eq!(blames(&fv), 1);
    fv.view.update(cx, |v, cx| v.set_moved(true, cx));
    cx.run_until_parked();
    assert_eq!(blames(&fv), 2);
    assert_eq!(
        fv.files.borrow().blames[1].0.options,
        BlameOptions {
            moved: true,
            copied: false
        }
    );
    // The result of the run before is still what is shown.
    let author_at_0 = |fv: &Fv, cx: &mut VisualTestContext| drawn_lines(fv, cx)[0].1.clone();
    assert_eq!(author_at_0(&fv, cx).as_deref(), Some("Ada"));
    let mut feed = Feed::default();
    send_blame(&fv.files, cx, feed.commit(6, "Bob", "a.rs", &[(0, 4)]));
    assert_eq!(
        author_at_0(&fv, cx).as_deref(),
        Some("Ada"),
        "no mixing of two results while the new one fills"
    );
    send_blame(&fv.files, cx, feed.commit(7, "Cy", "a.rs", &[(4, 6)]));
    end_blame(&fv.files, cx, Ok(()));
    assert_eq!(author_at_0(&fv, cx).as_deref(), Some("Bob"));
    assert_eq!(status(&fv, cx), BlameStatus::Done);
}

#[gpui::test]
fn copied_lines_include_moved_lines_so_a_moved_toggle_beside_it_restarts_nothing(
    cx: &mut TestAppContext,
) {
    let (fv, cx, _) = blaming(cx, 10);
    fv.view.update(cx, |v, cx| v.set_copied(true, cx));
    cx.run_until_parked();
    assert_eq!(blames(&fv), 2);
    assert_eq!(
        fv.files.borrow().blames[1].0.options,
        BlameOptions {
            moved: true,
            copied: true
        }
    );
    let stops = fv.files.borrow().blame_stops;
    fv.view.update(cx, |v, cx| v.set_moved(true, cx));
    fv.view.update(cx, |v, cx| v.set_moved(false, cx));
    cx.run_until_parked();
    assert_eq!(blames(&fv), 2, "no new run");
    assert_eq!(fv.files.borrow().blame_stops, stops, "and none stopped");
    assert!(
        !fv.view.read_with(cx, |v, _| v.moved()),
        "the switch is as left"
    );
    assert!(fv.view.read_with(cx, |v, _| v.options().moved));
    // Copied off again: moved is as the user left it (off), so the run is plain again.
    fv.view.update(cx, |v, cx| v.set_copied(false, cx));
    cx.run_until_parked();
    assert_eq!(blames(&fv), 3);
    assert_eq!(
        fv.files.borrow().blames[2].0.options,
        BlameOptions::default()
    );
}

#[gpui::test]
fn the_switches_work_before_blame_is_on_and_start_nothing(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    answer(&fv.files, cx, numbered_text(10));
    fv.view.update(cx, |v, cx| {
        v.set_moved(true, cx);
        v.set_copied(true, cx)
    });
    settle(cx, SELECTION_SETTLE);
    assert_eq!(blames(&fv), 0);
    fv.view.update(cx, |v, cx| v.set_blame(true, cx));
    cx.run_until_parked();
    assert_eq!(
        fv.files.borrow().blames[0].0.options,
        BlameOptions {
            moved: true,
            copied: true
        }
    );
}

#[gpui::test]
fn a_new_screen_starts_with_both_switches_off_and_nothing_is_saved(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    let events: Rc<RefCell<Vec<HistoryEvent>>> = Rc::default();
    let log = Rc::clone(&events);
    let subscription = cx.update(|_, app| {
        app.subscribe(&fv.history, move |_, event: &HistoryEvent, _| {
            log.borrow_mut().push(event.clone())
        })
    });
    std::mem::forget(subscription);
    answer(&fv.files, cx, numbered_text(10));
    fv.view.update(cx, |v, cx| {
        v.set_blame(true, cx);
        v.set_moved(true, cx);
        v.set_copied(true, cx)
    });
    cx.run_until_parked();
    assert!(
        !events
            .borrow()
            .iter()
            .any(|e| matches!(e, HistoryEvent::ChoicesChanged)),
        "no choice of the screen changed: the settings file is not asked to save"
    );
    // Close and open again: the screen opens in Diff view, blame off, switches off.
    cx.simulate_keystrokes("escape");
    let history = open_history(&fv.rig, cx, "a.rs", 30, ViewKind::Diff);
    let view = fv
        .rig
        .main
        .read_with(cx, |m, _| m.history_file_view())
        .unwrap();
    assert_eq!(history.read_with(cx, |h, _| h.view_kind()), ViewKind::Diff);
    assert!(!view.read_with(cx, |v, _| v.blame_on()));
    assert!(!view.read_with(cx, |v, _| v.moved()));
    assert!(!view.read_with(cx, |v, _| v.copied()));
}

// ---- The gutter -------------------------------------------------------------------------------

#[gpui::test]
fn a_gutter_entry_says_the_author_the_age_and_the_short_id(cx: &mut TestAppContext) {
    let (fv, cx, mut feed) = blaming(cx, 10);
    send_blame(
        &fv.files,
        cx,
        feed.commit(5, "Ada Lovelace", "a.rs", &[(0, 10)]),
    );
    let first = fv.view.read_with(cx, |v, _| v.painted()[0].clone());
    let gutter = first.gutter.expect("an entry at the first line");
    assert_eq!(gutter.author, "Ada Lovelace");
    assert_eq!(gutter.ago, "5h ago");
    assert_eq!(gutter.short, oid(5).short_hex(7).to_string());
    assert!(!gutter.not_committed);
}

#[gpui::test]
fn the_lines_of_the_selected_commit_are_marked_and_every_commit_has_its_own_band(
    cx: &mut TestAppContext,
) {
    let (fv, cx, mut feed) = blaming(cx, 10);
    send_blame(&fv.files, cx, feed.commit(30, "Ada", "a.rs", &[(0, 5)]));
    send_blame(&fv.files, cx, feed.commit(2, "Bob", "a.rs", &[(5, 5)]));
    let painted = fv.view.read_with(cx, |v, _| v.painted().clone());
    assert!(painted[0].of_selected, "commit 30 is the selected row");
    assert!(!painted[5].of_selected);
    assert_eq!(painted[0].band, painted[1].band, "one commit, one band");
}

#[gpui::test]
fn a_click_on_a_gutter_entry_selects_that_commit_when_it_is_a_row_and_does_nothing_otherwise(
    cx: &mut TestAppContext,
) {
    let (fv, cx, mut feed) = blaming(cx, 20);
    send_blame(&fv.files, cx, feed.commit(29, "Ada", "a.rs", &[(0, 10)]));
    send_blame(&fv.files, cx, feed.commit(5, "Bob", "a.rs", &[(10, 10)]));
    // Commit 5 is not a row of the list: a quiet no-op.
    click(cx, "file-gutter-10");
    assert_eq!(
        fv.history
            .read_with(cx, |h, _| h.selected_commit())
            .unwrap()
            .id,
        oid(30)
    );
    click(cx, "file-gutter-0");
    assert_eq!(
        fv.history
            .read_with(cx, |h, _| h.selected_commit())
            .unwrap()
            .id,
        oid(29)
    );
    assert_eq!(
        fv.files.borrow().loads.last().unwrap().0.wanted,
        wanted_commit(29)
    );
}

#[gpui::test]
fn the_tooltip_of_an_entry_names_the_message_and_the_file_it_came_from(cx: &mut TestAppContext) {
    let (fv, cx, mut feed) = blaming(cx, 20);
    send_blame(
        &fv.files,
        cx,
        feed.commit(5, "Ada", "src/old name.rs", &[(0, 10)]),
    );
    send_blame(
        &fv.files,
        cx,
        feed.commit(6, "Bob", "src/sync/socket.ts", &[(10, 10)]),
    );
    let renamed = fv.view.read_with(cx, |v, _| v.tip_for(0)).unwrap();
    assert!(renamed.starts_with("Change 5\nAda, "), "{renamed}");
    assert!(renamed.ends_with("From src/old name.rs"), "{renamed}");
    let same = fv.view.read_with(cx, |v, _| v.tip_for(10)).unwrap();
    assert!(!same.contains("From "), "{same}");
    let inside = fv.view.read_with(cx, |v, _| v.tip_for(15)).unwrap();
    assert_eq!(inside, same, "the whole run has the tooltip of its commit");
    assert_eq!(
        fv.view.read_with(cx, |v, _| v.tip_for(25)),
        None,
        "not blamed"
    );
}

#[gpui::test]
fn the_run_under_the_pointer_is_marked_as_a_whole(cx: &mut TestAppContext) {
    let (fv, cx, mut feed) = blaming(cx, 20);
    send_blame(&fv.files, cx, feed.commit(5, "Ada", "a.rs", &[(0, 10)]));
    send_blame(&fv.files, cx, feed.commit(6, "Bob", "a.rs", &[(10, 10)]));
    let at = bounds_of(cx, "file-line-3".to_string()).unwrap().center();
    cx.simulate_mouse_move(at, None, gpui::Modifiers::none());
    cx.run_until_parked();
    let hot: Vec<u32> = fv.view.read_with(cx, |v, _| {
        v.painted()
            .iter()
            .filter(|l| l.hot)
            .map(|l| l.line)
            .collect()
    });
    assert_eq!(hot, (0..10).collect::<Vec<u32>>());
}

// ---- Points and memory ------------------------------------------------------------------------

#[gpui::test]
fn the_three_points_are_told_once_each_in_order(cx: &mut TestAppContext) {
    let seen: Rc<RefCell<Vec<FilePoint>>> = Rc::default();
    let log = Rc::clone(&seen);
    let sink: gitmedussa::FileSink = Rc::new(move |point, _| log.borrow_mut().push(point));
    let (fv, cx) = open_fv_with(cx, ViewKind::File, Some(sink));
    fv.view.update(cx, |v, cx| v.set_blame(true, cx));
    answer(&fv.files, cx, numbered_text(10));
    settle(cx, SELECTION_SETTLE);
    let mut feed = Feed::default();
    send_blame(&fv.files, cx, feed.commit(5, "Ada", "a.rs", &[(0, 5)]));
    send_blame(&fv.files, cx, feed.commit(6, "Bob", "a.rs", &[(5, 5)]));
    end_blame(&fv.files, cx, Ok(()));
    cx.run_until_parked();
    assert_eq!(
        seen.borrow().as_slice(),
        [
            FilePoint::TextShown,
            FilePoint::FirstBlameShown,
            FilePoint::BlameComplete
        ]
    );
}

#[gpui::test]
fn the_state_of_a_file_of_13462_lines_is_small(cx: &mut TestAppContext) {
    let (fv, cx, mut feed) = blaming(cx, 13_462);
    let text_bytes = fv.view.read_with(cx, |v, _| v.heap_bytes());
    let data = 13_462 * 10;
    assert!(
        (data..=4 * data).contains(&text_bytes),
        "text, its index (4 bytes a line) and an empty model (4 bytes a line, 13,462 lines): {text_bytes} bytes for about {data} bytes of text"
    );
    for n in 0..2_815u32 {
        let start = n * 4 + 1;
        push_blame(
            &fv.files,
            feed.commit(n + 1, "Ada", "a.rs", &[(start.min(13_450), 1)]),
        );
    }
    cx.run_until_parked();
    let with_blame = fv.view.read_with(cx, |v, _| v.heap_bytes());
    assert!(
        with_blame - text_bytes < 1_000_000,
        "the blame of 13,462 lines costs {} bytes",
        with_blame - text_bytes
    );
}

#[allow(dead_code)]
fn _unused(_: ObjectId, _: FileShown, _: Duration) {}
