//! A thousand starts and stops of the file watcher leak no thread, file descriptor or handle.
//! Its own test binary with one test: thread and descriptor counts are per process, and other
//! tests running at the same time would change them.
#[path = "support/process_counts.rs"]
mod process_counts;
mod support;

use std::time::{Duration, Instant};

use gitmedussa_core::{WatchRoots, Watcher};
use process_counts::counts;
use support::*;

const CYCLES: usize = 1_000;

#[test]
fn a_thousand_starts_and_stops_leak_nothing() {
    let dir = TempDir::new("watch-cycles");
    let root = dir.path().join("repo");
    std::fs::create_dir_all(root.join(".git")).unwrap();
    let roots = WatchRoots {
        work_tree: Some(root.clone()),
        git_dir: root.join(".git"),
        common_dir: root.join(".git"),
    };
    // One cycle first, so what the system keeps for good after its first use (libdispatch's
    // worker pool, the FSEvents client connection) is in the baseline.
    drop(Watcher::start(&roots, |_| {}).unwrap());
    let base = counts();

    for i in 0..CYCLES {
        let watcher = Watcher::start(&roots, |_| {}).expect("start");
        if i % 10 == 0 {
            // A change in flight while the watcher stops.
            std::fs::write(root.join(format!("f{}.txt", i % 50)), "x").unwrap();
        }
        drop(watcher);
    }

    // Idle pool workers leave after a few seconds; wait for the counts to come back.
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
