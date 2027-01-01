//! The File view's text: what is asked for and when, the lines drawn (only those in view), what
//! another row does to the scroll, the panels for every file that is not text, "Load anyway",
//! and the keys.

mod file_view_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use file_view_common::*;
use gitmedussa::{FileShown, HistoryChunk, ViewKind};
use gitmedussa_core::FileLogStatus;
use gitmedussa_core::blame::BlameFile;
use gpui::TestAppContext;

fn record(fv: &Fv, cx: &mut VisualTestContext) {
    fv.view.update(cx, |view, cx| {
        view.record_painted(true);
        cx.notify();
    });
    cx.run_until_parked();
}

fn texts(fv: &Fv, cx: &mut VisualTestContext) -> Vec<(u32, String)> {
    fv.view.read_with(cx, |view, _| {
        view.painted()
            .iter()
            .map(|line| (line.line, line.text.to_string()))
            .collect()
    })
}

// ---- Registration and what is asked for ------------------------------------------------------

#[gpui::test]
fn without_a_screen_there_is_no_file_view(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    assert!(
        rig.main
            .read_with(cx, |main, _| main.history_file_view())
            .is_none()
    );
}

#[gpui::test]
fn the_switch_is_drawn_once_the_file_view_is_registered_and_the_screen_opens_in_diff_view(
    cx: &mut TestAppContext,
) {
    let (fv, cx) = open_fv(cx, ViewKind::Diff);
    assert!(drawn(cx, "history-view-file"));
    assert!(drawn(cx, "history-view-diff"));
    assert_eq!(
        fv.history.read_with(cx, |h, _| h.view_kind()),
        ViewKind::Diff
    );
    assert!(!fv.view.read_with(cx, |v, _| v.side_shown()));
    assert_eq!(shown(&fv, cx), FileShown::Nothing);
    // Nothing is read for a side that is not shown.
    assert!(fv.files.borrow().loads.is_empty());
}

#[gpui::test]
fn the_file_side_asks_for_the_text_of_the_selected_commit_at_its_path(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    assert!(fv.view.read_with(cx, |v, _| v.side_shown()));
    assert_eq!(shown(&fv, cx), FileShown::Loading);
    let calls = fv.files.borrow();
    assert_eq!(calls.loads.len(), 1);
    let job = &calls.loads[0].0;
    assert_eq!(job.wanted, wanted_commit(30));
    assert_eq!(job.path, b"src/sync/socket.ts");
    assert!(!job.force);
}

#[gpui::test]
fn switching_to_the_file_side_reads_the_text_and_switching_back_lets_it_go(
    cx: &mut TestAppContext,
) {
    let (fv, cx) = open_fv(cx, ViewKind::Diff);
    fv.history
        .update(cx, |h, cx| h.set_view_kind(ViewKind::File, cx));
    cx.run_until_parked();
    assert_eq!(fv.files.borrow().loads.len(), 1);
    answer(&fv.files, cx, numbered_text(10));
    assert_eq!(shown(&fv, cx), FileShown::Text { lines: 10 });
    fv.history
        .update(cx, |h, cx| h.set_view_kind(ViewKind::Diff, cx));
    cx.run_until_parked();
    assert_eq!(shown(&fv, cx), FileShown::Nothing, "the text is let go");
    // Back to the file side: the text of the selected commit is read again.
    fv.history
        .update(cx, |h, cx| h.set_view_kind(ViewKind::File, cx));
    cx.run_until_parked();
    assert_eq!(fv.files.borrow().loads.len(), 2);
}

// ---- The lines ------------------------------------------------------------------------------

#[gpui::test]
fn only_the_lines_in_view_are_built_for_a_file_of_twenty_thousand_lines(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    record(&fv, cx);
    answer(&fv.files, cx, numbered_text(20_000));
    assert_eq!(shown(&fv, cx), FileShown::Text { lines: 20_000 });
    let lines = texts(&fv, cx);
    assert!(
        (10..=120).contains(&lines.len()),
        "{} lines were built",
        lines.len()
    );
    assert_eq!(lines[0], (0, "line 1".to_string()));
    let last = lines.last().unwrap();
    assert_eq!(last.1, format!("line {}", last.0 + 1));
    // Scrolling far builds as many lines again, not more.
    fv.view.update(cx, |v, cx| v.scroll_to_line(15_000, cx));
    cx.run_until_parked();
    let lines = texts(&fv, cx);
    assert!((10..=120).contains(&lines.len()), "{}", lines.len());
    // The line above may be partly in view: the first built is the one at the top or just above.
    assert!((14_999..=15_000).contains(&lines[0].0), "{}", lines[0].0);
    assert_eq!(fv.view.read_with(cx, |v, _| v.top_line()), 15_000);
    assert!(lines.iter().any(|l| l.1 == "line 15001"));
}

