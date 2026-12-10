//! The repository page: everything that belongs to one open repository, and nothing that belongs
//! to the window. See [`RepositoryPage`].

use crate::diff::DiffView;
use crate::graph::{GraphView, RepositoryScope};
use crate::main_window::MainView;
use crate::shell::{messages, status_bar, tab_bar};
use gitmedussa_core::Error;
use gpui::{AnyView, Context, Entity, SharedString, Subscription};
use std::path::{Path, PathBuf};

/// The branch text when none is known.
pub(crate) const NO_BRANCH: &str = "No branch";

/// Which page: a number the window gives each page it makes, never used again. What runs for a
/// page (its subscriptions, its tasks, its reads) carries the number and finds the page by it, so
/// a page that is gone, or another page than the one shown, is never mistaken for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PageId(pub(crate) u64);

/// One open repository in the window: what the window shows of it and everything that runs for
/// it. The window holds at most one page for now ([`MainView`]); repository tabs will hold one per
/// tab. Opening another repository replaces the page, and closing the repository drops it, so
/// nothing of a repository outlives its page.
///
/// What is here and what stays on the window: a page keeps what must survive while its tab is in
/// the background (its status, its error, the diff it shows). The window keeps what is one per
/// window by nature or by decision: the panel widths, whether the right panel is open, the diff
/// view choices, the folder picker, the focus, and Git's silence prompt (the watchdog speaks for
/// the whole process and its events name no repository).
pub(crate) struct RepositoryPage {
    id: PageId,
    /// The folder that was opened (it may be a subfolder of the work tree).
    path: PathBuf,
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
}

impl RepositoryPage {
    /// The page of the repository at `path`, in the loading state.
    pub(crate) fn new(id: PageId, path: PathBuf) -> RepositoryPage {
        let mut page = RepositoryPage {
            id,
            tab_title: tab_bar::folder_title(&path).into(),
            label: path.display().to_string().into(),
            path,
            error: None,
            partial_shown: false,
            unplaced_stash: None,
            commits_loaded: 0,
            load_finished: false,
            status: SharedString::default(),
            hint_visible: false,
            hint_dismissed: false,
            centre: None,
            diff: None,
            branch: SharedString::new_static(NO_BRANCH),
            show_uncommitted: false,
            show_stash: false,
            refresh_note: None,
            scope: None,
            graph: None,
            subscriptions: Vec::new(),
        };
        page.rebuild_status();
        page
    }

    /// Which page this is.
    pub(crate) fn id(&self) -> PageId {
        self.id
    }

    /// True once the page's load was started (see [`crate::graph::start_page`]).
    pub(crate) fn is_started(&self) -> bool {
        self.graph.is_some()
    }

    /// The folder that was opened.
    pub(crate) fn path(&self) -> &Path {
        &self.path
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
        self.status = status_bar::status_text(true, self.commits_loaded, loading).into();
    }

    /// Names the repository by the top of its work tree; see [`MainView::set_work_tree`].
    pub(crate) fn set_work_tree(&mut self, top: &Path, cx: &mut Context<MainView>) {
        let label = top.display().to_string();
        if self.label != label {
            self.tab_title = tab_bar::folder_title(top).into();
            self.label = label.into();
            cx.notify();
        }
    }

    /// See [`MainView::set_branch`].
    pub(crate) fn set_branch(&mut self, branch: Option<&str>, cx: &mut Context<MainView>) {
        let text = branch.unwrap_or(NO_BRANCH);
        if self.branch != text {
            self.branch = text.to_string().into();
            cx.notify();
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
            cx.notify();
        }
    }

    /// See [`MainView::set_load_finished`].
    pub(crate) fn set_load_finished(&mut self, finished: bool, cx: &mut Context<MainView>) {
        if self.load_finished != finished {
            self.load_finished = finished;
            self.rebuild_status();
            cx.notify();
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
            cx.notify();
        }
    }

    /// Shows `note` in the status bar until the next refresh starts.
    pub(crate) fn set_refresh_note(&mut self, note: &'static str, cx: &mut Context<MainView>) {
        self.refresh_note = Some(SharedString::new_static(note));
        cx.notify();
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
            cx.notify();
        }
    }

    /// Shows the uncommitted-changes panel in the right panel or not.
    pub(crate) fn set_uncommitted_shown(&mut self, shown: bool, cx: &mut Context<MainView>) {
        if self.show_uncommitted != shown {
            self.show_uncommitted = shown;
            cx.notify();
        }
    }

    /// Shows the stash panel in the right panel or not.
    pub(crate) fn set_stash_shown(&mut self, shown: bool, cx: &mut Context<MainView>) {
        if self.show_stash != shown {
            self.show_stash = shown;
            cx.notify();
        }
    }

    /// The diff view shown in the centre, if any.
    pub(crate) fn diff_view(&self) -> Option<Entity<DiffView>> {
        self.diff.as_ref().map(|(view, _)| view.clone())
    }

    /// See [`MainView::clear_error`].
    pub(crate) fn clear_error(&mut self, cx: &mut Context<MainView>) {
        self.partial_shown = false;
        if self.error.take().is_some() {
            self.rebuild_status();
            cx.notify();
        }
    }
}
