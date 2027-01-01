//! How long the finder takes to open and to answer a keystroke with 5,000 entries.
//!
//! Run in release to get the figures (the test platform draws without a GPU, so this is the
//! cost of the entries, the matching and building the elements, not of the real frame):
//!
//! ```text
//! cargo test --release -p gitmedussa --test finder_timing -- --nocapture
//! ```
//!
//! In a debug build the figures are printed and nothing is asserted.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use common::open_now;
use gitmedussa::{
    Entry, EntryId, FinderMode, FinderSource, Group, MainView, StartState, open_main_window,
};
use gitmedussa_core::fuzzy::MatchKind;
use gpui::{Context, Entity, TestAppContext, Window};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// 5,000 entries as a real repository might give them: files, branches, commands.
struct Big;

impl FinderSource for Big {
    fn entries(&self, _: FinderMode, _: &MainView, _: &gpui::App) -> Vec<Entry> {
        let mut entries = Vec::with_capacity(5000);
        for n in 0..4400 {
            let dir = ["src", "crates", "tests", "docs"][n % 4];
            entries.push(
                Entry::new(
                    format!("file:{n}"),
                    format!("{dir}/module{}/component_{n}.rs", n / 40),
                    Group::FILES,
                )
                .kind(MatchKind::Path)
                .description("File history and blame"),
            );
        }
        for n in 0..500 {
            entries.push(
                Entry::new(
                    format!("branch:{n}"),
                    format!("feature/topic-{n}-offline-sync"),
                    Group::BRANCHES,
                )
                .kind(MatchKind::Name),
            );
        }
        for n in 0..100 {
            entries.push(Entry::new(
                format!("cmd:{n}"),
                format!("Command number {n}"),
                Group::COMMANDS,
            ));
        }
        entries
    }

    fn run(&self, _: &EntryId, _: &mut MainView, _: &mut Window, _: &mut Context<MainView>) {}
}

fn open(cx: &mut TestAppContext) -> (Entity<MainView>, &mut VisualTestContext) {
    let window = open_now(cx, |cx| {
        gitmedussa::bind_text_input_keys(cx);
        gitmedussa::bind_main_keys(cx);
        open_main_window(StartState::Welcome, cx)
    });
    let main: Entity<MainView> = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    main.update(cx, |main, _| main.set_finder_source(Rc::new(Big)));
    cx.run_until_parked();
    (main, cx)
}

fn timed(f: impl FnOnce()) -> Duration {
    let start = Instant::now();
    f();
    start.elapsed()
}

#[gpui::test]
fn five_thousand_entries_open_and_answer_at_once(cx: &mut TestAppContext) {
    let (_, cx) = open(cx);
    // Warm: the first frame of anything builds fonts and caches.
    cx.simulate_keystrokes("secondary-p");
    cx.simulate_keystrokes("escape");
    let opened = timed(|| cx.simulate_keystrokes("secondary-p"));
    let mut typed = Vec::new();
    for key in ["o", "f", "f", "l", "i", "n"] {
        typed.push(timed(|| cx.simulate_input(key)));
    }
    let worst = typed.iter().max().copied().unwrap();
    let closed = timed(|| cx.simulate_keystrokes("escape"));
    println!("finder, 5000 entries: open {opened:?}, keystrokes {typed:?}, close {closed:?}");
    if !cfg!(debug_assertions) {
        assert!(opened < Duration::from_millis(50), "open took {opened:?}");
        assert!(
            worst < Duration::from_millis(25),
            "a keystroke took {worst:?}"
        );
    }
}
