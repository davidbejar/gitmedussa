//! The file watcher on real files and real Git runs, in temporary repositories.
//!
//! Every wait polls with a generous timeout; no fixed sleep is an assertion. Before each step the
//! test proves the watch live with a probe file and waits for quiet, so events of the set-up
//! (which the operating system may still deliver after the start) do not count. Assertions say
//! "contains", never "equals", except for the classes that must be absent.
mod support;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use gitmedussa_core::{read_status, CannotWatch, Changes, Git, WatchRoots, WatchSignal, Watcher};
use support::*;

const TIMEOUT: Duration = Duration::from_secs(30);
/// How long without a signal counts as quiet. Longer than the quiet window plus the FSEvents
/// latency.
const SETTLE: Duration = Duration::from_millis(800);

struct Watched {
    watcher: Watcher,
    rx: Receiver<WatchSignal>,
}

impl Watched {
    fn start(roots: &WatchRoots) -> Watched {
        let (tx, rx) = mpsc::channel();
        let watcher = Watcher::start(roots, move |s| {
            let _ = tx.send(s);
        })
        .expect("the watcher starts");
        Watched { watcher, rx }
    }

    /// The next signal's classes.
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

    /// Collects signals until their classes together contain `want`, or a rescan (which stands
    /// for every class); returns them all, with the number of signals.
    fn until(&self, want: Changes) -> (Changes, usize) {
        let end = Instant::now() + TIMEOUT;
        let mut seen = Changes::NONE;
        let mut count = 0;
        while !seen.contains(want) && !seen.contains(Changes::RESCAN) {
            let left = end.saturating_duration_since(Instant::now());
            match self.rx.recv_timeout(left) {
                Ok(WatchSignal::Changed(c)) => {
                    seen |= c;
                    count += 1;
                }
                Ok(WatchSignal::Lost(why)) => panic!("the watch was lost: {why}"),
                Err(_) => panic!("timed out waiting for {want:?}; saw {seen:?}"),
            }
        }
        (seen, count)
    }

    /// Like [`Watched::until`], then waits for quiet and adds what came after.
    fn until_quiet(&self, want: Changes) -> (Changes, usize) {
        let (seen, count) = self.until(want);
        (seen | self.settle(), count)
    }
}

