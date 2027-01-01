//! The File view really stops its `git` processes, not only its channels, with the real `git`
//! and the stand-in that makes one command hang (see `history_window`). The processes are found
//! by the files they beat, so these tests run on Windows too.
//!
//! A blame run is stopped by closing the screen, by selecting another row, by showing the Diff
//! side, by turning blame off, by the Stop button and by a change of a switch. The reader of the
//! text (`cat-file`) goes with the screen. With no hang, blame of the real file ends and fills
//! the gutter.

mod history_window;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use gitmedussa::{BlameStatus, FileShown, ViewKind, bind_file_view_keys, file_source_with_git};
use gpui::Modifiers;
use history_window::*;

fn open_files<'a>(
    cx: &'a mut gpui::TestAppContext,
    test: &str,
    mode: &str,
) -> (World, &'a mut VisualTestContext) {
    let (world, cx) = open(cx, test, mode, Head::Unknown);
    let program = world
        .dir
        .tools()
        .join(if cfg!(windows) { "git.exe" } else { "git" });
    world.main.update(cx, |main, _| {
        main.set_file_view_source(file_source_with_git(program))
    });
    cx.update(|_, app| bind_file_view_keys(app));
    (world, cx)
}

fn show_file(world: &World, cx: &mut VisualTestContext) {
    let start = world.commits.main[0];
    let opened = cx.update(|window, app| {
        world.main.update(app, |main, cx| {
            main.open_file_history(b"notes.txt", start, ViewKind::File, window, cx)
        })
    });
    assert!(opened);
    cx.run_until_parked();
}

fn view(world: &World, cx: &mut VisualTestContext) -> gpui::Entity<gitmedussa::FileView> {
    world
        .main
        .read_with(cx, |m, _| m.history_file_view())
        .expect("the File view")
}

fn wait_for_text(world: &World, cx: &mut VisualTestContext) {
    let view = view(world, cx);
    poll(cx, "the text", |cx| {
        matches!(view.read_with(cx, |v, _| v.shown()), FileShown::Text { .. })
    });
}

#[gpui::test]
fn the_text_and_the_blame_of_a_real_file_are_shown(cx: &mut gpui::TestAppContext) {
    let (world, cx) = open_files(cx, "real", "none");
    show_file(&world, cx);
    wait_for_text(&world, cx);
    let view = view(&world, cx);
    view.update(cx, |v, cx| {
        v.record_painted(true);
        v.set_blame(true, cx)
    });
    poll(cx, "the blame", |cx| {
        view.read_with(cx, |v, _| v.blame_status()) == BlameStatus::Done
    });
    let painted = view.read_with(cx, |v, _| v.painted().clone());
    assert_eq!(painted.len(), 1);
    assert_eq!(painted[0].text, "version 4");
    let gutter = painted[0].gutter.clone().expect("an entry");
    assert_eq!(gutter.author, "Test");
    assert_eq!(gutter.short, world.commits.main[0].short_hex(7).to_string());
}

#[gpui::test]
fn closing_the_screen_kills_the_blame_run(cx: &mut gpui::TestAppContext) {
    let (world, cx) = open_files(cx, "close-blame", "hang-blame");
    show_file(&world, cx);
    wait_for_text(&world, cx);
    view(&world, cx).update(cx, |v, cx| v.set_blame(true, cx));
    wait_until_beating(cx, &world, "blame", 1);
    cx.simulate_keystrokes("escape");
    assert!(!world.main.read_with(cx, |m, _| m.has_history()));
    assert!(
        wait_until_none_beats(cx, &world, "blame"),
        "a blame process still runs"
    );
}

#[gpui::test]
fn closing_the_tab_kills_the_blame_run(cx: &mut gpui::TestAppContext) {
    let (world, cx) = open_files(cx, "tab-blame", "hang-blame");
    show_file(&world, cx);
    wait_for_text(&world, cx);
    view(&world, cx).update(cx, |v, cx| v.set_blame(true, cx));
    wait_until_beating(cx, &world, "blame", 1);
    cx.dispatch_action(gitmedussa::CloseTab);
    cx.run_until_parked();
    assert!(wait_until_none_beats(cx, &world, "blame"));
}

#[gpui::test]
fn selecting_another_row_kills_the_blame_run(cx: &mut gpui::TestAppContext) {
    let (world, cx) = open_files(cx, "select-blame", "hang-blame");
    show_file(&world, cx);
    wait_for_text(&world, cx);
    let history = world.main.read_with(cx, |m, _| m.history_view()).unwrap();
    poll(cx, "the rows", |cx| {
        history.read_with(cx, |h, _| h.model().row_count()) == 4
    });
    view(&world, cx).update(cx, |v, cx| v.set_blame(true, cx));
    wait_until_beating(cx, &world, "blame", 1);
    let selector: &'static str =
        Box::leak(format!("history-row-{}", world.commits.main[1]).into_boxed_str());
    let at = cx
        .debug_bounds(selector)
        .expect("the row is drawn")
        .center();
    cx.simulate_click(at, Modifiers::none());
    wait_for(cx, "the run to be killed", || {
        beating(&beat_files(&world.dir, "blame")).is_empty()
    });
    // The new text is shown, and the new run waits for its settle time (this window's clock is
    // not advanced): no process runs.
    assert!(wait_until_none_beats(cx, &world, "blame"));
}