#[gpui::test]
fn tabs_line_ends_missing_final_newline_and_bad_bytes_are_shown_as_the_diff_shows_them(
    cx: &mut TestAppContext,
) {
    let (fv, cx) = open_file_side(cx);
    record(&fv, cx);
    let mut data = b"a\tb\r\nsecond\r\n\x00x\xff y\n".to_vec();
    data.extend(std::iter::repeat_n(b'z', 10_000));
    answer(&fv.files, cx, content_of(data, false));
    let lines = texts(&fv, cx);
    assert_eq!(lines[0].1, "a   b");
    assert_eq!(lines[1].1, "second");
    assert_eq!(lines[2].1, "\u{2400}x\u{FFFD} y");
    assert!(lines[3].1.starts_with("zzzz"), "{}", lines[3].1);
    assert!(
        lines[3].1.ends_with("\u{2026} 5,904 more bytes not shown"),
        "a long line is cut and says so: {}",
        &lines[3].1[lines[3].1.len() - 40..]
    );
    assert_eq!(lines.len(), 4, "a last line without an end counts");
}

#[gpui::test]
fn a_link_is_said_to_be_a_link_and_an_empty_file_to_be_empty(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    answer(
        &fv.files,
        cx,
        content_of(b"../shared/config.json".to_vec(), true),
    );
    assert_eq!(shown(&fv, cx), FileShown::Notice("file-state-link"));
    assert!(drawn(cx, "file-state-link"));
    select(&fv, cx, 29);
    answer(&fv.files, cx, content_of(Vec::new(), false));
    assert_eq!(shown(&fv, cx), FileShown::Notice("file-state-empty"));
    assert!(drawn(cx, "file-state-empty"));
}

// ---- Another row ----------------------------------------------------------------------------

#[gpui::test]
fn another_row_loads_that_commit_and_keeps_the_scroll_line(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    answer(&fv.files, cx, numbered_text(2_000));
    fv.view.update(cx, |v, cx| v.scroll_to_line(500, cx));
    cx.run_until_parked();
    assert_eq!(fv.view.read_with(cx, |v, _| v.top_line()), 500);
    select(&fv, cx, 29);
    {
        let calls = fv.files.borrow();
        assert_eq!(calls.loads.len(), 2);
        assert_eq!(calls.loads[1].0.wanted, wanted_commit(29));
    }
    // The text of the commit before stays in view until the new one arrives.
    assert_eq!(shown(&fv, cx), FileShown::Text { lines: 2_000 });
    answer(&fv.files, cx, numbered_text(2_100));
    assert_eq!(fv.view.read_with(cx, |v, _| v.top_line()), 500);
    // A shorter file clamps the position to the end of the file: its last line is at the bottom.
    select(&fv, cx, 28);
    answer(&fv.files, cx, numbered_text(100));
    let (_, viewport_h) = fv.view.read_with(cx, |v, _| v.viewport());
    let end = ((100. * 20. + 6. + 24. - f64::from(viewport_h)) / 20.).floor() as u32;
    assert_eq!(fv.view.read_with(cx, |v, _| v.top_line()), end);
}

#[gpui::test]
fn an_answer_for_a_row_that_is_no_longer_selected_is_ignored(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    select(&fv, cx, 29);
    // The first request is answered late: the view waits for the second.
    answer_job(&fv.files, cx, 0, numbered_text(5));
    assert_eq!(shown(&fv, cx), FileShown::Loading);
    answer_job(&fv.files, cx, 1, numbered_text(7));
    assert_eq!(shown(&fv, cx), FileShown::Text { lines: 7 });
}

#[gpui::test]
fn a_deleted_row_says_the_commit_deleted_the_file_and_asks_for_nothing(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    cx.update(|_, app| gitmedussa::bind_history_keys(app));
    let history_calls = arm(&rig, cx);
    let files = arm_files(&rig, cx);
    let history = open_history(&rig, cx, "a.rs", 30, ViewKind::File);
    let mut chunk = HistoryChunk::default();
    chunk.push(&new_row(30, FileLogStatus::Modified));
    chunk.push(&new_row(29, FileLogStatus::Deleted));
    send_log(&history_calls, cx, gitmedussa::HistoryMessage::Rows(chunk));
    let view = rig
        .main
        .read_with(cx, |main, _| main.history_file_view())
        .unwrap();
    answer(&files, cx, numbered_text(3));
    let loads = files.borrow().loads.len();
    cx.update(|window, app| history.update(app, |h, cx| h.select_commit(oid(29), window, cx)));
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |v, _| v.shown()),
        FileShown::Notice("file-state-deleted")
    );
    assert!(drawn(cx, "file-state-deleted"));
    assert_eq!(files.borrow().loads.len(), loads, "nothing to read");
}

