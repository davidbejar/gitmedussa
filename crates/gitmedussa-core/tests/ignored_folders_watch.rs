//! The ignored folders fed into a real file watcher: writes below them make no signal, while a
//! tracked file inside an ignored folder, and a git dir placed inside one, are still heard.
//!
//! Every wait polls with a generous time-out; no fixed sleep is an assertion. Absence is shown
//! against a later positive control: the ignored writes come first, then a ref is moved, and once
//! that ref change has arrived and the watcher is quiet, the classes seen must not hold the work
//! files. The helpers are local to this file on purpose.
#![cfg(any(target_os = "macos", windows))]

mod support;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use gitmedussa_core::{ignored_folders, Changes, Git, WatchRoots, WatchSignal, Watcher};
use support::*;

const TIMEOUT: Duration = Duration::from_secs(30);
/// How long without a signal counts as quiet: longer than the quiet window plus the FSEvents
/// latency.
const SETTLE: Duration = Duration::from_millis(800);

struct Watched {
    watcher: Watcher,
    rx: Receiver<WatchSignal>,
}

impl Watched {
    fn next(&self) -> Changes {
        match self.rx.recv_timeout(TIMEOUT) {
            Ok(WatchSignal::Changed(c)) => c,
            Ok(WatchSignal::Lost(why)) => panic!("the watch was lost: {why}"),
            Err(e) => panic!("no signal: {e:?}"),
        }
    }

    /// Waits until no signal came for [`SETTLE`]; returns what came meanwhile.
    fn settle(&self) -> Changes {
        let end = Instant::now() + TIMEOUT;
        let mut seen = Changes::NONE;
        loop {
            match self.rx.recv_timeout(SETTLE) {
                Ok(WatchSignal::Changed(c)) => seen |= c,
                Ok(WatchSignal::Lost(why)) => panic!("the watch was lost: {why}"),
                Err(RecvTimeoutError::Timeout) => return seen,
                Err(RecvTimeoutError::Disconnected) => panic!("the watcher is gone"),
            }
            assert!(Instant::now() < end, "never quiet");
        }
    }

    /// Collects signals until their classes together contain `want` (or a rescan), then waits
    /// for quiet; returns every class seen.
    fn until_quiet(&self, want: Changes) -> Changes {
        let end = Instant::now() + TIMEOUT;
        let mut seen = Changes::NONE;
        while !seen.contains(want) && !seen.contains(Changes::RESCAN) {
            let left = end.saturating_duration_since(Instant::now());
            match self.rx.recv_timeout(left) {
                Ok(WatchSignal::Changed(c)) => seen |= c,
                Ok(WatchSignal::Lost(why)) => panic!("the watch was lost: {why}"),
                Err(_) => panic!("timed out waiting for {want:?}; saw {seen:?}"),
            }
        }
        seen | self.settle()
    }
}

fn roots_of(root: &Path) -> WatchRoots {
    let out = git(
        root,
        [
            "rev-parse",
            "--path-format=absolute",
            "--git-dir",
            "--git-common-dir",
        ],
    );
    let mut lines = out.lines();
    WatchRoots {
        work_tree: Some(root.to_path_buf()),
        git_dir: PathBuf::from(lines.next().unwrap()),
        common_dir: PathBuf::from(lines.next().unwrap()),
    }
}

/// Starts watching `root`, feeds it the ignored folders Git reports, and waits until the watch
/// is live: a probe file is written until its change arrives, then the watcher must go quiet.
fn watch_with_ignored(root: &Path) -> (Watched, Vec<PathBuf>) {
    let (tx, rx) = mpsc::channel();
    let watcher = Watcher::start(&roots_of(root), move |s| {
        let _ = tx.send(s);
    })
    .expect("the watcher starts");
    let repo = Git::start(None).unwrap().open(root).unwrap();
    let folders = ignored_folders(&repo).unwrap().unwrap().into_folders();
    watcher.set_ignored_dirs(folders.clone());
    let w = Watched { watcher, rx };
    let end = Instant::now() + TIMEOUT;
    let mut probe = 0;
    loop {
        probe += 1;
        std::fs::write(root.join(".watch-probe"), format!("{probe}\n")).unwrap();
        if (w.next() | w.settle()).contains(Changes::WORK_FILES) {
            return (w, folders);
        }
        assert!(Instant::now() < end, "no probe arrived on its own");
    }
}

