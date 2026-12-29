//! The repository page: everything that belongs to one open repository, and nothing that belongs
//! to the window. See [`RepositoryPage`].

use crate::diff::DiffView;
use crate::graph::{GraphView, RepositoryScope};
use crate::history::HistoryView;
use crate::main_window::MainView;
use crate::shell::commit_details::{CommitDetailsPanel, DetailsChoices, FileLayout};
use crate::shell::left_panel::{PanelBackend, PanelView, SharedFolds};
use crate::shell::stash_details::StashPanel;
use crate::shell::uncommitted::UncommittedPanel;
use crate::shell::{messages, status_bar, tab_bar};
use gitmedussa_core::Error;
use gpui::{AnyView, App, AppContext, Context, Entity, SharedString, Subscription};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The branch text when none is known.
pub(crate) const NO_BRANCH: &str = "No branch";

/// Which page: a number the window gives each page it makes, never used again. What runs for a
/// page (its subscriptions, its tasks, its reads) carries the number and finds the page by it, so
/// a page that is gone, or another page than the one shown, is never mistaken for it. A page made
/// later has the greater number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PageId(pub(crate) u64);

/// The panels of one page: the left panel (its references) and the three contents of the right
/// panel (commit details, uncommitted changes, stash details).
///
/// One set per page, not one for the window re-pointed at the page shown, for two reasons. What a
/// panel holds (the files of the commit shown, the uncommitted lists, the remote names) is read
/// with Git: a page brought back from the background shows it again without a Git run. And every
/// page listens to its own panels' events (a status read that ended, a file chosen): with panels
/// shared, one event would reach every page. Making the four is cheap and runs no Git (the left
/// panel opens its repository only when the graph offers refs). What the user chose in them that
/// is the window's (Path or Tree, what was folded) is kept by the window: see [`PanelChoices`].
#[derive(Clone)]
pub(crate) struct PagePanels {
    pub(crate) details: Entity<CommitDetailsPanel>,
    pub(crate) uncommitted: Entity<UncommittedPanel>,
    pub(crate) stash: Entity<StashPanel>,
    pub(crate) left: Entity<PanelView>,
}

impl PagePanels {
    /// The panels of a page for the repository at `path`, with the window's `choices`, its
    /// memory of what was folded (`folds`), and the left panel's Git work replaced by `backend`
    /// when the window was given one (tests). Runs no Git.
    pub(crate) fn new(
        path: &Path,
        choices: PanelChoices,
        folds: &SharedFolds,
        backend: Option<Arc<dyn PanelBackend>>,
        cx: &mut App,
    ) -> PagePanels {
        let details = cx.new(|cx| {
            let mut panel = CommitDetailsPanel::new(cx);
            panel.set_layout(choices.details.file_layout, cx);
            panel
        });
        let uncommitted = cx.new(|cx| {
            let mut panel = UncommittedPanel::new(cx);
            panel.set_layout(choices.uncommitted, cx);
            panel
        });
        let stash = cx.new(|cx| {
            let mut panel = StashPanel::new(cx);
            panel.set_layout(choices.stash, cx);
            panel
        });
        let left = cx.new(|cx| {
            let mut panel = PanelView::with_folds(folds.clone(), cx);
            if let Some(backend) = backend {
                panel.set_backend(backend);
            }
            panel.set_repository(Some(path.to_path_buf()), cx);
            panel
        });
        PagePanels {
            details,
            uncommitted,
            stash,
            left,
        }
    }
}

/// What the user chose in the panels that is the window's, not the repository's: Path or Tree in
/// each of the three right-panel contents (an app-wide view choice, decided for iteration 4). The
/// window keeps it while no page is shown, reads it back from a page that goes away and gives it
/// to each page it makes. They are saved in the settings file (see `crate::session`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PanelChoices {
    /// Path or Tree in the commit details panel.
    pub details: DetailsChoices,
    /// Path or Tree in the uncommitted changes panel.
    pub uncommitted: FileLayout,
    /// Path or Tree in the stash panel.
    pub stash: FileLayout,
}

impl PanelChoices {
    /// The choices `panels` hold now.
    pub(crate) fn read(panels: &PagePanels, cx: &App) -> PanelChoices {
        PanelChoices {
            details: panels.details.read(cx).choices(),
            uncommitted: panels.uncommitted.read(cx).layout(),
            stash: panels.stash.read(cx).layout(),
        }
    }
}