#[gpui::test]
fn a_renamed_file_is_asked_for_at_the_name_of_its_row(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    let history_calls = arm(&rig, cx);
    let files = arm_files(&rig, cx);
    let history = open_history(&rig, cx, "a.rs", 30, ViewKind::File);
    let mut chunk = HistoryChunk::default();
    chunk.push(&new_row(30, FileLogStatus::Modified));
    let mut renamed = new_row(29, FileLogStatus::Renamed);
    renamed.path = b"src/new.rs";
    renamed.old_path = b"src/old.rs";
    chunk.push(&renamed);
    let mut before = new_row(28, FileLogStatus::Modified);
    before.path = b"src/old.rs";
    chunk.push(&before);
    send_log(&history_calls, cx, gitmedussa::HistoryMessage::Rows(chunk));
    cx.update(|window, app| history.update(app, |h, cx| h.select_commit(oid(28), window, cx)));
    cx.run_until_parked();
    let calls = files.borrow();
    let last = &calls.loads.last().unwrap().0;
    assert_eq!(last.wanted, wanted_commit(28));
    assert_eq!(last.path, b"src/old.rs", "the file at the name it had then");
}

// ---- Files that are not text -----------------------------------------------------------------

#[gpui::test]
fn every_state_that_is_not_text_has_its_own_panel(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    let states: [(BlameFile, &str); 11] = [
        (BlameFile::Binary { size: 10 }, "file-state-binary"),
        (
            BlameFile::TooLarge {
                size: 6_000_000,
                lines: None,
                forcible: true,
            },
            "file-state-too-large",
        ),
        (BlameFile::Absent, "file-state-absent"),
        (BlameFile::Directory, "file-state-directory"),
        (BlameFile::Submodule, "file-state-submodule"),
        (BlameFile::Missing, "file-state-missing"),
        (BlameFile::NoWorkTree, "file-state-no-work-tree"),
        (BlameFile::UsesFilter, "file-state-uses-filter"),
        (BlameFile::UsesEncoding, "file-state-uses-encoding"),
        (BlameFile::NotOnDisk, "file-state-not-on-disk"),
        (BlameFile::NotInHead, "file-state-not-in-head"),
    ];
    for (state, selector) in states {
        answer_other(&fv.files, cx, state.clone());
        assert_eq!(shown(&fv, cx), FileShown::Notice(selector), "{state:?}");
        assert!(drawn(cx, selector), "{state:?} is drawn");
    }
}

#[gpui::test]
fn a_large_file_offers_load_anyway_and_asks_again_with_force(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    answer_other(
        &fv.files,
        cx,
        BlameFile::TooLarge {
            size: 6_000_000,
            lines: Some(30_000),
            forcible: true,
        },
    );
    assert!(drawn(cx, "file-load-anyway"));
    click(cx, "file-load-anyway");
    {
        let calls = fv.files.borrow();
        assert_eq!(calls.loads.len(), 2);
        let (job, _) = &calls.loads[1];
        assert!(job.force);
        assert_eq!(job.wanted, wanted_commit(30));
    }
    answer(&fv.files, cx, numbered_text(30_000));
    assert_eq!(shown(&fv, cx), FileShown::Text { lines: 30_000 });
    // Another row asks again without force.
    select(&fv, cx, 29);
    assert!(!fv.files.borrow().loads.last().unwrap().0.force);
}

#[gpui::test]
fn a_file_past_the_hard_limit_and_a_binary_file_offer_no_way_round(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    answer_other(
        &fv.files,
        cx,
        BlameFile::TooLarge {
            size: 2_000_000_000,
            lines: None,
            forcible: false,
        },
    );
    assert!(drawn(cx, "file-state-too-large"));
    assert!(!drawn(cx, "file-load-anyway"));
    answer_other(&fv.files, cx, BlameFile::Binary { size: 4_404_019 });
    assert!(drawn(cx, "file-state-binary"));
    assert!(!drawn(cx, "file-load-anyway"));
}