/// A repository with one commit holding `a.txt`.
fn repo(dir: &TempDir) -> PathBuf {
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    std::fs::write(root.join("a.txt"), "a\n").unwrap();
    git(&root, ["add", "a.txt"]);
    git(&root, ["commit", "-q", "-m", "one"]);
    root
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

/// Starts watching `root` and waits until the watch is live: a probe file is written and its
/// change must arrive, then the watcher must go quiet. Set-up events can come in the same batch
/// as the probe; a rescan among them stands for every class and hides the probe's work files.
/// Then the probe is written again: the set-up events are out by then, so it arrives on its own.
fn watch(root: &Path) -> Watched {
    let w = Watched::start(&roots_of(root));
    let end = Instant::now() + TIMEOUT;
    let mut probe = 0;
    loop {
        probe += 1;
        std::fs::write(root.join(".watch-probe"), format!("{probe}\n")).unwrap();
        if (w.next() | w.settle()).contains(Changes::WORK_FILES) {
            return w;
        }
        assert!(Instant::now() < end, "no probe arrived on its own");
    }
}

#[test]
fn editing_a_working_file_is_work_files() {
    let dir = TempDir::new("watch-edit");
    let root = repo(&dir);
    let w = watch(&root);
    std::fs::write(root.join("a.txt"), "edited\n").unwrap();
    let (seen, _) = w.until_quiet(Changes::WORK_FILES);
    assert!(
        !seen.intersects(Changes::RESCAN | Changes::REFS),
        "{seen:?}"
    );
}

#[test]
fn a_commit_is_refs_and_index_and_never_a_rescan() {
    let dir = TempDir::new("watch-commit");
    let root = repo(&dir);
    let w = watch(&root);
    std::fs::write(root.join("b.txt"), "b\n").unwrap();
    w.until_quiet(Changes::WORK_FILES);
    git(&root, ["add", "b.txt"]);
    git(&root, ["commit", "-q", "-m", "two"]);
    let (seen, _) = w.until_quiet(Changes::REFS | Changes::INDEX);
    assert!(!seen.contains(Changes::RESCAN), "{seen:?}");
}

#[test]
fn a_new_branch_is_refs() {
    let dir = TempDir::new("watch-branch");
    let root = repo(&dir);
    let w = watch(&root);
    git(&root, ["branch", "feature/x"]);
    let (seen, _) = w.until_quiet(Changes::REFS);
    assert!(!seen.contains(Changes::RESCAN), "{seen:?}");
}

#[test]
fn a_stash_is_stash() {
    let dir = TempDir::new("watch-stash");
    let root = repo(&dir);
    std::fs::write(root.join("a.txt"), "changed\n").unwrap();
    let w = watch(&root);
    git(&root, ["stash", "push", "-q"]);
    let (seen, _) = w.until_quiet(Changes::STASH);
    assert!(!seen.contains(Changes::RESCAN), "{seen:?}");
}

/// Packing refs writes `packed-refs.new` before renaming it; publishing server info writes
/// `info/refs_*` the same way. Both are refs, not a rescan.
#[test]
fn packing_refs_and_server_info_are_refs_not_a_rescan() {
    let dir = TempDir::new("watch-pack-refs");
    let root = repo(&dir);
    git(&root, ["branch", "other"]);
    let w = watch(&root);
    git(&root, ["pack-refs", "--all"]);
    git(&root, ["update-server-info"]);
    let (seen, _) = w.until_quiet(Changes::REFS);
    assert!(!seen.contains(Changes::RESCAN), "{seen:?}");
}

/// A gc packs refs and objects and writes its own bookkeeping: refs, not a rescan.
#[test]
fn a_gc_is_refs_not_a_rescan() {
    let dir = TempDir::new("watch-gc");
    let root = repo(&dir);
    git(&root, ["branch", "other"]);
    let w = watch(&root);
    git(&root, ["gc", "--quiet"]);
    let (seen, _) = w.until_quiet(Changes::REFS);
    assert!(!seen.contains(Changes::RESCAN), "{seen:?}");
}

/// A split index writes its shared part through a temporary `sharedindex_*` file.
#[test]
fn a_split_index_is_index_not_a_rescan() {
    let dir = TempDir::new("watch-split-index");
    let root = repo(&dir);
    let w = watch(&root);
    git(&root, ["update-index", "--split-index"]);
    let (seen, _) = w.until_quiet(Changes::INDEX);
    assert!(!seen.contains(Changes::RESCAN), "{seen:?}");
    std::fs::write(root.join("a.txt"), "edited\n").unwrap();
    git(&root, ["add", "a.txt"]);
    let (seen, _) = w.until_quiet(Changes::INDEX);
    assert!(!seen.contains(Changes::RESCAN), "{seen:?}");
}

/// `git rebase --apply` keeps the patches it replays in `rebased-patches`; the operation itself
/// shows in `rebase-apply/`.
#[test]
fn a_rebase_with_apply_is_refs_not_a_rescan() {
    let dir = TempDir::new("watch-rebase-apply");
    let root = repo(&dir);
    let main = git(&root, ["rev-parse", "--abbrev-ref", "HEAD"]);
    let main = main.trim();
    git(&root, ["checkout", "-q", "-b", "topic"]);
    std::fs::write(root.join("t.txt"), "t\n").unwrap();
    git(&root, ["add", "t.txt"]);
    git(&root, ["commit", "-q", "-m", "topic"]);
    git(&root, ["checkout", "-q", main]);
    std::fs::write(root.join("m.txt"), "m\n").unwrap();
    git(&root, ["add", "m.txt"]);
    git(&root, ["commit", "-q", "-m", "main"]);
    git(&root, ["checkout", "-q", "topic"]);
    let w = watch(&root);
    git(&root, ["rebase", "--apply", "-q", main]);
    let (seen, _) = w.until_quiet(Changes::REFS);
    assert!(!seen.contains(Changes::RESCAN), "{seen:?}");
}

/// Git stores a symbolic link as the link itself and never follows it, and neither watch
/// follows one: a change behind a link to a folder elsewhere is not reported, and needs not be.
/// The link itself, created, retargeted or removed, is a working file.
#[cfg(unix)]
#[test]
fn a_symbolic_link_is_a_working_file_and_is_not_followed() {
    let dir = TempDir::new("watch-symlink");
    let root = repo(&dir);
    let elsewhere = dir.path().join("elsewhere");
    let other = dir.path().join("other");
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::fs::create_dir_all(&other).unwrap();
    let w = watch(&root);
    let link = root.join("link");
    std::os::unix::fs::symlink(&elsewhere, &link).unwrap();
    let (seen, _) = w.until_quiet(Changes::WORK_FILES);
    assert!(!seen.contains(Changes::RESCAN), "{seen:?}");

    let heard = w.watcher.events_heard();
    for i in 0..20 {
        std::fs::write(elsewhere.join(format!("behind-{i}.txt")), "x\n").unwrap();
    }
    // A change of our own after them: once it arrived, theirs would have too.
    std::fs::write(root.join("after.txt"), "a\n").unwrap();
    let (seen, _) = w.until_quiet(Changes::WORK_FILES);
    assert!(!seen.contains(Changes::RESCAN), "{seen:?}");
    let delta = w.watcher.events_heard() - heard;
    assert!(delta < 20, "{delta} events: the link was followed");

    std::fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink(&other, &link).unwrap();
    let (seen, _) = w.until_quiet(Changes::WORK_FILES);
    assert!(!seen.contains(Changes::RESCAN), "{seen:?}");
}

#[test]
fn a_burst_of_five_thousand_files_is_one_signal() {
    let dir = TempDir::new("watch-burst");
    let root = repo(&dir);
    let w = watch(&root);
    let out = root.join("out");
    std::fs::create_dir_all(&out).unwrap();
    for i in 0..5_000 {
        std::fs::write(out.join(format!("f{i}.txt")), "x").unwrap();
    }
    let (seen, count) = w.until(Changes::WORK_FILES);
    let after = w.settle();
    let total = count + usize::from(!after.is_empty());
    assert!(seen.contains(Changes::WORK_FILES));
    // One signal is expected. A second is tolerated: a slow runner may stall longer than the
    // quiet window in the middle of the burst. Thousands would mean no coalescing.
    assert!(total <= 2, "{total} signals for one burst");
    assert!(w.watcher.events_heard() > 0);
}

#[test]
fn a_linked_worktree_sees_its_own_files_and_not_the_main_index() {
    let dir = TempDir::new("watch-linked");
    let root = repo(&dir);
    let linked = dir.path().join("linked");
    git(
        &root,
        [
            "worktree",
            "add",
            "-q",
            "-b",
            "side",
            linked.to_str().unwrap(),
        ],
    );
    let w = watch(&linked);
    // The main checkout's index changes: nothing of the linked one.
    std::fs::write(root.join("main-only.txt"), "m\n").unwrap();
    git(&root, ["add", "main-only.txt"]);
    // Then a change of its own working files.
    std::fs::write(linked.join("a.txt"), "linked edit\n").unwrap();
    // A rescan would end the wait and hide an index change: it must be absent too.
    let (seen, _) = w.until_quiet(Changes::WORK_FILES);
    assert!(
        !seen.intersects(Changes::INDEX | Changes::RESCAN),
        "{seen:?}"
    );
    // A commit in the linked worktree: its own index and its branch.
    git(&linked, ["commit", "-q", "-am", "linked"]);
    let (seen, _) = w.until_quiet(Changes::REFS | Changes::INDEX);
    assert!(!seen.contains(Changes::RESCAN), "{seen:?}");
}

/// The Git engine runs every command with `GIT_OPTIONAL_LOCKS=0` (`git/run/command.rs`), so
/// opening the repository and reading its status, as the product does, never rewrite the index
/// and cannot start a refresh loop. Plain `git status` does rewrite it when the index's file
/// times are stale; that is the control.
#[test]
fn the_products_own_status_read_writes_nothing_the_watcher_reports() {
    let dir = TempDir::new("watch-own-status");
    let root = repo(&dir);
    age_file(&root.join("a.txt"));
    let w = watch(&root);

    let repository = Git::start(None)
        .expect("tests need git on PATH")
        .open(&root)
        .unwrap();
    let status = read_status(&repository).unwrap().expect("a work tree");
    // Git had to compare `a.txt`, whose times no longer match the index, and found it unchanged.
    assert_eq!(status.unstaged().count(), 0);
    // A change of our own after the status run: the first signals up to it must not hold the
    // index.
    std::fs::write(root.join("probe.txt"), "p\n").unwrap();
    // A rescan would end the wait and hide an index change: it must be absent too.
    let (seen, _) = w.until_quiet(Changes::WORK_FILES);
    assert!(
        !seen.intersects(Changes::INDEX | Changes::RESCAN),
        "{seen:?}"
    );

    plain_status(&root);
    let (seen, _) = w.until_quiet(Changes::INDEX);
    assert!(!seen.contains(Changes::RESCAN), "{seen:?}");
}

/// `git status` as a person runs it, optional locks allowed.
fn plain_status(root: &Path) {
    let mut cmd = Command::new(system_git());
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().to_ascii_uppercase().starts_with("GIT_") {
            cmd.env_remove(k);
        }
    }
    let out = cmd
        .current_dir(root)
        .args(["status", "--porcelain=v2"])
        .output()
        .unwrap();
    assert!(out.status.success());
}

