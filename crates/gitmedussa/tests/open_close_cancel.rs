//! A replaced or closed repository really loses its `git` process, not only its channel. The
//! loader runs a stand-in `git` (a shell script that answers `--version` and otherwise beats a
//! heartbeat file for ever), so the process is observable. Unix only: the script is a shell
//! script.
//!
//! Dropping the load's handle cancels it too, so these tests cannot tell the explicit
//! `Session::stop` in `GraphView` from the drop that follows it: they assert the outcome (the
//! process stops beating promptly), which both give.
#![cfg(unix)]

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use gpui::TestBackgroundExecutorExt as _;

use gitmedussa::{
    open_main_window_with_loader, CloseTab, MainView, OpenRepository, Session, StartLoad,
    StartState,
};
use gitmedussa_core::LoadOptions;
use gpui::{Entity, TestAppContext};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// A folder with a stand-in `git` that beats `heartbeat` beside it.
fn fake_git(test: &str, name: &str) -> (PathBuf, PathBuf) {
    let real = real_git();
    let dir = std::env::temp_dir().join(format!("gitmedussa-{test}-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("git");
    // Everything but `git log` is the real Git (the load needs a real repository to get as far as
    // the log); the log runs for at most about 30 s, so a leftover process ends by itself. A beat
    // is written to a temporary file and renamed, so a reader never sees a half-written one.
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\n\
             case \" $* \" in *\" log \"*) ;; *) exec '{}' \"$@\";; esac\n\
             d=\"${{0%/*}}\"; n=0\n\
             while [ $n -lt 1500 ]; do\n\
               n=$((n+1)); echo $n > \"$d/heartbeat.tmp\" && mv \"$d/heartbeat.tmp\" \"$d/heartbeat\"\n\
               sleep 0.02\n\
             done\n",
            real.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    (script, dir.join("heartbeat"))
}

fn real_git() -> PathBuf {
    std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|dir| dir.join("git"))
        .find(|path| path.is_file())
        .expect("git on PATH")
}

fn init_repository(folder: &Path) {
    std::fs::create_dir_all(folder).unwrap();
    let status = std::process::Command::new(real_git())
        .args(["init", "-q"])
        .arg(folder)
        .status()
        .unwrap();
    assert!(status.success());
}

fn beat(file: &Path) -> String {
    std::fs::read_to_string(file).unwrap_or_default()
}

/// Waits until the heartbeat has been seen to change: the process runs. The deadline is long
/// because a loaded runner can be slow to start a process; the wait ends as soon as it is true.
fn wait_until_beating(file: &Path) {
    let end = Instant::now() + Duration::from_secs(60);
    let mut seen = beat(file);
    loop {
        std::thread::sleep(Duration::from_millis(50));
        let now = beat(file);
        if !now.is_empty() && !seen.is_empty() && now != seen {
            return;
        }
        if !now.is_empty() {
            seen = now;
        }
        assert!(
            Instant::now() < end,
            "the stand-in git never beat ({file:?})"
        );
    }
}

/// True when the heartbeat stops changing (unchanged for 500 ms, while a beat is every 20 ms).
fn wait_until_silent(file: &Path) -> bool {
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end {
        let first = beat(file);
        std::thread::sleep(Duration::from_millis(500));
        if beat(file) == first {
            return true;
        }
    }
    false
}

struct Fakes {
    old: (PathBuf, PathBuf),
    new: (PathBuf, PathBuf),
}

/// Removes the temporary folders when the test ends, on a pass and on a failure.
impl Drop for Fakes {
    fn drop(&mut self) {
        for (_, heartbeat) in [&self.old, &self.new] {
            let _ = std::fs::remove_dir_all(heartbeat.parent().unwrap());
        }
    }
}

fn open<'a>(
    cx: &'a mut TestAppContext,
    test: &str,
) -> (Fakes, Entity<MainView>, &'a mut VisualTestContext) {
    // A real loader thread wakes the test scheduler from outside: allow it.
    cx.executor().allow_parking();
    let fakes = Fakes {
        old: fake_git(test, "old"),
        new: fake_git(test, "new"),
    };
    let (old, new) = (fakes.old.0.clone(), fakes.new.0.clone());
    let loader: StartLoad = Rc::new(move |folder, _| {
        let git = if folder.ends_with("new") { &new } else { &old };
        Session::start(
            folder,
            LoadOptions {
                git: Some(git.clone()),
                ..LoadOptions::default()
            },
        )
    });
    // The folders must be repositories, or the load fails before it runs `git log`.
    let folder = fakes.old.1.parent().unwrap().join("old");
    init_repository(&folder);
    init_repository(&fakes.new.1.parent().unwrap().join("new"));
    let first = loader(&folder, gitmedussa_core::RunOrigin::User);
    let window = common::open_now(cx, |cx| {
        gitmedussa::bind_main_keys(cx);
        open_main_window_with_loader(StartState::Repository(folder), Some(first), loader, cx)
    });
    let view = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    (fakes, view, cx)
}

#[gpui::test]
fn closing_the_first_tab_kills_its_git_and_opening_another_does_not(cx: &mut TestAppContext) {
    let (fakes, view, cx) = open(cx, "replace");
    wait_until_beating(&fakes.old.1);
    cx.dispatch_action(OpenRepository);
    let new = fakes.new.1.parent().unwrap().join("new");
    cx.platform()
        .simulate_path_prompt_response(move |_| Some(vec![new.clone()]));
    cx.run_until_parked();
    wait_until_beating(&fakes.new.1);
    // The old repository goes on in its tab in the background.
    wait_until_beating(&fakes.old.1);
    view.update(cx, |main, cx| {
        let first = main.tabs()[0].id;
        main.close_tab(first, cx);
    });
    cx.run_until_parked();
    assert!(wait_until_silent(&fakes.old.1), "the old git still runs");
    wait_until_beating(&fakes.new.1);
    // Closing stops the new one too.
    cx.dispatch_action(CloseTab);
    cx.run_until_parked();
    assert!(wait_until_silent(&fakes.new.1), "the new git still runs");
}

#[gpui::test]
fn closing_the_repository_kills_its_git(cx: &mut TestAppContext) {
    let (fakes, _view, cx) = open(cx, "close");
    wait_until_beating(&fakes.old.1);
    cx.dispatch_action(CloseTab);
    cx.run_until_parked();
    assert!(wait_until_silent(&fakes.old.1), "the git still runs");
}
