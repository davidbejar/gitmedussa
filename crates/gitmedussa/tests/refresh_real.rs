//! The automatic refresh end to end, on real files: the real watcher, the real loader and the
//! real Git behind the uncommitted panel and the left panel, in the window. A change made
//! outside reaches the view; a refresh with no outside change makes no further one. The window
//! is polled while the threads work, with a long time-out; no sleep is an assertion except the
//! quiet period of the last test, which can only be shown by waiting.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use gpui::TestBackgroundExecutorExt as _;

use gitmedussa::{
    open_main_window_with_refresh, real_watch, GraphView, MainView, PanelView, RealWorkTree,
    RefreshReason, Session, StartLoad, StartState, StartWatch, StartWorkTree, WatchPort,
    WorkTreePort,
};
use gitmedussa_core::{
    Changes, GitRef, LoadOptions, ObjectId, Result, Stash, StashFiles, UntrackedFolder,
    WorkTreeDiff, WorkTreeFileRequest, WorkTreeStatus,
};
use gpui::{Entity, TestAppContext};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const TIME_OUT: Duration = Duration::from_secs(30);

fn git(folder: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=Ada Lovelace",
            "-c",
            "user.email=ada@example.org",
        ])
        .args(["-c", "commit.gpgsign=false", "-c", "core.hooksPath="])
        .args(["-c", "maintenance.auto=false", "-c", "gc.auto=0"])
        .args(args)
        .current_dir(folder)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

fn commit(folder: &Path, file: &str) {
    std::fs::write(folder.join(file), file).unwrap();
    git(folder, &["add", "."]);
    git(folder, &["commit", "-q", "-m", file]);
}

/// A repository with three commits on `main`, in a folder of its own.
fn repository(name: &str) -> (PathBuf, PathBuf) {
    let base =
        std::env::temp_dir().join(format!("gitmedussa-refresh-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let repo = base.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    for file in ["one", "two", "three"] {
        commit(&repo, file);
    }
    (base, repo)
}

/// The real port, counting the status reads and the reads of the ignored folders.
struct Counting {
    real: RealWorkTree,
    statuses: AtomicUsize,
    folder_reads: AtomicUsize,
}

impl WorkTreePort for Counting {
    fn read_status(&self, origin: gitmedussa_core::RunOrigin) -> Result<Option<WorkTreeStatus>> {
        self.statuses.fetch_add(1, Ordering::SeqCst);
        self.real.read_status(origin)
    }

    fn untracked_files(
        &self,
        folder: &[u8],
        limit: usize,
        origin: gitmedussa_core::RunOrigin,
    ) -> Result<Option<UntrackedFolder>> {
        self.real.untracked_files(folder, limit, origin)
    }

    fn diff(
        &self,
        request: &WorkTreeFileRequest,
        origin: gitmedussa_core::RunOrigin,
    ) -> WorkTreeDiff {
        self.real.diff(request, origin)
    }

    fn stash_files(&self, stash: &Stash) -> Result<StashFiles> {
        self.real.stash_files(stash)
    }

    fn read_refs(&self, origin: gitmedussa_core::RunOrigin) -> Result<Vec<GitRef>> {
        self.real.read_refs(origin)
    }

    fn ignored_folders(&self, origin: gitmedussa_core::RunOrigin) -> Result<Option<Vec<PathBuf>>> {
        self.folder_reads.fetch_add(1, Ordering::SeqCst);
        self.real.ignored_folders(origin)
    }
}

/// The real watcher, recording each list of ignored folders it is given.
struct Recording {
    real: Box<dyn WatchPort>,
    lists: Arc<Mutex<Vec<Vec<PathBuf>>>>,
}

impl WatchPort for Recording {
    fn still_valid(&self) -> bool {
        self.real.still_valid()
    }

    fn events_heard(&self) -> u64 {
        self.real.events_heard()
    }

    fn set_ignored_dirs(&self, dirs: Vec<PathBuf>) {
        self.lists.lock().unwrap().push(dirs.clone());
        self.real.set_ignored_dirs(dirs);
    }

    fn take_pending(&self) -> Changes {
        self.real.take_pending()
    }
}

struct Rig<'a> {
    main: Entity<MainView>,
    graph: Entity<GraphView>,
    cx: &'a mut VisualTestContext,
    port: Arc<Counting>,
    loads: Arc<AtomicUsize>,
    /// Each list of ignored folders given to a watcher.
    lists: Arc<Mutex<Vec<Vec<PathBuf>>>>,
    base: PathBuf,
}

