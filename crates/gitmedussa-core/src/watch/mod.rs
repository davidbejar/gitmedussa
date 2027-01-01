//! Watching a repository for changes on disk, so the views can refresh without a reload.
//!
//! [`Watcher::start`] watches the working files, the git dir and the common dir of one repository.
//! A linked worktree or a submodule keeps its git dir outside its working files, so all three
//! folders are given; any that lies inside another is not watched twice. The watcher uses the
//! operating system's own calls:
//!
//! - macOS: one FSEvents stream delivered on a serial dispatch queue. No thread of ours.
//! - Windows: `ReadDirectoryChangesW` on one thread of ours, one directory handle per watched
//!   folder (one for an ordinary repository), a 64 KiB buffer each.
//! - Elsewhere: [`CannotWatch::Unsupported`].
//!
//! The operating system's callback only sorts each path into a class (see [`Changes`]) and ORs
//! the class into a pending set. There is no queue of events, so memory stays bounded however
//! many events arrive. The sink gets one [`WatchSignal::Changed`] once nothing has changed for
//! [`QUIET`], or [`MAX_WAIT`] after the first change of a burst that does not stop.
//!
//! Git's own noise is dropped by the watcher: lock files, `objects/`, reflogs other than the
//! stash's, `ORIG_HEAD`, `FETCH_HEAD` and similar files that never change what the views show.
//! Working files are never dropped by name (a repository may track `target/` or a file ending in
//! `~`), only below the folders the caller lists with [`Watcher::set_ignored_dirs`]. An unknown
//! path inside the git dir becomes [`Changes::RESCAN`]: an extra refresh is better than a
//! missed one.
//!
//! # For the code that wires the refresh
//!
//! - Start the watcher before the first read of the repository, so no change falls between.
//!   Changes made moments before the start can still arrive once after it: FSEvents numbers an
//!   event when its service reads it, which can be after the stream started (measured: events of
//!   a folder created just before the start carried ids above the current id read before the
//!   stream was created). If such an event is the folder itself or `config`, the first signal is
//!   a rescan. On an idle repository nothing arrives (measured: 0 signals in 25 starts on the
//!   100,000-commit benchmark repository).
//! - Treat [`Changes::RESCAN`] as "anything may have changed".
//! - [`Changes::IGNORE_RULES`] comes with [`Changes::WORK_FILES`]: read the status as for any
//!   work-file change, and read the ignored folders again for [`Watcher::set_ignored_dirs`]. A
//!   rescan stands for it too. It is raised by the ignore-rule files, and by a listed folder,
//!   or a folder above one, that the system reports as created or renamed (see
//!   [`Changes::IGNORE_RULES`]).
//! - After the repository folder is renamed or a folder above it moves, the watch is not
//!   reliable: on macOS it hears nothing more (no WatchRoot flag, see `budget.rs`). On macOS
//!   moving or deleting a watched folder itself is reported as a rescan, but nothing after it.
//!   On Windows deleting it ends the watch with a [`WatchSignal::Lost`], and renaming or moving
//!   it is not reported at all (the watch follows the folder to its new name). The catch-up
//!   refresh on window activation and the manual refresh are the safety net: on each activation
//!   call [`Watcher::still_valid`], and when it returns false read the repository again and
//!   start a new watcher.
//! - [`Watcher::pause`] is strict: no change signal after it returns, and
//!   [`Watcher::resume`] returns everything that changed meanwhile.

use std::fmt;
use std::ops::{BitOr, BitOrAssign};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

mod budget;
mod classify;
mod coalesce;
mod fsevents_flags;
mod hub;
mod records;
mod turns;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as platform;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as platform;

#[cfg(not(any(target_os = "macos", windows)))]
mod unsupported;
#[cfg(not(any(target_os = "macos", windows)))]
use unsupported as platform;

use classify::Classifier;
use hub::{Hub, Timing};

/// How long nothing must change before a signal is sent.
///
/// FSEvents delivers a burst in groups about [`FSEVENTS_LATENCY`] apart, so the quiet window is
/// four times that: a burst still running is never taken for a quiet moment. Measured in the
/// watcher comparison: 20,000 file operations took 1.7 s and arrived as a steady stream.
pub const QUIET: Duration = Duration::from_millis(200);

/// The longest a change waits for a burst to end. A build or a checkout that never pauses for
/// [`QUIET`] still gets one signal every `MAX_WAIT`, so the view is never stale for long. A
/// checkout of 10,000 files (about a second on the measuring Mac) stays well inside it.
pub const MAX_WAIT: Duration = Duration::from_secs(5);

