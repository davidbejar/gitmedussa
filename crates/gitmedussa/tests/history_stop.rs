//! The history screen really stops its `git` processes, not only its channels. The stand-in `git`
//! (a shell script) runs the real Git for everything except one subcommand, which it replaces
//! with a process that beats a heartbeat file for as long as it lives. Unix only: the stand-in is
//! a shell script.
//!
//! The tests close the screen, replace it and close its tab, and select another row while a read
//! is in flight, and then look for a beating process. The beat files are one per process
//! (`<name>.<pid>`), so a process that was not stopped cannot hide behind a new one.
#![cfg(unix)]

mod common;

use gitmedussa::{
    open_main_window_with_loader, source_with_git, CloseTab, MainView, Session, StartLoad,
    StartState, ViewKind,
};
use gitmedussa_core::{CommitBatchBuilder, CommitGraph, LoadEvent, ObjectId};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

fn real_git() -> PathBuf {
    std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|dir| dir.join("git"))
        .find(|path| path.is_file())
        .expect("git on PATH")
}

fn git(folder: &Path, args: &[&str]) -> String {
    let output = std::process::Command::new(real_git())
        .current_dir(folder)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.org"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?} failed");
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

/// A repository with a file that three commits changed. Returns the commits, newest first.
fn repository(dir: &Path) -> Vec<ObjectId> {
    let folder = dir.join("repo");
    std::fs::create_dir_all(&folder).unwrap();
    git(&folder, &["init", "-q", "-b", "main"]);
    let mut commits = Vec::new();
    for n in 1..=3 {
        std::fs::write(folder.join("notes.txt"), format!("version {n}\n")).unwrap();
        git(&folder, &["add", "notes.txt"]);
        git(&folder, &["commit", "-q", "-m", &format!("Change {n}")]);
        commits.push(ObjectId::from_hex(&git(&folder, &["rev-parse", "HEAD"])).unwrap());
    }
    commits.reverse();
    commits
}

/// A stand-in `git` that hangs (beating) in `hang`, a subcommand, and is the real Git otherwise.
fn stand_in(dir: &Path, hang: &str) -> PathBuf {
    let script = dir.join("git");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\n\
             case \" $* \" in *\" {hang} \"*) ;; *) exec '{}' \"$@\";; esac\n\
             d=\"${{0%/*}}\"; n=0\n\
             while [ $n -lt 1500 ]; do\n\
               n=$((n+1)); echo $n > \"$d/{hang}.$$.tmp\" && mv \"$d/{hang}.$$.tmp\" \"$d/{hang}.$$\"\n\
               sleep 0.02\n\
             done\n",
            real_git().display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    script
}

/// The beat files of the stand-in's processes of `hang`.
fn beat_files(dir: &Path, hang: &str) -> Vec<PathBuf> {
    let prefix = format!("{hang}.");
    std::fs::read_dir(dir)
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(&prefix) && !name.ends_with(".tmp"))
        })
        .collect()
}

fn beat(file: &Path) -> String {
    std::fs::read_to_string(file).unwrap_or_default()
}

/// The files among `files` whose process beats now (the content changes within 300 ms).
fn beating(files: &[PathBuf]) -> Vec<PathBuf> {
    let first: Vec<String> = files.iter().map(|file| beat(file)).collect();
    std::thread::sleep(Duration::from_millis(300));
    files
        .iter()
        .zip(first)
        .filter(|(file, before)| beat(file) != *before)
        .map(|(file, _)| file.clone())
        .collect()
}