/// The window on `repo` as the application opens it, with the real watcher, after its first
/// load and its first status read.
fn open<'a>(cx: &'a mut TestAppContext, base: PathBuf, repo: &Path) -> Rig<'a> {
    cx.update(gitmedussa::bind_graph_keys);
    cx.update(gitmedussa::bind_filter_keys);
    cx.executor().allow_parking();
    let port = Arc::new(Counting {
        real: RealWorkTree::new(repo),
        statuses: AtomicUsize::new(0),
        folder_reads: AtomicUsize::new(0),
    });
    let lists: Arc<Mutex<Vec<Vec<PathBuf>>>> = Arc::default();
    let recorded = Arc::clone(&lists);
    let real = real_watch();
    let start_watch: StartWatch = Arc::new(move |roots, sink| {
        real(roots, sink).map(|real| {
            Box::new(Recording {
                real,
                lists: Arc::clone(&recorded),
            }) as Box<dyn WatchPort>
        })
    });
    let p = Arc::clone(&port);
    let start_work_tree: StartWorkTree = Rc::new(move |_| p.clone() as Arc<dyn WorkTreePort>);
    let loads = Arc::new(AtomicUsize::new(0));
    let l = Arc::clone(&loads);
    let start_load: StartLoad = Rc::new(move |folder: &Path, origin| {
        l.fetch_add(1, Ordering::SeqCst);
        Session::start(
            folder,
            LoadOptions {
                origin,
                ..LoadOptions::default()
            },
        )
    });
    let first = Session::start(repo, LoadOptions::default());
    let window = common::open_now(cx, |cx| {
        open_main_window_with_refresh(
            StartState::Repository(repo.to_path_buf()),
            Some(first),
            start_load,
            None,
            Some(start_work_tree),
            start_watch,
            cx,
        )
    });
    let main: Entity<MainView> = window.root(cx).expect("open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    // The test platform's window is never active by itself; Windows refreshes only an active one.
    cx.update(|window, _| window.activate_window());
    let graph = main.read_with(cx, |m, _| m.graph().unwrap());
    let mut rig = Rig {
        main,
        graph,
        cx,
        port,
        loads,
        lists,
        base,
    };
    rig.poll("the first load and the first status", |rig| {
        rig.graph.read_with(rig.cx, |g, _| g.load_finished())
            && rig.port.statuses.load(Ordering::SeqCst) > 0
    });
    rig
}

