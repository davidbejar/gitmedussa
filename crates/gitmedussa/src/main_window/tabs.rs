//! The window's tab list: one tab per open repository, in order, one of them shown.
//!
//! This is the API the next packages build on: saving the tabs between launches, the finder and
//! the command palette. See [`TabInfo`] for what a tab says about itself, [`TabEvent`] for what
//! the window announces, and the methods of [`MainView`] below for what can be asked of it.

use super::{MainView, OpenRequested};
use crate::page::{PageId, PanelChoices, RepositoryPage};
use gitmedussa_core::panel::FoldState;
use gpui::{App, Context, EventEmitter, SharedString, Window};
use std::path::{Path, PathBuf};

/// What one tab says about itself (see [`MainView::tabs`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabInfo {
    /// The tab's page; never used again once the tab is closed.
    pub id: PageId,
    /// The folder that was opened (it may be a subfolder of the work tree).
    pub path: PathBuf,
    /// The repository the tab stands for: the top of its work tree once the load has found it,
    /// the folder that was opened before.
    pub identity: PathBuf,
    /// The title the tab shows.
    pub title: SharedString,
    /// This is the tab shown.
    pub active: bool,
    /// The tab's history load was started. A tab that was only added shows its name and loads
    /// the first time it is selected.
    pub started: bool,
}

/// A tab that was closed: what a "recent repositories" list needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClosedTab {
    /// The page that was closed.
    pub id: PageId,
    /// The folder that was opened.
    pub path: PathBuf,
    /// The repository the tab stood for (see [`TabInfo::identity`]).
    pub identity: PathBuf,
}

/// What the window announces about its tab list. `index` is the position in the list when the
/// event happens: a store that mirrors the list applies the events in order and needs no diff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TabEvent {
    /// A tab was added at `index`, which is always the end of the list.
    Opened { id: PageId, index: usize },
    /// The tab `id` at `index` is the one shown now.
    Selected { id: PageId, index: usize },
    /// The tab at `index` was closed.
    Closed { tab: ClosedTab, index: usize },
    /// The tab `id` moved from `from` to `to`.
    Moved { id: PageId, from: usize, to: usize },
    /// The repository of the tab at `index` was opened again in place (a retry, or the
    /// repository moved): the page `old` is replaced by `new`, with the same folder and place.
    Reloaded {
        old: PageId,
        new: PageId,
        index: usize,
    },
}

impl EventEmitter<TabEvent> for MainView {}

impl MainView {
    /// The tabs in order.
    pub fn tabs(&self) -> Vec<TabInfo> {
        self.pages
            .iter()
            .map(|page| TabInfo {
                id: page.id(),
                path: page.path().to_path_buf(),
                identity: page.identity().to_path_buf(),
                title: page.tab_title().clone(),
                active: self.active == Some(page.id()),
                started: page.is_started(),
            })
            .collect()
    }

    /// The place of tab `id` in the list.
    pub fn tab_index(&self, id: PageId) -> Option<usize> {
        self.pages.iter().position(|page| page.id() == id)
    }

    /// The tab at `index`.
    pub fn page_at(&self, index: usize) -> Option<PageId> {
        self.pages.get(index).map(RepositoryPage::id)
    }

    /// Makes `id` the page shown and tells the pages that they were shown or hidden. The one
    /// place that changes which page is shown. Does not start the page, and does not announce
    /// anything: [`MainView::switch_to`] does.
    fn set_active_page(&mut self, id: Option<PageId>) {
        self.active = id;
        for page in &mut self.pages {
            let shown = Some(page.id()) == id;
            page.set_active(shown);
        }
    }

    /// Takes the Path or Tree choices of the page shown into the window's own: they are the
    /// window's, and only the page shown can be changed by hand.
    fn sync_choices(&mut self, cx: &App) {
        if let Some(page) = self.shown() {
            self.choices = PanelChoices::read(&page.panels, cx);
        }
    }

    /// The window's Path or Tree choices (the page shown has them live; the choices a page that
    /// was in the background kept are brought to it when it is shown).
    pub fn panel_choices(&self, cx: &App) -> PanelChoices {
        self.shown()
            .map_or(self.choices, |page| PanelChoices::read(&page.panels, cx))
    }