/// The FSEvents latency: the stream groups the events of this window into one callback.
pub const FSEVENTS_LATENCY: Duration = Duration::from_millis(50);

/// The classes of change a signal reports. A set: several classes can be present at once.
///
/// The refresh can stay small: a change in [`Changes::WORK_FILES`] alone needs a new status, not
/// a new graph. [`Changes::RESCAN`] means events may have been missed, or a path inside the git
/// dir was not recognised, and everything must be read again. It replaces every other class: a
/// signal holding it may lack the classes of the changes that came with it, so a consumer must
/// treat it as "anything may have changed", never test only for the other classes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Changes(u8);

impl Changes {
    /// Nothing changed.
    pub const NONE: Changes = Changes(0);
    /// `HEAD`, anything under `refs/`, `packed-refs`, `reftable/`, `shallow`.
    pub const REFS: Changes = Changes(1);
    /// The index of the checkout (`index`).
    pub const INDEX: Changes = Changes(1 << 1);
    /// The markers of a merge, rebase, cherry-pick or revert in progress.
    pub const OPERATION: Changes = Changes(1 << 2);
    /// The stash: `refs/stash` or its reflog `logs/refs/stash` (dropping an older stash changes
    /// only the reflog).
    pub const STASH: Changes = Changes(1 << 3);
    /// The working files, and what decides which of them are untracked (`.gitignore` files,
    /// `info/exclude`, `info/sparse-checkout`, `info/attributes`).
    pub const WORK_FILES: Changes = Changes(1 << 4);
    /// Read everything again: events were dropped or overflowed, the watched folder itself
    /// changed (deleted, moved, unmounted), the configuration changed, or a path in the git dir
    /// was not recognised. It stands for every other class: a signal holding it may lack the
    /// classes of the changes that came with it.
    pub const RESCAN: Changes = Changes(1 << 5);
    /// A file of ignore rules changed, was created, deleted or renamed: a `.gitignore` anywhere
    /// in the work tree, `info/exclude` or `info/sparse-checkout`. Or the system reported a
    /// creation or a rename at the path of a folder listed with [`Watcher::set_ignored_dirs`]
    /// or of a folder that holds one (a deletion alone does not count). macOS reports a move
    /// inside the work tree as a rename of both paths; Windows is expected to report a move
    /// into another folder as removed and added, so there only the added path counts, and only
    /// if it is listed or holds a listed folder. The folders Git ignores may have changed, so
    /// read them again. Always comes with [`Changes::WORK_FILES`], never alone.
    pub const IGNORE_RULES: Changes = Changes(1 << 6);

    const NAMES: [(Changes, &'static str); 7] = [
        (Changes::REFS, "REFS"),
        (Changes::INDEX, "INDEX"),
        (Changes::OPERATION, "OPERATION"),
        (Changes::STASH, "STASH"),
        (Changes::WORK_FILES, "WORK_FILES"),
        (Changes::RESCAN, "RESCAN"),
        (Changes::IGNORE_RULES, "IGNORE_RULES"),
    ];

    /// True when no class is present.
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// True when every class of `other` is present.
    pub fn contains(self, other: Changes) -> bool {
        self.0 & other.0 == other.0
    }

    /// True when at least one class of `other` is present.
    pub fn intersects(self, other: Changes) -> bool {
        self.0 & other.0 != 0
    }
}

impl BitOr for Changes {
    type Output = Changes;
    fn bitor(self, rhs: Changes) -> Changes {
        Changes(self.0 | rhs.0)
    }
}

impl BitOrAssign for Changes {
    fn bitor_assign(&mut self, rhs: Changes) {
        self.0 |= rhs.0;
    }
}

impl fmt::Debug for Changes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_empty() {
            return f.write_str("NONE");
        }
        let mut first = true;
        for (class, name) in Changes::NAMES {
            if self.contains(class) {
                if !first {
                    f.write_str("|")?;
                }
                f.write_str(name)?;
                first = false;
            }
        }
        Ok(())
    }
}

/// What the sink receives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WatchSignal {
    /// These classes changed since the last signal. With [`Changes::RESCAN`], anything may have
    /// changed, whatever other classes it holds.
    Changed(Changes),
    /// The watcher stopped working and sends nothing more. Show the "Automatic refresh is off"
    /// note, refresh once, and start a new watcher if the repository is still there.
    Lost(CannotWatch),
}

