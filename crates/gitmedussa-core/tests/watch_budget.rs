//! The FSEvents path budget: at the open-file limit a process started by launchd gets (256), the
//! 22nd watched folder is refused with `TooManyWatches`, not a crash, and file descriptor 0 stays
//! open. Its own test binary: it lowers the open-file limit of the whole process.
#![cfg(target_os = "macos")]
mod support;

use std::ffi::c_int;

use gitmedussa_core::{CannotWatch, WatchRoots, Watcher};
use support::*;

#[repr(C)]
struct Rlimit {
    cur: u64,
    max: u64,
}

const RLIMIT_NOFILE: c_int = 8;

extern "C" {
    fn getrlimit(resource: c_int, rlp: *mut Rlimit) -> c_int;
    fn setrlimit(resource: c_int, rlp: *const Rlimit) -> c_int;
}

#[test]
fn past_the_budget_a_start_is_refused_and_nothing_breaks() {
    let mut limit = Rlimit { cur: 0, max: 0 };
    // SAFETY: `limit` is a valid `struct rlimit` (two `rlim_t`, `sys/resource.h`).
    assert_eq!(unsafe { getrlimit(RLIMIT_NOFILE, &mut limit) }, 0);
    limit.cur = 256;
    // SAFETY: as above; lowering the soft limit is always allowed.
    assert_eq!(unsafe { setrlimit(RLIMIT_NOFILE, &limit) }, 0);

    let dir = TempDir::new("watch-budget");
    let mut watchers = Vec::new();
    let refused = loop {
        let root = dir.path().join(format!("r{}", watchers.len()));
        std::fs::create_dir_all(&root).unwrap();
        let roots = WatchRoots {
            work_tree: None,
            git_dir: root.clone(),
            common_dir: root,
        };
        match Watcher::start(&roots, |_| {}) {
            Ok(w) => watchers.push(w),
            Err(e) => break e,
        }
        assert!(watchers.len() < 1000, "never refused");
    };
    assert_eq!(refused, CannotWatch::TooManyWatches { limit: 21 });
    assert_eq!(watchers.len(), 21);
    assert!(
        std::fs::metadata("/dev/fd/0").is_ok(),
        "file descriptor 0 was closed"
    );
    // Stopping one frees its place.
    watchers.pop();
    let root = dir.path().join("again");
    std::fs::create_dir_all(&root).unwrap();
    let roots = WatchRoots {
        work_tree: None,
        git_dir: root.clone(),
        common_dir: root,
    };
    watchers.push(Watcher::start(&roots, |_| {}).expect("a place is free again"));
}