    /// Sets the window's Path or Tree choices, for the page shown and every page made or shown
    /// after.
    pub fn set_panel_choices(&mut self, choices: PanelChoices, cx: &mut Context<Self>) {
        self.choices = choices;
        if let Some(id) = self.active {
            self.apply_choices(id, cx);
        }
        self.request_save(cx);
    }

    /// What was folded in the left panel of every repository the window has had open since the
    /// program started, the tabs open now included, for each folder: what the settings file
    /// will keep (see `crate::session`). A folder with nothing
    /// folded is left out.
    pub fn remembered_folds(&self, cx: &App) -> Vec<(PathBuf, FoldState)> {
        let mut folds: Vec<(PathBuf, FoldState)> = self
            .folds
            .borrow()
            .iter()
            .filter(|(_, fold)| !fold.is_empty())
            .map(|(folder, fold)| (folder.clone(), fold.clone()))
            .collect();
        for page in &self.pages {
            if let Some((folder, fold)) = page.panels.left.read(cx).fold_snapshot() {
                folds.retain(|(kept, _)| *kept != folder);
                folds.push((folder, fold));
            }
        }
        folds
    }

    /// Gives page `id`'s panels the window's choices. Lazy by design: a page in the background
    /// keeps what it had, and is brought up to date when it is shown (a layout that is the same
    /// rebuilds nothing).
    fn apply_choices(&mut self, id: PageId, cx: &mut Context<Self>) {
        let Some(panels) = self.panels(id) else {
            return;
        };
        let choices = self.choices;
        panels.details.update(cx, |panel, cx| {
            panel.set_layout(choices.details.file_layout, cx)
        });
        panels
            .uncommitted
            .update(cx, |panel, cx| panel.set_layout(choices.uncommitted, cx));
        panels
            .stash
            .update(cx, |panel, cx| panel.set_layout(choices.stash, cx));
    }

    /// A page for `path`, made after the window's choices were brought up to date. Not in the
    /// list yet, and nothing runs for it.
    fn new_page(&mut self, path: PathBuf, cx: &mut Context<Self>) -> RepositoryPage {
        self.sync_choices(cx);
        self.make_page(path, cx)
    }

    /// Adds a tab for the repository at `path` at the end of the list, without starting it: no
    /// load, no watcher, no worker, no Git run. The tab shown stays the one shown, unless there
    /// is none: then this one is shown (and still not started). [`MainView::select_page`]
    /// starts it. What a restored list of tabs is made with.
    pub fn add_page(&mut self, path: PathBuf, cx: &mut Context<Self>) -> PageId {
        let page = self.new_page(path, cx);
        let id = page.id();
        let index = self.pages.len();
        self.pages.push(page);
        cx.emit(TabEvent::Opened { id, index });
        if self.active.is_none() {
            self.show_page(id, cx);
        }
        cx.notify();
        id
    }

    /// Opens `path` as if the user had chosen it. A folder that is open in a tab (or inside the
    /// repository of one, see [`MainView::existing_page_for`]) switches to that tab and loads
    /// nothing; any other folder is a new tab after the last, shown and loading. Emits
    /// [`OpenRequested`], which whoever starts the load listens for: it starts the page, once.
    pub fn open_repository(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let id = match self.existing_page_for(&path) {
            Some(id) => {
                self.show_page(id, cx);
                id
            }
            None => {
                let id = self.add_page(path.clone(), cx);
                self.show_page(id, cx);
                id
            }
        };
        cx.emit(OpenRequested(path, id));
    }

    /// The tab that already has the repository `folder` is in, if any: the page whose
    /// repository holds `folder` (see [`MainView::page_for_folder`]), unless a `.git` entry (a
    /// folder, or a file as a linked work tree or a submodule has) lies on the way from `folder`
    /// up to that repository: the folder is another repository then, and the nearest page that
    /// holds it, if any, is the one. A few file system checks, no Git run. Pass an absolute path.
    pub fn existing_page_for(&self, folder: &Path) -> Option<PageId> {
        self.pages
            .iter()
            .filter_map(|page| {
                let top = page.top_holding(folder)?;
                let nested = crate::session::git_entry_between(folder, top);
                (!nested).then_some((top.components().count(), page.id()))
            })
            .max_by_key(|(depth, _)| *depth)
            .map(|(_, id)| id)
    }

