//! The window of the history tests that use a real repository and real `git` (through a stand-in
//! program that is the real `git` except for one command it can make hang, see
//! `examples/history-stand-in-git.rs`). The stand-in is a Rust program, so these tests run on
//! every system, and the processes it leaves are found by the files they beat, not by a process
//! list.

#![allow(dead_code)]

#[path = "../common/mod.rs"]
pub mod common;

use crate::visual::VisualTestContext;
use gpui::TestBackgroundExecutorExt as _;

use gitmedussa::{
    MainView, Session, StartLoad, StartState, open_main_window_with_loader, source_with_git,
    source_with_git_and_stall,
};
use gitmedussa_core::{CommitBatchBuilder, CommitGraph, GitRef, LoadEvent, ObjectId, RefKind};
use gpui::{Entity, TestAppContext};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

pub fn real_git() -> PathBuf {
    std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|dir| dir.join(if cfg!(windows) { "git.exe" } else { "git" }))
        .find(|path| path.is_file())
        .expect("git on PATH")
}

pub fn git(folder: &Path, args: &[&str]) -> String {
    let output = std::process::Command::new(real_git())
        .current_dir(folder)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.org"])
        .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

/// The commits of the test repository, by name. The file `notes.txt` changes in each; `side` is
/// on a branch that `main` does not contain.
pub struct Commits {
    /// Newest first: `main[0]` is the tip of `main`.
    pub main: Vec<ObjectId>,
    pub side: ObjectId,
}

/// A repository with four commits of `notes.txt` on `main` and one more on a side branch cut
/// from the oldest of them.
pub fn repository(folder: &Path) -> Commits {
    std::fs::create_dir_all(folder).unwrap();
    git(folder, &["init", "-q", "-b", "main"]);
    let mut main = Vec::new();
    for n in 1..=4 {
        std::fs::write(folder.join("notes.txt"), format!("version {n}\n")).unwrap();
        git(folder, &["add", "notes.txt"]);
        git(folder, &["commit", "-q", "-m", &format!("Change {n}")]);
        main.push(ObjectId::from_hex(&git(folder, &["rev-parse", "HEAD"])).unwrap());
    }
    git(folder, &["checkout", "-q", "-b", "side", "HEAD~3"]);
    std::fs::write(folder.join("notes.txt"), "side version\n").unwrap();
    git(folder, &["add", "notes.txt"]);
    git(folder, &["commit", "-q", "-m", "Side change"]);
    let side = ObjectId::from_hex(&git(folder, &["rev-parse", "HEAD"])).unwrap();
    git(folder, &["checkout", "-q", "main"]);
    main.reverse();
    Commits { main, side }
}

/// What the graph knows about `HEAD` when the screen opens.
#[derive(Clone, Copy)]
pub enum Head {
    /// No ref names it (an unborn branch, or the refs are not read yet).
    Unknown,
    /// The checked-out branch at `main[n]`.
    Branch(usize),
    /// A detached `HEAD` at `main[n]`.
    Detached(usize),
}

pub struct World {
    pub dir: Dir,
    pub commits: Commits,
    pub main: Entity<MainView>,
    /// Where the graph's own events are sent (so a test can send the refs later).
    pub loads: futures::channel::mpsc::UnboundedSender<LoadEvent<gitmedussa_core::CommitBatch>>,
}

pub struct Dir(pub PathBuf);

impl Dir {
    /// The folder of the stand-in and its files.
    pub fn tools(&self) -> PathBuf {
        self.0.join("tools")
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn stand_in_build() -> PathBuf {
    let exe = std::env::current_exe().expect("current_exe");
    let name = if cfg!(windows) {
        "history-stand-in-git.exe"
    } else {
        "history-stand-in-git"
    };
    exe.ancestors()
        .map(|dir| dir.join("examples").join(name))
        .find(|path| path.is_file())
        .unwrap_or_else(|| {
            panic!(
                "no examples/{name} above {}: run `cargo test -p gitmedussa`",
                exe.display()
            )
        })
}

/// Copies the stand-in into `<dir>/tools` with the given mode and returns its path.
pub fn install_stand_in(dir: &Dir, mode: &str) -> PathBuf {
    let tools = dir.tools();
    std::fs::create_dir_all(&tools).unwrap();
    let target = tools.join(if cfg!(windows) { "git.exe" } else { "git" });
    // A new file every time: macOS kills some starts of a program copied over one that has run.
    #[cfg(unix)]
    let _ = std::fs::remove_file(&target);
    std::fs::copy(stand_in_build(), &target).expect("copy the stand-in");
    std::fs::write(tools.join("mode.txt"), mode).unwrap();
    std::fs::write(tools.join("real-git.txt"), real_git().display().to_string()).unwrap();
    target
}

/// The refs for `head`, as the graph's load reports them.
pub fn refs_of(commits: &Commits, head: Head) -> Vec<GitRef> {
    match head {
        Head::Unknown => Vec::new(),
        Head::Branch(n) => vec![GitRef {
            kind: RefKind::LocalBranch,
            name: "main".into(),
            target: commits.main[n],
            is_checked_out: true,
        }],
        Head::Detached(n) => vec![GitRef {
            kind: RefKind::Head,
            name: "HEAD".into(),
            target: commits.main[n],
            is_checked_out: false,
        }],
    }
}

/// A window on the repository with the history source running the stand-in in `mode`.
pub fn open<'a>(
    cx: &'a mut TestAppContext,
    test: &str,
    mode: &str,
    head: Head,
) -> (World, &'a mut VisualTestContext) {
    open_with_stall(cx, test, mode, head, None)
}

/// Like [`open`], with the time after which a read of the sides counts as stalled.
pub fn open_with_stall<'a>(
    cx: &'a mut TestAppContext,
    test: &str,
    mode: &str,
    head: Head,
    stalled_after: Option<Duration>,
) -> (World, &'a mut VisualTestContext) {
    // The history's worker threads wake the test scheduler from outside: allow it.
    cx.executor().allow_parking();
    let dir = Dir(std::env::temp_dir().join(format!(
        "gitmedussa-test-{}-history-{test}",
        std::process::id()
    )));
    let _ = std::fs::remove_dir_all(&dir.0);
    let folder = dir.0.join("repo");
    let commits = repository(&folder);
    let program = install_stand_in(&dir, mode);
    let (events, session) = Session::injected();
    let mut builder = CommitBatchBuilder::new();
    let mut info = common::info(true, CommitGraph::Single);
    info.work_tree = Some(folder.clone());
    info.git_dir = folder.join(".git");
    info.common_dir = folder.join(".git");
    events.unbounded_send(LoadEvent::Opened(info)).unwrap();
    let refs = refs_of(&commits, head);
    if !refs.is_empty() {
        events.unbounded_send(LoadEvent::RefsKnown(refs)).unwrap();
    }
    events
        .unbounded_send(LoadEvent::Commits(common::chain_batch(
            &mut builder,
            0,
            5,
            5,
        )))
        .unwrap();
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
    let main: Entity<MainView> = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    main.update(cx, |main, _| {
        main.set_history_source(match stalled_after {
            Some(after) => source_with_git_and_stall(program, after),
            None => source_with_git(program),
        })
    });
    (
        World {
            dir,
            commits,
            main,
            loads: events,
        },
        cx,
    )
}

/// Opens the history of `notes.txt` from `start`.
pub fn show(world: &World, cx: &mut VisualTestContext, start: ObjectId) {
    let opened = cx.update(|window, app| {
        world.main.update(app, |main, cx| {
            main.open_file_history(b"notes.txt", start, gitmedussa::ViewKind::Diff, window, cx)
        })
    });
    assert!(opened);
    cx.run_until_parked();
}

// ---- Processes the stand-in left, found by their beat files ----------------------------------

pub fn beat_files(dir: &Dir, command: &str) -> Vec<PathBuf> {
    let prefix = format!("{command}.");
    std::fs::read_dir(dir.tools())
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| {
                    path.file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| name.starts_with(&prefix) && !name.ends_with(".tmp"))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn beat(file: &Path) -> String {
    std::fs::read_to_string(file).unwrap_or_default()
}

/// The files among `files` whose process beats now (the content changes within 300 ms).
pub fn beating(files: &[PathBuf]) -> Vec<PathBuf> {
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
pub fn wait_for(cx: &mut VisualTestContext, what: &str, mut done: impl FnMut() -> bool) {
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

pub fn wait_until_beating(cx: &mut VisualTestContext, world: &World, command: &str, count: usize) {
    wait_for(cx, "a process to beat", || {
        beating(&beat_files(&world.dir, command)).len() >= count
    });
}

pub fn wait_until_none_beats(cx: &mut VisualTestContext, world: &World, command: &str) -> bool {
    // Under the two minutes after which a stand-in nobody stopped ends by itself.
    let end = Instant::now() + Duration::from_secs(60);
    while Instant::now() < end {
        cx.run_until_parked();
        if beating(&beat_files(&world.dir, command)).is_empty() {
            return true;
        }
    }
    false
}

/// The arguments of every run of the stand-in so far, one per line.
pub fn runs(world: &World) -> String {
    std::fs::read_to_string(world.dir.tools().join("runs.txt")).unwrap_or_default()
}

/// How many `cat-file` processes the stand-in started in `slow-cat-file` mode.
pub fn spawns(world: &World) -> usize {
    std::fs::read_to_string(world.dir.tools().join("spawns.txt"))
        .map(|text| text.lines().count())
        .unwrap_or(0)
}

/// Like [`wait_for`], for a condition that reads the window (so it is given the context).
pub fn poll(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(30));
    }
}

/// Keeps the window running for `ms` milliseconds, so that what is going to happen has.
pub fn settle(cx: &mut VisualTestContext, ms: u64) {
    let end = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < end {
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub fn drawn(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    cx.debug_bounds(selector).is_some()
}

pub fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let at = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is drawn"))
        .center();
    cx.simulate_click(at, gpui::Modifiers::none());
    cx.run_until_parked();
}