impl Rig<'_> {
    fn poll(&mut self, what: &str, mut done: impl FnMut(&mut Self) -> bool) {
        let start = Instant::now();
        loop {
            self.cx.run_until_parked();
            self.cx.update(|window, _| window.refresh());
            if done(self) {
                return;
            }
            assert!(start.elapsed() < TIME_OUT, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn row_count(&mut self) -> u32 {
        self.graph.read_with(self.cx, |g, _| g.row_count())
    }

    fn untracked(&mut self) -> Option<usize> {
        self.graph
            .read_with(self.cx, |g, _| g.uncommitted().map(|u| u.counts.untracked))
    }

    fn reads(&self) -> (usize, usize) {
        (
            self.port.statuses.load(Ordering::SeqCst),
            self.loads.load(Ordering::SeqCst),
        )
    }

    /// The last list of ignored folders given to the watcher, sorted.
    fn last_list(&self) -> Option<Vec<PathBuf>> {
        self.lists.lock().unwrap().last().cloned().map(|mut list| {
            list.sort();
            list
        })
    }

    /// Lets the window run for longer than the watcher's quiet period and its delivery, so a
    /// change it heard would have started a refresh.
    fn settle(&mut self) {
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(1500) {
            self.cx.run_until_parked();
            std::thread::sleep(Duration::from_millis(20));
        }
        self.cx.run_until_parked();
    }

    fn close(self) {
        self.main.update(self.cx, |m, cx| m.close_repository(cx));
        self.cx.run_until_parked();
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

#[gpui::test]
fn an_edit_to_a_working_file_reaches_the_uncommitted_lists(cx: &mut TestAppContext) {
    let (base, repo) = repository("edit");
    let mut rig = open(cx, base, &repo);
    assert_eq!(rig.untracked(), None, "a clean work tree has no row");
    std::fs::write(repo.join("new.txt"), "new\n").unwrap();
    rig.poll("the new file in the uncommitted lists", |rig| {
        rig.untracked() == Some(1)
    });
    rig.close();
}

#[gpui::test]
fn a_commit_made_outside_reaches_the_graph_and_keeps_the_selection(cx: &mut TestAppContext) {
    let (base, repo) = repository("commit");
    let mut rig = open(cx, base, &repo);
    assert_eq!(rig.row_count(), 3);
    let second = ObjectId::from_hex(&git(&repo, &["rev-parse", "HEAD~1"])).unwrap();
    rig.graph.update_in(rig.cx, |g, window, cx| {
        assert!(g.select_commit_id(&second, window, cx));
    });
    commit(&repo, "four");
    rig.poll("the new commit in the graph", |rig| rig.row_count() == 4);
    let selected = rig.graph.read_with(rig.cx, |g, _| g.selected_commit_id());
    assert_eq!(selected, Some(second));
    rig.close();
}

/// The loads keep the product's stash wait. On a very busy machine a load can run past it: the
/// graph then shows the stash's commits as ordinary rows, and the comparison is owed to the
/// next change (the product's choice, on the maintainer's list). The test makes that change
/// when it sees it, so it pins both paths: at once, or at the next change.
#[gpui::test]
fn a_stash_made_outside_reaches_the_graph_and_the_left_panel(cx: &mut TestAppContext) {
    let (base, repo) = repository("stash");
    let mut rig = open(cx, base, &repo);
    let panel: Entity<PanelView> = rig.main.read_with(rig.cx, |m, _| m.left_panel().unwrap());
    assert_eq!(rig.row_count(), 3);
    std::fs::write(repo.join("one"), "changed, then stashed").unwrap();
    git(&repo, &["stash", "push", "-q", "-m", "made outside"]);
    let id = ObjectId::from_hex(&git(&repo, &["rev-parse", "stash@{0}"])).unwrap();
    let mut nudges = 0;
    let mut last_nudge: Option<Instant> = None;
    rig.poll("the stash in the graph and the panel", |rig| {
        let (stashes, unresolved, busy) = rig.graph.read_with(rig.cx, |g, _| {
            let ids: Vec<ObjectId> = g.stashes().iter().map(|s| s.id).collect();
            (ids, g.stashes_unresolved(), g.is_refreshing())
        });
        let quiet = last_nudge.is_none_or(|at| at.elapsed() > Duration::from_secs(1));
        if unresolved && !busy && quiet {
            // The load ran past the wait: the next change compares again.
            nudges += 1;
            last_nudge = Some(Instant::now());
            std::fs::write(repo.join("nudge.txt"), nudges.to_string()).unwrap();
        }
        stashes == [id] && panel.read_with(rig.cx, |p, _| p.counts().stashes == 1)
    });
    if nudges > 0 {
        eprintln!("the stash arrived at a later change ({nudges} made)");
    }
    assert_eq!(
        rig.row_count(),
        4,
        "the stash's row; its index commit is hidden"
    );
    assert!(!rig.graph.read_with(rig.cx, |g, _| g.stashes_unresolved()));
    rig.close();
}

#[gpui::test]
fn a_branch_created_outside_appears_in_the_left_panel(cx: &mut TestAppContext) {
    let (base, repo) = repository("branch");
    let mut rig = open(cx, base, &repo);
    let panel: Entity<PanelView> = rig.main.read_with(rig.cx, |m, _| m.left_panel().unwrap());
    rig.poll("the panel's first sections", |rig| {
        panel.read_with(rig.cx, |p, _| p.counts().local == 1)
    });
    git(&repo, &["branch", "topic", "HEAD~1"]);
    rig.poll("the new branch in the left panel", |rig| {
        panel.read_with(rig.cx, |p, _| p.counts().local == 2)
    });
    rig.close();
}

#[gpui::test]
fn a_refresh_with_no_outside_change_makes_no_further_refresh(cx: &mut TestAppContext) {
    let (base, repo) = repository("quiet");
    let mut rig = open(cx, base, &repo);
    let (statuses, loads) = rig.reads();
    rig.main
        .update(rig.cx, |m, cx| m.refresh_now(RefreshReason::Manual, cx));
    rig.poll("the refresh's reads", |rig| {
        let (s, l) = rig.reads();
        s > statuses && l > loads
    });
    rig.poll("the refresh's end", |rig| {
        rig.graph.read_with(rig.cx, |g, _| !g.is_refreshing())
    });
    let after = rig.reads();
    // The watcher's own debounce is well under this; its reads cause no signal.
    let quiet = Instant::now();
    while quiet.elapsed() < Duration::from_secs(2) {
        rig.cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(rig.reads(), after, "no refresh loop");
    rig.close();
}

/// Windows refuses to delete a folder that a running program holds open (the watcher and the
/// long-lived `git` do), so a repository cannot be deleted while it is open there.
#[gpui::test]
#[cfg_attr(
    windows,
    ignore = "Windows refuses to delete a folder the program holds open"
)]
fn a_repository_deleted_while_open_keeps_the_last_view_and_says_so(cx: &mut TestAppContext) {
    let (base, repo) = repository("deleted");
    let mut rig = open(cx, base, &repo);
    assert_eq!(rig.row_count(), 3);
    std::fs::remove_dir_all(&repo).unwrap();
    // The watch hears it or is lost; a window return refreshes in any case.
    rig.cx.deactivate_window();
    rig.cx.run_until_parked();
    rig.cx.update(|window, _| window.activate_window());
    rig.poll("the note", |rig| {
        rig.main
            .read_with(rig.cx, |m, _| m.status_note().map(str::to_string))
            == Some("This repository is no longer there.".to_string())
    });
    assert_eq!(rig.row_count(), 3, "the last view stays");
    rig.close();
}

/// A repository folder renamed while open (decision item 18): the watch is no longer valid and
/// the path leads nowhere, so the note shows and nothing is read for it. On Windows the watch
/// follows the folder to its new name and says nothing; only the check on the return finds out.
///
/// Windows refuses to rename a folder that is the current folder of a running process, and a
/// short `git` run of the window (the left panel's reads, the status) is that for a moment: CI
/// refused the first attempt on x64 ("being used by another process") and accepted it on ARM64.
/// The window keeps running while the rename is tried again, until the time-out.
#[gpui::test]
fn a_repository_renamed_while_open_keeps_the_last_view_and_says_so(cx: &mut TestAppContext) {
    let (base, repo) = repository("renamed");
    let mut rig = open(cx, base.clone(), &repo);
    assert_eq!(rig.row_count(), 3);
    let (start, mut attempts) = (Instant::now(), 0);
    loop {
        rig.cx.run_until_parked();
        rig.cx.update(|window, _| window.refresh());
        attempts += 1;
        match std::fs::rename(&repo, base.join("moved")) {
            Ok(()) => break,
            Err(error) => assert!(
                start.elapsed() < TIME_OUT,
                "the rename was refused {attempts} times in {TIME_OUT:?}: {error}"
            ),
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    rig.cx.deactivate_window();
    rig.cx.run_until_parked();
    rig.cx.update(|window, _| window.activate_window());
    rig.poll("the note", |rig| {
        rig.main
            .read_with(rig.cx, |m, _| m.status_note().map(str::to_string))
            == Some("This repository is no longer there.".to_string())
    });
    assert_eq!(rig.row_count(), 3, "the last view stays");
    let reads = rig.reads();
    rig.cx.deactivate_window();
    rig.cx.run_until_parked();
    rig.cx.update(|window, _| window.activate_window());
    rig.cx.run_until_parked();
    assert_eq!(rig.reads(), reads, "a return reads nothing more");
    rig.close();
}

#[gpui::test]
fn a_git_folder_replaced_while_open_shows_the_new_history(cx: &mut TestAppContext) {
    let (base, repo) = repository("replaced");
    let other = base.join("other");
    std::fs::create_dir_all(&other).unwrap();
    git(&other, &["init", "-q", "-b", "main"]);
    for file in ["a", "b", "c", "d", "e"] {
        commit(&other, file);
    }
    let mut rig = open(cx, base.clone(), &repo);
    assert_eq!(rig.row_count(), 3);
    std::fs::rename(repo.join(".git"), base.join("old.git")).unwrap();
    std::fs::rename(other.join(".git"), repo.join(".git")).unwrap();
    // The window comes back: the watch is checked, and the history read again.
    rig.cx.deactivate_window();
    rig.cx.run_until_parked();
    rig.cx.update(|window, _| window.activate_window());
    rig.poll("the new history", |rig| rig.row_count() == 5);
    rig.close();
}

/// Decision item 16 end to end: writes inside a folder Git ignores make no refresh; a rule added
/// to `.gitignore` silences a second folder after the refresh it causes; removing the rule makes
/// that folder heard again. The status is checked at each step. Silence is shown by waiting
/// past the watcher's quiet period; the last step is the positive control.
#[gpui::test]
fn ignored_folders_make_no_refresh_and_follow_the_rules(cx: &mut TestAppContext) {
    let (base, repo) = repository("ignored");
    std::fs::write(repo.join(".gitignore"), "target/\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-q", "-m", "ignore target"]);
    std::fs::create_dir_all(repo.join("target")).unwrap();
    std::fs::write(repo.join("target").join("a.o"), "a").unwrap();
    std::fs::create_dir_all(repo.join("out")).unwrap();
    std::fs::write(repo.join("out").join("1.txt"), "1").unwrap();
    let mut rig = open(cx, base, &repo);
    let target = PathBuf::from("target");
    let out = PathBuf::from("out");
    rig.poll("the first list", |rig| {
        rig.last_list() == Some(vec![target.clone()])
    });
    assert_eq!(rig.untracked(), Some(1), "out/ is untracked");
    rig.settle();

    // A build writing into `target/`: no refresh.
    let reads = rig.reads();
    std::fs::write(repo.join("target").join("b.o"), "b").unwrap();
    rig.settle();
    assert_eq!(rig.reads(), reads, "a write in target/ refreshes nothing");

    // A rule for `out/`: the refresh it causes lists `out/` too.
    std::fs::write(repo.join(".gitignore"), "target/\nout/\n").unwrap();
    rig.poll("out/ listed and no longer untracked", |rig| {
        rig.last_list() == Some(vec![out.clone(), target.clone()]) && rig.untracked() == Some(0)
    });
    rig.settle();
    let reads = rig.reads();
    std::fs::write(repo.join("out").join("2.txt"), "2").unwrap();
    rig.settle();
    assert_eq!(rig.reads(), reads, "a write in out/ refreshes nothing");
    assert_eq!(rig.untracked(), Some(0));

    // The rule removed: `out/` leaves the list, and the status is read once more for what was
    // dropped while it was listed.
    let (statuses, _) = rig.reads();
    std::fs::write(repo.join(".gitignore"), "target/\n").unwrap();
    rig.poll("out/ untracked again and off the list", |rig| {
        rig.last_list() == Some(vec![target.clone()])
            && rig.untracked() == Some(1)
            && rig.reads().0 >= statuses + 2
    });
    rig.settle();

    // The positive control: a write in `out/` is heard again.
    let (statuses, _) = rig.reads();
    std::fs::write(repo.join("out").join("3.txt"), "3").unwrap();
    rig.poll("the write in out/ heard", |rig| rig.reads().0 > statuses);
    assert_eq!(rig.untracked(), Some(1));
    rig.close();
}