/// Why a repository cannot be watched, or why a watcher stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CannotWatch {
    /// This platform has no watcher.
    Unsupported,
    /// A folder to watch does not exist.
    Missing(PathBuf),
    /// A folder to watch is not a folder.
    NotADirectory(PathBuf),
    /// A folder to watch cannot be listed (no permission, or another error).
    Unreadable(PathBuf),
    /// A folder to watch is on a network volume: changes made on other machines would not be
    /// reported, so the watcher does not pretend to watch it.
    NotLocal(PathBuf),
    /// The process already runs as many watchers as it may (macOS: 256 FSEvents streams, half
    /// the measured system limit; see `budget.rs`).
    TooManyWatches {
        /// The number of watchers the process may run.
        limit: usize,
    },
    /// The operating system refused to start the watch; the text names the call.
    StartFailed(String),
    /// Reading the changes failed after the start (Windows: the folder was deleted, or another
    /// error); the code is the operating system's error number.
    ReadFailed(u32),
    /// The watcher's own code or the sink panicked, and the panic was caught at the operating
    /// system boundary. Debug and test builds only: the release profile sets `panic = "abort"`,
    /// so in the product a panic ends the application. The callback paths are written not to
    /// panic on what the system hands them (see the platform modules).
    Internal,
}

impl fmt::Display for CannotWatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CannotWatch::Unsupported => f.write_str("watching is not supported on this system"),
            CannotWatch::Missing(p) => write!(f, "{} does not exist", p.display()),
            CannotWatch::NotADirectory(p) => write!(f, "{} is not a folder", p.display()),
            CannotWatch::Unreadable(p) => write!(f, "{} cannot be read", p.display()),
            CannotWatch::NotLocal(p) => write!(f, "{} is on a network volume", p.display()),
            CannotWatch::TooManyWatches { limit } => {
                write!(
                    f,
                    "the process already watches {limit} repositories, its limit"
                )
            }
            CannotWatch::StartFailed(what) => write!(f, "the watch did not start: {what}"),
            CannotWatch::ReadFailed(code) => write!(f, "reading changes failed (error {code})"),
            CannotWatch::Internal => f.write_str("the watcher failed"),
        }
    }
}

impl std::error::Error for CannotWatch {}

/// The folders of one repository, as `Repository` reports them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WatchRoots {
    /// The working files, if the repository has a work tree.
    pub work_tree: Option<PathBuf>,
    /// The git dir of this checkout (for a linked worktree, `<common>/worktrees/<name>`).
    pub git_dir: PathBuf,
    /// The common dir: refs, objects and configuration shared by every worktree.
    pub common_dir: PathBuf,
}

/// Watches one repository until dropped. See the module documentation.
///
/// Dropping it stops the watch; the sink is not called after drop returns. A sink call running on
/// another thread is waited for. On macOS work already running on the queue may finish after
/// drop returns, without calling the sink; on Windows drop joins the watcher's thread. The sink
/// runs on the watcher's queue (macOS) or thread (Windows), one call at a time. It must return
/// quickly (send on a channel, set a flag), must not panic (release builds abort on a panic),
/// and must not drop the watcher of another repository whose sink could be dropping this one.
pub struct Watcher {
    hub: Arc<Hub>,
    // Held for its `Drop`, which stops the watch (see each platform's `Drop`).
    _backend: platform::Backend,
    /// The canonical folders and what each was at the start (see [`Watcher::still_valid`]).
    folders: Vec<(PathBuf, Option<Identity>)>,
}

/// What a folder is, whatever path leads to it: its device (volume) and its file number.
type Identity = (u64, u64);

/// What the file or folder at `path` is (see [`Identity`]), or `None` when it cannot be read.
/// Also used to tell whether a volume ignores case (`work_tree/ignored.rs`).
#[cfg(windows)]
pub(crate) use platform::identity;

/// What the file or folder at `path` is (see [`Identity`]), or `None` when it cannot be read.
/// Also used to tell whether a volume ignores case (`work_tree/ignored.rs`).
#[cfg(not(windows))]
pub(crate) fn identity(path: &Path) -> Option<Identity> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let meta = std::fs::metadata(path).ok()?;
        Some((meta.dev(), meta.ino()))
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        None
    }
}

