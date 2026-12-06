//! How many folders the process may watch with FSEvents.
//!
//! FSEvents has a fault of its own: with more watched paths than about a tenth of the open-file
//! limit across all live streams, it closes file descriptor 0 of the process. The `notify` crate
//! (9.0.0, `fsevent.rs`, `fsevents_path_budget`) therefore refuses paths past a twelfth of the
//! soft limit; this module keeps the same budget. A process started by launchd has a soft limit
//! of 256 (21 paths); a shell's is far higher. Past the budget, a start is
//! [`super::CannotWatch::TooManyWatches`].

#![cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]

use std::sync::atomic::{AtomicUsize, Ordering};

/// Streams the process may run at once (stub).
pub(crate) const STREAM_BUDGET: usize = 0;

/// The number of folders the process may watch at the open-file soft limit `soft_limit`.
pub(crate) fn path_budget(soft_limit: u64) -> usize {
    usize::try_from(soft_limit / 12).unwrap_or(usize::MAX)
}

/// Folders counted against the budget until dropped.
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

/// Counts `paths` folders against `counter` if the total stays within `budget`.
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
    fn the_stream_budget_stays_below_the_measured_system_limit() {
        assert!(STREAM_BUDGET >= 64, "enough for many repository tabs");
        assert!(
            STREAM_BUDGET < 512,
            "FSEventStreamStart fails at 512 streams"
        );
    }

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
