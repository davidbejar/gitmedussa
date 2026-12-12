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
//!
//! Saving never blocks the window. A tab event, a change of focus, a drag of a panel divider, a
//! change of Path or Tree or a choice in the diff view asks for a save; one pause of
//! [`SAVE_PAUSE`] follows, whatever else is asked meanwhile; then the snapshot is taken on the
//! main thread and the write runs on the background executor. A change during a write makes one
//! more write after it, not one each ([`Saver`]). The choices the window keeps in shared cells
//! with no event (the column widths, the folds) are sampled when a write starts: they are written
//! with the next of those, or at the quit, not the moment they change.
//!
//! The last state reaches the disk at the quit with one small synchronous write: from the quit
//! action and from the window being closed, while the view is still alive.

use super::{MainView, TabEvent};
use crate::page::PageId;
use crate::session::{fill, view, Folds, Remembered, Saver, Step, TabRow};
use crate::shell::messages::settings_notice_text;
use gitmedussa_core::panel::FoldState;
use gitmedussa_core::settings::{PendingSave, SaveDone, SaveOutcome, Settings, SettingsStore};
use gpui::{App, Context, SharedString, Subscription, Window};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// How long after a change the settings are written: a burst of changes (a restore, many tabs
/// opened) makes one write.
pub const SAVE_PAUSE: Duration = Duration::from_millis(400);

/// Runs one write of the settings file. The application's is [`PendingSave::write`]; a test gives
/// one that counts.
pub type SaveWriter = Arc<dyn Fn(PendingSave) -> SaveDone + Send + Sync>;

/// The store and what drives its writes.
pub(super) struct Link {
    store: SettingsStore,
    writer: SaveWriter,
    saver: Saver,
    _subscriptions: Vec<Subscription>,
}

impl MainView {
    /// The recent repositories, most recent first, at most ten. A repository enters the list when
    /// it is opened or shown and moves to the front when it is opened or shown again; closing its
    /// tab keeps it, and the open tabs are in it too. Kept with or without a settings store.
    pub fn recent_repositories(&self) -> &[PathBuf] {
        self.recents.list()
    }

