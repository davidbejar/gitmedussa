//! The finder offers the window's recent repositories (the ones the last run saved, and the ones
//! closed since), through the real source, opened by its key and chosen with Enter.

mod common;
mod session_common;
mod tabs_common;
#[path = "common/visual.rs"]
mod visual;

use gitmedussa::{FinderView, Remembered, StartState};
use gpui::{Entity, TestAppContext};
use session_common::*;
use tabs_common::*;

const MODE_ALL: &str = "secondary-p";

fn start(cx: &mut TestAppContext) -> Rig<'_> {
    // Two tabs, and three recents of which one is also an open tab.
    let saved = settings(
        &["alpha", "beta"],
        0,
        &["older-project", "beta", "ancient-project"],
    );
    let rig = open_start(
        cx,
        false,
        StartState::Restored(Box::new(Remembered::new(&saved, None))),
    );
    rig.cx.update(|_, cx| gitmedussa::bind_text_input_keys(cx));
    rig
}

fn finder(rig: &mut Rig<'_>) -> Entity<FinderView> {
    rig.main
        .read_with(rig.cx, |m, _| m.finder_view())
        .expect("the finder is open")
}

#[gpui::test]
fn the_finder_lists_the_recents_once_and_an_open_one_as_open(cx: &mut TestAppContext) {
    let mut rig = start(cx);
    rig.cx.simulate_keystrokes(MODE_ALL);
    let finder = finder(&mut rig);
    let (groups, labels) = finder.read_with(rig.cx, |f, _| (f.group_counts(), f.row_labels()));
    assert!(
        groups.contains(&("REPOSITORIES".to_string(), 4)),
        "two tabs and two closed recents, the open one once: {groups:?}"
    );
    for name in ["alpha", "beta", "older-project", "ancient-project"] {
        assert_eq!(
            labels.iter().filter(|label| label.as_str() == name).count(),
            1,
            "{name} once in {labels:?}"
        );
    }
}

#[gpui::test]
fn choosing_a_recent_opens_its_tab(cx: &mut TestAppContext) {
    let mut rig = start(cx);
    let loads = rig.load_count();
    rig.cx.simulate_keystrokes(MODE_ALL);
    rig.cx.simulate_input("older");
    rig.cx.simulate_keystrokes("enter");
    rig.cx.run_until_parked();
    assert_eq!(rig.load_count(), loads + 1, "its history load started");
    let titles = rig.titles();
    assert_eq!(titles.len(), 3);
    assert_eq!(titles.last(), Some(&("older-project".to_string(), true)));
}

#[gpui::test]
fn a_repository_opened_from_a_subfolder_is_listed_by_its_top_open_and_closed(
    cx: &mut TestAppContext,
) {
    let mut rig = open_start(cx, false, StartState::Welcome);
    rig.cx.update(|_, cx| gitmedussa::bind_text_input_keys(cx));
    let sub = session_common::folder("hoops-academy").join("deploy");
    rig.open_folder(&sub);
    rig.feed(&sub, history(&session_common::folder("hoops-academy"), 5));
    for closed in [false, true] {
        if closed {
            let id = rig.active();
            rig.close(id);
        }
        rig.cx.simulate_keystrokes(MODE_ALL);
        let labels = finder(&mut rig).read_with(rig.cx, |f, _| f.row_labels());
        assert_eq!(
            labels
                .iter()
                .filter(|l| l.as_str() == "hoops-academy")
                .count(),
            1,
            "closed: {closed}, {labels:?}"
        );
        assert!(!labels.iter().any(|l| l == "deploy"), "{labels:?}");
        rig.cx.simulate_keystrokes("escape");
    }
}

#[gpui::test]
fn a_restored_top_is_listed_with_its_name_and_path_before_it_loads(cx: &mut TestAppContext) {
    let saved = settings(&["other", "hoops-academy"], 0, &[]);
    let mut rig = open_start(
        cx,
        false,
        StartState::Restored(Box::new(Remembered::new(&saved, None))),
    );
    rig.cx.update(|_, cx| gitmedussa::bind_text_input_keys(cx));
    let tabs = rig.main.read_with(rig.cx, |m, _| m.tabs());
    assert!(!tabs[1].started);
    assert_eq!(tabs[1].title, "hoops-academy");
    assert_eq!(tabs[1].identity, session_common::folder("hoops-academy"));
    rig.cx.simulate_keystrokes(MODE_ALL);
    let labels = finder(&mut rig).read_with(rig.cx, |f, _| f.row_labels());
    assert!(labels.iter().any(|l| l == "hoops-academy"), "{labels:?}");
}
