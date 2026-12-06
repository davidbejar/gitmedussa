//! Grouping a burst of changes into one signal: a quiet window, and a cap for bursts that do not
//! stop. Pure: the time is passed in, so tests drive it.
//!
//! Stub.

use std::time::{Duration, Instant};

use super::Changes;

/// The pending classes and when the burst started and last moved.
#[derive(Debug)]
pub(crate) struct Coalescer {
    pending: Changes,
    first: Option<Instant>,
    last: Option<Instant>,
    quiet: Duration,
    max_wait: Duration,
}

impl Coalescer {
    pub(crate) fn new(quiet: Duration, max_wait: Duration) -> Coalescer {
        Coalescer {
            pending: Changes::NONE,
            first: None,
            last: None,
            quiet,
            max_wait,
        }
    }

    /// Adds the classes of one batch of events seen at `now`. An empty set changes nothing.
    pub(crate) fn add(&mut self, _changes: Changes, _now: Instant) {}

    /// When the pending classes are due, if any are pending.
    pub(crate) fn due(&self) -> Option<Instant> {
        None
    }

    /// The pending classes, if they are due at `now`; they are then no longer pending.
    pub(crate) fn take_if_due(&mut self, _now: Instant) -> Option<Changes> {
        None
    }

    /// Every pending class, due or not.
    pub(crate) fn take_all(&mut self) -> Changes {
        Changes::NONE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUIET: Duration = Duration::from_millis(200);
    const MAX: Duration = Duration::from_secs(5);

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn nothing_pending_is_never_due() {
        let mut c = Coalescer::new(QUIET, MAX);
        let t0 = Instant::now();
        assert_eq!(c.due(), None);
        c.add(Changes::NONE, t0);
        assert_eq!(c.due(), None);
        assert_eq!(c.take_if_due(t0 + ms(10_000)), None);
    }

    #[test]
    fn one_change_is_due_after_the_quiet_window() {
        let mut c = Coalescer::new(QUIET, MAX);
        let t0 = Instant::now();
        c.add(Changes::INDEX, t0);
        assert_eq!(c.due(), Some(t0 + QUIET));
        assert_eq!(c.take_if_due(t0 + ms(199)), None);
        assert_eq!(c.take_if_due(t0 + QUIET), Some(Changes::INDEX));
        assert_eq!(c.due(), None, "taken");
        assert_eq!(c.take_if_due(t0 + ms(10_000)), None);
    }

    #[test]
    fn each_change_moves_the_quiet_window_and_classes_add_up() {
        let mut c = Coalescer::new(QUIET, MAX);
        let t0 = Instant::now();
        c.add(Changes::WORK_FILES, t0);
        c.add(Changes::REFS, t0 + ms(150));
        assert_eq!(c.due(), Some(t0 + ms(350)));
        assert_eq!(c.take_if_due(t0 + ms(300)), None);
        assert_eq!(
            c.take_if_due(t0 + ms(350)),
            Some(Changes::WORK_FILES | Changes::REFS)
        );
    }

    #[test]
    fn a_burst_that_never_pauses_is_due_at_the_cap() {
        let mut c = Coalescer::new(QUIET, MAX);
        let t0 = Instant::now();
        for i in 0..200 {
            c.add(Changes::WORK_FILES, t0 + ms(i * 50));
        }
        assert_eq!(c.due(), Some(t0 + MAX));
        assert_eq!(c.take_if_due(t0 + MAX), Some(Changes::WORK_FILES));
    }

    #[test]
    fn take_all_empties_whether_due_or_not() {
        let mut c = Coalescer::new(QUIET, MAX);
        let t0 = Instant::now();
        c.add(Changes::STASH, t0);
        assert_eq!(c.take_all(), Changes::STASH);
        assert_eq!(c.due(), None);
        assert_eq!(c.take_all(), Changes::NONE);
    }
}
