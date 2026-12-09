//! Tests of a running watcher, with events injected below the operating system layer: they go
//! through the platform's own queue (macOS) or thread (Windows), its timer and its stop path.
//!
//! The operating system may still deliver the creation of the test folder after the start (a
//! rescan: the watched folder itself changed), even in the same batch as a later change. Tests
//! that read signals prove the watch live and wait for quiet first; tests with their own sink
//! only count signals holding the class they inject.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::*;

const TIMEOUT: Duration = Duration::from_secs(30);

/// A folder under the system temporary folder with an empty `.git` folder, removed when dropped.
struct Repo {
    path: PathBuf,
}

impl Repo {
    fn new(label: &str) -> Repo {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "gitmedussa-watch-unit-{}-{n}-{label}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(path.join(".git")).unwrap();
        Repo { path }
    }

    fn roots(&self) -> WatchRoots {
        WatchRoots {
            work_tree: Some(self.path.clone()),
            git_dir: self.path.join(".git"),
            common_dir: self.path.join(".git"),
        }
    }

    /// The canonical path of `rel` (with `/` between names), as the operating system would
    /// report it. Joined name by name: a Windows `\\?\` path does not split on `/`.
    fn real(&self, rel: &str) -> PathBuf {
        rel.split('/')
            .fold(canonical(&self.path), |p, name| p.join(name))
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn canonical(path: &Path) -> PathBuf {
    platform::canonical_local_dir(path).expect("a watchable folder")
}

/// Starts a watcher, proves it live with a probe file, and waits until it has been quiet.
///
/// The creation of the test folder can come in the same batch as the probe. The folder's own
/// event is a rescan, which stands for every class, so the probe's work files do not show. Then
/// the probe is written again: the set-up events are out by then, so it arrives on its own.
fn start(repo: &Repo) -> (Watcher, Receiver<WatchSignal>) {
    let (tx, rx) = mpsc::channel();
    let watcher = Watcher::start(&repo.roots(), move |s| {
        let _ = tx.send(s);
    })
    .expect("the watcher starts");
    let end = Instant::now() + TIMEOUT;
    let mut probe = 0;
    loop {
        probe += 1;
        std::fs::write(repo.path.join("probe"), probe.to_string()).unwrap();
        let mut seen = is_work(&next_signal(&rx));
        while let Ok(s) = rx.recv_timeout(QUIET * 3) {
            seen |= is_work(&s);
            assert!(Instant::now() < end, "never quiet");
        }
        if seen {
            return (watcher, rx);
        }
        assert!(Instant::now() < end, "no probe arrived on its own");
    }
}

fn is_work(s: &WatchSignal) -> bool {
    matches!(s, WatchSignal::Changed(c) if c.contains(Changes::WORK_FILES))
}

fn next_signal(rx: &Receiver<WatchSignal>) -> WatchSignal {
    rx.recv_timeout(TIMEOUT)
        .expect("a signal within the timeout")
}

/// The classes of the next signal, which must be a change. A late event of the set-up can add
/// a rescan to it under heavy load, so tests check for the classes they expect, and for those
/// that must be absent.
fn next_changes(rx: &Receiver<WatchSignal>) -> Changes {
    match next_signal(rx) {
        WatchSignal::Changed(c) => c,
        other => panic!("expected a change, got {other:?}"),
    }
}

/// Waits until `f` is true, polling.
fn wait_for(what: &str, f: impl Fn() -> bool) {
    let end = Instant::now() + TIMEOUT;
    while !f() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn an_injected_change_reaches_the_sink_through_the_platform() {
    let repo = Repo::new("inject");
    let (watcher, rx) = start(&repo);
    watcher.backend().inject_change(&repo.real("src/a.rs"));
    let first = next_changes(&rx);
    assert!(first.contains(Changes::WORK_FILES), "{first:?}");
    assert!(
        !first.intersects(Changes::INDEX | Changes::REFS),
        "{first:?}"
    );
    watcher.backend().inject_change(&repo.real(".git/index"));
    watcher
        .backend()
        .inject_change(&repo.real(".git/refs/heads/main"));
    let second = next_changes(&rx);
    assert!(
        second.contains(Changes::INDEX | Changes::REFS),
        "{second:?}"
    );
}

#[test]
fn an_injected_ignore_rule_change_reaches_the_sink_with_its_class() {
    let repo = Repo::new("rules");
    let (watcher, rx) = start(&repo);
    watcher
        .backend()
        .inject_change(&repo.real("src/.gitignore"));
    let first = next_changes(&rx);
    assert!(
        first.contains(Changes::WORK_FILES | Changes::IGNORE_RULES),
        "{first:?}"
    );
    watcher
        .backend()
        .inject_change(&repo.real(".git/info/exclude"));
    let second = next_changes(&rx);
    assert!(
        second.contains(Changes::WORK_FILES | Changes::IGNORE_RULES),
        "{second:?}"
    );
}

#[test]
fn injected_noise_sends_nothing_but_is_heard() {
    let repo = Repo::new("noise");
    let (watcher, rx) = start(&repo);
    let before = watcher.events_heard();
    watcher
        .backend()
        .inject_change(&repo.real(".git/index.lock"));
    watcher
        .backend()
        .inject_change(&repo.real(".git/objects/ab/cd"));
    wait_for("the noise to be heard", || {
        watcher.events_heard() >= before + 2
    });
    watcher.backend().inject_change(&repo.real("a.txt"));
    let seen = next_changes(&rx);
    assert!(seen.contains(Changes::WORK_FILES), "{seen:?}");
    assert!(
        !seen.contains(Changes::INDEX),
        "the lock file was not dropped"
    );
}

#[test]
fn an_overflow_is_a_rescan() {
    let repo = Repo::new("overflow");
    let (watcher, rx) = start(&repo);
    watcher.backend().inject_overflow();
    assert!(next_changes(&rx).contains(Changes::RESCAN));
}

/// Why [`start`] may write its probe more than once: a batch holding the watched folder itself
/// is one rescan, and the rest of it is not classified.
#[cfg(target_os = "macos")]
#[test]
fn a_batch_holding_the_watched_folder_is_one_rescan_for_all_of_it() {
    use super::fsevents_flags::{ITEM_CREATED, ITEM_IS_FILE, ITEM_MODIFIED};
    let repo = Repo::new("root-batch");
    let (watcher, rx) = start(&repo);
    watcher.backend().inject(vec![
        (canonical(&repo.path), ITEM_CREATED),
        (repo.real("probe"), ITEM_MODIFIED | ITEM_IS_FILE),
    ]);
    let seen = next_changes(&rx);
    assert!(seen.contains(Changes::RESCAN), "{seen:?}");
    assert!(!seen.contains(Changes::WORK_FILES), "{seen:?}");
}

#[test]
fn pause_keeps_changes_for_resume() {
    let repo = Repo::new("pause");
    let (watcher, rx) = start(&repo);
    watcher.pause();
    let before = watcher.events_heard();
    watcher
        .backend()
        .inject_change(&repo.real(".git/refs/stash"));
    wait_for("the change to be heard", || watcher.events_heard() > before);
    // Longer than the quiet window: a running watcher would have sent it by now.
    std::thread::sleep(QUIET * 3);
    assert!(rx.try_recv().is_err(), "nothing is sent while paused");
    assert!(watcher.resume().contains(Changes::STASH));
    watcher.backend().inject_change(&repo.real("b.txt"));
    assert!(next_changes(&rx).contains(Changes::WORK_FILES));
}

#[test]
fn drop_waits_for_a_running_sink_and_nothing_is_sent_after() {
    let repo = Repo::new("drop-order");
    let calls = Arc::new(AtomicUsize::new(0));
    let finished = Arc::new(AtomicBool::new(false));
    let (entered_tx, entered_rx) = mpsc::channel();
    let watcher = {
        let calls = Arc::clone(&calls);
        let finished = Arc::clone(&finished);
        let entered_tx = Mutex::new(entered_tx);
        Watcher::start(&repo.roots(), move |_| {
            if calls.fetch_add(1, Ordering::SeqCst) == 0 {
                let _ = entered_tx.lock().unwrap().send(());
                std::thread::sleep(Duration::from_millis(300));
                finished.store(true, Ordering::SeqCst);
            }
        })
        .unwrap()
    };
    watcher.backend().inject_change(&repo.real("a.txt"));
    entered_rx.recv_timeout(TIMEOUT).expect("the sink runs");
    drop(watcher);
    assert!(
        finished.load(Ordering::SeqCst),
        "drop returned while the sink was still running"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[test]
fn a_change_pending_at_drop_is_never_sent() {
    let repo = Repo::new("drop-pending");
    let calls = Arc::new(AtomicUsize::new(0));
    let watcher = {
        let calls = Arc::clone(&calls);
        Watcher::start(&repo.roots(), move |s| {
            if is_work(&s) {
                calls.fetch_add(1, Ordering::SeqCst);
            }
        })
        .unwrap()
    };
    let before = watcher.events_heard();
    watcher.backend().inject_change(&repo.real("a.txt"));
    wait_for("the change to be heard", || watcher.events_heard() > before);
    drop(watcher);
    // The timer armed for the change would fire within the quiet window.
    std::thread::sleep(QUIET * 3);
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

/// Every count on the shared state (the stream's, a pending timer's, a running callback's) is
/// given back after drop, so nothing of the watcher outlives it for long.
#[test]
fn dropping_the_watcher_frees_what_it_shared() {
    let repo = Repo::new("freed");
    let watcher = Watcher::start(&repo.roots(), |_| {}).unwrap();
    let before = watcher.events_heard();
    watcher.backend().inject_change(&repo.real("a.txt"));
    wait_for("the change to be heard", || watcher.events_heard() > before);
    let hub = watcher.hub_weak();
    drop(watcher);
    wait_for("the shared state to be freed", || hub.upgrade().is_none());
}

#[test]
fn the_watcher_can_be_dropped_from_inside_its_sink() {
    let repo = Repo::new("drop-inside");
    let slot: Arc<Mutex<Option<Watcher>>> = Arc::new(Mutex::new(None));
    let (done_tx, done_rx) = mpsc::channel();
    let watcher = {
        let slot = Arc::clone(&slot);
        let done_tx = Mutex::new(done_tx);
        Watcher::start(&repo.roots(), move |s| {
            if !is_work(&s) {
                return;
            }
            let taken = slot.lock().unwrap().take();
            drop(taken);
            let _ = done_tx.lock().unwrap().send(());
        })
        .unwrap()
    };
    let backend_inject = |w: &Watcher| w.backend().inject_change(&repo.real("a.txt"));
    backend_inject(&watcher);
    *slot.lock().unwrap() = Some(watcher);
    done_rx
        .recv_timeout(TIMEOUT)
        .expect("drop inside the sink returned");
    assert!(slot.lock().unwrap().is_none());
}

#[test]
fn the_watcher_can_be_paused_from_inside_its_sink() {
    let repo = Repo::new("pause-inside");
    let slot: Arc<Mutex<Option<Watcher>>> = Arc::new(Mutex::new(None));
    let (done_tx, done_rx) = mpsc::channel();
    let watcher = {
        let slot = Arc::clone(&slot);
        let done_tx = Mutex::new(done_tx);
        Watcher::start(&repo.roots(), move |s| {
            if !is_work(&s) {
                return;
            }
            if let Some(w) = slot.lock().unwrap().as_ref() {
                w.pause();
            }
            let _ = done_tx.lock().unwrap().send(());
        })
        .unwrap()
    };
    *slot.lock().unwrap() = Some(watcher);
    if let Some(w) = slot.lock().unwrap().as_ref() {
        w.backend().inject_change(&repo.real("a.txt"));
    }
    done_rx
        .recv_timeout(TIMEOUT)
        .expect("pause inside the sink returned");
    assert!(slot.lock().unwrap().take().is_some());
}

#[test]
fn a_panicking_sink_loses_the_watch_without_crossing_the_boundary() {
    let repo = Repo::new("panic");
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let watcher = Watcher::start(&repo.roots(), move |s| {
        let _ = tx.lock().unwrap().send(s.clone());
        if matches!(s, WatchSignal::Changed(_)) {
            panic!("a sink that fails");
        }
    })
    .unwrap();
    watcher.backend().inject_change(&repo.real("a.txt"));
    // The first signal (the injected change, or the folder's own creation) makes it panic.
    assert!(matches!(next_signal(&rx), WatchSignal::Changed(_)));
    assert_eq!(next_signal(&rx), WatchSignal::Lost(CannotWatch::Internal));
}

#[test]
fn a_watch_whose_folder_was_replaced_is_no_longer_valid() {
    let repo = Repo::new("replaced");
    let watcher = Watcher::start(&repo.roots(), |_| {}).unwrap();
    assert!(watcher.still_valid());
    std::fs::rename(repo.path.join(".git"), repo.path.join("old-git")).unwrap();
    std::fs::create_dir(repo.path.join(".git")).unwrap();
    assert!(!watcher.still_valid(), "the path leads to another folder");
}

#[cfg(unix)]
#[test]
fn a_watch_whose_folder_was_moved_away_is_no_longer_valid() {
    let repo = Repo::new("moved");
    let watcher = Watcher::start(&repo.roots(), |_| {}).unwrap();
    let away = repo.path.with_extension("away");
    std::fs::rename(&repo.path, &away).unwrap();
    let valid = watcher.still_valid();
    std::fs::rename(&away, &repo.path).unwrap();
    assert!(!valid, "the path leads nowhere");
    assert!(watcher.still_valid(), "moved back: the same folder again");
}

#[test]
fn missing_and_non_folder_roots_cannot_be_watched() {
    let repo = Repo::new("bad-roots");
    let missing = repo.path.join("missing");
    let mut roots = repo.roots();
    roots.work_tree = Some(missing.clone());
    assert_eq!(
        Watcher::start(&roots, |_| {}).unwrap_err(),
        CannotWatch::Missing(missing)
    );
    let file = repo.path.join("file");
    std::fs::write(&file, "x").unwrap();
    let mut roots = repo.roots();
    roots.git_dir = file.clone();
    assert_eq!(
        Watcher::start(&roots, |_| {}).unwrap_err(),
        CannotWatch::NotADirectory(file)
    );
}

#[cfg(windows)]
#[test]
fn injected_records_are_walked_and_classified() {
    use super::records::tests::chain;
    let repo = Repo::new("records");
    let (watcher, rx) = start(&repo);
    let buf = chain(&[
        (1, ".git\\index.lock"),
        (3, ".git"),
        (5, ".git\\index"),
        (3, "src\\a.rs"),
    ]);
    watcher.backend().inject_records(0, buf);
    let seen = next_changes(&rx);
    assert!(
        seen.contains(Changes::INDEX | Changes::WORK_FILES),
        "{seen:?}"
    );
}

#[cfg(windows)]
#[test]
fn malformed_records_are_a_rescan() {
    use super::records::tests::record;
    let repo = Repo::new("malformed");
    let (watcher, rx) = start(&repo);
    let mut buf = record(0, 1, "a.txt");
    buf[8..12].copy_from_slice(&999u32.to_ne_bytes());
    watcher.backend().inject_records(0, buf);
    assert!(next_changes(&rx).contains(Changes::RESCAN));
}