    /// Shows tab `id`: the page that was shown goes to the background (its watcher goes on, its
    /// refreshes are held), `id` is shown, the right panel follows its selection, and the keys
    /// go to its graph or diff at the next frame. Does not start the page. False when `id` is
    /// shown already or gone.
    pub(super) fn show_page(&mut self, id: PageId, cx: &mut Context<Self>) -> bool {
        if self.active == Some(id) {
            return false;
        }
        let Some(index) = self.tab_index(id) else {
            return false;
        };
        self.sync_choices(cx);
        // A menu and the hidden-commit dialog belong to the tab they were opened in.
        self.drop_file_menu(cx);
        self.drop_hidden_dialog(cx);
        if let Some(old) = self.active {
            self.deactivate_page(old, cx);
        }
        self.set_active_page(Some(id));
        self.apply_choices(id, cx);
        // The right panel follows the selection of the page now shown.
        let selected = self
            .page(id)
            .and_then(|page| page.graph.clone())
            .is_some_and(|graph| graph.read(cx).selection().is_some());
        self.collapse.selection_changed(selected);
        // A note of Git's silence is about what ran before.
        self.silence.clear_note();
        self.refocus_page = true;
        self.tab_scroll.scroll_to_item(index);
        self.activate_page(id, cx);
        // A repository that moved while its tab was in the background is opened again now.
        let id = if self.page(id).is_some_and(|page| page.reopen_on_select) {
            self.reload_page(id, cx).unwrap_or(id)
        } else {
            id
        };
        if let Some(index) = self.tab_index(id) {
            cx.emit(TabEvent::Selected { id, index });
        }
        cx.notify();
        true
    }

    /// Shows tab `id`, and starts its load when it was never started (a tab that was only
    /// added). Moves nothing else: no page is rebuilt or loaded again. False when there is no
    /// such tab.
    pub fn select_page(&mut self, id: PageId, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.tab_index(id).is_none() {
            return false;
        }
        self.show_page(id, cx);
        // The id may have changed if the page was opened again; start what is shown.
        if let Some(shown) = self.active {
            self.start_page(shown, window, cx);
        }
        true
    }

    /// Shows the tab at `index` (see [`MainView::select_page`]).
    pub fn select_tab_at(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match self.page_at(index) {
            Some(id) => self.select_page(id, window, cx),
            None => false,
        }
    }

