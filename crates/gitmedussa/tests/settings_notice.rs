//! A settings file that could not be read at start: the notice the person sees, on the welcome
//! screen and over a repository, that it does not block and can be dismissed, and what the
//! window then writes. Every test has a settings folder of its own in the temporary folder.

mod common;
mod session_common;
mod tabs_common;
#[path = "common/visual.rs"]
mod visual;

use gitmedussa::{StartState, SAVE_PAUSE};
use gitmedussa_core::settings::SaveOutcome;
use gpui::{Modifiers, TestAppContext};
use session_common::*;
use std::sync::atomic::AtomicUsize;
use std::sync::Arc;
use std::time::Duration;
use tabs_common::{open_start, Rig};

/// Gives the window the store on `dir` and a counting writer: how many writes were started.
fn attach(rig: &mut Rig<'_>, dir: &TempDir) -> Arc<AtomicUsize> {
    let (writer, count) = counting_writer();
    let store = dir.store();
    rig.main.update_in(rig.cx, |m, window, cx| {
        m.attach_settings_with(store, writer, window, cx)
    });
    rig.cx.run_until_parked();
    count
}

fn pass_the_pause(rig: &mut Rig<'_>) {
    rig.cx.advance_clock(SAVE_PAUSE + Duration::from_millis(1));
    rig.cx.run_until_parked();
}

fn drawn(rig: &mut Rig<'_>, selector: &'static str) -> bool {
    rig.cx.debug_bounds(selector).is_some()
}

fn notice(rig: &mut Rig<'_>) -> Option<String> {
    rig.main
        .read_with(rig.cx, |m, _| m.settings_notice().map(str::to_owned))
}

/// A file that no settings reader understands.
const GARBAGE: &[u8] = b"\xff\xfe not a settings file \x00";

fn backups(dir: &TempDir) -> Vec<String> {
    std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("settings.txt.unreadable-"))
        .collect()
}

#[gpui::test]
fn an_unreadable_file_gives_a_notice_on_the_welcome_screen_with_the_backup_name(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("notice-welcome");
    std::fs::write(dir.file(), GARBAGE).unwrap();
    let mut rig = open_start(cx, false, StartState::Welcome);
    assert!(!drawn(&mut rig, "settings-notice"));
    attach(&mut rig, &dir);
    let kept = backups(&dir);
    assert_eq!(kept.len(), 1);
    let text = notice(&mut rig).expect("a notice");
    assert_eq!(
        text,
        format!(
            "The settings file could not be read. It was kept as {} and the defaults are used.",
            kept[0]
        )
    );
    assert!(
        !text.contains(dir.path().to_str().unwrap()),
        "the name only, never the path"
    );
    assert!(drawn(&mut rig, "settings-notice"));
}

#[gpui::test]
fn the_notice_does_not_block_and_is_dismissed_by_a_click(cx: &mut TestAppContext) {
    let dir = TempDir::new("notice-dismiss");
    std::fs::write(dir.file(), GARBAGE).unwrap();
    let mut rig = open_start(cx, false, StartState::Welcome);
    let before = rig.cx.debug_bounds("centre-slot").unwrap();
    attach(&mut rig, &dir);
    let strip = rig.cx.debug_bounds("settings-notice").unwrap();
    let after = rig.cx.debug_bounds("centre-slot").unwrap();
    assert!(
        strip.bottom() <= after.top() + gpui::px(1.),
        "above the centre"
    );
    assert_eq!(
        after.size.width, before.size.width,
        "the centre keeps its width"
    );
    // Dismiss with a click on its close button.
    let at = rig
        .cx
        .debug_bounds("settings-notice-dismiss")
        .unwrap()
        .center();
    rig.cx.simulate_click(at, Modifiers::none());
    rig.cx.run_until_parked();
    assert!(!drawn(&mut rig, "settings-notice"));
    assert_eq!(notice(&mut rig), None);
    // It does not come back by itself.
    pass_the_pause(&mut rig);
    assert!(!drawn(&mut rig, "settings-notice"));
}

