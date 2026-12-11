//! What the loader's threads share: the way to stop them, and the one place events are sent from.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::event::{LoadEvent, RepositoryInfo};
use crate::git::GitCancel;
use crate::refs::GitRef;
use crate::store::CommitBatch;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panic while holding one of these locks leaves nothing half-done worth refusing.
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// Stopping: `cancelled` means nobody is listening (no more events); `halted` means kill every
/// `git` run and start none (the load is ending, or one of its runs failed).
#[derive(Debug, Default)]
pub(super) struct Control {
    cancelled: AtomicBool,
    halted: AtomicBool,
    runs: Mutex<Vec<(u64, GitCancel)>>,
    next_run: AtomicU64,
    /// The most commits in a batch after the first; the consumer may change it while the load
    /// runs.
    batch: AtomicUsize,
}

impl Control {
    pub(super) fn new(batch: usize) -> Arc<Control> {
        Arc::new(Control {
            batch: AtomicUsize::new(batch),
            ..Control::default()
        })
    }

    /// The most commits in a batch after the first, as of now.
    pub(super) fn batch(&self) -> usize {
        self.batch.load(Ordering::Relaxed)
    }

    pub(super) fn set_batch(&self, batch: usize) {
        self.batch.store(batch, Ordering::Relaxed);
    }

    /// Stops everything and sends nothing more.
    pub(super) fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.halt();
    }

    /// Kills every registered run; runs registered later are killed at once.
    pub(super) fn halt(&self) {
        self.halted.store(true, Ordering::SeqCst);
        for (_, run) in lock(&self.runs).iter() {
            run.cancel();
        }
    }

    pub(super) fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    pub(super) fn is_halted(&self) -> bool {
        self.halted.load(Ordering::SeqCst)
    }

    /// Makes a run stoppable. Returns its number for [`Control::release`].
    pub(super) fn register(&self, run: GitCancel) -> u64 {
        let mut runs = lock(&self.runs);
        let number = self.next_run.fetch_add(1, Ordering::Relaxed);
        // `halt` sets its flag before it looks at the list, and this looks at the flag while
        // holding the list: one of the two sees the other.
        if self.is_halted() {
            run.cancel();
        }
        runs.push((number, run));
        number
    }

    /// Forgets a run's canceller (a kept one keeps the finished process's handle open, and makes
    /// waiting for the process poll).
    pub(super) fn release(&self, number: u64) {
        lock(&self.runs).retain(|(n, _)| *n != number);
    }
}

type Callback = Box<dyn FnMut(LoadEvent<CommitBatch>) -> bool + Send>;

struct State {
    callback: Callback,
    /// `Opened` has been sent.
    opened: bool,
    /// Refs that were ready before `Opened` went out.
    pending_refs: Option<Vec<GitRef>>,
    /// A final event has been sent.
    ended: bool,
}

/// The sink callback behind a lock, so the loader thread and the refs thread can both send, and
/// events keep their order: `Opened` first, `RefsKnown` never before it, one final event last.
pub(super) struct Sink {
    state: Mutex<State>,
    control: Arc<Control>,
}

impl Sink {
    pub(super) fn new(callback: Callback, control: Arc<Control>) -> Sink {
        Sink {
            state: Mutex::new(State {
                callback,
                opened: false,
                pending_refs: None,
                ended: false,
            }),
            control,
        }
    }

    /// Sends one event. False when the load is over: cancelled, ended, or the callback said stop
    /// (which cancels the load).
    fn deliver(&self, state: &mut State, event: LoadEvent<CommitBatch>) -> bool {
        if self.control.is_cancelled() || state.ended {
            return false;
        }
        state.ended |= matches!(event, LoadEvent::Finished { .. } | LoadEvent::Failed(_));
        let keep_going = (state.callback)(event);
        if !keep_going {
            self.control.cancel();
        }
        keep_going
    }

    /// A batch, `Finished` or `Failed`.
    pub(super) fn send(&self, event: LoadEvent<CommitBatch>) -> bool {
        let mut state = lock(&self.state);
        self.deliver(&mut state, event)
    }

