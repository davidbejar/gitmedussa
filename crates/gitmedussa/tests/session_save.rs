//! Saving: what is written, when, and what is never written. Every test has a settings folder of
//! its own in the temporary folder and counts the writes through the window's writer seam.

mod common;
mod session_common;
mod tabs_common;
#[path = "common/visual.rs"]
mod visual;

use gitmedussa::{DiffMode, FileLayout, Remembered, SAVE_PAUSE, StartState};
use gitmedussa_core::panel::{FoldKey, Section};
use gitmedussa_core::settings::{
    DiffModeSetting, FileLayoutSetting, SaveOutcome, Settings, SettingsStore, lexical_id,
};
use gpui::TestAppContext;
use session_common::*;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;
use std::time::Duration;
use tabs_common::{Rig, open_start};

fn start_from(store: &SettingsStore) -> StartState {
    StartState::Restored(Box::new(Remembered::new(store.settings(), None)))
}

/// Gives the window the store and a counting writer.
fn attach(rig: &mut Rig<'_>, store: SettingsStore) -> Arc<AtomicUsize> {
    let (writer, count) = counting_writer();
    rig.main.update_in(rig.cx, |m, window, cx| {
        m.attach_settings_with(store, writer, window, cx)
    });
    rig.cx.run_until_parked();
    count
}

/// Lets the pause that follows a change pass, and what it starts run.
fn pass_the_pause(rig: &mut Rig<'_>) {
    rig.cx.advance_clock(SAVE_PAUSE + Duration::from_millis(1));
    rig.cx.run_until_parked();
}

fn saved(dir: &TempDir) -> Settings {
    Settings::parse(&std::fs::read(dir.file()).expect("a settings file")).settings
}

fn save_now(rig: &mut Rig<'_>) -> Option<SaveOutcome> {
    rig.main.update(rig.cx, |m, cx| m.save_settings_now(cx))
}

#[gpui::test]
fn many_tab_events_in_a_row_make_one_write_after_the_pause(cx: &mut TestAppContext) {
    let dir = TempDir::new("burst");
    let mut rig = open_start(cx, false, StartState::Welcome);
    let writes_made = attach(&mut rig, dir.store());
    for name in ["a", "b", "c", "d", "e"] {
        rig.open_folder(&folder(name));
    }
    assert_eq!(
        writes(&writes_made),
        0,
        "nothing is written before the pause"
    );
    assert!(!dir.file().exists());
    pass_the_pause(&mut rig);
    assert_eq!(writes(&writes_made), 1, "one write for the whole burst");
    let file = saved(&dir);
    assert_eq!(
        file.tabs.tabs(),
        ["a", "b", "c", "d", "e"].map(folder),
        "the tabs in order"
    );
    assert_eq!(file.tabs.active(), Some(4));
}

#[gpui::test]
fn a_later_change_is_one_more_write_and_no_change_is_none(cx: &mut TestAppContext) {
    let dir = TempDir::new("later");
    let mut rig = open_start(cx, false, StartState::Welcome);
    let writes_made = attach(&mut rig, dir.store());
    rig.open_folder(&folder("a"));
    rig.open_folder(&folder("b"));
    pass_the_pause(&mut rig);
    assert_eq!(writes(&writes_made), 1);
    pass_the_pause(&mut rig);
    assert_eq!(
        writes(&writes_made),
        1,
        "nothing changed, nothing is written"
    );
    let a = rig.ids()[0];
    rig.close(a);
    pass_the_pause(&mut rig);
    assert_eq!(writes(&writes_made), 2);
    let file = saved(&dir);
    assert_eq!(file.tabs.tabs(), [folder("b")]);
    assert_eq!(
        file.tabs.recents(),
        [folder("a")],
        "a closed tab is a recent"
    );
}

#[gpui::test]
fn a_start_that_changes_nothing_writes_nothing(cx: &mut TestAppContext) {
    let dir = TempDir::new("quiet");
    {
        let mut store = dir.store();
        store.update(|s| *s = settings(&["a", "b"], 1, &["old"]));
        store.save().unwrap();
    }
    let before = std::fs::read(dir.file()).unwrap();
    let store = dir.store();
    let mut rig = open_start(cx, false, start_from(&store));
    let writes_made = attach(&mut rig, store);
    // Look at the other tab and come back: the same state in the end.
    let ids = rig.ids();
    rig.select(ids[0]);
    rig.select(ids[1]);
    pass_the_pause(&mut rig);
    assert_eq!(writes(&writes_made), 0);
    assert_eq!(save_now(&mut rig), Some(SaveOutcome::Unchanged));
    assert_eq!(std::fs::read(dir.file()).unwrap(), before);
}