#[gpui::test]
fn the_notice_is_shown_over_a_repository_too(cx: &mut TestAppContext) {
    let dir = TempDir::new("notice-repo");
    std::fs::write(dir.file(), GARBAGE).unwrap();
    let mut rig = open_start(cx, false, StartState::Repository(folder("a")));
    attach(&mut rig, &dir);
    assert!(drawn(&mut rig, "settings-notice"));
}

#[gpui::test]
fn a_first_start_and_a_good_file_give_no_notice(cx: &mut TestAppContext) {
    // No file: a first start.
    let dir = TempDir::new("notice-first");
    let mut rig = open_start(cx, false, StartState::Welcome);
    attach(&mut rig, &dir);
    assert_eq!(notice(&mut rig), None);
    assert!(!drawn(&mut rig, "settings-notice"));
    assert!(backups(&dir).is_empty());
}

#[gpui::test]
fn a_good_file_and_an_empty_one_give_no_notice_and_are_not_moved(cx: &mut TestAppContext) {
    for (name, text) in [
        (
            "good",
            "gitmedussa-settings 1\ntab = projects/a\nfuture = 1\n",
        ),
        ("empty", ""),
    ] {
        let dir = TempDir::new(name);
        std::fs::write(dir.file(), text).unwrap();
        let mut rig = open_start(cx, false, StartState::Welcome);
        attach(&mut rig, &dir);
        assert_eq!(notice(&mut rig), None, "{name}");
        assert!(backups(&dir).is_empty(), "{name}");
        assert_eq!(dir.text(), text, "{name}");
    }
}

#[gpui::test]
fn after_the_backup_the_window_writes_new_settings_and_the_next_start_is_silent(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("notice-then-write");
    std::fs::write(dir.file(), GARBAGE).unwrap();
    let mut rig = open_start(cx, false, StartState::Welcome);
    attach(&mut rig, &dir);
    rig.open_folder(&folder("a"));
    pass_the_pause(&mut rig);
    assert!(dir.text().contains("tab = projects"), "{}", dir.text());
    let kept = backups(&dir);
    assert_eq!(kept.len(), 1);
    // The next start: a good file, no notice, no second backup.
    let mut next = dir.store();
    assert!(next.take_notices().is_empty());
    assert_eq!(next.settings().tabs.tabs(), [folder("a")]);
    assert_eq!(backups(&dir), kept);
}

#[gpui::test]
fn a_file_that_cannot_be_opened_is_left_alone_and_no_write_is_ever_started(
    cx: &mut TestAppContext,
) {
    // A folder in the place of the file cannot be opened as a file, on both systems.
    let dir = TempDir::new("notice-left");
    std::fs::create_dir(dir.file()).unwrap();
    let mut rig = open_start(cx, false, StartState::Welcome);
    let writes_made = attach(&mut rig, &dir);
    let text = notice(&mut rig).expect("a notice");
    assert!(text.contains("not saved in this session"), "{text}");
    rig.open_folder(&folder("a"));
    pass_the_pause(&mut rig);
    rig.open_folder(&folder("b"));
    pass_the_pause(&mut rig);
    assert_eq!(
        writes(&writes_made),
        0,
        "no write was started after a tab event"
    );
    // The quit: the last state is not written either.
    let outcome = rig.main.update(rig.cx, |m, cx| m.save_settings_now(cx));
    assert_eq!(outcome, Some(SaveOutcome::Kept));
    assert_eq!(writes(&writes_made), 0);
    assert!(dir.file().is_dir(), "nothing was written over it");
    assert!(backups(&dir).is_empty());
    let names: Vec<_> = std::fs::read_dir(dir.path()).unwrap().collect();
    assert_eq!(names.len(), 1, "no temporary file was made either");
}