    /// Gives the window the settings store: from now on tab events, a change of focus, a drag of
    /// a panel divider and the quit write the settings file (see the module documentation). The
    /// store should be the one the window started from
    /// ([`StartState::Restored`](super::StartState)). A store that never writes (a file of a newer
    /// version, or a settings file that could not be read or kept aside) is never written. The
    /// store's notice about an unreadable file is shown above the centre (see
    /// [`MainView::settings_notice`]).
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
        mut store: SettingsStore,
        writer: SaveWriter,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // What the store found at start-up and the person should know: a settings file that could
        // not be read (kept aside, or left as it is). It is shown once, over any screen.
        self.settings_notice = store
            .take_notices()
            .iter()
            .find_map(settings_notice_text)
            .map(SharedString::from);
        cx.notify();
        let subscriptions = vec![
            cx.observe_window_activation(window, |this, _, cx| this.request_save(cx)),
            // The quit action: the windows are still there when this runs.
            cx.on_app_quit(|this, cx| {
                this.save_settings_now(cx);
                async {}
            }),
        ];
        // The window being closed: the view may be gone by the time the app quits.
        let view = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            view.update(cx, |this, cx| {
                this.save_settings_now(cx);
            })
            .ok();
            true
        });
        self.link = Some(Link {
            store,
            writer,
            saver: Saver::default(),
            _subscriptions: subscriptions,
        });
    }

    /// Writes the settings now, on this thread, and returns what the store did: `None` without a
    /// store, and when the write failed. The quit calls it, so the last state is on the disk
    /// whatever the pause was.
    pub fn save_settings_now(&mut self, cx: &App) -> Option<SaveOutcome> {
        let snapshot = self.settings_snapshot(cx);
        let link = self.link.as_mut()?;
        if link.store.newer_version().is_some() {
            return Some(SaveOutcome::Kept);
        }
        link.store.update(|settings| *settings = snapshot);
        link.store.save().ok()
    }

    /// The settings as the window would write them now: the store's settings (the defaults
    /// without a store) with the tabs, the view choices and the folds of the live window.
    pub fn settings_snapshot(&self, cx: &App) -> Settings {
        let mut settings = self
            .link
            .as_ref()
            .map_or_else(Settings::new, |link| link.store.settings().clone());
        let tabs = self.recents.tab_set(&self.tab_rows());
        let live = view::Live {
            diff: self.diff_choices.get(),
            panels: self.panel_choices(cx),
            columns: self.columns.get(),
            layout: view::with_right_width(self.sizes.read(cx).to_settings(), self.right_width),
        };
        fill(
            &mut settings,
            tabs,
            view::to_settings(&live),
            self.fold_choices(cx),
        );
        settings
    }

    /// The tabs as the session sees them.
    fn tab_rows(&self) -> Vec<TabRow> {
        self.tabs().iter().map(TabRow::from).collect()
    }

    /// What was folded in each repository the window knows: the open tabs (with nothing when
    /// the user put it all back) and the repositories closed since the program started.
    fn fold_choices(&self, cx: &App) -> Vec<Folds> {
        let mut states: Vec<(PathBuf, FoldState)> = self
            .folds
            .borrow()
            .iter()
            .map(|(folder, state)| (folder.clone(), state.clone()))
            .collect();
        for page in &self.pages {
            // Named by the repository: its top once the load found it (see `work_tree_found`).
            let folder = page.identity().to_path_buf();
            let state = page
                .panels
                .left
                .read(cx)
                .fold_snapshot()
                .map(|(_, state)| state)
                .unwrap_or_default();
            states.retain(|(kept, _)| *kept != folder);
            states.push((folder, state));
        }
        states
            .into_iter()
            .map(|(folder, state)| (folder, state.choices()))
            .collect()
    }

    /// Takes in what the last run left: the view choices and the folds (before any page is
    /// made, which copies them), then the tabs, none of them started, and the active one shown.
    pub(super) fn restore(&mut self, remembered: &Remembered, cx: &mut Context<Self>) {
        let live = view::from_settings(&remembered.view);
        self.diff_choices.set(live.diff);
        self.columns.set(live.columns);
        self.right_width = view::right_width(&live.layout);
        self.sizes
            .update(cx, |sizes, cx| sizes.load(live.layout, cx));
        self.choices = live.panels;
        {
            let mut folds = self.folds.borrow_mut();
            for repo in &remembered.folds {
                let state = FoldState::from_choices(repo.folds.iter().cloned());
                folds.insert(repo.repo.clone(), state);
            }
        }
        let ids: Vec<_> = remembered
            .tabs
            .tabs()
            .iter()
            .map(|path| self.add_page(path.clone(), cx))
            .collect();
        if let Some(id) = remembered.tabs.active().and_then(|at| ids.get(at)) {
            self.show_page(*id, cx);
        }
    }

    /// Takes the tabs made while the window was built into the recents.
    pub(super) fn seed_recents(&mut self) {
        let rows = self.tab_rows();
        self.recents.seed(&rows);
    }

    /// Page `id` has learned the top of its work tree, which is what is saved for it from now
    /// on: its folds are kept under the top, the recents name it by the top, and a save is asked
    /// for (nothing else says that the
    /// tab's saved name changed). Nothing is read from the disk and no Git run is made: the
    /// load had the top already.
    pub(crate) fn work_tree_found(&mut self, id: PageId, cx: &mut Context<Self>) {
        if let Some(page) = self.page(id) {
            let top = page.identity().to_path_buf();
            page.panels
                .left
                .update(cx, |panel, cx| panel.set_fold_key(&top, cx));
        }
        let rows = self.tab_rows();
        self.recents.name_by_identity(&rows);
        self.request_save(cx);
    }

    /// A tab event: the recents follow it, and the tabs are saved.
    pub(super) fn tab_event(&mut self, event: &TabEvent, cx: &mut Context<Self>) {
        let rows = self.tab_rows();
        self.recents.apply(event, &rows);
        self.request_save(cx);
    }

    /// Something worth saving changed: one write follows after a pause, whatever else changes
    /// meanwhile. Does nothing without a store, or with a store that never writes. `pub(crate)`
    /// for the graph, which asks when its column widths are final.
    pub(crate) fn request_save(&mut self, cx: &mut Context<Self>) {
        let Some(link) = self.link.as_mut() else {
            return;
        };
        if link.store.newer_version().is_some() || link.store.folder().is_none() {
            return;
        }
        if link.saver.changed() == Step::Wait {
            self.wait_to_write(cx);
        }
    }

    fn wait_to_write(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAVE_PAUSE).await;
            this.update(cx, |this, cx| this.start_write(cx)).ok();
        })
        .detach();
    }

    /// The pause is over: the snapshot is taken here, on the main thread, and the disk work runs
    /// on the background executor.
    fn start_write(&mut self, cx: &mut Context<Self>) {
        let Some(link) = self.link.as_mut() else {
            return;
        };
        if link.saver.pause_over() != Step::Write {
            return;
        }
        let snapshot = self.settings_snapshot(cx);
        let Some(link) = self.link.as_mut() else {
            return;
        };
        link.store.update(|settings| *settings = snapshot);
        let Some(pending) = link.store.begin_save() else {
            link.saver.nothing_to_write();
            return;
        };
        let writer = Arc::clone(&link.writer);
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move { writer(pending) })
                .await;
            this.update(cx, |this, cx| this.write_done(done, cx)).ok();
        })
        .detach();
    }

    /// The write ended. A write that failed keeps its changes marked and is not tried again until
    /// something changes: the file's problem (a full disk, a locked folder) is not made worse by
    /// a loop.
    fn write_done(&mut self, done: SaveDone, cx: &mut Context<Self>) {
        let Some(link) = self.link.as_mut() else {
            return;
        };
        let _ = link.store.finish_save(done);
        if link.saver.write_done() == Step::Wait {
            self.wait_to_write(cx);
        }
    }
}
