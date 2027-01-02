//! A saved tab whose folder is gone, or is no longer a repository, through the real loader: the
//! tab is kept and shows the message when it is selected (it is not dropped without a word).

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use gpui::TestBackgroundExecutorExt as _;
mod session_common;

use gitmedussa::{
    MainView, Remembered, Session, StartState, open_main_window_with_options, real_loader,
};
use gitmedussa_core::LoadOptions;
use gpui::{Entity, TestAppContext};
use session_common::{TempDir, settings};
use std::time::{Duration, Instant};

fn poll(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let start = Instant::now();
    loop {
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        if done(cx) {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(120),
            "timed out waiting for {what}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[gpui::test]
fn a_saved_tab_of_a_missing_or_plain_folder_keeps_its_tab_and_shows_a_message(
    cx: &mut TestAppContext,
) {
    cx.update(gitmedussa::bind_graph_keys);
    cx.update(gitmedussa::bind_main_keys);
    cx.executor().allow_parking();
    let base = TempDir::new("missing");
    let gone = base.path().join("gone");
    let also_gone = base.path().join("also-gone");
    let plain = base.path().join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    // The three folders by their full paths: the settings helper takes names under `projects`.
    let mut saved = settings(&[], 0, &[]);
    saved.tabs = gitmedussa_core::settings::TabSet::from_parts(
        vec![gone.clone(), also_gone.clone(), plain.clone()],
        Some(0),
        vec![],
        |path: &std::path::Path| gitmedussa_core::settings::lexical_id(path),
    );
    let start = StartState::Restored(Box::new(Remembered::new(&saved, None)));
    let first = Session::start(&gone, LoadOptions::default());
    let window = common::open_now(cx, |cx| {
        open_main_window_with_options(start, Some(first), real_loader(), |_, _| {}, |_, _| {}, cx)
    });
    let main: Entity<MainView> = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();

    // The tab shown is the first, whose folder is gone: its load fails with a message.
    poll(cx, "the message of the tab shown", |cx| {
        main.read_with(cx, |m, _| m.error().is_some())
    });
    let ids: Vec<_> = main.read_with(cx, |m, _| m.tabs().iter().map(|tab| tab.id).collect());
    assert_eq!(ids.len(), 3, "no tab was dropped");

    // The other two were never started: each shows its message the first time it is selected.
    for (at, id) in ids.iter().enumerate().skip(1) {
        let started = main.read_with(cx, |m, _| m.tabs()[at].started);
        assert!(!started, "tab {at} loads when selected, not before");
        main.update_in(cx, |m, window, cx| m.select_page(*id, window, cx));
        poll(cx, "the message of the selected tab", |cx| {
            main.read_with(cx, |m, _| m.error().is_some())
        });
        let kept = main.read_with(cx, |m, _| m.tabs().len());
        assert_eq!(kept, 3, "the tab is kept");
    }
    // Every tab is still there, with its folder name as the title.
    let titles: Vec<String> = main.read_with(cx, |m, _| {
        m.tabs().iter().map(|tab| tab.title.to_string()).collect()
    });
    assert_eq!(titles, ["gone", "also-gone", "plain"]);
    // A tab that shows a message stays in the saved list until the user closes it.
    let saved = main.read_with(cx, |m, cx| m.settings_snapshot(cx).tabs.tabs().to_vec());
    assert_eq!(saved, [gone, also_gone, plain]);
}
