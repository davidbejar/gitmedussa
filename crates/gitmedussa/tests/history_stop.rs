//! The history screen really stops its `git` processes, not only its channels. The stand-in `git`
//! is the real Git except for one command, which it replaces with a process that beats a file of
//! its own for as long as it lives (see `history_window`). The stand-in is a Rust program and the
//! processes are found by their beat files, so these tests run on Windows too.
//!
//! The tests close the screen, replace it and close its tab, and select another row while a read
//! is in flight, and then look for a beating process.

mod history_window;
#[path = "common/visual.rs"]
mod visual;

use gitmedussa::CloseTab;
use gpui::{Modifiers, TestAppContext};
use history_window::*;
use std::time::Duration;

#[gpui::test]
fn closing_the_history_kills_the_log_run(cx: &mut TestAppContext) {
    let (world, cx) = open(cx, "close", "hang-log", Head::Unknown);
    show(&world, cx, world.commits.main[0]);
    wait_until_beating(cx, &world, "log", 1);
    cx.simulate_keystrokes("escape");
    assert!(!world.main.read_with(cx, |m, _| m.has_history()));
    assert!(
        wait_until_none_beats(cx, &world, "log"),
        "a log process still runs"
    );
}

#[gpui::test]
fn replacing_the_history_kills_the_old_run(cx: &mut TestAppContext) {
    let (world, cx) = open(cx, "replace", "hang-log", Head::Unknown);
    show(&world, cx, world.commits.main[0]);
    wait_until_beating(cx, &world, "log", 1);
    show(&world, cx, world.commits.main[1]);
    wait_until_beating(cx, &world, "log", 1);
    // Only the new run is left.
    wait_for(cx, "the old run to end", || {
        beating(&beat_files(&world.dir, "log")).len() == 1
    });
    cx.dispatch_action(CloseTab);
    cx.run_until_parked();
    assert!(
        wait_until_none_beats(cx, &world, "log"),
        "closing the tab left a log process"
    );
}

#[gpui::test]
fn closing_the_tab_kills_the_log_run(cx: &mut TestAppContext) {
    let (world, cx) = open(cx, "tab", "hang-log", Head::Unknown);
    show(&world, cx, world.commits.main[0]);
    wait_until_beating(cx, &world, "log", 1);
    cx.dispatch_action(CloseTab);
    cx.run_until_parked();
    assert!(wait_until_none_beats(cx, &world, "log"));
}

#[gpui::test]
fn selecting_another_row_stops_the_read_of_the_one_before(cx: &mut TestAppContext) {
    let (world, cx) = open(cx, "select", "hang-cat-file", Head::Unknown);
    show(&world, cx, world.commits.main[0]);
    // The real log fills the list; the first row is selected and its trees are asked for.
    wait_until_beating(cx, &world, "cat-file", 1);
    let history = world.main.read_with(cx, |m, _| m.history_view()).unwrap();
    assert_eq!(history.read_with(cx, |h, _| h.model().row_count()), 4);
    let before = beat_files(&world.dir, "cat-file");
    let selector: &'static str =
        Box::leak(format!("history-row-{}", world.commits.main[1]).into_boxed_str());
    let at = cx
        .debug_bounds(selector)
        .expect("the row is drawn")
        .center();
    cx.simulate_click(at, Modifiers::none());
    // A new read starts and the one before it is killed: one beating process at a time.
    wait_for(cx, "the new read", || {
        beat_files(&world.dir, "cat-file").len() > before.len()
    });
    wait_for(cx, "the old read to stop", || {
        beating(&beat_files(&world.dir, "cat-file")).len() == 1
    });
    cx.simulate_keystrokes("escape");
    assert!(
        wait_until_none_beats(cx, &world, "cat-file"),
        "a cat-file process still runs after closing"
    );
}

#[gpui::test]
fn closing_the_history_during_the_ancestor_check_kills_it(cx: &mut TestAppContext) {
    let (world, cx) = open(cx, "merge-base", "hang-merge-base", Head::Branch(0));
    show(&world, cx, world.commits.main[2]);
    wait_until_beating(cx, &world, "merge-base", 1);
    cx.simulate_keystrokes("escape");
    assert!(
        wait_until_none_beats(cx, &world, "merge-base"),
        "the ancestor check was left running"
    );
}

/// Selects the four rows in turn, 30 times, 10 ms apart, with the stand-in answering each read
/// after 30 ms; returns how many `cat-file` processes were started.
fn quick_selections(
    cx: &mut TestAppContext,
    test: &str,
    stalled_after: Duration,
    enough: impl Fn(usize) -> bool,
) -> usize {
    let (world, cx) = open_with_stall(
        cx,
        test,
        "slow-cat-file",
        Head::Unknown,
        Some(stalled_after),
    );
    show(&world, cx, world.commits.main[0]);
    let history = world.main.read_with(cx, |m, _| m.history_view()).unwrap();
    let mut rows = 0;
    while rows < 4 {
        wait_for(cx, "a row", || true);
        rows = history.read_with(cx, |h, _| h.model().row_count());
        std::thread::sleep(Duration::from_millis(20));
    }
    wait_for(cx, "the first read to start", || spawns(&world) >= 1);
    // At least 30 selections; then, if `enough` is not true yet, more (up to a minute): a slow
    // machine starts a new process late, and the count must not depend on how late.
    let end = std::time::Instant::now() + Duration::from_secs(60);
    let mut n = 0usize;
    while n < 30 || (!enough(spawns(&world)) && std::time::Instant::now() < end) {
        let id = world.commits.main[n % 4];
        cx.update(|window, app| history.update(app, |h, cx| h.select_commit(id, window, cx)));
        std::thread::sleep(Duration::from_millis(10));
        cx.run_until_parked();
        n += 1;
    }
    spawns(&world)
}

#[gpui::test]
fn quick_selections_do_not_restart_the_object_reader_each_time(cx: &mut TestAppContext) {
    // No read can count as stalled with this limit, however loaded the machine is, so the one
    // `cat-file` must serve all 30 selections (30 before the change). The old read's answer is
    // still never shown.
    let spawned = quick_selections(cx, "quick", Duration::from_secs(3600), |_| true);
    assert_eq!(spawned, 1, "{spawned} cat-file processes for 30 selections");
}

#[gpui::test]
fn a_stalled_read_is_cut_short_and_replaced(cx: &mut TestAppContext) {
    // The stand-in never answers, so the first read hangs. The limit is above the time a
    // process takes to start on Windows, so a process is never cut short before it is running
    // (with no time allowed, the next selection killed each new `cat-file` before the stand-in
    // had written anything, on a slow start). Once the limit has passed, the next selection cuts
    // the hung read short and a second process starts: two beat files have then existed.
    let (world, cx) = open_with_stall(
        cx,
        "stalled",
        "hang-cat-file",
        Head::Unknown,
        Some(Duration::from_millis(300)),
    );
    show(&world, cx, world.commits.main[0]);
    wait_until_beating(cx, &world, "cat-file", 1);
    let history = world.main.read_with(cx, |m, _| m.history_view()).unwrap();
    let mut n = 0usize;
    poll(cx, "the hung read to be cut short and replaced", |cx| {
        n += 1;
        let id = world.commits.main[n % 4];
        cx.update(|window, app| history.update(app, |h, cx| h.select_commit(id, window, cx)));
        beat_files(&world.dir, "cat-file").len() >= 2
    });
}
