//! Two hundred watchers, each dropped from inside its own sink, leak no thread, file descriptor
//! or handle. On Windows the watcher's thread is not joined by such a drop: it ends on its own
//! once the sink returns, and closes its folder handles and events then. Its own test binary with
//! one test: handle counts are per process.
//!
//! Shown to fail (CI, both Windows runners): `let inside = false;` in `Backend::drop`
//! (`windows.rs`); the drop then joins its own thread and the first cycle never finishes. The
//! handle count assertion itself (a thread that never ends) is not shown to fail.
#[path = "support/process_counts.rs"]
mod process_counts;
mod support;

use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use gitmedussa_core::{WatchRoots, Watcher};
use process_counts::counts;
use support::*;

const CYCLES: usize = 200;

#[test]
fn two_hundred_watchers_dropped_from_their_sinks_leak_nothing() {
    let dir = TempDir::new("watch-cycles-sink");
    let root = dir.path().join("repo");
    std::fs::create_dir_all(root.join(".git")).unwrap();
    let roots = WatchRoots {
        work_tree: Some(root.clone()),
        git_dir: root.join(".git"),
        common_dir: root.join(".git"),
    };
    one_cycle(&roots, &root, 0);
    let base = counts();

    for i in 1..=CYCLES {
        one_cycle(&roots, &root, i);
    }

    let end = Instant::now() + Duration::from_secs(60);
    let mut now = counts();
    while !now.within(&base) && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(250));
        now = counts();
    }
    eprintln!("before: {base:?}; after {CYCLES} cycles: {now:?}");
    assert!(
        now.within(&base),
        "after {CYCLES} cycles: {now:?}, before: {base:?}"
    );
}

/// Starts a watcher whose sink drops it, changes a file until the sink did, and returns.
fn one_cycle(roots: &WatchRoots, root: &std::path::Path, n: usize) {
    let slot: Arc<Mutex<Option<Watcher>>> = Arc::new(Mutex::new(None));
    let (done_tx, done_rx) = mpsc::channel();
    let watcher = {
        let slot = Arc::clone(&slot);
        let done_tx = Mutex::new(done_tx);
        Watcher::start(roots, move |_| {
            let taken = slot.lock().unwrap().take();
            let had = taken.is_some();
            drop(taken);
            if had {
                let _ = done_tx.lock().unwrap().send(());
            }
        })
        .expect("start")
    };
    *slot.lock().unwrap() = Some(watcher);
    let end = Instant::now() + Duration::from_secs(60);
    let mut writes = 0;
    loop {
        writes += 1;
        std::fs::write(root.join("f.txt"), format!("{n} {writes}\n")).unwrap();
        if done_rx.recv_timeout(Duration::from_millis(1000)).is_ok() {
            return;
        }
        assert!(
            Instant::now() < end,
            "cycle {n}: never dropped from the sink"
        );
    }
}
