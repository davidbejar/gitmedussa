//! The co-authors against a real repository: the real loader, the real work-tree port whose
//! repository the reader borrows, the real co-author reader and the installed `git`, in the
//! window. The newest commit names two co-authors in its message.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use gpui::TestBackgroundExecutorExt as _;

use gitmedussa::{MainView, StartState, open_main_window_with_options, real_loader};
use gpui::{Modifiers, TestAppContext, point, px};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn git(folder: &Path, args: &[&str]) {
    let status = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=Ada Lovelace",
            "-c",
            "user.email=ada@example.org",
        ])
        .args(["-c", "commit.gpgsign=false"])
        .args(["-c", "maintenance.auto=false", "-c", "gc.auto=0"])
        .args(args)
        .current_dir(folder)
        .env("GIT_AUTHOR_DATE", "2023-11-14T22:13:20+01:00")
        .env("GIT_COMMITTER_DATE", "2023-11-14T22:13:20+01:00")
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?}");
}

fn repository(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gitmedussa-peek-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    std::fs::write(dir.join("README.md"), "one\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-q", "-m", "First commit"]);
    std::fs::write(dir.join("README.md"), "one\ntwo\n").unwrap();
    git(&dir, &["add", "."]);
    git(
        &dir,
        &[
            "commit",
            "-q",
            "-m",
            "Second commit\n\nThe body.\n\nCo-authored-by: Grace Hopper <grace@example.org>\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
        ],
    );
    dir
}

fn open<'a>(
    cx: &'a mut TestAppContext,
    name: &str,
) -> (gpui::Entity<MainView>, &'a mut VisualTestContext, PathBuf) {
    cx.update(gitmedussa::bind_graph_keys);
    cx.executor().allow_parking();
    let folder = repository(name);
    let window = common::open_now(cx, |cx| {
        open_main_window_with_options(
            StartState::Repository(folder.clone()),
            Some(gitmedussa::Session::start(
                &folder,
                gitmedussa_core::LoadOptions::default(),
            )),
            real_loader(),
            |_, _| {},
            |_, _| {},
            cx,
        )
    });
    let main = window.root(cx).expect("open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    (main, cx, folder)
}

/// Runs `step` and then waits a little, until `done`: the threads of the real parts need real
/// time. The first read may come before the repository is open (it is then absent, and a later
/// request asks again), so `step` is what asks.
fn retry(
    cx: &mut VisualTestContext,
    what: &str,
    mut step: impl FnMut(&mut VisualTestContext),
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let start = Instant::now();
    loop {
        step(cx);
        for _ in 0..10 {
            cx.run_until_parked();
            if done(cx) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(
            start.elapsed() < Duration::from_secs(120),
            "timed out waiting for {what}"
        );
    }
}

#[gpui::test]
fn the_details_panel_shows_the_co_authors_of_a_real_commit(cx: &mut TestAppContext) {
    let (main, cx, folder) = open(cx, "panel");
    retry(
        cx,
        "the history",
        |_| {},
        |cx| cx.debug_bounds("graph-row-1").is_some(),
    );
    let panel = main.read_with(cx, |m, _| m.details().unwrap());
    retry(
        cx,
        "the co-authors",
        |cx| {
            // Select the older commit and then the newest again: each selection asks.
            for row in [1, 0] {
                let at = cx
                    .debug_bounds(common::leak(format!("graph-row-{row}")))
                    .unwrap()
                    .center();
                cx.simulate_click(at, Modifiers::none());
                cx.run_until_parked();
            }
        },
        |cx| !panel.read_with(cx, |p, _| p.co_authors().is_empty()),
    );
    let names = panel.read_with(cx, |p, _| p.co_authors().to_vec());
    assert_eq!(names, ["Grace Hopper", "Claude Opus 5.5"]);
    assert!(cx.debug_bounds("details-co-authors").is_some());
    let _ = std::fs::remove_dir_all(folder);
}

#[gpui::test]
fn the_tooltip_of_a_real_commit_gains_its_co_authors(cx: &mut TestAppContext) {
    let (main, cx, folder) = open(cx, "tooltip");
    retry(
        cx,
        "the history",
        |_| {},
        |cx| cx.debug_bounds("graph-row-1-avatar").is_some(),
    );
    let graph = main.read_with(cx, |m, _| m.graph().unwrap());
    retry(
        cx,
        "the co-authors in the tooltip",
        |cx| {
            // Off the row and on its avatar again, and let the pointer rest: each rest asks.
            cx.simulate_mouse_move(point(px(2.), px(2.)), None, Modifiers::none());
            let at = cx.debug_bounds("graph-row-0-avatar").unwrap().center();
            cx.simulate_mouse_move(at, None, Modifiers::none());
            cx.advance_clock(Duration::from_millis(500));
            cx.run_until_parked();
        },
        |cx| graph.read_with(cx, |g, _| g.tooltip_lines().len() == 2),
    );
    let lines = graph.read_with(cx, |g, _| g.tooltip_lines());
    assert_eq!(
        lines,
        [
            "Author: Ada Lovelace",
            "Co-authors: Grace Hopper, Claude Opus 5.5"
        ]
    );
    let _ = std::fs::remove_dir_all(folder);
}