#[gpui::test]
fn showing_the_diff_side_turning_blame_off_and_stop_each_kill_the_run(
    cx: &mut gpui::TestAppContext,
) {
    let (world, cx) = open_files(cx, "three", "hang-blame");
    show_file(&world, cx);
    wait_for_text(&world, cx);
    let view = view(&world, cx);
    let history = world.main.read_with(cx, |m, _| m.history_view()).unwrap();

    view.update(cx, |v, cx| v.set_blame(true, cx));
    wait_until_beating(cx, &world, "blame", 1);
    history.update(cx, |h, cx| h.set_view_kind(ViewKind::Diff, cx));
    assert!(wait_until_none_beats(cx, &world, "blame"), "the Diff side");

    history.update(cx, |h, cx| h.set_view_kind(ViewKind::File, cx));
    wait_for_text(&world, cx);
    // The window's clock is a fake one: the settle time passes when it is told to.
    cx.advance_clock(gitmedussa::SELECTION_SETTLE);
    wait_for(cx, "a second blame run", || {
        beat_files(&world.dir, "blame").len() >= 2
    });
    wait_until_beating(cx, &world, "blame", 1);
    view.update(cx, |v, cx| v.set_blame(false, cx));
    assert!(wait_until_none_beats(cx, &world, "blame"), "blame off");

    view.update(cx, |v, cx| v.set_blame(true, cx));
    wait_for(cx, "a third run", || {
        beat_files(&world.dir, "blame").len() >= 3
    });
    wait_until_beating(cx, &world, "blame", 1);
    click(cx, "file-blame-stop");
    assert!(wait_until_none_beats(cx, &world, "blame"), "Stop");
}

#[gpui::test]
fn changing_a_switch_replaces_the_run_and_leaves_one_process(cx: &mut gpui::TestAppContext) {
    let (world, cx) = open_files(cx, "switch", "hang-blame");
    show_file(&world, cx);
    wait_for_text(&world, cx);
    let view = view(&world, cx);
    view.update(cx, |v, cx| v.set_blame(true, cx));
    wait_until_beating(cx, &world, "blame", 1);
    view.update(cx, |v, cx| v.set_moved(true, cx));
    wait_for(cx, "the new run", || {
        beat_files(&world.dir, "blame").len() >= 2
    });
    wait_for(cx, "the old run to stop", || {
        beating(&beat_files(&world.dir, "blame")).len() == 1
    });
    assert!(runs(&world).contains(" -M"), "{}", runs(&world));
    cx.simulate_keystrokes("escape");
    assert!(wait_until_none_beats(cx, &world, "blame"));
}

#[gpui::test]
fn closing_the_screen_kills_a_text_read_that_hangs(cx: &mut gpui::TestAppContext) {
    let (world, cx) = open_files(cx, "close-text", "hang-cat-file");
    show_file(&world, cx);
    wait_until_beating(cx, &world, "cat-file", 1);
    cx.simulate_keystrokes("escape");
    assert!(
        wait_until_none_beats(cx, &world, "cat-file"),
        "a cat-file process still runs after closing"
    );
}

/// A window whose File view runs the stand-in (in `mode`) and whose history screen runs the
/// real `git`, so that a hanging `cat-file` can only be the File view's.
fn open_with_real_history<'a>(
    cx: &'a mut gpui::TestAppContext,
    test: &str,
    mode: &str,
) -> (World, &'a mut VisualTestContext) {
    let (world, cx) = open_files(cx, test, mode);
    world.main.update(cx, |main, _| {
        main.set_history_source(gitmedussa::source_with_git(real_git()))
    });
    (world, cx)
}

#[gpui::test]
fn no_reader_of_the_file_view_lives_in_the_diff_view(cx: &mut gpui::TestAppContext) {
    let (world, cx) = open_with_real_history(cx, "reader", "hang-cat-file");
    let start = world.commits.main[0];
    let opened = cx.update(|window, app| {
        world.main.update(app, |main, cx| {
            main.open_file_history(b"notes.txt", start, ViewKind::Diff, window, cx)
        })
    });
    assert!(opened);
    let history = world.main.read_with(cx, |m, _| m.history_view()).unwrap();
    poll(cx, "the rows", |cx| {
        history.read_with(cx, |h, _| h.model().row_count()) == 4
    });
    settle(cx, 300);
    assert!(
        beat_files(&world.dir, "cat-file").is_empty(),
        "opened in the Diff view: no reader was made"
    );
    // The File side starts one (it hangs, which is the point)...
    history.update(cx, |h, cx| h.set_view_kind(ViewKind::File, cx));
    wait_until_beating(cx, &world, "cat-file", 1);
    // ...and leaving it kills it.
    history.update(cx, |h, cx| h.set_view_kind(ViewKind::Diff, cx));
    assert!(
        wait_until_none_beats(cx, &world, "cat-file"),
        "the reader of the File view lives on in the Diff view"
    );
    // Back in the File view a new one starts.
    history.update(cx, |h, cx| h.set_view_kind(ViewKind::File, cx));
    wait_until_beating(cx, &world, "cat-file", 1);
    cx.simulate_keystrokes("escape");
    assert!(wait_until_none_beats(cx, &world, "cat-file"));
}