/// One open repository in the window: what the window shows of it and everything that runs for
/// it. The window ([`MainView`]) holds one page per repository tab, in tab order. Closing a tab
/// drops its page, so nothing of a repository outlives its page.
///
/// What is here and what stays on the window: a page keeps what must survive while its tab is in
/// the background (its status, its error, its graph view with scroll and selection, the diff it
/// shows, its panels, and what runs for it). The window keeps what is one per window by nature or
/// by decision (view choices are app-wide in iteration 4): the panel widths, whether the right
/// panel is open, the diff view choices, the graph's column widths, Path or Tree in the right
/// panel ([`PanelChoices`]), what was folded in the left panel, the folder picker, the focus, how
/// to start a page, and Git's silence prompt (the watchdog speaks for the whole process and its
/// events name no repository).
///
/// The window holds the pages in a `Vec` in tab order, and the id of the one shown. What runs for
/// a page is routed by [`PageId`]; the window's own methods reach "the page shown" through
/// `shown()` and `shown_mut()`. A page in the background keeps everything it has (its graph
/// view, scroll and selection, its diff, its panels, its watcher) and costs the window no frame:
/// what it changes redraws only when it is the page shown (see [`RepositoryPage::changed`]).
///
/// The page is a plain struct the window owns, not an entity: what in it must be an entity (the
/// graph view, the panels, the diff view) already is, and everything that runs for the page finds
/// it through the window by its [`PageId`]. So a page needs no handle of its own and cannot be kept
/// alive by one after the window let it go.
pub(crate) struct RepositoryPage {
    id: PageId,
    /// The folder that was opened (it may be a subfolder of the work tree).
    path: PathBuf,
    /// The top of the work tree, once the load has found it.
    work_tree: Option<PathBuf>,
    /// The tab title and the repository folder as the status bar shows it, built when the
    /// repository's name changes and not in `render`.
    tab_title: SharedString,
    label: SharedString,
    /// The error shown in place of the centre content.
    pub(crate) error: Option<Error>,
    /// The user chose "Show the rows loaded": the graph of the rows that arrived before `error`
    /// is shown, with a note, in place of the error page. Only ever true while `error` is set.
    pub(crate) partial_shown: bool,
    /// The stash the user chose in the left panel that has no row in the graph, while it has
    /// none and the selection has not moved. It makes the status bar note of that stash.
    pub(crate) unplaced_stash: Option<gitmedussa_core::ObjectId>,
    pub(crate) commits_loaded: usize,
    /// The commits shown, while branches are hidden; `None` with nothing hidden.
    commits_shown: Option<usize>,
    pub(crate) load_finished: bool,
    /// The status bar text for the commit count, rebuilt when its inputs change.
    status: SharedString,
    pub(crate) hint_visible: bool,
    /// The user closed the hint: it stays hidden until another repository is opened.
    pub(crate) hint_dismissed: bool,
    /// The view in the centre slot (the graph view).
    pub(crate) centre: Option<AnyView>,
    /// The diff view shown in the centre beside the one-column graph, with the subscription that
    /// closes it.
    pub(crate) diff: Option<(Entity<DiffView>, Subscription)>,
    /// The file list that last opened a diff or marked a file: the diff's Left key gives it the
    /// keys back.
    pub(crate) file_list: Option<gpui::WeakFocusHandle>,
    /// The file history screen shown in place of the centre, with the subscription that closes
    /// it. It belongs to the page: it is not saved and not restored, and it goes with the page.
    pub(crate) history: Option<(Entity<HistoryView>, Subscription)>,
    pub(crate) branch: SharedString,
    /// Whether the right panel shows the uncommitted-changes panel instead of the details.
    pub(crate) show_uncommitted: bool,
    /// Whether the right panel shows the stash panel.
    pub(crate) show_stash: bool,
    /// The note of the last automatic refresh, when it has something to say (it failed, the
    /// selected commit is gone); taken away when the next refresh starts.
    pub(crate) refresh_note: Option<SharedString>,
    /// What runs for the repository (the loader's graph, the details worker, the work tree's
    /// port, the refresh and its watcher), once its load is started; closed with the page.
    pub(crate) scope: Option<RepositoryScope>,
    /// The graph view of the repository: its loaded history, scroll and selection. Made when the
    /// page's load starts (a window without a loader has none).
    pub(crate) graph: Option<Entity<GraphView>>,
    /// What the page listens to (its graph, the panels); dropped with the page, so nothing keeps
    /// its entities alive after it is closed.
    pub(crate) subscriptions: Vec<Subscription>,
    /// The left panel and the contents of the right panel.
    pub(crate) panels: PagePanels,
    /// Whether this is the page shown: only the window's tab list sets it (see
    /// `MainView::set_active_page`). What a page changes in the background redraws nothing.
    active: bool,
    /// The repository moved while the page was in the background: it is opened again when its
    /// tab is selected, not before.
    pub(crate) reopen_on_select: bool,
}

