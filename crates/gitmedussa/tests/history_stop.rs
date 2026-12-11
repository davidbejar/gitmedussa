//! The history screen really stops its `git` processes, not only its channels. The stand-in `git`
//! is the real Git except for one command, which it replaces with a process that beats a file of
//! its own for as long as it lives (see `history_window`). The stand-in is a Rust program and the
//! processes are found by their beat files, so these tests run on Windows too.
//!
//! The tests close the screen, replace it and close its tab, and select another row while a read
//! is in flight, and then look for a beating process.

mod history_window;

use gitmedussa::CloseTab;
use gpui::{Modifiers, TestAppContext};
use history_window::*;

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

#[gpui::test]
fn quick_selections_do_not_restart_the_object_reader_each_time(cx: &mut TestAppContext) {
    // Each read takes 30 ms in this stand-in. A new selection every 10 ms must leave a read that
    // is still healthy alone (as the details worker does): killing it would start a new
    // `cat-file` for every selection. The old read's answer is still never shown.
    let (world, cx) = open(cx, "quick", "slow-cat-file", Head::Unknown);
    show(&world, cx, world.commits.main[0]);
    let history = world.main.read_with(cx, |m, _| m.history_view()).unwrap();
    let mut rows = 0;
    while rows < 4 {
        wait_for(cx, "a row", || true);
        rows = history.read_with(cx, |h, _| h.model().row_count());
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    wait_for(cx, "the first read to start", || spawns(&world) >= 1);
    for n in 0..30usize {
        let id = world.commits.main[n % 4];
        cx.update(|window, app| history.update(app, |h, cx| h.select_commit(id, window, cx)));
        std::thread::sleep(std::time::Duration::from_millis(10));
        cx.run_until_parked();
    }
    // About one on a quiet machine (30 before the change). A loaded machine delays a read past
    // the 100 ms limit now and then, and that one is cut short; a third of the selections is far
    // from "one process each".
    assert!(
        spawns(&world) <= 10,
        "{} cat-file processes for 30 selections",
        spawns(&world)
    );
}
