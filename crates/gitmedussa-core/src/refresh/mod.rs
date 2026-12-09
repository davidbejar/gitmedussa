//! The automatic refresh, in pure parts: no window, no thread, no Git run.
//!
//! - [`plan`]: which reads a refresh makes and whether it compares the history, so a refresh
//!   stays small.
//! - [`RefreshSchedule`]: when a refresh starts. One at a time, signals merged while one runs,
//!   held while the window does not allow a refresh, one refresh when the window comes back.
//! - [`refresh_allowed`]: the platform's window rule, with the platform as an input so both
//!   rules are tested on every platform.
//! - [`same_refs`]: whether the refs listing moved, for a catch-up the watch heard nothing for.
//!
//! The window code feeds these with the watcher's signals and the window's facts, and does the
//! reads they ask for through the existing typed reads.

mod fingerprint;
mod history;
mod plan;
mod refs;
mod schedule;
mod window;

pub use fingerprint::{same_refs, same_stashes};
pub use history::{HistoryCheck, Step};
pub use plan::{plan, reads_ignored_folders, History, Plan, Reads, WatchState};
pub use refs::{read_refs, read_stash_record};
pub use schedule::{Outcome, RefreshSchedule, Start};
pub use window::{refresh_allowed, RefreshRule, WindowFacts};
