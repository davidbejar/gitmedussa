//! FSEvents limits. At the open-file limit a process started by launchd gets (256), watchers hold
//! no file descriptors, so many more than 21 repositories can be watched; past the stream budget
//! a start is refused with `TooManyWatches`, not a crash, and file descriptor 0 stays open. Its
//! own test binary: it lowers the open-file limit of the whole process.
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
/// The budget the watcher keeps (`watch/budget.rs`).
const STREAMS: usize = 256;

unsafe extern "C" {
    fn getrlimit(resource: c_int, rlp: *mut Rlimit) -> c_int;
    fn setrlimit(resource: c_int, rlp: *const Rlimit) -> c_int;
}

fn open_descriptors() -> usize {
    std::fs::read_dir("/dev/fd").unwrap().count()
}

fn roots(dir: &TempDir, name: &str) -> WatchRoots {
    let root = dir.path().join(name);
    std::fs::create_dir_all(root.join(".git")).unwrap();
    WatchRoots {
        work_tree: Some(root.clone()),
        git_dir: root.join(".git"),
        common_dir: root.join(".git"),
    }
}

#[test]
fn watchers_hold_no_descriptors_and_past_the_budget_a_start_is_refused() {
    let mut limit = Rlimit { cur: 0, max: 0 };
    // SAFETY: `limit` is a valid `struct rlimit` (two `rlim_t`, `sys/resource.h`).
    assert_eq!(unsafe { getrlimit(RLIMIT_NOFILE, &mut limit) }, 0);
    limit.cur = 256;
    // SAFETY: as above; lowering the soft limit is always allowed.
    assert_eq!(unsafe { setrlimit(RLIMIT_NOFILE, &limit) }, 0);

    let dir = TempDir::new("watch-budget");
    let before = open_descriptors();
    let mut watchers = Vec::new();
    let refused = loop {
        match Watcher::start(&roots(&dir, &format!("r{}", watchers.len())), |_| {}) {
            Ok(w) => watchers.push(w),
            Err(e) => break e,
        }
        assert!(watchers.len() <= STREAMS, "never refused");
        if watchers.len() == 40 {
            assert!(
                open_descriptors() <= before + 1,
                "40 watchers hold {} descriptors more",
                open_descriptors() - before
            );
        }
    };
    assert_eq!(refused, CannotWatch::TooManyWatches { limit: STREAMS });
    assert_eq!(watchers.len(), STREAMS);
    assert!(
        std::fs::metadata("/dev/fd/0").is_ok(),
        "file descriptor 0 was closed"
    );
    // Stopping one frees its place.
    watchers.pop();
    watchers.push(Watcher::start(&roots(&dir, "again"), |_| {}).expect("a place is free again"));
}
