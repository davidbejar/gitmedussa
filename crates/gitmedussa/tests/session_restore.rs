//! What the window starts with: the tabs of the last run (only the active one loads), the folder
//! on the command line, the view choices and folds, and the recent repositories.

mod common;
mod session_common;
mod tabs_common;
#[path = "common/visual.rs"]
mod visual;

use gitmedussa::{DiffMode, FileLayout, Remembered, StartState};
use gitmedussa_core::panel::{FoldKey, Section};
use gitmedussa_core::settings::{FileLayoutSetting, MAX_RECENTS, lexical_id};
use gitmedussa_core::{Error, LoadEvent};
use gpui::{TestAppContext, px};
use session_common::*;
use std::path::Path;
use tabs_common::{Counts, Rig, open_start};

fn start(
    settings: &gitmedussa_core::settings::Settings,
    command_line: Option<&Path>,
) -> StartState {
    StartState::Restored(Box::new(Remembered::new(settings, command_line)))
}

fn started(rig: &mut Rig<'_>) -> Vec<bool> {
    rig.main.read_with(rig.cx, |m, _| {
        m.tabs().iter().map(|tab| tab.started).collect()
    })
}

fn recents(rig: &mut Rig<'_>) -> Vec<String> {
    rig.main.read_with(rig.cx, |m, _| {
        m.recent_repositories()
            .iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    })
}

#[gpui::test]
fn the_tabs_come_back_in_order_and_only_the_active_one_loads(cx: &mut TestAppContext) {
    let saved = settings(&["one", "two", "three"], 1, &[]);
    let mut rig = open_start(cx, false, start(&saved, None));
    assert_eq!(
        rig.titles(),
        [
            ("one".to_string(), false),
            ("two".to_string(), true),
            ("three".to_string(), false)
        ]
    );
    assert_eq!(started(&mut rig), [false, true, false]);
    assert_eq!(rig.load_count(), 1, "one history load, for the active tab");
    assert_eq!(rig.loads.borrow()[0].0, folder("two"));
    assert_eq!(Counts::get(&rig.counts.workers_made), 1);
    assert_eq!(Counts::get(&rig.counts.status_reads), 0);
}

#[gpui::test]
fn a_tab_that_was_not_started_loads_the_first_time_it_is_selected(cx: &mut TestAppContext) {
    let saved = settings(&["one", "two", "three"], 1, &[]);
    let mut rig = open_start(cx, false, start(&saved, None));
    let ids = rig.ids();
    assert!(rig.select(ids[2]));
    assert_eq!(rig.load_count(), 2);
    assert_eq!(rig.loads.borrow()[1].0, folder("three"));
    assert_eq!(started(&mut rig), [false, true, true]);
    assert!(rig.select(ids[1]));
    assert_eq!(rig.load_count(), 2, "a started tab is not loaded again");
}

#[gpui::test]
fn no_saved_tab_is_the_welcome_screen(cx: &mut TestAppContext) {
    let mut rig = open_start(cx, false, start(&settings(&[], 0, &[]), None));
    assert!(rig.titles().is_empty());
    assert_eq!(rig.load_count(), 0);
    assert_eq!(rig.main.read_with(rig.cx, |m, _| m.active_page()), None);
}

#[gpui::test]
fn a_folder_on_the_command_line_is_the_active_tab_after_the_saved_ones(cx: &mut TestAppContext) {
    let saved = settings(&["one", "two"], 0, &[]);
    let mut rig = open_start(cx, false, start(&saved, Some(&folder("fresh"))));
    assert_eq!(
        rig.titles(),
        [
            ("one".to_string(), false),
            ("two".to_string(), false),
            ("fresh".to_string(), true)
        ]
    );
    assert_eq!(started(&mut rig), [false, false, true]);
    assert_eq!(rig.loads.borrow()[0].0, folder("fresh"));
}

#[gpui::test]
fn a_command_line_folder_that_is_a_saved_tab_switches_to_that_tab(cx: &mut TestAppContext) {
    let saved = settings(&["one", "two"], 0, &[]);
    let mut rig = open_start(cx, false, start(&saved, Some(&folder("two"))));
    assert_eq!(rig.titles().len(), 2, "no second tab");
    assert_eq!(rig.titles()[1], ("two".to_string(), true));
    assert_eq!(started(&mut rig), [false, true]);
    assert_eq!(rig.loads.borrow()[0].0, folder("two"));
}

#[gpui::test]
fn a_saved_tab_whose_folder_is_gone_keeps_its_tab_and_shows_the_message(cx: &mut TestAppContext) {
    let saved = settings(&["here", "gone"], 0, &[]);
    let mut rig = open_start(cx, false, start(&saved, None));
    let ids = rig.ids();
    // The folder of the active tab is gone: its load fails, the tab stays.
    let failure = LoadEvent::Failed(Error::NotARepository {
        path: folder("here"),
    });
    rig.feed(&folder("here"), vec![failure]);
    assert_eq!(rig.ids(), ids);
    assert!(rig.main.read_with(rig.cx, |m, _| m.error().is_some()));
    // The tab that was not started shows its message when it is first selected.
    assert!(rig.select(ids[1]));
    let failure = LoadEvent::Failed(Error::NotARepository {
        path: folder("gone"),
    });
    rig.feed(&folder("gone"), vec![failure]);
    assert_eq!(rig.ids(), ids, "both tabs are kept");
    assert!(rig.main.read_with(rig.cx, |m, _| m.error().is_some()));
    assert_eq!(rig.titles()[1], ("gone".to_string(), true));
}

