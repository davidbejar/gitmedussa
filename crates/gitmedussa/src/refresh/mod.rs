//! The automatic refresh of the open repository: its watcher, and what each change reads.

use crate::graph::OpenedHook;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender};
use gitmedussa_core::{CannotWatch, Changes, RepositoryInfo, WatchRoots, WatchSignal, Watcher};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

/// What the window asks of a running watcher. [`Watcher`] is the one the application uses;
/// tests put a hand in its place.
pub trait WatchPort: Send {
    /// [`Watcher::still_valid`].
    fn still_valid(&self) -> bool;
    /// [`Watcher::events_heard`].
    fn events_heard(&self) -> u64;
    /// [`Watcher::set_ignored_dirs`].
    fn set_ignored_dirs(&self, dirs: Vec<PathBuf>);
    /// Takes the classes heard but not signalled yet (still in the debounce): they will not be
    /// signalled. [`Watcher::pause`] then [`Watcher::resume`].
    fn take_pending(&self) -> Changes;
}

impl WatchPort for Watcher {
    fn still_valid(&self) -> bool {
        Watcher::still_valid(self)
    }

    fn events_heard(&self) -> u64 {
        Watcher::events_heard(self)
    }

    fn set_ignored_dirs(&self, dirs: Vec<PathBuf>) {
        Watcher::set_ignored_dirs(self, dirs)
    }

    fn take_pending(&self) -> Changes {
        self.pause();
        self.resume()
    }
}

/// Where a watcher sends its signals.
pub type WatchSink = Box<dyn Fn(WatchSignal) + Send>;

/// How a watcher is started on a repository's folders. Called on the loader's thread, when the
/// load has opened the repository and before it reads the history.
pub type StartWatch =
    Arc<dyn Fn(&WatchRoots, WatchSink) -> Result<Box<dyn WatchPort>, CannotWatch> + Send + Sync>;

/// The watcher of the installed operating system.
pub fn real_watch() -> StartWatch {
    Arc::new(|roots, sink| {
        Watcher::start(roots, sink).map(|watcher| Box::new(watcher) as Box<dyn WatchPort>)
    })
}

/// Why a refresh was asked for by hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefreshReason {
    /// The user asked for it (the Refresh command).
    Manual,
}

/// The folders to watch for what a load found when it opened the repository.
pub(crate) fn roots_of(info: &RepositoryInfo) -> WatchRoots {
    WatchRoots {
        work_tree: info.work_tree.clone(),
        git_dir: info.git_dir.clone(),
        common_dir: info.common_dir.clone(),
    }
}

/// A watcher's signal, with the number of the watcher that sent it.
pub(crate) type Tagged = (u32, WatchSignal);

/// The watcher of one repository, as the hook that starts it on the loader's thread leaves it.
#[derive(Default)]
pub(crate) struct Slot {
    /// The number of the last hook made; a hook that is not the last one keeps nothing.
    pub(crate) generation: u32,
    /// The folders the last watcher was started on.
    pub(crate) roots: Option<WatchRoots>,
    /// The running watcher, if any.
    pub(crate) watch: Option<Box<dyn WatchPort>>,
    /// A watcher started again found other folders than the one before (the repository was
    /// moved, or its `.git` replaced).
    pub(crate) moved: bool,
}

/// Locks the slot; a panic while it was held cannot leave it half written, so a poisoned lock is
/// used as it is.
pub(crate) fn lock(slot: &Mutex<Slot>) -> MutexGuard<'_, Slot> {
    slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// What the window needs to watch one repository: the slot the watcher is put in, the channel
/// its signals come through, and how a watcher is started.
pub struct WatchHandoff {
    pub(crate) slot: Arc<Mutex<Slot>>,
    pub(crate) tx: UnboundedSender<Tagged>,
    pub(crate) rx: Option<UnboundedReceiver<Tagged>>,
    pub(crate) start: StartWatch,
}

impl WatchHandoff {
    /// A handoff whose watchers are started by `start`.
    pub fn new(start: StartWatch) -> WatchHandoff {
        let (tx, rx) = futures::channel::mpsc::unbounded();
        WatchHandoff {
            slot: Arc::default(),
            tx,
            rx: Some(rx),
            start,
        }
    }

    /// A hook for a load's `Opened` that starts a watcher on the folders the load found, and
    /// puts it in the slot in place of the one before.
    pub(crate) fn hook(&self) -> OpenedHook {
        let generation = {
            let mut slot = lock(&self.slot);
            slot.generation += 1;
            slot.generation
        };
        let slot = Arc::clone(&self.slot);
        let tx = self.tx.clone();
        let start = Arc::clone(&self.start);
        Box::new(move |info| {
            let roots = roots_of(info);
            let sink: WatchSink = Box::new(move |signal| {
                let _ = tx.unbounded_send((generation, signal));
            });
            let started = start(&roots, sink).ok();
            let old = {
                let mut slot = lock(&slot);
                if slot.generation != generation {
                    return; // a later hook took over; `started` is dropped
                }
                slot.moved |= slot.roots.as_ref().is_some_and(|old| *old != roots);
                slot.roots = Some(roots);
                std::mem::replace(&mut slot.watch, started)
            };
            drop(old);
        })
    }
}
