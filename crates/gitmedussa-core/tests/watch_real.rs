//! The file watcher on real files and real Git runs, in temporary repositories.
//!
//! Every wait polls with a generous timeout; no fixed sleep is an assertion. Before each step the
//! test proves the watch live with a probe file and waits for quiet, so events of the set-up
//! (which the operating system may still deliver after the start) do not count. Assertions say
//! "contains", never "equals", except for the classes that must be absent.
mod support;

#[path = "support/watching.rs"]
mod watching;

use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gitmedussa_core::{CannotWatch, Changes, Git, WatchRoots, Watcher, read_status};
use support::*;
use watching::*;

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
///
/// Unix only because the test makes the link with `std::os::unix`. Its Windows twin, with
/// `symlink_dir` (which needs a privilege and skips without it), is in `watch_real_windows.rs`.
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
///
/// Two checks, each one that holds on a busy machine. On the files: every file of the git dir,
/// content and modification time, is the same after the product's read, and the same check does
/// see the plain run's rewrite. On the watcher: no signal of the `INDEX` class comes out of the
/// read. A rescan stands for every class and the system sends one when it drops events, so a
/// round with a rescan in it proves nothing and the read is made again (up to three rounds);
/// the test does not ask the watcher for silence. (It once failed with `WORK_FILES|RESCAN` on a
/// busy machine. The cause is probable, not proven: dropped or late events, not reproduced.)
#[test]
fn the_products_own_status_read_writes_nothing_the_watcher_reports() {
    let dir = TempDir::new("watch-own-status");
    let root = repo(&dir);
    age_file(&root.join("a.txt"));
    let w = watch(&root);

    let before = git_dir_state(&root);
    let repository = Git::start(None)
        .expect("tests need git on PATH")
        .open(&root)
        .unwrap();
    // The product's read, and what it must leave: nothing written into the git dir.
    let read = || {
        let status = read_status(&repository).unwrap().expect("a work tree");
        // Git had to compare `a.txt`, whose times no longer match the index, and found it
        // unchanged.
        assert_eq!(status.unstaged().count(), 0);
        assert!(
            git_dir_state(&root) == before,
            "the product's read wrote into the git dir"
        );
    };
    read();

    // The watcher's side: no `INDEX` signal comes out of the read. A rescan among the signals
    // stands for every class and may come from events the system dropped, so such a round proves
    // nothing: the read is made again. (Files made and removed within the read, which the
    // check above cannot see, are the watcher's `*.lock` and `objects/` noise, dropped by
    // design, or an unknown name, which is a rescan: not told apart from a dropped event.)
    for _ in 0..3 {
        let seen = w.settle();
        if seen.contains(Changes::RESCAN) {
            read();
            continue;
        }
        assert!(
            !seen.contains(Changes::INDEX),
            "the product's read made the watcher report the index: {seen:?}"
        );
        break;
    }

    // Whatever the operating system still delivers is out first.
    w.settle();
    plain_status(&root);
    assert!(
        git_dir_state(&root) != before,
        "the control did not rewrite the index: the check above could not see a write"
    );
    // The class itself must arrive; a rescan does not stand for it.
    w.until_class(Changes::INDEX, || {});
}