#[gpui::test]
fn a_failed_read_is_said_and_the_next_row_tries_again(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    let (job, out) = fv.files.borrow().loads[0].clone();
    out.unbounded_send(gitmedussa::FileMessage::Text {
        job: job.job,
        result: Err(failure()),
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(shown(&fv, cx), FileShown::Notice("file-state-error"));
    assert!(drawn(cx, "file-state-error"));
    select(&fv, cx, 29);
    answer(&fv.files, cx, numbered_text(3));
    assert_eq!(shown(&fv, cx), FileShown::Text { lines: 3 });
}

// ---- Keys ------------------------------------------------------------------------------------

fn focus_body(cx: &mut VisualTestContext) {
    click(cx, "file-body");
}

#[gpui::test]
fn the_keys_scroll_the_text_when_the_view_has_the_keyboard(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    answer(&fv.files, cx, numbered_text(5_000));
    focus_body(cx);
    cx.simulate_keystrokes("down down down");
    assert_eq!(fv.view.read_with(cx, |v, _| v.top_line()), 3);
    cx.simulate_keystrokes("up");
    assert_eq!(fv.view.read_with(cx, |v, _| v.top_line()), 2);
    cx.simulate_keystrokes("pagedown");
    let after_page = fv.view.read_with(cx, |v, _| v.top_line());
    assert!(after_page > 10, "a page is many lines: {after_page}");
    cx.simulate_keystrokes("end");
    assert!(fv.view.read_with(cx, |v, _| v.top_line()) > 4_900);
    cx.simulate_keystrokes("home");
    assert_eq!(fv.view.read_with(cx, |v, _| v.top_line()), 0);
    // The list's selection did not move: the keys were the view's.
    assert_eq!(
        fv.history
            .read_with(cx, |h, _| h.selected_commit())
            .unwrap()
            .id,
        oid(30)
    );
}

#[gpui::test]
fn the_list_keys_move_the_selection_after_a_click_in_the_list_gives_it_the_keyboard_back(
    cx: &mut TestAppContext,
) {
    let (fv, cx) = open_file_side(cx);
    answer(&fv.files, cx, numbered_text(100));
    click_row(cx, 30);
    cx.simulate_keystrokes("down");
    assert_eq!(
        fv.history
            .read_with(cx, |h, _| h.selected_commit())
            .unwrap()
            .id,
        oid(29)
    );
    assert_eq!(fv.view.read_with(cx, |v, _| v.top_line()), 0);
    assert_eq!(
        fv.files.borrow().loads.last().unwrap().0.wanted,
        wanted_commit(29)
    );
}

fn click_row(cx: &mut VisualTestContext, n: u32) {
    let at = bounds_of(cx, row_selector(n)).expect("the row").center();
    cx.simulate_click(at, gpui::Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn opening_in_the_file_view_gives_the_keyboard_to_the_text(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    answer(&fv.files, cx, numbered_text(5_000));
    cx.simulate_keystrokes("down down pagedown");
    assert!(fv.view.read_with(cx, |v, _| v.top_line()) > 10);
    assert_eq!(
        fv.history
            .read_with(cx, |h, _| h.selected_commit())
            .unwrap()
            .id,
        oid(30),
        "the list did not move"
    );
    cx.simulate_keystrokes("escape");
    assert!(!fv.rig.main.read_with(cx, |m, _| m.has_history()));
}

#[gpui::test]
fn showing_the_file_side_gives_the_keyboard_to_the_text_even_for_a_panel(cx: &mut TestAppContext) {
    let (fv, cx) = open_fv(cx, ViewKind::Diff);
    click(cx, "history-view-file");
    answer(&fv.files, cx, numbered_text(5_000));
    cx.simulate_keystrokes("down down down");
    assert_eq!(fv.view.read_with(cx, |v, _| v.top_line()), 3);
    // Back in the Diff view and again in the File view: the text has the keyboard again.
    click(cx, "history-view-diff");
    click(cx, "history-view-file");
    answer(&fv.files, cx, numbered_text(5_000));
    cx.simulate_keystrokes("pagedown");
    assert!(fv.view.read_with(cx, |v, _| v.top_line()) > 10);
    // A panel takes the keys too: Escape closes the screen from it.
    select(&fv, cx, 29);
    answer_other(&fv.files, cx, gitmedussa_core::blame::BlameFile::Absent);
    cx.simulate_keystrokes("escape");
    assert!(!fv.rig.main.read_with(cx, |m, _| m.has_history()));
}

#[gpui::test]
fn leaving_the_file_side_lets_the_reader_of_the_text_go_and_opening_in_diff_never_made_one(
    cx: &mut TestAppContext,
) {
    let (fv, cx) = open_fv(cx, ViewKind::Diff);
    assert_eq!(fv.files.borrow().releases, 0);
    assert!(fv.files.borrow().loads.is_empty());
    fv.history
        .update(cx, |h, cx| h.set_view_kind(ViewKind::File, cx));
    cx.run_until_parked();
    answer(&fv.files, cx, numbered_text(5));
    assert_eq!(fv.files.borrow().releases, 0);
    fv.history
        .update(cx, |h, cx| h.set_view_kind(ViewKind::Diff, cx));
    cx.run_until_parked();
    assert_eq!(fv.files.borrow().releases, 1);
    // Back: the text is asked for again.
    fv.history
        .update(cx, |h, cx| h.set_view_kind(ViewKind::File, cx));
    cx.run_until_parked();
    assert_eq!(fv.files.borrow().loads.len(), 2);
}

#[gpui::test]
fn escape_closes_the_screen_from_the_file_view(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    answer(&fv.files, cx, numbered_text(100));
    focus_body(cx);
    cx.simulate_keystrokes("escape");
    assert!(!fv.rig.main.read_with(cx, |m, _| m.has_history()));
}

#[gpui::test]
fn a_wheel_and_a_drag_of_the_scrollbar_move_the_text(cx: &mut TestAppContext) {
    let (fv, cx) = open_file_side(cx);
    answer(&fv.files, cx, numbered_text(5_000));
    let body = bounds_of(cx, "file-body".to_string()).expect("the body is drawn");
    cx.simulate_event(gpui::ScrollEvent {
        position: body.center(),
        delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.), gpui::px(-100.))),
        ..Default::default()
    });
    cx.run_until_parked();
    assert_eq!(fv.view.read_with(cx, |v, _| v.top_line()), 5);
    assert!(drawn(cx, "diff-scrollbar-vertical"));
    assert!(fv.view.read_with(cx, |v, _| v.scroll_top()) > 0.);
}

/// A wheel with notches reports lines, or whole pages where Windows is set to scroll "one screen at
/// a time".
#[gpui::test]
fn a_wheel_that_reports_lines_or_pages_moves_the_text_by_lines_and_by_the_height_of_the_body(
    cx: &mut TestAppContext,
) {
    let (fv, cx) = open_file_side(cx);
    answer(&fv.files, cx, numbered_text(5_000));
    let body = bounds_of(cx, "file-body".to_string()).expect("the body is drawn");
    let mut top_after = |delta| {
        cx.simulate_event(gpui::ScrollEvent {
            position: body.center(),
            delta,
            ..Default::default()
        });
        cx.run_until_parked();
        fv.view.read_with(cx, |v, _| v.scroll_top())
    };
    let one = top_after(gpui::ScrollDelta::Lines(gpui::point(0., -1.)));
    assert!(one > 0.);
    let three = top_after(gpui::ScrollDelta::Lines(gpui::point(0., -2.)));
    assert_eq!(three, 3. * one);
    let page = f64::from(f32::from(body.size.height));
    assert!(page > 10. * one, "{page}");
    let down = top_after(gpui::ScrollDelta::Pages(gpui::point(0., -2.)));
    assert_eq!(down, three + 2. * page);
    let up = top_after(gpui::ScrollDelta::Pages(gpui::point(0., 1.)));
    assert_eq!(up, three + page);
}

#[gpui::test]
fn the_list_keeps_the_keyboard_while_the_selection_moves_through_arrivals_and_a_refresh(
    cx: &mut TestAppContext,
) {
    let (fv, cx) = open_file_side(cx);
    answer(&fv.files, cx, numbered_text(100));
    // A click in the list gives it the keyboard; it keeps it from then on.
    click_row(cx, 30);
    let selected = |cx: &mut VisualTestContext| {
        fv.history
            .read_with(cx, |h, _| h.selected_commit())
            .unwrap()
            .id
    };
    cx.simulate_keystrokes("down");
    assert_eq!(selected(cx), oid(29));
    // The text of the new row arrives, and the next key still moves the selection.
    answer(&fv.files, cx, numbered_text(100));
    cx.simulate_keystrokes("down");
    assert_eq!(selected(cx), oid(28));
    // So does a refresh of the work tree, and the arrival of what it asks for.
    fv.view.update(cx, |v, cx| v.work_tree_changed(cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("up");
    assert_eq!(selected(cx), oid(29));
    assert_eq!(fv.view.read_with(cx, |v, _| v.top_line()), 0);
}