#[gpui::test]
fn the_quit_writes_the_last_state_without_waiting_for_the_pause(cx: &mut TestAppContext) {
    let dir = TempDir::new("quit");
    let mut rig = open_start(cx, false, StartState::Welcome);
    let writes_made = attach(&mut rig, dir.store());
    rig.open_folder(&folder("a"));
    assert_eq!(save_now(&mut rig), Some(SaveOutcome::Written));
    assert_eq!(saved(&dir).tabs.tabs(), [folder("a")]);
    pass_the_pause(&mut rig);
    assert_eq!(
        writes(&writes_made),
        0,
        "the pause finds nothing left to write"
    );
}

#[gpui::test]
fn a_file_of_a_newer_version_is_never_written_over(cx: &mut TestAppContext) {
    let dir = TempDir::new("newer");
    let original = "gitmedussa-settings 9\ntab = projects/a\nactive = 0\nfuture = yes\n";
    std::fs::write(dir.file(), original).unwrap();
    let store = dir.store();
    let mut rig = open_start(cx, false, start_from(&store));
    assert_eq!(
        rig.titles(),
        [("a".to_string(), true)],
        "read as far as it is understood"
    );
    let writes_made = attach(&mut rig, store);
    rig.open_folder(&folder("b"));
    pass_the_pause(&mut rig);
    assert_eq!(save_now(&mut rig), Some(SaveOutcome::Kept));
    assert_eq!(writes(&writes_made), 0);
    assert_eq!(dir.text(), original);
}

#[gpui::test]
fn a_damaged_file_starts_with_the_defaults_is_kept_aside_and_the_next_save_makes_a_new_one(
    cx: &mut TestAppContext,
) {
    let dir = TempDir::new("damaged");
    let damaged = b"\xff\xfe not a settings file \x00\x01";
    std::fs::write(dir.file(), damaged).unwrap();
    let store = dir.store();
    let mut rig = open_start(cx, false, start_from(&store));
    assert!(rig.titles().is_empty(), "the welcome screen");
    let writes_made = attach(&mut rig, store);
    rig.open_folder(&folder("a"));
    pass_the_pause(&mut rig);
    assert_eq!(writes(&writes_made), 1);
    assert_eq!(saved(&dir).tabs.tabs(), [folder("a")]);
    let kept: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|path| path != &dir.file())
        .collect();
    assert_eq!(kept.len(), 1, "the damaged file is kept");
    assert_eq!(std::fs::read(&kept[0]).unwrap(), damaged);
}

#[gpui::test]
fn a_write_that_fails_is_not_tried_again_until_something_changes(cx: &mut TestAppContext) {
    let dir = TempDir::new("failing");
    // The "folder" is a file: nothing can be written inside it.
    let blocker = dir.path().join("blocker");
    std::fs::write(&blocker, b"x").unwrap();
    let mut rig = open_start(cx, false, StartState::Welcome);
    let writes_made = attach(&mut rig, SettingsStore::open(Some(blocker.join("inner"))));
    rig.open_folder(&folder("a"));
    pass_the_pause(&mut rig);
    assert_eq!(writes(&writes_made), 1);
    pass_the_pause(&mut rig);
    pass_the_pause(&mut rig);
    assert_eq!(writes(&writes_made), 1, "no loop");
    rig.open_folder(&folder("b"));
    pass_the_pause(&mut rig);
    assert_eq!(writes(&writes_made), 2, "a change tries again");
}

#[gpui::test]
fn without_a_store_nothing_is_written_and_the_snapshot_still_works(cx: &mut TestAppContext) {
    let dir = TempDir::new("nostore");
    let mut rig = open_start(cx, false, StartState::Welcome);
    rig.open_folder(&folder("a"));
    rig.open_folder(&folder("b"));
    pass_the_pause(&mut rig);
    assert_eq!(save_now(&mut rig), None);
    assert!(!dir.file().exists());
    let snapshot = rig.main.read_with(rig.cx, |m, cx| m.settings_snapshot(cx));
    assert_eq!(snapshot.tabs.tabs(), [folder("a"), folder("b")]);
    assert_eq!(snapshot.tabs.active(), Some(1));
}