impl RepositoryPage {
    /// The page of the repository at `path`, in the loading state, with its `panels`. Nothing
    /// runs for it until it is started (see [`crate::graph::start_page`]).
    pub(crate) fn new(id: PageId, path: PathBuf, panels: PagePanels) -> RepositoryPage {
        let mut page = RepositoryPage {
            id,
            tab_title: tab_bar::folder_title(&path).into(),
            label: path.display().to_string().into(),
            path,
            work_tree: None,
            error: None,
            partial_shown: false,
            unplaced_stash: None,
            commits_loaded: 0,
            commits_shown: None,
            load_finished: false,
            status: SharedString::default(),
            hint_visible: false,
            hint_dismissed: false,
            centre: None,
            diff: None,
            file_list: None,
            history: None,
            branch: SharedString::new_static(NO_BRANCH),
            show_uncommitted: false,
            show_stash: false,
            refresh_note: None,
            scope: None,
            graph: None,
            subscriptions: Vec::new(),
            panels,
            active: false,
            reopen_on_select: false,
        };
        page.rebuild_status();
        page
    }

    /// Which page this is.
    pub(crate) fn id(&self) -> PageId {
        self.id
    }

    /// Set by the window's tab list, and only by it.
    pub(crate) fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    /// Redraws the window for a change of what the page shows. A page in the background shows
    /// nothing, so its changes cost no frame (the tab bar's title is the one exception, see
    /// [`RepositoryPage::set_work_tree`]).
    pub(crate) fn changed(&self, cx: &mut Context<MainView>) {
        if self.active {
            cx.notify();
        }
    }

    /// True once the page's load was started (see [`crate::graph::start_page`]).
    pub(crate) fn is_started(&self) -> bool {
        self.graph.is_some()
    }

    /// The folder that was opened.
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// The repository the page stands for: the top of its work tree once the load has found it,
    /// the folder that was opened before (and for a repository with no work tree).
    pub(crate) fn identity(&self) -> &Path {
        self.work_tree.as_deref().unwrap_or(&self.path)
    }

    /// Whether `folder` is in the page's repository: its identity or inside it, or the folder
    /// that was opened or inside that (Git names the top with links resolved, so the folder the
    /// user opened may be spelled otherwise). Compared by path components (`projects/one-two` is
    /// not inside `projects/one`); nothing is read from the disk, so another spelling of the
    /// same folder that neither the user nor Git gave is not recognised.
    pub(crate) fn holds(&self, folder: &Path) -> bool {
        self.top_holding(folder).is_some()
    }

    /// The top that makes `folder` part of the page's repository: the identity or the folder that
    /// was opened, whichever `folder` is in (the deeper one when both are). A folder with a `..`
    /// in it is in neither, unless it is the very folder that was opened: `one/../two` starts
    /// with `one` but is not inside it, and nothing is read from the disk to find out where it
    /// leads (the duplicate rule merges the tabs once its load has named the repository).
    pub(crate) fn top_holding(&self, folder: &Path) -> Option<&Path> {
        if folder
            .components()
            .any(|part| part == std::path::Component::ParentDir)
        {
            return (folder == self.path).then_some(self.path.as_path());
        }
        let identity = folder
            .starts_with(self.identity())
            .then_some(self.identity());
        let opened = folder
            .starts_with(&self.path)
            .then_some(self.path.as_path());
        match (identity, opened) {
            (Some(a), Some(b)) => Some(if a.components().count() >= b.components().count() {
                a
            } else {
                b
            }),
            (a, b) => a.or(b),
        }
    }

    /// The tab title: the name of the top of the work tree once the loader has found it, the
    /// folder's name before.
    pub(crate) fn tab_title(&self) -> &SharedString {
        &self.tab_title
    }

    /// The repository folder as the status bar shows it.
    pub(crate) fn label(&self) -> &SharedString {
        &self.label
    }

    /// The status bar text about the commits.
    pub(crate) fn status(&self) -> &SharedString {
        &self.status
    }

    pub(crate) fn rebuild_status(&mut self) {
        let loading = !self.load_finished && self.error.is_none();
        self.status = match self.commits_shown {
            Some(shown) => {
                status_bar::hidden_status_text(self.commits_loaded, shown, loading).into()
            }
            None => status_bar::status_text(true, self.commits_loaded, loading).into(),
        };
    }

    /// The commits the graph shows while it hides branches, `None` while it hides none. The
    /// status text is rebuilt only when this changes.
    pub(crate) fn set_commits_shown(&mut self, shown: Option<usize>, cx: &mut Context<MainView>) {
        if self.commits_shown != shown {
            self.commits_shown = shown;
            self.rebuild_status();
            self.changed(cx);
        }
    }

    /// Names the repository by the top of its work tree; see `sync` in `crate::graph::wiring`. True
    /// when the top is new (the page's identity changed); called after every drain, it then
    /// allocates nothing.
    pub(crate) fn set_work_tree(&mut self, top: &Path, cx: &mut Context<MainView>) -> bool {
        if self.work_tree.as_deref() == Some(top) {
            return false;
        }
        self.work_tree = Some(top.to_path_buf());
        let label = top.display().to_string();
        if self.label != label {
            self.tab_title = tab_bar::folder_title(top).into();
            self.label = label.into();
            cx.notify();
        }
        true
    }

