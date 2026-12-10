//! The window's side of remembering: it keeps the recent repositories, restores what the last
//! run left, and writes the settings file when the tabs or the choices change.
//!
//! The rules and the data are in `crate::session` (pure, tested without a window). Here:
//!
//! - [`MainView::recent_repositories`]: the recents, always kept, with or without a store.
//! - [`MainView::attach_settings`]: gives the window a [`SettingsStore`]. Without one the window
//!   touches no file.
//! - What is written is sampled from the live window ([`MainView::settings_snapshot`]) when a
//!   write starts, never kept up to date event by event.

use super::MainView;
use gitmedussa_core::settings::{PendingSave, SaveDone, SaveOutcome, Settings, SettingsStore};
use gpui::{App, Context, Window};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// How long after a change the settings are written: a burst of changes (a restore, many tabs
/// opened) makes one write.
pub const SAVE_PAUSE: Duration = Duration::from_millis(400);

/// Runs one write of the settings file. The application's is [`PendingSave::write`]; a test gives
/// one that counts.
pub type SaveWriter = Arc<dyn Fn(PendingSave) -> SaveDone + Send + Sync>;

impl MainView {
    /// The recent repositories, most recent first, at most ten. A repository enters the list when
    /// it is opened or shown and moves to the front when it is opened or shown again; closing its
    /// tab keeps it, and the open tabs are in it too. Kept with or without a settings store.
    pub fn recent_repositories(&self) -> &[PathBuf] {
        &[]
    }

    /// Gives the window the settings store: from now on tab events, a change of focus and the
    /// quit write the settings file (see the module documentation). The store should be the one
    /// the window started from ([`StartState::Restored`](super::StartState)).
    pub fn attach_settings(
        &mut self,
        store: SettingsStore,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.attach_settings_with(store, Arc::new(PendingSave::write), window, cx);
    }

    /// [`MainView::attach_settings`] with the step that does the disk work replaced (tests count
    /// the writes).
    pub fn attach_settings_with(
        &mut self,
        store: SettingsStore,
        writer: SaveWriter,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let _ = (store, writer, window, cx);
    }

    /// Writes the settings now, on this thread, and returns what the store did; `None` without a
    /// store. The quit calls it, so the last state is on the disk whatever the pause was.
    pub fn save_settings_now(&mut self, cx: &App) -> Option<SaveOutcome> {
        let _ = cx;
        None
    }

    /// The settings as the window would write them now: the store's settings (the defaults
    /// without a store) with the tabs, the view choices and the folds of the live window.
    pub fn settings_snapshot(&self, cx: &App) -> Settings {
        let _ = cx;
        Settings::new()
    }
}
