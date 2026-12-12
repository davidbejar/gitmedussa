//! What gitMedussa remembers between launches: the open tabs, the recent repositories, the view
//! choices and the folds of the left panel. Plain data, a small text file in the per-user
//! application folder, and no UI types: the application maps to and from its own.
//!
//! The pieces, from the bottom:
//!
//! 1. [`resolve_folder`] and [`default_folder`] tell where the file lives (see the
//!    `docs/development/settings-file.md` page); the variable [`OVERRIDE_VAR`] moves it, for tests
//!    and the benchmark.
//! 2. [`Settings`] is the data: a [`TabSet`] (open tabs, the active one, up to
//!    [`MAX_RECENTS`] recents, with the rules for opening, closing and reordering), the
//!    [`ViewSettings`] and the fold choices per repository.
//! 3. [`Settings::to_text`] and [`Settings::parse`] are the line format, documented in
//!    `text.rs`. Reading is tolerant and never fails; writing is stable.
//! 4. [`SettingsStore`] holds the settings and the file: it reads once at start-up, marks
//!    changes, and saves atomically, only when something changed, and optionally off the main
//!    thread ([`SettingsStore::begin_save`], [`PendingSave::write`],
//!    [`SettingsStore::finish_save`]).
//!
//! The file holds the user's folder paths: it stays on the machine, and nothing here logs its
//! content. [`Notice`] values carry no path.

mod backup;
mod escape;
mod file;
mod folder;
mod model;
mod store;
mod tabs;
mod text;

pub use folder::{default_folder, resolve_folder, Platform, FILE_NAME, FOLDER_NAME, OVERRIDE_VAR};
pub use model::{
    ColumnWidths, DiffModeSetting, DiffSettings, FileLayoutSetting, LayoutKey, LayoutSettings,
    PanelSettings, RepoFolds, Settings, ViewSettings, MAX_FOLDS_PER_REPO, MAX_WIDTH,
};
pub use store::{
    FileState, Kept, Notice, PendingSave, ReadFailure, SaveDone, SaveOutcome, SettingsStore,
};
pub use tabs::{lexical_id, Opened, TabSet, MAX_RECENTS, MAX_SAVED_TABS};
pub use text::{Parsed, FORMAT_VERSION, HEADER_WORD, MAX_FILE_BYTES};