fn rel(path: &str) -> PathBuf {
    path.split('/').collect()
}

fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(rel(path));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

/// Writes a burst into every folder of `folders` (new subfolders included), then moves a ref,
/// and returns every class seen until that ref change has arrived and the watcher is quiet.
/// Retries while a rescan hides the classes (a rescan stands for everything).
fn burst_then_ref(w: &Watched, root: &Path, folders: &[&str]) -> Changes {
    let end = Instant::now() + TIMEOUT;
    for round in 0.. {
        for folder in folders {
            for i in 0..20 {
                write(root, &format!("{folder}/r{round}/f{i}.o"), "built\n");
                write(root, &format!("{folder}/top{i}.o"), &format!("{round}\n"));
            }
        }
        git(
            root,
            ["update-ref", &format!("refs/heads/probe{round}"), "HEAD"],
        );
        let seen = w.until_quiet(Changes::REFS);
        if !seen.contains(Changes::RESCAN) {
            return seen;
        }
        assert!(Instant::now() < end, "every round was a rescan");
    }
    unreachable!()
}

#[test]
fn writes_below_ignored_folders_make_no_signal_but_a_tracked_file_there_does() {
    let dir = TempDir::new("ignored-watch");
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    write(&root, ".gitignore", "target/\nnode_modules/\ngen/\n");
    write(&root, "a.txt", "a\n");
    write(&root, "gen/keep.txt", "keep\n");
    git(&root, ["add", ".gitignore", "a.txt"]);
    git(&root, ["add", "-f", "gen/keep.txt"]);
    git(&root, ["commit", "-q", "-m", "one"]);
    write(&root, "target/debug/x.o", "x");
    write(&root, "web/node_modules/pkg/index.js", "j");
    write(&root, "gen/out/y.o", "y");

    let (w, folders) = watch_with_ignored(&root);
    assert_eq!(
        folders,
        [rel("target"), rel("gen/out"), rel("web/node_modules")]
    );

    let seen = burst_then_ref(
        &w,
        &root,
        &["target/debug", "web/node_modules/pkg", "gen/out"],
    );
    assert!(seen.contains(Changes::REFS), "{seen:?}");
    assert!(
        !seen.contains(Changes::WORK_FILES),
        "writes below ignored folders made a work-file signal: {seen:?}"
    );

    // The force-added file inside the ignored `gen/` is tracked: its change is heard.
    write(&root, "gen/keep.txt", "edited\n");
    let seen = w.until_quiet(Changes::WORK_FILES);
    assert!(seen.contains(Changes::WORK_FILES), "{seen:?}");
    drop(w.watcher);
}

#[test]
fn a_git_dir_inside_an_ignored_folder_is_still_heard() {
    let dir = TempDir::new("ignored-watch-gitdir");
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    let git_dir = root.join("build").join("gitdir");
    std::fs::create_dir_all(root.join("build")).unwrap();
    git(
        &root,
        [
            "init",
            "-q",
            "--separate-git-dir",
            &git_dir.to_string_lossy(),
        ],
    );
    write(&root, ".gitignore", "build/\n");
    write(&root, "a.txt", "a\n");
    git(&root, ["add", ".gitignore", "a.txt"]);
    git(&root, ["commit", "-q", "-m", "one"]);
    write(&root, "build/out.o", "o");

    let (w, folders) = watch_with_ignored(&root);
    assert_eq!(folders, [rel("build")]);

    // The ref change lives below `build/`, which is ignored, yet it is the git dir: heard.
    git(&root, ["update-ref", "refs/heads/moved", "HEAD"]);
    let seen = w.until_quiet(Changes::REFS);
    assert!(seen.intersects(Changes::REFS | Changes::RESCAN), "{seen:?}");
    drop(w.watcher);
}