    /// Shows the tab after the one shown, the first after the last.
    pub fn select_next_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.select_by(1, window, cx);
    }

    /// Shows the tab before the one shown, the last before the first.
    pub fn select_previous_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.select_by(self.pages.len().saturating_sub(1), window, cx);
    }

    fn select_by(&mut self, step: usize, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(active), count) = (
            self.active.and_then(|id| self.tab_index(id)),
            self.pages.len(),
        ) else {
            return;
        };
        if count > 1 {
            self.select_tab_at((active + step) % count, window, cx);
        }
    }

    /// Moves tab `id` to place `to` in the list (the place it has after the move, at most the
    /// last). False when there is no such tab or it does not move. The tab shown stays shown.
    pub fn move_tab(&mut self, id: PageId, to: usize, cx: &mut Context<Self>) -> bool {
        let Some(from) = self.tab_index(id) else {
            return false;
        };
        let to = to.min(self.pages.len() - 1);
        if from == to {
            return false;
        }
        let page = self.pages.remove(from);
        self.pages.insert(to, page);
        cx.emit(TabEvent::Moved { id, from, to });
        cx.notify();
        true
    }

    /// Closes tab `id`: everything that runs for it stops (its Git processes, its worker, its
    /// watcher). If it was the one shown, the tab that took its place is shown (the one to its
    /// right, else the one to its left); with no tab left, the welcome screen. Closing a
    /// background tab leaves the one shown alone. Returns the folder that was closed, which
    /// can become a recent repository; `None` when there is no such tab.
    pub fn close_tab(&mut self, id: PageId, cx: &mut Context<Self>) -> Option<ClosedTab> {
        self.close_tab_then(id, None, cx)
    }

    /// Closes the tab shown (see [`MainView::close_tab`]).
    pub fn close_active_tab(&mut self, cx: &mut Context<Self>) -> Option<ClosedTab> {
        let id = self.active?;
        self.close_tab(id, cx)
    }

    /// [`MainView::close_tab`]; when the tab shown is the one closed, `prefer` is shown after it
    /// when there is such a tab, instead of the neighbour.
    fn close_tab_then(
        &mut self,
        id: PageId,
        prefer: Option<PageId>,
        cx: &mut Context<Self>,
    ) -> Option<ClosedTab> {
        let index = self.tab_index(id)?;
        let was_active = self.active == Some(id);
        if was_active {
            self.sync_choices(cx);
        }
        self.drop_file_menu_of(id, cx);
        self.drop_hidden_dialog_of(id, cx);
        let page = self.pages.remove(index);
        let tab = ClosedTab {
            id,
            path: page.path().to_path_buf(),
            identity: page.identity().to_path_buf(),
        };
        if was_active {
            self.active = None;
        }
        page.close(cx);
        cx.emit(TabEvent::Closed {
            tab: tab.clone(),
            index,
        });
        if was_active {
            let next = prefer
                .filter(|id| self.tab_index(*id).is_some())
                .or_else(|| {
                    self.pages
                        .get(index)
                        .or_else(|| index.checked_sub(1).and_then(|left| self.pages.get(left)))
                        .map(RepositoryPage::id)
                });
            match next {
                Some(next) => {
                    self.show_page(next, cx);
                    // A neighbour that was never started loads when the next frame has a window.
                    if self.page(next).is_some_and(|page| !page.is_started()) {
                        self.pending_start = Some(next);
                    }
                }
                None => {
                    // The welcome screen: nothing is selected, and the root takes the keys.
                    self.refocus = true;
                    self.collapse.selection_changed(false);
                    self.silence.clear_note();
                }
            }
        }
        cx.notify();
        Some(tab)
    }

    /// Closes every tab and shows the welcome screen.
    pub(super) fn close_all_tabs(&mut self, cx: &mut Context<Self>) {
        self.sync_choices(cx);
        self.drop_file_menu(cx);
        self.drop_hidden_dialog(cx);
        self.active = None;
        while let Some(page) = self.pages.pop() {
            let index = self.pages.len();
            let tab = ClosedTab {
                id: page.id(),
                path: page.path().to_path_buf(),
                identity: page.identity().to_path_buf(),
            };
            page.close(cx);
            cx.emit(TabEvent::Closed { tab, index });
        }
        self.refocus = true;
        self.collapse.selection_changed(false);
        self.silence.clear_note();
        cx.notify();
    }

    /// Opens the repository of tab `id` again in the same place: a new page for the same
    /// repository (its top once known, else the folder opened) replaces the old one (retry after
    /// an error, a repository that moved). The new page is shown when the old one was, and is
    /// started by the open request. Returns the new page's id.
    pub(crate) fn reload_page(&mut self, id: PageId, cx: &mut Context<Self>) -> Option<PageId> {
        let index = self.tab_index(id)?;
        let was_active = self.active == Some(id);
        self.drop_file_menu_of(id, cx);
        self.drop_hidden_dialog_of(id, cx);
        if was_active {
            self.sync_choices(cx);
            self.active = None;
        }
        // The repository's top once known: the tab is made again by what it stands for, so it
        // keeps the repository's name and is saved by it even if this load fails too. The new
        // page does not carry the top over: its load names it again, which saves it and moves
        // its folds.
        let path = self.pages[index].identity().to_path_buf();
        let old = self.pages.remove(index);
        old.close(cx);
        let page = self.new_page(path.clone(), cx);
        let new = page.id();
        self.pages.insert(index, page);
        if was_active {
            self.set_active_page(Some(new));
            self.collapse.selection_changed(false);
            self.silence.clear_note();
            self.refocus_page = true;
        }
        cx.emit(TabEvent::Reloaded {
            old: id,
            new,
            index,
        });
        cx.emit(OpenRequested(path, new));
        cx.notify();
        Some(new)
    }

    /// Page `id` has learned where its repository's work tree begins. When another tab stands
    /// for the same repository (the identities are equal), the newer of the two is closed and
    /// the older is shown if the newer was: one repository, one tab. Called by the loader's
    /// wiring when the top of the work tree becomes known.
    pub(crate) fn close_duplicate_of(&mut self, id: PageId, cx: &mut Context<Self>) {
        let Some(identity) = self.page(id).map(|page| page.identity().to_path_buf()) else {
            return;
        };
        let Some(other) = self
            .pages
            .iter()
            .find(|page| page.id() != id && page.identity() == identity)
            .map(RepositoryPage::id)
        else {
            return;
        };
        let (older, newer) = if other < id { (other, id) } else { (id, other) };
        self.close_tab_then(newer, Some(older), cx);
    }
}
