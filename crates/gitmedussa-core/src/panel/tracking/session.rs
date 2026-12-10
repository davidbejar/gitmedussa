//! What the ahead and behind steps of one open repository share: the counts already known, the
//! branches the panel shows now, and the places for counting processes.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use super::cache::PairCache;
use super::BATCH_PROCESSES as PROCESSES;

/// What the ahead and behind steps of one open repository share. Make one when the repository is
/// opened and drop it when it is closed: the counts it keeps go with it. Cheap to clone.
#[derive(Clone, Debug, Default)]
pub struct TrackingSession {
    inner: Arc<Inner>,
}

#[derive(Debug, Default)]
struct Inner {
    cache: Mutex<PairCache>,
    focus: Mutex<Vec<String>>,
    slots: Arc<Slots>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl TrackingSession {
    /// A session with nothing known yet.
    pub fn new() -> TrackingSession {
        TrackingSession::default()
    }

    /// The local branches the panel shows now (names like `feature/x`), in the order shown. A
    /// running step counts them before the rest; nothing already counted is counted again.
    pub fn set_focus(&self, branches: Vec<String>) {
        *lock(&self.inner.focus) = branches;
    }

    /// How many pairs of commit ids have their counts kept.
    pub fn cached_pairs(&self) -> usize {
        lock(&self.inner.cache).len()
    }

    /// The most counting processes that were alive at once in this session (tests read it).
    pub fn most_processes(&self) -> usize {
        self.inner.slots.most.load(Ordering::SeqCst)
    }

    pub(crate) fn cache(&self) -> MutexGuard<'_, PairCache> {
        lock(&self.inner.cache)
    }

    pub(crate) fn focus(&self) -> MutexGuard<'_, Vec<String>> {
        lock(&self.inner.focus)
    }

    pub(crate) fn slots(&self) -> &Arc<Slots> {
        &self.inner.slots
    }
}

/// The places for counting processes: at most [`BATCH_PROCESSES`](super::BATCH_PROCESSES) are
/// taken at once. A place is given
/// back only after its process has been reaped, so a step that was stopped and a step that
/// follows it never have more processes alive together.
#[derive(Debug, Default)]
pub(crate) struct Slots {
    taken: Mutex<usize>,
    freed: Condvar,
    running: AtomicUsize,
    most: AtomicUsize,
}

impl Slots {
    /// Takes a place, waiting while all are taken. `None`, without a place, as soon as
    /// `give_up` says so; whoever makes it say so calls [`Slots::wake`].
    pub(crate) fn take(&self, give_up: impl Fn() -> bool) -> Option<Slot<'_>> {
        let mut taken = lock(&self.taken);
        loop {
            if give_up() {
                return None;
            }
            if *taken < PROCESSES {
                *taken += 1;
                return Some(Slot { slots: self });
            }
            taken = self
                .freed
                .wait(taken)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Wakes every step that waits for a place, so that it looks at its `give_up` again.
    pub(crate) fn wake(&self) {
        let _taken = lock(&self.taken);
        self.freed.notify_all();
    }

    /// Counts a process as alive until the returned value is dropped.
    pub(crate) fn alive(&self) -> Alive<'_> {
        let now = self.running.fetch_add(1, Ordering::SeqCst) + 1;
        self.most.fetch_max(now, Ordering::SeqCst);
        Alive { slots: self }
    }
}

/// A taken place, given back when dropped.
#[derive(Debug)]
pub(crate) struct Slot<'a> {
    slots: &'a Slots,
}

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        let mut taken = lock(&self.slots.taken);
        *taken = taken.saturating_sub(1);
        self.slots.freed.notify_all();
    }
}

/// A process counted as alive.
#[derive(Debug)]
pub(crate) struct Alive<'a> {
    slots: &'a Slots,
}

impl Drop for Alive<'_> {
    fn drop(&mut self) {
        self.slots.running.fetch_sub(1, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;

    #[test]
    fn no_more_places_than_processes_are_taken_at_once() {
        let slots = Arc::new(Slots::default());
        let taken: Vec<_> = (0..PROCESSES)
            .map(|_| slots.take(|| false).expect("a free place"))
            .collect();
        assert_eq!(*lock(&slots.taken), PROCESSES);
        let waiting = {
            let slots = Arc::clone(&slots);
            std::thread::spawn(move || slots.take(|| false).is_some())
        };
        std::thread::sleep(Duration::from_millis(100));
        assert!(!waiting.is_finished(), "a fifth place was taken");
        drop(taken);
        assert!(
            waiting.join().unwrap(),
            "the waiting step got the freed place"
        );
        assert_eq!(*lock(&slots.taken), 0);
    }

    #[test]
    fn a_step_that_gives_up_while_waiting_takes_no_place() {
        let slots = Arc::new(Slots::default());
        let _taken: Vec<_> = (0..PROCESSES)
            .map(|_| slots.take(|| false).unwrap())
            .collect();
        let stop = Arc::new(AtomicBool::new(false));
        let waiting = {
            let (slots, stop) = (Arc::clone(&slots), Arc::clone(&stop));
            std::thread::spawn(move || slots.take(|| stop.load(Ordering::SeqCst)).is_none())
        };
        std::thread::sleep(Duration::from_millis(100));
        assert!(!waiting.is_finished());
        stop.store(true, Ordering::SeqCst);
        slots.wake();
        assert!(waiting.join().unwrap(), "it gave up without a place");
        assert_eq!(*lock(&slots.taken), PROCESSES);
    }

    #[test]
    fn the_most_processes_alive_at_once_is_remembered() {
        let session = TrackingSession::new();
        let slots = session.slots();
        let one = slots.alive();
        let two = slots.alive();
        drop(one);
        let three = slots.alive();
        assert_eq!(session.most_processes(), 2);
        drop((two, three));
        assert_eq!(slots.running.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn the_focus_is_replaced_and_the_cache_starts_empty() {
        let session = TrackingSession::new();
        assert_eq!(session.cached_pairs(), 0);
        session.set_focus(vec!["a".into(), "b".into()]);
        session.set_focus(vec!["c".into()]);
        assert_eq!(*session.focus(), ["c"]);
        // A clone is the same session.
        let clone = session.clone();
        clone.set_focus(Vec::new());
        assert!(session.focus().is_empty());
    }
}
