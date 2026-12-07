//! A thousand starts and stops of the file watcher leak no thread, file descriptor or handle.
//! Its own test binary with one test: thread and descriptor counts are per process, and other
//! tests running at the same time would change them.
mod support;

use std::time::{Duration, Instant};

use gitmedussa_core::{WatchRoots, Watcher};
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

#[derive(Debug)]
struct Counts {
    /// Open file descriptors (Unix) or handles (Windows).
    handles: usize,
    /// Threads, where the platform lets a test count them.
    threads: Option<usize>,
}

impl Counts {
    /// Equal or lower, with a slack of two threads for system pool workers that come and go,
    /// and of a few handles for what the system opens lazily (a real leak is a thousand).
    fn within(&self, base: &Counts) -> bool {
        self.handles <= base.handles + 8
            && match (self.threads, base.threads) {
                (Some(now), Some(base)) => now <= base + 2,
                _ => true,
            }
    }
}

#[cfg(target_os = "macos")]
fn counts() -> Counts {
    let handles = std::fs::read_dir("/dev/fd").unwrap().count();
    let out = std::process::Command::new("ps")
        .args(["-M", "-p", &std::process::id().to_string()])
        .output()
        .unwrap();
    // A header line, then one line per thread.
    let threads = String::from_utf8_lossy(&out.stdout).lines().count() - 1;
    Counts {
        handles,
        threads: Some(threads),
    }
}

#[cfg(windows)]
fn counts() -> Counts {
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessHandleCount};
    let mut n = 0u32;
    // SAFETY: the pseudo handle of the current process needs no closing, and `n` is a valid
    // place for the count.
    let ok = unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut n) };
    assert_ne!(ok, 0, "GetProcessHandleCount failed");
    // A thread of ours that did not end would keep its directory and event handles open, so the
    // handle count also catches a leaked thread.
    Counts {
        handles: n as usize,
        threads: None,
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
fn counts() -> Counts {
    Counts {
        handles: 0,
        threads: None,
    }
}