/// The files of the git dir with their content, and the modification time of the index.
fn git_dir_state(
    root: &Path,
) -> (
    std::collections::BTreeMap<std::path::PathBuf, Vec<u8>>,
    std::time::SystemTime,
) {
    let git_dir = root.join(".git");
    let modified = std::fs::metadata(git_dir.join("index"))
        .and_then(|m| m.modified())
        .expect("the index has a modification time");
    (snapshot(&git_dir), modified)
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
    // A set-up event that came late may have been sent before the pause took hold.
    while w.rx.try_recv().is_ok() {}
    let heard = w.watcher.events_heard();
    git(&root, ["branch", "while-paused"]);
    let end = Instant::now() + TIMEOUT;
    while w.watcher.events_heard() == heard {
        assert!(Instant::now() < end, "the change was never heard");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(w.settle().is_empty(), "nothing is sent while paused");
    // One change of Git's is several events, and on a busy machine the one that counts can be
    // heard after the first of them: then it was not missed while paused and comes as a signal.
    // A pause that dropped what it heard gives neither.
    if !w.watcher.resume().contains(Changes::REFS) {
        w.until_class(Changes::REFS, || {});
    }
}

/// Deleting the watched folder is a rescan, and a folder made again at its path is watched again.
///
/// macOS only: it is FSEvents that reports the folder's own path and watches the path again. The
/// Windows watch ends with `Lost` instead, and its test is
/// `deleting_the_watched_folder_loses_the_watch` in `watch_real_windows.rs`.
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
/// the watched folder itself is seen as an event on its own path. On Windows the rename is not
/// reported at all (`renaming_the_watched_folder_is_silent_but_not_valid` in
/// `watch_real_windows.rs`).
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

/// Unix only: it takes a folder whose permissions forbid listing it. Windows has no simple
/// equivalent (a folder that an access control list hides from the account would need another
/// account to set up and to run as), so there is no twin; `folders_that_cannot_be_watched_say_so`
/// covers the missing and not-a-folder refusals on every platform.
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

/// `Watcher::pause` waits for a sink call that is running on another thread, so that no signal
/// is sent once it has returned. A reviewer showed that without this test nothing failed when
/// `pause` stopped taking the sink lock.
///
/// The sink is held in a gate while another thread calls `pause`. Once the sink returns it sets
/// a flag, and the pause must not have returned before that. The short wait before the sink is
/// released only gives a `pause` that does not wait time to return early; a correct `pause`
/// cannot fail because of it.
///
/// Mutation that makes it fail: in `Hub::pause` (`hub.rs`) do not take the sink lock
/// (`let _sink = None::<std::sync::MutexGuard<'_, Option<Sink>>>;`).
#[test]
fn pause_waits_for_a_sink_call_running_on_another_thread() {
    let dir = TempDir::new("watch-pause-waits");
    let root = repo(&dir);
    let w = watch_gated(&root);
    w.gate().arm();
    std::fs::write(root.join("a.txt"), "edited\n").unwrap();
    w.gate().wait_entered();
    // The signal that held the sink is in the channel already.
    w.next();
    let finished = w.gate().finished_flag();
    let watcher = &w.watcher;

    let sink_was_done = std::thread::scope(|scope| {
        let pauser = scope.spawn(|| {
            watcher.pause();
            finished.load(Ordering::SeqCst)
        });
        let end = Instant::now() + Duration::from_millis(500);
        while Instant::now() < end && !pauser.is_finished() {
            std::thread::sleep(Duration::from_millis(10));
        }
        let early = pauser.is_finished();
        w.gate().release();
        let done = pauser.join().unwrap();
        assert!(!early, "pause returned while the sink was still running");
        done
    });
    assert!(sink_was_done, "pause returned before the sink did");

    // Signals sent before the pause returned may be in the channel; a change now is remembered,
    // not sent.
    while w.rx.try_recv().is_ok() {}
    let heard = w.watcher.events_heard();
    std::fs::write(root.join("c.txt"), "c\n").unwrap();
    let end = Instant::now() + TIMEOUT;
    while w.watcher.events_heard() == heard {
        assert!(Instant::now() < end, "the change was never heard");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(w.settle().is_empty(), "nothing is sent while paused");
    assert!(w.watcher.resume().contains(Changes::WORK_FILES));
}

/// The sink is called on a thread of the watcher, never on the caller's. On Windows it is the
/// watcher's own thread, named `gitmedussa-watch`, whose stack is 256 KiB: a sink that sends on
/// a channel and formats a string, as here, is far inside it. This test does not try to
/// overflow the stack.
///
/// Mutation: none that is small; it pins the documented contract.
#[test]
fn the_sink_runs_on_a_thread_that_is_not_the_callers() {
    let dir = TempDir::new("watch-sink-thread");
    let root = repo(&dir);
    let caller = std::thread::current().id();
    let (tx, rx) = mpsc::channel();
    let watcher = Watcher::start(&roots_of(&root), move |s| {
        // A realistic amount of work: format, a small buffer, a send.
        let text = format!("{s:?}");
        let buffer = [text.len() as u8; 4096];
        let here = std::thread::current();
        let _ = tx.send((here.id(), here.name().map(String::from), text, buffer[0]));
    })
    .expect("the watcher starts");
    let end = Instant::now() + TIMEOUT;
    let mut n = 0;
    let (id, name, text, _) = loop {
        n += 1;
        std::fs::write(root.join("probe.txt"), format!("{n}\n")).unwrap();
        if let Ok(heard) = rx.recv_timeout(Duration::from_secs(2)) {
            break heard;
        }
        assert!(Instant::now() < end, "the sink was never called");
    };
    assert_ne!(id, caller, "the sink ran on the caller's thread");
    assert!(text.contains("Changed"), "{text}");
    #[cfg(windows)]
    assert_eq!(name.as_deref(), Some("gitmedussa-watch"));
    let _ = name;
    drop(watcher);
}

/// Dropping the watcher from inside its own sink, with real files, returns and ends the sink
/// calls: the unit tests do it with injected events only. On Windows the drop must not join the
/// watcher's own thread.
///
/// Mutation that makes it fail: Windows, `Backend::drop` (`windows.rs`), `let inside = false;`
/// (the thread joins itself and the drop never returns); macOS, `Backend`'s `Drop` in
/// `macos.rs`, call the wait even when `in_callback_of` is true.
#[test]
fn the_watcher_can_be_dropped_from_inside_its_sink_on_real_files() {
    let dir = TempDir::new("watch-drop-inside");
    let root = repo(&dir);
    let slot: Arc<Mutex<Option<Watcher>>> = Arc::new(Mutex::new(None));
    let calls = Arc::new(AtomicUsize::new(0));
    let (done_tx, done_rx) = mpsc::channel();
    let watcher = {
        let slot = Arc::clone(&slot);
        let calls = Arc::clone(&calls);
        let done_tx = Mutex::new(done_tx);
        Watcher::start(&roots_of(&root), move |_| {
            calls.fetch_add(1, Ordering::SeqCst);
            let taken = slot.lock().unwrap().take();
            let had = taken.is_some();
            drop(taken); // the drop, on the sink's own thread
            if had {
                let _ = done_tx.lock().unwrap().send(());
            }
        })
        .expect("the watcher starts")
    };
    *slot.lock().unwrap() = Some(watcher);

    let end = Instant::now() + TIMEOUT;
    let mut n = 0;
    loop {
        n += 1;
        std::fs::write(root.join("probe.txt"), format!("{n}\n")).unwrap();
        if done_rx.recv_timeout(Duration::from_secs(2)).is_ok() {
            break;
        }
        assert!(
            Instant::now() < end,
            "the watcher was never dropped from its sink"
        );
    }
    assert!(slot.lock().unwrap().is_none());
    let at_drop = calls.load(Ordering::SeqCst);
    // Changes after the drop reach nobody.
    for i in 0..2 {
        std::fs::write(root.join(format!("after{i}.txt")), "x\n").unwrap();
        std::thread::sleep(Duration::from_millis(300));
    }
    std::thread::sleep(SETTLE);
    assert_eq!(
        calls.load(Ordering::SeqCst),
        at_drop,
        "a sink call followed"
    );
}

/// While the sink is busy nothing reads the folder's events: on Windows the 64 KiB buffer of the
/// folder overflows, on macOS the queue holds them. Either way the burst ends in a signal that
/// covers it (a rescan, or the class itself), never in silence. `burst` makes the changes while
/// the sink is held.
///
/// Mutation that makes it fail (Windows): in `read_one` (`windows.rs`), `Completion::Overflow =>
/// (Changes::NONE, 1)`; the lost events then give no rescan.
fn burst_while_the_sink_is_busy(root: &Path, want: Changes, burst: impl FnOnce()) {
    let w = watch_gated(root);
    w.gate().arm();
    std::fs::write(root.join("first.txt"), "1\n").unwrap();
    w.gate().wait_entered();
    // The signal that held the sink is in the channel already.
    w.next();
    burst();
    w.gate().release();
    let (seen, _) = w.until_quiet(want);
    eprintln!("a burst while the sink was busy gave {seen:?}");
    #[cfg(windows)]
    assert!(
        seen.contains(Changes::RESCAN),
        "the buffer should have overflowed into a rescan: {seen:?}"
    );
}

#[test]
fn a_burst_of_files_while_the_sink_is_busy_is_never_lost() {
    let dir = TempDir::new("watch-busy-sink");
    let root = repo(&dir);
    burst_while_the_sink_is_busy(&root, Changes::WORK_FILES, || {
        let out = root.join("out");
        std::fs::create_dir_all(&out).unwrap();
        for i in 0..3_000 {
            std::fs::write(out.join(format!("file-number-{i}.txt")), "x").unwrap();
        }
    });
}

/// The same with refs: a fetch that writes thousands of them.
#[test]
fn a_burst_of_refs_while_the_sink_is_busy_is_never_lost() {
    let dir = TempDir::new("watch-busy-sink-refs");
    let root = repo(&dir);
    burst_while_the_sink_is_busy(&root, Changes::REFS, || {
        let heads = root.join(".git").join("refs").join("heads").join("burst");
        std::fs::create_dir_all(&heads).unwrap();
        for i in 0..3_000 {
            std::fs::write(heads.join(format!("branch-number-{i}")), "0\n").unwrap();
        }
    });
}

/// A big commit writes thousands of loose objects, then moves the branch and the index. On
/// Windows the object store is watched too, so its records can overflow the buffer: the answer
/// is then a rescan. It must never be nothing, and where the refs are read from their own
/// records they must be there.
///
/// Mutation that makes it fail (macOS, which sees the refs): in `classify.rs`, `git_path`, a
/// path under `refs/` gives `Changes::NONE`.
#[test]
fn a_commit_of_thousands_of_objects_still_reports_the_moved_ref() {
    let dir = TempDir::new("watch-many-objects");
    let root = repo(&dir);
    let bulk = root.join("bulk");
    std::fs::create_dir_all(&bulk).unwrap();
    for i in 0..1_000 {
        std::fs::write(bulk.join(format!("file-{i}.txt")), format!("content {i}\n")).unwrap();
    }
    let w = watch(&root);
    git(&root, ["add", "-A"]);
    git(&root, ["commit", "-q", "-m", "bulk"]);
    let (seen, _) = w.until_quiet(Changes::REFS | Changes::INDEX);
    eprintln!("a commit of 1000 new objects gave {seen:?}");
    assert!(
        seen.contains(Changes::RESCAN) || seen.contains(Changes::REFS | Changes::INDEX),
        "{seen:?}"
    );
}

/// Work in a repository whose git dir is outside its work tree, so that two folders are
/// watched. `stream_in_work_tree` says which folder gets the constant stream of writes. The
/// busy folder sorts first, which is the one the Windows wait always reports first: if the
/// watcher did not take turns, the other folder would starve. The other folder gets one change
/// (a new ref, or a new working file) that must arrive as its own class within the time-out,
/// while the stream is still running. A rescan, which an overflow of the busy folder can
/// cause, does not count: the class bit itself must arrive.
fn fairness(stream_in_work_tree: bool) {
    let dir = TempDir::new("watch-fairness");
    let (work, gitdir) = if stream_in_work_tree {
        (dir.path().join("a-work"), dir.path().join("b-git"))
    } else {
        (dir.path().join("b-work"), dir.path().join("a-git"))
    };
    std::fs::create_dir_all(&work).unwrap();
    git(
        dir.path(),
        [
            "init".as_ref(),
            "-q".as_ref(),
            "--separate-git-dir".as_ref(),
            gitdir.as_os_str(),
            work.as_os_str(),
        ],
    );
    let roots = roots_of(&work);
    assert_ne!(roots.git_dir, work, "two folders are watched");
    let w = watch_roots(&roots, &work, || {});

    let (busy_dir, busy_name) = if stream_in_work_tree {
        (work.join("stream"), "s")
    } else {
        (gitdir.join("refs").join("heads").join("stream"), "r")
    };
    std::fs::create_dir_all(&busy_dir).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let written = Arc::new(AtomicUsize::new(0));
    // Two writers keep the busy folder busier than one does. A watcher that did not take turns
    // is still not starved on the runners, however: a watcher is faster than its writers.
    let writers: Vec<_> = (0..2)
        .map(|t| {
            let (stop, written) = (Arc::clone(&stop), Arc::clone(&written));
            let busy_dir = busy_dir.clone();
            std::thread::spawn(move || {
                let mut i = 0usize;
                while !stop.load(Ordering::SeqCst) {
                    let name = format!("{busy_name}{t}-{}", i % 400);
                    let _ = std::fs::write(busy_dir.join(name), format!("{i}\n"));
                    i += 1;
                    written.fetch_add(1, Ordering::SeqCst);
                    std::thread::yield_now();
                }
            })
        })
        .collect();
    let end = Instant::now() + TIMEOUT;
    while written.load(Ordering::SeqCst) < 200 {
        assert!(Instant::now() < end, "the stream never started");
        std::thread::sleep(Duration::from_millis(10));
    }

    let (target, want) = if stream_in_work_tree {
        (gitdir.join("refs").join("heads"), Changes::REFS)
    } else {
        (work.clone(), Changes::WORK_FILES)
    };
    let mut n = 0;
    let started = written.load(Ordering::SeqCst);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut last = Instant::now() - Duration::from_secs(1);
        w.until_class(want, || {
            // The change is made again from time to time: a rescan caused by the busy folder
            // can swallow one.
            if last.elapsed() >= Duration::from_millis(500) {
                n += 1;
                std::fs::write(target.join(format!("target-{n}")), format!("{n}\n")).unwrap();
                last = Instant::now();
            }
        })
    }));
    let still_streaming = written.load(Ordering::SeqCst) > started;
    stop.store(true, Ordering::SeqCst);
    for writer in writers {
        writer.join().unwrap();
    }
    let seen = match result {
        Ok(seen) => seen,
        Err(e) => std::panic::resume_unwind(e),
    };
    assert!(still_streaming, "the stream had stopped");
    eprintln!("fairness (stream in work tree: {stream_in_work_tree}): saw {seen:?}");
}

/// A constant stream of writes in the work tree does not keep a new ref in the git dir from
/// being reported.
///
/// NOT shown to fail: with `for i in [woke] {` in place of the `in_turn` call in `watch`
/// (`windows.rs`), which reads only the folder the wait reported, this test and its twin still
/// passed on both Windows runners with three writer threads. The watcher walks a read in
/// microseconds, so the busy folder's event is not set at every wait and the other folder gets
/// its turn anyway. The turn order itself is tested in `turns.rs`; this test guards that two
/// folders both deliver while one is busy.
#[test]
fn a_stream_in_the_work_tree_does_not_starve_the_git_dir() {
    fairness(true);
}

/// The same the other way round: a stream of ref writes does not starve the working files.
/// Not shown to fail either (see above).
#[test]
fn a_stream_in_the_git_dir_does_not_starve_the_work_tree() {
    fairness(false);
}