#[gpui::test]
fn the_view_choices_and_the_folds_are_in_place_before_anything_is_drawn(cx: &mut TestAppContext) {
    let mut saved = settings(&["one"], 0, &[]);
    saved.view.diff.mode = gitmedussa_core::settings::DiffModeSetting::Split;
    saved.view.diff.whole_file = true;
    saved.view.uncommitted_layout = FileLayoutSetting::Tree;
    saved
        .view
        .layout
        .set_size(gitmedussa_core::settings::LayoutKey::LeftPanel, Some(300.));
    saved
        .view
        .layout
        .set_size(gitmedussa_core::settings::LayoutKey::RightPanel, Some(500.));
    saved.set_folds(
        &folder("one"),
        vec![(FoldKey::Section(Section::Tags), true)],
        |path: &Path| lexical_id(path),
    );
    let rig = open_start(cx, false, start(&saved, None));
    rig.main.read_with(rig.cx, |m, cx| {
        let diff = m.diff_choices().get();
        assert_eq!(diff.mode, DiffMode::Split);
        assert!(diff.whole_file);
        assert_eq!(m.panel_choices(cx).uncommitted, FileLayout::Tree);
        assert_eq!(m.panel_choices(cx).stash, FileLayout::Path);
        assert_eq!(m.left_panel_width(cx), px(300.));
        assert_eq!(m.right_panel_width(cx), px(500.));
        let folds = m.remembered_folds(cx);
        assert_eq!(folds.len(), 1);
        assert_eq!(folds[0].0, folder("one"));
        assert!(folds[0].1.is_open(&FoldKey::Section(Section::Tags)));
    });
}

#[gpui::test]
fn a_window_that_was_not_restored_has_the_defaults(cx: &mut TestAppContext) {
    let rig = tabs_common::open(cx);
    rig.main.read_with(rig.cx, |m, cx| {
        assert_eq!(m.diff_choices().get().mode, DiffMode::Unified);
        assert_eq!(m.panel_choices(cx).uncommitted, FileLayout::Path);
        assert!(m.recent_repositories().is_empty());
    });
}

#[gpui::test]
fn the_saved_recents_follow_the_open_tabs(cx: &mut TestAppContext) {
    let saved = settings(&["one", "two"], 1, &["old", "older"]);
    let mut rig = open_start(cx, false, start(&saved, None));
    assert_eq!(recents(&mut rig), ["two", "one", "old", "older"]);
}

#[gpui::test]
fn a_repository_enters_the_recents_when_opened_and_moves_up_when_opened_again(
    cx: &mut TestAppContext,
) {
    let mut rig = tabs_common::open(cx);
    rig.open_and_load(&folder("one"), 5);
    rig.open_and_load(&folder("two"), 5);
    rig.open_and_load(&folder("three"), 5);
    assert_eq!(recents(&mut rig), ["three", "two", "one"]);
    rig.open_folder(&folder("one"));
    assert_eq!(recents(&mut rig), ["one", "three", "two"]);
}

#[gpui::test]
fn closing_a_tab_keeps_it_in_the_recents(cx: &mut TestAppContext) {
    let mut rig = tabs_common::open(cx);
    let one = rig.open_and_load(&folder("one"), 5);
    rig.open_and_load(&folder("two"), 5);
    rig.close(one);
    assert_eq!(rig.titles().len(), 1);
    assert_eq!(recents(&mut rig), ["two", "one"]);
    let two = rig.active();
    rig.close(two);
    assert_eq!(recents(&mut rig), ["two", "one"], "no tab left, both kept");
}

#[gpui::test]
fn there_are_at_most_ten_recents_most_recent_first(cx: &mut TestAppContext) {
    let mut rig = tabs_common::open(cx);
    for n in 0..13 {
        rig.open_folder(&folder(&format!("r{n:02}")));
    }
    let list = recents(&mut rig);
    assert_eq!(list.len(), MAX_RECENTS);
    assert_eq!(list[0], "r12");
    assert_eq!(list[MAX_RECENTS - 1], "r03");
}

#[gpui::test]
fn showing_the_welcome_screen_keeps_every_repository_as_a_recent(cx: &mut TestAppContext) {
    let mut rig = tabs_common::open(cx);
    rig.open_and_load(&folder("one"), 5);
    rig.open_and_load(&folder("two"), 5);
    rig.main.update(rig.cx, |m, cx| m.show_welcome(cx));
    rig.cx.run_until_parked();
    assert!(rig.titles().is_empty());
    assert_eq!(recents(&mut rig), ["two", "one"]);
}

#[gpui::test]
fn a_duplicate_found_when_it_loads_leaves_one_tab_and_one_recent(cx: &mut TestAppContext) {
    let mut rig = tabs_common::open(cx);
    let sub = folder("one").join("src");
    rig.open_folder(&sub);
    rig.open_folder(&folder("one"));
    // The older tab's load says where the top of its repository is: the newer tab is the same
    // repository and closes.
    rig.feed(&sub, tabs_common::history(&folder("one"), 10));
    assert_eq!(rig.titles().len(), 1, "one repository, one tab");
    assert_eq!(recents(&mut rig), ["one"]);
}