    /// `Opened`, then the refs that were waiting for it.
    pub(super) fn send_opened(&self, info: RepositoryInfo) -> bool {
        let mut state = lock(&self.state);
        if !self.deliver(&mut state, LoadEvent::Opened(info)) {
            return false;
        }
        state.opened = true;
        match state.pending_refs.take() {
            Some(refs) => self.deliver(&mut state, LoadEvent::RefsKnown(refs)),
            None => true,
        }
    }

    /// `RefsKnown`, or kept until `Opened` has gone out.
    pub(super) fn send_refs(&self, refs: Vec<GitRef>) -> bool {
        let mut state = lock(&self.state);
        if self.control.is_cancelled() || state.ended {
            return false;
        }
        if !state.opened {
            state.pending_refs = Some(refs);
            return true;
        }
        self.deliver(&mut state, LoadEvent::RefsKnown(refs))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn info() -> RepositoryInfo {
        RepositoryInfo {
            work_tree: None,
            git_dir: "/x/.git".into(),
            common_dir: "/x/.git".into(),
            is_bare: true,
            commit_graph: crate::git::CommitGraph::Missing,
            opened_inside_work_tree: false,
        }
    }

    /// A sink whose callback records a word per event and answers `keep_going`.
    fn sink(keep_going: bool) -> (Sink, Arc<Control>, mpsc::Receiver<&'static str>) {
        let (tx, rx) = mpsc::channel();
        let control = Control::new(1);
        let callback = move |event: LoadEvent<CommitBatch>| {
            let word = match event {
                LoadEvent::Opened(_) => "opened",
                LoadEvent::Commits(_) => "commits",
                LoadEvent::RefsKnown(_) => "refs",
                LoadEvent::StashesKnown(_) => "stashes",
                LoadEvent::Finished { .. } => "finished",
                LoadEvent::Failed(_) => "failed",
            };
            let _ = tx.send(word);
            keep_going
        };
        (
            Sink::new(Box::new(callback), Arc::clone(&control)),
            control,
            rx,
        )
    }

    #[test]
    fn refs_that_are_ready_before_opened_wait_for_it() {
        let (sink, _control, rx) = sink(true);
        assert!(sink.send_refs(Vec::new()));
        assert!(rx.try_recv().is_err(), "nothing yet");
        assert!(sink.send_opened(info()));
        assert!(sink.send(LoadEvent::Commits(CommitBatch::default())));
        assert!(sink.send_refs(Vec::new()));
        assert!(sink.send(LoadEvent::Finished {
            total: 0,
            stashes_unresolved: false
        }));
        assert_eq!(
            rx.try_iter().collect::<Vec<_>>(),
            ["opened", "refs", "commits", "refs", "finished"]
        );
    }

    #[test]
    fn nothing_is_sent_after_the_final_event() {
        let (sink, _control, rx) = sink(true);
        assert!(sink.send(LoadEvent::Failed(crate::error::Error::GitNotFound)));
        assert!(!sink.send(LoadEvent::Commits(CommitBatch::default())));
        assert!(!sink.send_refs(Vec::new()));
        assert!(!sink.send(LoadEvent::Finished {
            total: 0,
            stashes_unresolved: false
        }));
        assert_eq!(rx.try_iter().collect::<Vec<_>>(), ["failed"]);
    }

    #[test]
    fn a_callback_that_says_stop_cancels_the_load() {
        let (sink, control, rx) = sink(false);
        assert!(!sink.send_opened(info()));
        assert!(control.is_cancelled());
        assert!(control.is_halted());
        assert!(!sink.send(LoadEvent::Finished {
            total: 0,
            stashes_unresolved: false
        }));
        assert_eq!(rx.try_iter().collect::<Vec<_>>(), ["opened"]);
    }

    #[test]
    fn a_cancelled_load_sends_nothing() {
        let (sink, control, rx) = sink(true);
        control.cancel();
        assert!(!sink.send_opened(info()));
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn halting_is_not_cancelling() {
        let (sink, control, rx) = sink(true);
        control.halt();
        assert!(!control.is_cancelled());
        assert!(sink.send(LoadEvent::Failed(crate::error::Error::GitNotFound)));
        assert_eq!(rx.try_iter().collect::<Vec<_>>(), ["failed"]);
    }
}
