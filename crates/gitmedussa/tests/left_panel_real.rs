//! The left panel against real repositories: the real loader, the real Git behind the panel, in
//! the window. A clone that is one commit ahead of and one behind its upstream shows both
//! numbers, and the sections count what is really there. The window is polled while the threads
//! work.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use gpui::TestBackgroundExecutorExt as _;

use gitmedussa::{
    open_main_window_with_options, real_loader, MainView, PanelBackend, PanelView, RealBackend,
    StartState,
};
use gitmedussa_core::panel::TrackingPolicy;
use gpui::{Entity, TestAppContext};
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
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "maintenance.auto=false",
            "-c",
            "gc.auto=0",
            "-c",
            "protocol.file.allow=always",
        ])
        .args(args)
        .current_dir(folder)
        .env("GIT_AUTHOR_DATE", "2023-11-14T22:13:20+01:00")
        .env("GIT_COMMITTER_DATE", "2023-11-14T22:13:20+01:00")
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?}");
}

fn commit(folder: &Path, file: &str) {
    std::fs::write(folder.join(file), file).unwrap();
    git(folder, &["add", "."]);
    git(folder, &["commit", "-q", "-m", file]);
}

/// A clone of a small repository: its `main` has one commit its upstream lacks and lacks one
/// its upstream has; it has a local branch in a folder whose upstream is gone, and a tag.
fn clone(name: &str) -> (PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("gitmedussa-panel-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let origin = base.join("origin");
    std::fs::create_dir_all(&origin).unwrap();
    git(&origin, &["init", "-q", "-b", "main"]);
    commit(&origin, "one");
    git(&origin, &["branch", "release/1.0"]);
    git(&origin, &["tag", "v1.0"]);
    let work = base.join("work");
    git(
        &base,
        &[
            "clone",
            "-q",
            origin.to_str().unwrap(),
            work.to_str().unwrap(),
        ],
    );
    git(
        &work,
        &["branch", "--track", "feature/x", "origin/release/1.0"],
    );
    commit(&work, "mine");
    commit(&origin, "theirs");
    // The upstream of feature/x goes away.
    git(&origin, &["branch", "-D", "release/1.0"]);
    git(&work, &["fetch", "-q", "--prune"]);
    (base, work)
}

fn poll(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let start = Instant::now();
    loop {
        cx.run_until_parked();
        // Draw again, so that the wait does not depend on what the loader happens to notify.
        cx.update(|window, _| window.refresh());
        if done(cx) {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "timed out waiting for {what}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[gpui::test]
fn a_real_clone_shows_its_sections_and_its_ahead_and_behind_counts(cx: &mut TestAppContext) {
    cx.update(gitmedussa::bind_graph_keys);
    cx.update(gitmedussa::bind_filter_keys);
    cx.executor().allow_parking();
    let (base, work) = clone("window");
    let window = common::open_now(cx, |cx| {
        open_main_window_with_options(
            StartState::Repository(work.clone()),
            Some(gitmedussa::Session::start(
                &work,
                gitmedussa_core::LoadOptions::default(),
            )),
            real_loader(),
            |_, _| {},
            |_, _| {},
            cx,
        )
    });
    let main: Entity<MainView> = window.root(cx).expect("open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    let panel: Entity<PanelView> = main.read_with(cx, |m, _| m.left_panel().unwrap());
    poll(cx, "the sections", |cx| {
        panel.read_with(cx, |p, _| p.counts().local == 2)
    });
    let counts = panel.read_with(cx, |p, _| p.counts());
    // main and feature/x; origin/main only (origin/HEAD is not listed); v1.0.
    assert_eq!((counts.local, counts.remote, counts.tags), (2, 1, 1));
    let labels: Vec<String> = panel.read_with(cx, |p, _| {
        p.rows().iter().map(|r| r.label.clone()).collect()
    });
    assert_eq!(labels[..4], ["LOCAL", "feature", "x", "main"]);
    // The tick is on main.
    let main_ix = labels.iter().position(|l| l == "main").unwrap();
    let tick: &'static str = Box::leak(format!("lp-tick-{main_ix}").into_boxed_str());
    assert!(cx.debug_bounds(tick).is_some());
    // The numbers arrive after the first draw: one ahead, one behind.
    let ahead: &'static str = Box::leak(format!("lp-ahead-{main_ix}").into_boxed_str());
    let behind: &'static str = Box::leak(format!("lp-behind-{main_ix}").into_boxed_str());
    poll(cx, "the ahead and behind counts", |cx| {
        cx.debug_bounds(ahead).is_some() && cx.debug_bounds(behind).is_some()
    });
    let main_row = panel.read_with(cx, |p, _| p.rows()[main_ix].clone());
    let counts = main_row.ahead_behind.expect("counts");
    assert_eq!((counts.ahead, counts.behind), (1, 1));
    // feature/x lost its upstream: a quiet mark, and no numbers.
    assert!(cx.debug_bounds("lp-gone-2").is_some());
    assert!(cx.debug_bounds("lp-ahead-2").is_none());
    let log = panel.read_with(cx, |p, _| p.tracking_log().to_vec());
    assert_eq!(log.len(), 1);
    assert!(log[0].1, "started after the refs were drawn");
    main.update(cx, |m, cx| m.close_repository(cx));
    cx.run_until_parked();
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn the_real_backend_lets_go_of_a_repository_when_it_is_closed() {
    let (base, work) = clone("backend");
    let backend = RealBackend::default();
    let step = |backend: &RealBackend| {
        backend.start_tracking(
            &work,
            Some("main".to_string()),
            TrackingPolicy::CheckedOutOnly,
            Box::new(|_| {}),
        )
    };
    // Nothing was opened, so there is nothing to track.
    assert!(step(&backend).is_none());
    let remotes = backend.open(&work).expect("the clone opens");
    assert_eq!(remotes, ["origin"]);
    assert!(step(&backend).is_some(), "an opened repository is kept");
    backend.close(&work);
    assert!(step(&backend).is_none(), "a closed one is let go");
    // Closing again, or a folder never opened, is harmless.
    backend.close(&work);
    backend.close(Path::new("nowhere"));
    let _ = std::fs::remove_dir_all(&base);
}

/// The counts of an open repository are kept by its tips; closing it forgets them.
#[test]
fn the_real_backend_keeps_the_counts_of_an_open_repository_and_forgets_them_when_closed() {
    let (base, work) = clone("cache");
    let backend = RealBackend::default();
    backend.open(&work).expect("the clone opens");
    let (tx, rx) = std::sync::mpsc::channel();
    let guard = backend.start_tracking(
        &work,
        Some("main".to_string()),
        TrackingPolicy::DEFAULT,
        Box::new(move |result| {
            if let Ok(t) = result {
                if t.is_complete() {
                    tx.send(t).ok();
                }
            }
        }),
    );
    assert!(guard.is_some());
    let t = rx
        .recv_timeout(Duration::from_secs(20))
        .expect("the counts");
    assert!(matches!(
        t.state("main"),
        Some(gitmedussa_core::panel::UpstreamState::Counts(_))
    ));
    let session = backend.session(&work).expect("a session while open");
    assert_eq!(session.cached_pairs(), 1, "main and its upstream");
    drop(guard);
    backend.close(&work);
    assert!(backend.session(&work).is_none(), "closed: nothing kept");
    backend.open(&work).expect("opens again");
    assert_eq!(backend.session(&work).unwrap().cached_pairs(), 0);
    backend.close(&work);
    let _ = std::fs::remove_dir_all(&base);
}