/// Waits for `done`, letting the window's foreground tasks run while it waits (the history's
/// messages come from worker threads and are taken by a task).
fn wait_for(cx: &mut VisualTestContext, what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        cx.run_until_parked();
        if done() {
            return;
        }
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn wait_until_beating(cx: &mut VisualTestContext, dir: &Path, hang: &str, count: usize) {
    wait_for(cx, "a process to beat", || {
        beating(&beat_files(dir, hang)).len() >= count
    });
}

fn wait_until_none_beats(cx: &mut VisualTestContext, dir: &Path, hang: &str) -> bool {
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end {
        cx.run_until_parked();
        if beating(&beat_files(dir, hang)).is_empty() {
            return true;
        }
    }
    false
}

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn open<'a>(
    cx: &'a mut TestAppContext,
    test: &str,
    hang: &str,
) -> (
    Dir,
    Vec<ObjectId>,
    Entity<MainView>,
    &'a mut VisualTestContext,
) {
    // The history's worker threads wake the test scheduler from outside: allow it.
    cx.executor().allow_parking();
    let dir = Dir(std::env::temp_dir().join(format!(
        "gitmedussa-history-stop-{test}-{}",
        std::process::id()
    )));
    std::fs::create_dir_all(&dir.0).unwrap();
    let commits = repository(&dir.0);
    let git = stand_in(&dir.0, hang);
    let folder = dir.0.join("repo");
    let (events, session) = Session::injected();
    // The graph's own load: an opened repository with a few commits, so the page is drawn.
    let mut builder = CommitBatchBuilder::new();
    let mut info = common::info(true, CommitGraph::Single);
    info.work_tree = Some(folder.clone());
    info.git_dir = folder.join(".git");
    info.common_dir = folder.join(".git");
    events.unbounded_send(LoadEvent::Opened(info)).unwrap();
    events
        .unbounded_send(LoadEvent::Commits(common::chain_batch(
            &mut builder,
            0,
            5,
            5,
        )))
        .unwrap();
    std::mem::forget(events);
    let loader: StartLoad = Rc::new(|_, _| Session::injected().1);
    let window = common::open_now(cx, |cx| {
        gitmedussa::bind_main_keys(cx);
        gitmedussa::bind_history_keys(cx);
        open_main_window_with_loader(
            StartState::Repository(folder.clone()),
            Some(session),
            loader,
            cx,
        )
    });
    let view: Entity<MainView> = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    view.update(cx, |main, _| main.set_history_source(source_with_git(git)));
    (dir, commits, view, cx)
}

fn show(view: &Entity<MainView>, cx: &mut VisualTestContext, start: ObjectId) {
    let opened = cx.update(|window, app| {
        view.update(app, |main, cx| {
            main.open_file_history(b"notes.txt", start, ViewKind::Diff, window, cx)
        })
    });
    assert!(opened);
    cx.run_until_parked();
}

#[gpui::test]
fn closing_the_history_kills_the_log_run(cx: &mut TestAppContext) {
    let (dir, commits, view, cx) = open(cx, "close", "log");
    show(&view, cx, commits[0]);
    wait_until_beating(cx, &dir.0, "log", 1);
    cx.simulate_keystrokes("escape");
    assert!(!view.read_with(cx, |m, _| m.has_history()));
    assert!(
        wait_until_none_beats(cx, &dir.0, "log"),
        "a log process still runs"
    );
}

#[gpui::test]
fn replacing_the_history_kills_the_old_run(cx: &mut TestAppContext) {
    let (dir, commits, view, cx) = open(cx, "replace", "log");
    show(&view, cx, commits[0]);
    wait_until_beating(cx, &dir.0, "log", 1);
    show(&view, cx, commits[1]);
    wait_until_beating(cx, &dir.0, "log", 1);
    // Only the new run is left.
    wait_for(cx, "the old run to end", || {
        beating(&beat_files(&dir.0, "log")).len() == 1
    });
    cx.dispatch_action(CloseTab);
    cx.run_until_parked();
    assert!(
        wait_until_none_beats(cx, &dir.0, "log"),
        "closing the tab left a log process"
    );
}

#[gpui::test]
fn closing_the_tab_kills_the_log_run(cx: &mut TestAppContext) {
    let (dir, commits, view, cx) = open(cx, "tab", "log");
    show(&view, cx, commits[0]);
    wait_until_beating(cx, &dir.0, "log", 1);
    cx.dispatch_action(CloseTab);
    cx.run_until_parked();
    assert!(wait_until_none_beats(cx, &dir.0, "log"));
}

#[gpui::test]
fn selecting_another_row_stops_the_read_of_the_one_before(cx: &mut TestAppContext) {
    let (dir, commits, view, cx) = open(cx, "select", "cat-file");
    show(&view, cx, commits[0]);
    // The real log fills the list; the first row is selected and its trees are asked for.
    wait_until_beating(cx, &dir.0, "cat-file", 1);
    let history = view.read_with(cx, |m, _| m.history_view()).unwrap();
    assert_eq!(history.read_with(cx, |h, _| h.model().row_count()), 3);
    let before = beat_files(&dir.0, "cat-file");
    let selector: &'static str = Box::leak(format!("history-row-{}", commits[1]).into_boxed_str());
    let at = cx
        .debug_bounds(selector)
        .expect("the row is drawn")
        .center();
    cx.simulate_click(at, Modifiers::none());
    // A new read starts and the one before it is killed: one beating process at a time.
    wait_for(cx, "the new read", || {
        beat_files(&dir.0, "cat-file").len() > before.len()
    });
    wait_for(cx, "the old read to stop", || {
        beating(&beat_files(&dir.0, "cat-file")).len() == 1
    });
    cx.simulate_keystrokes("escape");
    assert!(
        wait_until_none_beats(cx, &dir.0, "cat-file"),
        "a cat-file process still runs after closing"
    );
}
