//! How many FSEvents streams the process may run.
//!
//! Measured on macOS 27 (the maintainer's Mac, 2026-12-07, with a throwaway program, not a test of
//! this crate): `FSEventStreamStart` fails once a process runs 512 streams; the limit is per
//! process (two processes ran 400 each). A stream made without `kFSEventStreamCreateFlagWatchRoot`
//! holds no file descriptor, so the open-file limit does not matter. With that flag a stream opens
//! every ancestor folder of each watched path (14 descriptors for a path 13 folders deep), which
//! exhausts the soft limit of 256 that a process started by launchd gets after about 18 streams.
//! The `notify` crate keeps a budget of a twelfth of the limit against a fault it describes as
//! FSEvents closing descriptor 0; this exhaustion is probably that fault (an inference: descriptor
//! 0 stayed open in every run here). The watcher does not use the flag (see `macos.rs`), and keeps
//! half the measured stream limit as its budget, so a start past it is a clear
//! [`super::CannotWatch::TooManyWatches`] rather than a failed start call.

#![cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]

use std::sync::atomic::{AtomicUsize, Ordering};

/// Streams the process may run at once: half the measured system limit of 512.
pub(crate) const STREAM_BUDGET: usize = 256;

// Enough for many repository tabs, and below the 512 streams at which `FSEventStreamStart` fails.
const _: () = assert!(STREAM_BUDGET >= 64 && STREAM_BUDGET < 512);

/// Streams counted against the budget until dropped.
#[derive(Debug)]
pub(crate) struct Reservation {
    counter: &'static AtomicUsize,
    paths: usize,
}

impl Drop for Reservation {
    fn drop(&mut self) {
        self.counter.fetch_sub(self.paths, Ordering::SeqCst);
    }
}

/// Counts `paths` streams against `counter` if the total stays within `budget`.
pub(crate) fn reserve(
    counter: &'static AtomicUsize,
    paths: usize,
    budget: usize,
) -> Option<Reservation> {
    let mut live = counter.load(Ordering::SeqCst);
    loop {
        let total = live.checked_add(paths).filter(|total| *total <= budget)?;
        match counter.compare_exchange_weak(live, total, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(_) => return Some(Reservation { counter, paths }),
            Err(now) => live = now,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering;

    #[test]
    fn reservations_stop_at_the_budget_and_return_on_drop() {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let a = reserve(&COUNTER, 2, 3).expect("2 of 3");
        assert!(reserve(&COUNTER, 2, 3).is_none(), "4 of 3");
        let b = reserve(&COUNTER, 1, 3).expect("3 of 3");
        assert_eq!(COUNTER.load(Ordering::SeqCst), 3);
        drop(a);
        assert_eq!(COUNTER.load(Ordering::SeqCst), 1);
        let c = reserve(&COUNTER, 2, 3).expect("3 of 3 again");
        drop((b, c));
        assert_eq!(COUNTER.load(Ordering::SeqCst), 0);
    }
}
