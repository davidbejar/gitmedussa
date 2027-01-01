//! Measurements of the diff wiring (not assertions about speed): what the UI thread spends on a
//! text reply of the file pipeline, and what freeing a text costs where it is freed. Run on
//! purpose, in release mode:
//!
//! `cargo test --release -p gitmedussa --test diff_wiring_cost -- --ignored --nocapture`
//!
//! The worker is the hand of the wiring tests; the diff is computed before the clock starts (in
//! the product the worker's compute thread does it). What is timed is `MainView::take_file_event`,
//! the body of the window's reply task: matching the generation, moving the contents into a
//! document and setting it on the view (which hands a large layout to the background).

mod diff_wiring_common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use diff_wiring_common::*;
use gitmedussa::{DiffBody, DiffEvent};
use gitmedussa_core::{
    DetailsReply, DiffOptions, DiffOutcome, FileDiff, FileEvent, FileReply, Generation,
};
use gpui::TestAppContext;
use std::time::{Duration, Instant};

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// A file of `lines` lines and its new version with one line in fifty changed.
fn contents(lines: usize) -> (Vec<u8>, Vec<u8>) {
    let old: String = (0..lines)
        .map(|i| format!("    let value_{i} = compute(input_{i}, {i});\n"))
        .collect();
    let new: String = (0..lines)
        .map(|i| {
            if i % 50 == 7 {
                format!("    let value_{i} = compute_again(input_{i}, {i} + 1);\n")
            } else {
                format!("    let value_{i} = compute(input_{i}, {i});\n")
            }
        })
        .collect();
    (old.into_bytes(), new.into_bytes())
}

fn text_outcome(old: Vec<u8>, new: Vec<u8>) -> (DiffOutcome, Duration) {
    let started = Instant::now();
    let diff = FileDiff::compute(Some(&old), Some(&new), DiffOptions::default()).unwrap();
    let computed = started.elapsed();
    (
        DiffOutcome::Text(Box::new(gitmedussa_core::TextDiff { diff, old, new })),
        computed,
    )
}

/// Selects commit row 3 and clicks its first file, without the mouse (no debug selectors in a
/// release build).
fn open_first_file(rig: &Rig, cx: &mut VisualTestContext) {
    let graph = rig.graph.clone();
    cx.update(|window, app| graph.update(app, |g, cx| g.select_commit_row(3, window, cx)));
    cx.run_until_parked();
    let generation = rig
        .panel
        .read_with(cx, |p, _| p.shown().unwrap().generation);
    rig.details_reply(cx, generation, DetailsReply::Files(files(false)));
    rig.panel.update(cx, |p, cx| p.select_file_at(0, cx));
    cx.run_until_parked();
    assert!(rig.has_diff(cx));
}

/// Times the UI thread's handling of `outcome` as the answer to the last file request, and says
/// whether the view built the layout in that time or handed it to the background.
fn time_reply(rig: &Rig, cx: &mut VisualTestContext, outcome: DiffOutcome) -> (Duration, bool) {
    let (generation, _): (Generation, _) = rig.log().last_file();
    let event = FileEvent {
        generation,
        reply: FileReply::Diff(outcome),
    };
    let started = Instant::now();
    rig.main.update(cx, |m, cx| m.take_file_event(event, cx));
    let spent = started.elapsed();
    let view = rig.diff(cx).unwrap();
    let background = view.read_with(cx, |v, _| v.is_building());
    cx.run_until_parked();
    assert!(view.read_with(cx, |v, _| matches!(
        v.document().map(|d| &d.body),
        Some(DiffBody::Text(_))
    )));
    assert!(view.read_with(cx, |v, _| v.row_count()) > 0);
    (spent, background)
}

fn report(what: &str, mut samples: Vec<f64>) {
    samples.sort_by(f64::total_cmp);
    eprintln!(
        "{what}: n={} median={:.3} ms max={:.3} ms",
        samples.len(),
        samples[samples.len() / 2],
        samples.last().unwrap()
    );
}

#[gpui::test]
#[ignore = "a measurement, run on purpose in release"]
fn ui_thread_time_of_a_text_reply(cx: &mut TestAppContext) {
    let (rig, cx) = open(cx);
    open_first_file(&rig, cx);
    let view = rig.diff(cx).unwrap();
    for (label, lines, forced) in [
        ("20,000 lines together (the most unforced)", 10_000, false),
        (
            "39,998 lines together (forced, largest built at once)",
            19_999,
            true,
        ),
        (
            "400,000 lines together (forced, 200,000 a side)",
            200_000,
            true,
        ),
    ] {
        let mut samples = Vec::new();
        let mut background = false;
        for _ in 0..7 {
            if forced {
                view.update(cx, |_, cx| cx.emit(DiffEvent::LoadAnyway));
            } else {
                view.update(cx, |_, cx| {
                    cx.emit(DiffEvent::IgnoreWhitespaceChanged(false))
                });
            }
            cx.run_until_parked();
            assert_eq!(rig.log().last_file().1.force, forced);
            let (old, new) = contents(lines);
            let bytes = old.len() + new.len();
            let (outcome, computed) = text_outcome(old, new);
            let (spent, in_background) = time_reply(&rig, cx, outcome);
            background = in_background;
            eprintln!(
                "{label}: {:.1} MB, diff computed in {:.1} ms (worker's share), UI thread {:.3} ms, \
                 layout {}",
                bytes as f64 / 1e6,
                ms(computed),
                ms(spent),
                if in_background {
                    "in the background"
                } else {
                    "built at once"
                }
            );
            samples.push(ms(spent));
        }
        report(
            &format!(
                "UI thread, text reply of {label}, layout {}",
                if background {
                    "in the background"
                } else {
                    "at once"
                }
            ),
            samples,
        );
    }
    // Closing the largest: what the UI thread spends letting go of it (the view's maps and caches
    // are freed here; the text itself goes to a background task).
    let started = Instant::now();
    let main = rig.main.clone();
    cx.update(|window, app| main.update(app, |m, cx| m.clear_diff(window, cx)));
    eprintln!(
        "closing the 400,000-line diff: UI thread {:.3} ms",
        ms(started.elapsed())
    );
}

#[test]
#[ignore = "a measurement, run on purpose in release"]
fn cost_of_freeing_a_text_on_the_thread_that_drops_it() {
    for lines in [2_000, 20_000, 200_000] {
        let mut samples = Vec::new();
        for _ in 0..7 {
            let (old, new) = contents(lines);
            let (outcome, _) = text_outcome(old, new);
            let started = Instant::now();
            drop(outcome);
            samples.push(ms(started.elapsed()));
        }
        report(&format!("free a text of {lines} lines"), samples);
    }
}
