//! What the window remembers between launches, as plain data and rules with no window in them.
//!
//! The pieces (each tested without GPUI):
//!
//! - [`Recents`]: the recent repositories, most recent first, and how the tab events move them;
//!   it also makes the tab list the settings file keeps ([`Recents::tab_set`]).
//! - [`Saver`]: when a write starts, so many events make one write and a write in flight is
//!   followed by at most one more.
//! - [`Remembered`]: the tabs the window starts with, the saved ones and the folder given on the
//!   command line.
//! - [`fill`]: the live window's state put into the settings the store holds.
//! - [`view`]: the view choices of the window to and from the settings file's own types.
//!
//! The wiring to the window is `crate::main_window::session`.

mod recents;
mod restore;
mod saver;
mod snapshot;
pub(crate) mod view;

pub(crate) use recents::{Recents, TabRow};
pub(crate) use restore::git_entry_between;
pub use restore::Remembered;
pub(crate) use saver::{Saver, Step};
pub(crate) use snapshot::{fill, Folds};
