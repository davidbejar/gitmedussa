//! The row's read of the file stops with the screen: closing it, selecting another row and
//! replacing the screen kill the `git` process of the diff, not only drop its answer. The
//! stand-in `git` makes every `cat-file` hang and beat a file, so a process left alive is found
//! (see `history_window`); the work tree's port runs the stand-in too. Run `cargo build -p
//! gitmedussa --examples` first.

mod history_uncommitted_window;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use gitmedussa::HistoryView;
use gpui::{Entity, TestAppContext};
use history_uncommitted_window::*;
use std::path::PathBuf;

fn edited<'a>(cx: &'a mut TestAppContext, name: &str) -> (Rig, &'a mut VisualTestContext) {
    open_with_work_tree(cx, name, "hang-cat-file", Head::Unknown, |dir| {
        write(dir, "notes.txt", "edited\n")
    })
}

/// Opens the history and selects the row, so that its read hangs in the stand-in's `cat-file`.
fn reading(rig: &Rig, cx: &mut VisualTestContext) -> (Entity<HistoryView>, Vec<PathBuf>) {
    rig.wait_for_status(cx);
    show(&rig.world, cx, rig.world.commits.main[0]);
    let history = rig.history(cx).expect("open");
    until(cx, "the row", |cx| {
        history.read_with(cx, |h, _| h.model().extra().is_some())
    });
    // The screen's own tree walk of the selected commit hangs too: one process.
    until(cx, "the sides read", |_| {
        !beat_files(&rig.world.dir, "cat-file").is_empty()
    });
    let before = beat_files(&rig.world.dir, "cat-file");
    click(cx, "history-extra");
    until(cx, "the row's read", |_| {
        beat_files(&rig.world.dir, "cat-file").len() > before.len()
    });
    // The process the row started: the file that was not there before.
    let mine: Vec<PathBuf> = beat_files(&rig.world.dir, "cat-file")
        .into_iter()
        .filter(|file| !before.contains(file))
        .collect();
    assert_eq!(mine.len(), 1);
    // One look lasts 300 ms, which a busy machine may let a live process sleep through.
    until(cx, "it hangs, waiting for Git", |_| beating(&mine) == mine);
    (history, mine)
}

#[gpui::test]
fn closing_the_screen_kills_the_read_of_the_row(cx: &mut TestAppContext) {
    let (rig, cx) = edited(cx, "stop-close");
    let (_history, mine) = reading(&rig, cx);
    cx.simulate_keystrokes("escape");
    assert!(!rig.world.main.read_with(cx, |m, _| m.has_history()));
    assert!(
        wait_until_none_beats(cx, &rig.world, "cat-file"),
        "a cat-file process still runs"
    );
    assert!(beating(&mine).is_empty());
}

#[gpui::test]
fn selecting_another_row_kills_the_read_of_the_row(cx: &mut TestAppContext) {
    let (rig, cx) = edited(cx, "stop-select");
    let (history, mine) = reading(&rig, cx);
    let first = rig.world.commits.main[0];
    cx.update(|window, app| history.update(app, |h, cx| h.select_commit(first, window, cx)));
    until(cx, "the row's read to stop", |_| beating(&mine).is_empty());
}

#[gpui::test]
fn closing_the_tab_kills_the_read_of_the_row(cx: &mut TestAppContext) {
    let (rig, cx) = edited(cx, "stop-tab");
    let (_history, mine) = reading(&rig, cx);
    cx.dispatch_action(gitmedussa::CloseTab);
    cx.run_until_parked();
    assert!(wait_until_none_beats(cx, &rig.world, "cat-file"));
    assert!(beating(&mine).is_empty());
}

#[gpui::test]
fn replacing_the_screen_kills_the_read_of_the_row(cx: &mut TestAppContext) {
    let (rig, cx) = edited(cx, "stop-replace");
    let (_history, mine) = reading(&rig, cx);
    // A new screen of the same page: the old one ends its runs first.
    show(&rig.world, cx, rig.world.commits.main[1]);
    until(cx, "the old read to stop", |_| beating(&mine).is_empty());
}

#[gpui::test]
fn a_stop_that_comes_while_the_read_is_starting_leaves_no_process(cx: &mut TestAppContext) {
    // The row's read starts with two short `git` runs, and only then its object reader's
    // request: a stop in that time has no request to cancel, and must still keep the request
    // from starting a process that would wait for ever.
    let (rig, cx) = edited(cx, "stop-early");
    rig.wait_for_status(cx);
    show(&rig.world, cx, rig.world.commits.main[0]);
    let history = rig.history(cx).expect("open");
    until(cx, "the row", |cx| {
        history.read_with(cx, |h, _| h.model().extra().is_some())
    });
    let first = rig.world.commits.main[0];
    for _ in 0..25 {
        cx.update(|window, app| history.update(app, |h, cx| h.select_extra(window, cx)));
        cx.run_until_parked();
        // Right away, before the runs of the read can have ended.
        cx.update(|window, app| history.update(app, |h, cx| h.select_commit(first, window, cx)));
        cx.run_until_parked();
    }
    cx.simulate_keystrokes("escape");
    settle(cx, 500);
    assert!(
        wait_until_none_beats(cx, &rig.world, "cat-file"),
        "a cat-file process of a stopped read is still waiting for Git"
    );
}
