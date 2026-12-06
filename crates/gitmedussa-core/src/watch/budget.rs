//! How many folders the process may watch with FSEvents.
//!
//! Stub.

#![cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]

use std::sync::atomic::AtomicUsize;

/// The number of folders the process may watch at the open-file soft limit `soft_limit`.
pub(crate) fn path_budget(_soft_limit: u64) -> usize {
    0
}

/// Folders counted against the budget until dropped.
#[derive(Debug)]
pub(crate) struct Reservation {
    counter: &'static AtomicUsize,
    paths: usize,
}

/// Counts `paths` folders against `counter` if the total stays within `budget`.
pub(crate) fn reserve(
    counter: &'static AtomicUsize,
    paths: usize,
    _budget: usize,
) -> Option<Reservation> {
    Some(Reservation { counter, paths })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering;

    #[test]
    fn the_budget_is_a_twelfth_of_the_open_file_limit() {
        assert_eq!(path_budget(256), 21);
        assert_eq!(path_budget(10_240), 853);
        assert_eq!(path_budget(11), 0);
        assert!(
            path_budget(u64::MAX) >= 1 << 20,
            "no limit: no practical budget"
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