#[gpui::test]
fn the_snapshot_has_the_tabs_the_active_one_the_recents_and_the_folds(cx: &mut TestAppContext) {
    let mut saved_settings = settings(&["one", "two"], 0, &["old"]);
    saved_settings.set_folds(
        &folder("two"),
        vec![(FoldKey::Section(Section::Tags), true)],
        |path: &Path| lexical_id(path),
    );
    let mut rig = open_start(
        cx,
        false,
        StartState::Restored(Box::new(Remembered::new(&saved_settings, None))),
    );
    let ids = rig.ids();
    rig.select(ids[1]);
    let snapshot = rig.main.read_with(rig.cx, |m, cx| m.settings_snapshot(cx));
    assert_eq!(snapshot.tabs.tabs(), [folder("one"), folder("two")]);
    assert_eq!(snapshot.tabs.active(), Some(1));
    assert_eq!(snapshot.tabs.recents(), [folder("old")]);
    assert_eq!(snapshot.fold_repos().len(), 1);
    assert_eq!(snapshot.fold_repos()[0].repo, folder("two"));
    assert_eq!(
        snapshot.fold_repos()[0].folds,
        [(FoldKey::Section(Section::Tags), true)]
    );
}

#[gpui::test]
fn the_view_choices_make_the_round_trip_through_a_real_file(cx: &mut TestAppContext) {
    let dir = TempDir::new("roundtrip");
    let mut first = settings(&["one"], 0, &[]);
    first
        .view
        .layout
        .set_size(gitmedussa_core::settings::LayoutKey::LeftPanel, Some(310.));
    first.view.columns.labels = Some(190.);
    first.set_folds(
        &folder("one"),
        vec![(FoldKey::Section(Section::Tags), true)],
        |path: &Path| lexical_id(path),
    );
    let mut rig = open_start(
        cx,
        false,
        StartState::Restored(Box::new(Remembered::new(&first, None))),
    );
    rig.main.update(rig.cx, |m, cx| {
        let mut diff = m.diff_choices().get();
        diff.mode = DiffMode::Inline;
        diff.ignore_whitespace = true;
        m.diff_choices().set(diff);
        let mut choices = m.panel_choices(cx);
        choices.stash = FileLayout::Tree;
        choices.details.file_layout = FileLayout::Tree;
        m.set_panel_choices(choices, cx);
    });
    rig.cx.run_until_parked();
    rig.main.update_in(rig.cx, |m, window, cx| {
        m.attach_settings(dir.store(), window, cx)
    });
    assert_eq!(save_now(&mut rig), Some(SaveOutcome::Written));
    let file = saved(&dir);
    assert_eq!(file.view.diff.mode, DiffModeSetting::Inline);
    assert!(file.view.diff.ignore_whitespace);
    assert_eq!(file.view.stash_layout, FileLayoutSetting::Tree);
    assert_eq!(file.view.file_layout, FileLayoutSetting::Tree);
    assert_eq!(file.view.uncommitted_layout, FileLayoutSetting::Path);
    assert_eq!(
        file.view
            .layout
            .size(gitmedussa_core::settings::LayoutKey::LeftPanel),
        Some(310.)
    );
    assert_eq!(file.view.columns.labels, Some(190.));
    assert!(!file.view.layout.right_collapsed);

    // A second run reads the file and has the same choices.
    drop(rig);
    let again = dir.store();
    let mut rig = open_start(
        cx,
        false,
        StartState::Restored(Box::new(Remembered::new(again.settings(), None))),
    );
    rig.main.read_with(rig.cx, |m, cx| {
        assert_eq!(m.diff_choices().get().mode, DiffMode::Inline);
        assert_eq!(m.panel_choices(cx).stash, FileLayout::Tree);
        assert_eq!(m.panel_choices(cx).uncommitted, FileLayout::Path);
        assert_eq!(m.left_panel_width(cx), gpui::px(310.));
        assert_eq!(m.remembered_folds(cx).len(), 1);
        assert_eq!(m.settings_snapshot(cx).view, file.view);
    });
    assert_eq!(rig.titles(), [("one".to_string(), true)]);
}