impl Watcher {
    /// Checks the folders and starts watching them. `sink` receives the signals.
    ///
    /// The checks: each folder exists, is a folder, can be listed and is on a local volume, and
    /// the process may run one more watcher. A failed check, or a failed start call, is a
    /// [`CannotWatch`]. A start that succeeds can still never deliver an event in a few cases
    /// that cannot be told from a quiet repository: a network volume that claims to be local,
    /// a file system that sends no events, or a watch the system silently stops serving.
    pub fn start(
        roots: &WatchRoots,
        sink: impl Fn(WatchSignal) + Send + 'static,
    ) -> Result<Watcher, CannotWatch> {
        let work_tree = match &roots.work_tree {
            Some(path) => Some(platform::canonical_local_dir(path)?),
            None => None,
        };
        let git_dir = platform::canonical_local_dir(&roots.git_dir)?;
        let common_dir = platform::canonical_local_dir(&roots.common_dir)?;
        let folders = work_tree
            .iter()
            .chain([&git_dir, &common_dir])
            .map(|p| (p.clone(), identity(p)))
            .collect();
        let classifier = Classifier::new(work_tree, git_dir, common_dir);
        let hub = Arc::new(Hub::new(classifier, Box::new(sink), Timing::DEFAULT));
        let backend = platform::Backend::start(&hub)?;
        Ok(Watcher {
            hub,
            _backend: backend,
            folders,
        })
    }

    /// Stops sending signals. Changes still arrive and are remembered, so [`Watcher::resume`]
    /// can say whether anything changed. Cheap: the operating system watch keeps running.
    ///
    /// Strict: once it returns, no change signal is sent until [`Watcher::resume`] (a lost watch
    /// still is). A sink call running on another thread is waited for, so do not call it from a
    /// thread the sink waits on; from inside the sink itself it is fine.
    pub fn pause(&self) {
        self.hub.pause();
    }

    /// Sends signals again, and returns every class that changed while paused (including what
    /// was pending when [`Watcher::pause`] was called). Empty: nothing changed meanwhile. With
    /// [`Changes::RESCAN`], anything may have changed, whatever other classes it holds.
    pub fn resume(&self) -> Changes {
        self.hub.resume()
    }

    /// Folders below the work tree, relative to it, whose changes are dropped without a signal
    /// (for example ignored build output that Git reported as ignored). Replaces the previous
    /// list. Only whole folders: a file inside one of them, at any depth, is dropped; the
    /// folder's own path is still heard (deleted, renamed, replaced by a file). Created or
    /// renamed, it or a folder above it also raises [`Changes::IGNORE_RULES`] (see there for
    /// how each system reports a move), so the list is read and set again. On Windows a record
    /// that only says the listed path was modified
    /// stays dropped (for a folder it means an entry inside changed), so once a file has
    /// replaced the folder, edits of that file are silent until the list is set again, which
    /// the replacement itself asks for. A listed
    /// folder must hold no tracked file (Git lists a folder as ignored only then, but a file
    /// added later with `git add --force` would go unseen until the next full refresh).
    pub fn set_ignored_dirs(&self, dirs: impl IntoIterator<Item = PathBuf>) {
        self.hub.set_ignored_dirs(dirs);
    }

    /// True while every watched folder's path still leads to the folder the watch started on:
    /// the same device and file number. False once one was moved, deleted or replaced (a
    /// `.git` swapped for another, a folder above the repository renamed). Then the watch may
    /// hear nothing more, and the owner should read the repository again and start a new
    /// watcher. Cheap: one `stat` (Windows: one open) per folder, at most three.
    pub fn still_valid(&self) -> bool {
        self.folders
            .iter()
            .all(|(path, at_start)| at_start.is_some() && identity(path) == *at_start)
    }

    /// How many raw events the operating system has delivered, before any filtering. A refresh
    /// that finds a change while this number has not moved suggests a watch that hears nothing.
    pub fn events_heard(&self) -> u64 {
        self.hub.events_heard()
    }

    #[cfg(test)]
    fn backend(&self) -> &platform::Backend {
        &self._backend
    }

    /// The shared state, without keeping it alive.
    #[cfg(test)]
    fn hub_weak(&self) -> std::sync::Weak<Hub> {
        Arc::downgrade(&self.hub)
    }
}

impl fmt::Debug for Watcher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Watcher").finish_non_exhaustive()
    }
}

/// The checks every platform makes before it watches `path`: it exists, is a folder and can be
/// listed. Listing reads at most one entry.
#[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))]
fn check_dir(path: &Path) -> Result<(), CannotWatch> {
    let meta = match std::fs::metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(CannotWatch::Missing(path.to_path_buf()));
        }
        Err(_) => return Err(CannotWatch::Unreadable(path.to_path_buf())),
    };
    if !meta.is_dir() {
        return Err(CannotWatch::NotADirectory(path.to_path_buf()));
    }
    match std::fs::read_dir(path) {
        Ok(mut entries) => match entries.next() {
            Some(Err(_)) => Err(CannotWatch::Unreadable(path.to_path_buf())),
            _ => Ok(()),
        },
        Err(_) => Err(CannotWatch::Unreadable(path.to_path_buf())),
    }
}

#[cfg(test)]
mod tests;