#[test]
fn pause_remembers_a_real_change_for_resume() {
    let dir = TempDir::new("watch-pause");
    let root = repo(&dir);
    let w = watch(&root);
    w.watcher.pause();
    let heard = w.watcher.events_heard();
    git(&root, ["branch", "while-paused"]);
    let end = Instant::now() + TIMEOUT;
    while w.watcher.events_heard() == heard {
        assert!(Instant::now() < end, "the change was never heard");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(w.settle().is_empty(), "nothing is sent while paused");
    assert!(w.watcher.resume().contains(Changes::REFS));
}

#[cfg(target_os = "macos")]
#[test]
fn deleting_the_watched_folder_is_a_rescan() {
    let dir = TempDir::new("watch-root");
    let root = repo(&dir);
    let w = watch(&root);
    std::fs::remove_dir_all(&root).unwrap();
    w.until(Changes::RESCAN);
    // FSEvents watches by path: a folder made again at the same place is watched again.
    std::fs::create_dir_all(&root).unwrap();
    w.settle();
    std::fs::write(root.join("new.txt"), "n\n").unwrap();
    w.until(Changes::WORK_FILES);
}

/// The stream has no WatchRoot flag (it would hold a descriptor per ancestor folder), so moving
/// the watched folder itself is seen as an event on its own path.
#[cfg(target_os = "macos")]
#[test]
fn renaming_the_watched_folder_is_a_rescan() {
    let dir = TempDir::new("watch-rename");
    let root = repo(&dir);
    let w = watch(&root);
    std::fs::rename(&root, dir.path().join("moved")).unwrap();
    w.until(Changes::RESCAN);
}

#[test]
fn folders_that_cannot_be_watched_say_so() {
    let dir = TempDir::new("watch-cannot");
    let missing = dir.path().join("missing");
    let roots = WatchRoots {
        work_tree: None,
        git_dir: missing.clone(),
        common_dir: missing.clone(),
    };
    assert_eq!(
        Watcher::start(&roots, |_| {}).unwrap_err(),
        CannotWatch::Missing(missing)
    );
    let file = dir.path().join("file");
    std::fs::write(&file, "x").unwrap();
    let roots = WatchRoots {
        work_tree: None,
        git_dir: file.clone(),
        common_dir: file.clone(),
    };
    assert_eq!(
        Watcher::start(&roots, |_| {}).unwrap_err(),
        CannotWatch::NotADirectory(file)
    );
}

#[cfg(unix)]
#[test]
fn an_unreadable_folder_cannot_be_watched() {
    use std::os::unix::fs::PermissionsExt;
    let dir = TempDir::new("watch-unreadable");
    let locked = dir.path().join("locked");
    std::fs::create_dir_all(&locked).unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    let readable = std::fs::read_dir(&locked).is_ok(); // true when the tests run as root
    let roots = WatchRoots {
        work_tree: None,
        git_dir: locked.clone(),
        common_dir: locked.clone(),
    };
    let result = Watcher::start(&roots, |_| {});
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    if !readable {
        assert_eq!(result.unwrap_err(), CannotWatch::Unreadable(locked));
    }
}