    /// See [`MainView::set_branch`].
    pub(crate) fn set_branch(&mut self, branch: Option<&str>, cx: &mut Context<MainView>) {
        let text = branch.unwrap_or(NO_BRANCH);
        if self.branch != text {
            self.branch = text.to_string().into();
            self.changed(cx);
        }
    }

    /// Whether the error page offers "Show the rows loaded": it does while the page is shown and
    /// at least one row arrived before the failure.
    pub(crate) fn can_show_rows(&self) -> bool {
        self.error.is_some() && !self.partial_shown && self.commits_loaded > 0
    }

    /// The error page is shown in place of the centre (an error, and not the partial graph).
    pub(crate) fn error_page(&self) -> Option<&Error> {
        self.error.as_ref().filter(|_| !self.partial_shown)
    }

    /// The note the partial graph carries while it is shown.
    pub(crate) fn incomplete_note(&self) -> Option<&'static str> {
        self.partial_shown.then_some(messages::HISTORY_INCOMPLETE)
    }

    /// See [`MainView::set_commits_loaded`].
    pub(crate) fn set_commits_loaded(&mut self, count: usize, cx: &mut Context<MainView>) {
        if self.commits_loaded != count {
            self.commits_loaded = count;
            self.rebuild_status();
            self.changed(cx);
        }
    }

    /// See [`MainView::set_load_finished`].
    pub(crate) fn set_load_finished(&mut self, finished: bool, cx: &mut Context<MainView>) {
        if self.load_finished != finished {
            self.load_finished = finished;
            self.rebuild_status();
            self.changed(cx);
        }
    }

    /// See [`MainView::set_commit_graph_hint_visible`].
    pub(crate) fn set_commit_graph_hint_visible(
        &mut self,
        visible: bool,
        cx: &mut Context<MainView>,
    ) {
        let visible = visible && !self.hint_dismissed;
        if self.hint_visible != visible {
            self.hint_visible = visible;
            self.changed(cx);
        }
    }

    /// Shows `note` in the status bar until the next refresh starts.
    pub(crate) fn set_refresh_note(&mut self, note: &'static str, cx: &mut Context<MainView>) {
        self.refresh_note = Some(SharedString::new_static(note));
        self.changed(cx);
    }

    /// Sets the stash the user chose that has no row in the graph, or none. The status bar shows
    /// its note until this is set again.
    pub(crate) fn set_unplaced_stash(
        &mut self,
        id: Option<gitmedussa_core::ObjectId>,
        cx: &mut Context<MainView>,
    ) {
        if self.unplaced_stash != id {
            self.unplaced_stash = id;
            self.changed(cx);
        }
    }

    /// Shows the uncommitted-changes panel in the right panel or not.
    pub(crate) fn set_uncommitted_shown(&mut self, shown: bool, cx: &mut Context<MainView>) {
        if self.show_uncommitted != shown {
            self.show_uncommitted = shown;
            self.changed(cx);
        }
    }

    /// Shows the stash panel in the right panel or not.
    pub(crate) fn set_stash_shown(&mut self, shown: bool, cx: &mut Context<MainView>) {
        if self.show_stash != shown {
            self.show_stash = shown;
            self.changed(cx);
        }
    }

    /// The diff view shown in the centre, if any.
    pub(crate) fn diff_view(&self) -> Option<Entity<DiffView>> {
        self.diff.as_ref().map(|(view, _)| view.clone())
    }

    /// Closes the page: everything that runs for it stops (the load, the refresh and its
    /// watcher, the details worker, the work tree's port, the left panel's Git work; see
    /// [`RepositoryScope::close`]), and the page is dropped with its graph view, its panels and
    /// what it listens to. What was folded in the left panel is kept by the window.
    pub(crate) fn close(mut self, cx: &mut App) {
        if let Some((history, _)) = self.history.take() {
            // Every `git` run of the screen ends with the page.
            history.update(cx, |history, _| history.stop());
        }
        if let Some(scope) = self.scope.take() {
            scope.close(cx, &self.panels.uncommitted);
            self.panels
                .stash
                .update(cx, |panel, cx| panel.set_port(None, cx));
        }
        self.panels
            .left
            .update(cx, |panel, cx| panel.set_repository(None, cx));
    }

    /// See [`MainView::clear_error`].
    pub(crate) fn clear_error(&mut self, cx: &mut Context<MainView>) {
        self.partial_shown = false;
        if self.error.take().is_some() {
            self.rebuild_status();
            self.changed(cx);
        }
    }
}
