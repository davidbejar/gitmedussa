//! Puts the graph view into the main window and connects the commit loader to it.

use super::file_diff::{self, OpenFile};
use super::peeks::{Asker, PeekPort, Peeks};
use super::refreshing::{self, RefreshScope};
use super::session::{LoadStatus, Session};
use super::stash_diff;
use super::summary::CommitSummary;
use super::view::{
    ColumnsSettled, Comparison, DiffCloseRequested, GraphEvent, GraphView, PeekWanted,
    RefreshEvent, Selection, SelectionChanged, VisibilityChanged, unix_now,
};
use super::wip_diff::{self, OpenWipFile};
use crate::history::ViewKind;
use crate::main_window::file_list_keys;
use crate::main_window::{MainView, OpenRequested, StartState, main_window_options, when_opened};
use crate::page::{PageId, PagePanels};
use crate::refresh::StartWatch;
use crate::shell::branch_visibility::BranchCommand;
use crate::shell::commit_details::{
    CommitDetailsPanel, FileHistoryRequested, FileSelected, FilesArrived, PanelPressed,
    ParentSelected,
};
use crate::shell::file_list::FileListUsed;
use crate::shell::left_panel::connect_panel;
use crate::shell::messages::COMMIT_GRAPH_HINT_MIN_COMMITS;
use crate::shell::stash_details::{StashFileChosen, StashPressed};
use crate::shell::uncommitted::{
    FileChosen, StartWorkTree, StatusApplied, StatusFailed, UncommittedPanel, UncommittedPressed,
    WorkFileHistoryRequested, WorkTreePort, real_work_tree,
};
use futures::StreamExt;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa_core::refresh::WindowFacts;
use gitmedussa_core::{
    CompareRequest, DetailsEvent, DetailsRequest, DetailsWorker, FileEvent, FileRequest,
    Generation, Git, LoadOptions, ObjectId, PeekEvent, PeekReader, RefKind, RunOrigin,
};
use gpui::{
    App, AppContext, Context, Entity, Focusable, Subscription, Task, Window, WindowHandle,
    WindowOptions,
};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

/// How a load is started for a folder. The application uses [`real_loader`]; tests inject one
/// that returns a session fed by hand.
pub type StartLoad = Rc<dyn Fn(&Path, RunOrigin) -> Session>;

/// What the window asks of the details worker of a repository: the commit details and the file
/// contents of the diff view. [`DetailsWorker`] is the one the application uses; tests put a hand
/// in its place to see what was asked and to answer by hand. See [`DetailsWorker`] for what each
/// call means.
pub trait DetailsPort {
    /// [`DetailsWorker::request`].
    fn request(&self, request: DetailsRequest) -> Generation;
    /// [`DetailsWorker::request_compare`].
    fn request_compare(&self, request: CompareRequest) -> Generation;
    /// [`DetailsWorker::supersede`].
    fn supersede(&self) -> Generation;
    /// [`DetailsWorker::request_file`].
    fn request_file(&self, request: FileRequest) -> Generation;
    /// [`DetailsWorker::request_md5`].
    fn request_md5(&self, blob: ObjectId) -> Option<Generation>;
    /// [`DetailsWorker::release_file`].
    fn release_file(&self) -> Generation;
}

impl DetailsPort for DetailsWorker {
    fn request(&self, request: DetailsRequest) -> Generation {
        DetailsWorker::request(self, request)
    }

    fn request_compare(&self, request: CompareRequest) -> Generation {
        DetailsWorker::request_compare(self, request)
    }

    fn supersede(&self) -> Generation {
        DetailsWorker::supersede(self)
    }

    fn request_file(&self, request: FileRequest) -> Generation {
        DetailsWorker::request_file(self, request)
    }

    fn request_md5(&self, blob: ObjectId) -> Option<Generation> {
        DetailsWorker::request_md5(self, blob)
    }

    fn release_file(&self) -> Generation {
        DetailsWorker::release_file(self)
    }
}

/// How the details worker of a folder is made, with the file contents too: given the folder, the
/// sender of the commit details' replies and the sender of the file replies. The application
/// uses [`real_worker`]; tests inject a [`DetailsPort`] of their own.
pub type StartWorker = Rc<
    dyn Fn(
        &Path,
        UnboundedSender<DetailsEvent>,
        UnboundedSender<FileEvent>,
    ) -> Box<dyn DetailsPort>,
>;

/// What the window gives to make the co-author reader of a repository.
pub struct PeekStart {
    /// The folder of the repository.
    pub folder: PathBuf,
    /// The repository's work-tree port, whose already opened repository (and so already checked
    /// `git`) the real reader borrows; `None` in a window without one.
    pub work_tree: Option<Arc<dyn WorkTreePort>>,
    /// Where the reader sends its answers (see [`PeekReader`]).
    pub replies: UnboundedSender<PeekEvent>,
}

/// How the co-author reader of a folder is made. The application uses [`real_peek`]; tests inject
/// a [`PeekPort`] of their own.
pub type StartPeek = Rc<dyn Fn(PeekStart) -> Box<dyn PeekPort>>;

/// The reader that reads the repository with the installed `git`: what the application's window
/// uses. It starts nothing until the first hover (see [`PeekReader`]), and borrows the
/// repository the work-tree port opened, which `git` was checked when it was started: a hover
/// never runs `git --version` itself. Its runs are those of a refresh (the reader sees to it),
/// so a `git` that goes silent under a hover is stopped without asking the user anything. A
/// repository the port has not opened yet is an absent answer: the author line alone, and the
/// next hover asks again.
pub fn real_peek() -> StartPeek {
    Rc::new(|start| {
        let PeekStart {
            work_tree, replies, ..
        } = start;
        Box::new(PeekReader::new(
            move || {
                work_tree
                    .as_ref()
                    .and_then(|port| port.opened_repository())
                    .ok_or_else(|| {
                        gitmedussa_core::Error::malformed_output(
                            "git cat-file --batch",
                            "the repository is not open yet",
                        )
                    })
            },
            move |event| replies.unbounded_send(event).is_ok(),
        ))
    })
}

/// The co-author reader of a repository and the task that carries its answers to the window.
/// Dropped with the scope: the reader ends and its `git` closes (see [`PeekReader`]).
pub(super) struct PeekScope {
    pub(super) peeks: Peeks,
    _replies: Task<()>,
}

/// Everything that belongs to the one repository the window has open, and nothing else: the
/// window's single per-repository owner. [`MainView`] holds it from the moment a folder is opened
/// until the repository is replaced or closed, and then calls [`RepositoryScope::close`], which
/// stops everything it holds.
///
/// Later packages attach their per-repository resources here: a field for each (the long-lived
/// `git cat-file` process, the commit details and diff state), created where the scope is made
/// ([`open_scope`]) and stopped in [`RepositoryScope::close`]. Anything that must not outlive the
/// repository belongs in this struct and nowhere else.
pub(crate) struct RepositoryScope {
    /// The folder of the repository.
    path: PathBuf,
    /// The window's graph view, which owns the commit loader's session while the scope lives.
    pub(super) graph: Entity<GraphView>,
    /// The commit details worker of the repository and the task that carries its replies to the
    /// window's details panel.
    /// `None` when the window was opened without a details worker (the tests of the graph).
    details: Option<DetailsScope>,
    /// The uncommitted state of the repository: its port and the working file whose diff is
    /// shown. `None` when the window was opened without a work-tree port (the tests of the
    /// graph).
    work_tree: Option<WorkTreeScope>,
    /// The automatic refresh: the watcher and what each change reads. `None` when the window was
    /// opened without watching (the tests of other parts).
    pub(super) refresh: Option<RefreshScope>,
    /// The co-author reader. `None` when the window was opened without one.
    pub(super) peeks: Option<PeekScope>,
}

/// The per-repository part of the uncommitted changes: how Git is read for them, whether the first
/// read was started, and the working file whose diff is shown (see [`super::wip_diff`]). The
/// panel's own reads are dropped with the port when the scope closes.
pub(super) struct WorkTreeScope {
    pub(super) port: Arc<dyn WorkTreePort>,
    pub(super) file: Option<OpenWipFile>,
    /// The first read of the status was started.
    started: bool,
}

/// The per-repository part of the commit details: the worker (its thread starts with the first
/// request and ends when it is dropped, without blocking) and the foreground task that applies
/// its replies to the panel. Dropping the task drops the receiver, so what the worker still sends
/// goes nowhere and the worker's sink tells it to stop.
pub(super) struct DetailsScope {
    pub(super) worker: Box<dyn DetailsPort>,
    pub(super) panel: Entity<CommitDetailsPanel>,
    _replies: Task<()>,
    /// The file whose diff is shown, if any (see [`super::file_diff`]).
    pub(super) file: Option<OpenFile>,
    /// The foreground task that applies the worker's file replies.
    _file_replies: Task<()>,
}

impl RepositoryScope {
    /// The repository folder this scope is for.
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// The diff in the centre was closed (by the user, the work-tree row or no selection, or the
    /// window): the worker lets go of the file (its reads stop and its `git` processes close), and
    /// the panel no longer marks it.
    pub(crate) fn diff_closed(&mut self, cx: &mut App, panel: &Entity<UncommittedPanel>) {
        if let Some(open) = self.work_tree.as_mut().and_then(|w| w.file.take()) {
            wip_diff::closed(open, cx);
            panel.update(cx, |panel, cx| panel.clear_selection(cx));
        }
        let Some(details) = &mut self.details else {
            return;
        };
        if let Some(open) = details.file.take() {
            file_diff::empty_view(&open, cx);
            details.worker.release_file();
            details
                .panel
                .update(cx, |panel, cx| panel.clear_file_mark(cx));
        }
    }

    /// True when the repository is refreshed automatically but no watcher runs.
    pub(crate) fn automatic_refresh_off(&self) -> bool {
        self.refresh.as_ref().is_some_and(RefreshScope::is_off)
    }

    /// True when the first load has ended and no watcher runs (see [`RefreshScope::is_off`]).
    pub(crate) fn watch_is_missing(&self) -> bool {
        self.refresh
            .as_ref()
            .is_some_and(RefreshScope::is_unwatched)
    }

    /// True while the catch-up refresh after a lost watch runs.
    pub(crate) fn catching_up_after_lost_watch(&self) -> bool {
        self.refresh
            .as_ref()
            .is_some_and(RefreshScope::is_catching_up_after_lost_watch)
    }

    /// True when the repository has a refresh to ask for.
    pub(crate) fn can_refresh(&self) -> bool {
        self.refresh.is_some()
    }

    /// The uncommitted-changes part, when the window has a work-tree port.
    pub(super) fn work_tree_mut(&mut self) -> Option<&mut WorkTreeScope> {
        self.work_tree.as_mut()
    }

    /// The port the uncommitted state of the repository is read through, when the window has one.
    pub(crate) fn work_tree_port(&self) -> Option<Arc<dyn WorkTreePort>> {
        self.work_tree
            .as_ref()
            .map(|work_tree| work_tree.port.clone())
    }

    /// The commit details part, when the window has a details worker.
    pub(super) fn details_mut(&mut self) -> Option<&mut DetailsScope> {
        self.details.as_mut()
    }

    /// Stops everything of the repository: the commit loader (thread and `git` process) and the
    /// graph view's state. Nothing the old loader still sends is applied afterwards.
    pub(crate) fn close(mut self, cx: &mut App, panel: &Entity<UncommittedPanel>) {
        self.graph.update(cx, |graph, cx| graph.stop(cx));
        if let Some(open) = self.work_tree.as_mut().and_then(|w| w.file.take()) {
            wip_diff::closed(open, cx);
        }
        if self.work_tree.is_some() {
            panel.update(cx, |panel, cx| panel.set_port(None, cx));
        }
        if let Some(open) = self
            .details
            .as_ref()
            .and_then(|details| details.file.as_ref())
        {
            file_diff::empty_view(open, cx);
        }
        if let Some(details) = &self.details {
            details.panel.update(cx, |panel, cx| panel.clear(cx));
        }
        // The worker and the task are dropped with `self`.
    }
}

/// The loader that runs the installed `git`.
pub fn real_loader() -> StartLoad {
    Rc::new(|folder, origin| {
        Session::start(
            folder,
            LoadOptions {
                origin,
                ..LoadOptions::default()
            },
        )
    })
}

/// The details worker that reads the repository with the installed `git`, with the file
/// contents of the diff view: what the application's window uses.
pub fn real_worker() -> StartWorker {
    Rc::new(|folder, replies, files| {
        let folder = folder.to_path_buf();
        Box::new(DetailsWorker::with_file_sink(
            move || Git::start(None)?.open(&folder),
            move |event| replies.unbounded_send(event).is_ok(),
            move |event| files.unbounded_send(event).is_ok(),
        ))
    })
}

/// Opens the main window showing `start`, with the graph view and the loader wired in, and no
/// commit details worker: selecting a commit leaves the right panel as it is. (The application
/// opens its window with [`open_main_window_with_options`], which has the real worker; tests that
/// need details use [`open_main_window_with_worker`].)
///
/// `first_load` is a load that was started before the window existed (the folder given on the
/// command line): the very first frame already shows what it has produced so far. Later folders
/// (the picker) arrive as [`OpenRequested`] and are started with `start_load`.
///
/// Like every `open_main_window*`, it returns GPUI's open task: the window exists once the task
/// has run (see [`crate::open_main_window`]).
pub fn open_main_window_with_loader(
    start: StartState,
    first_load: Option<Session>,
    start_load: StartLoad,
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<MainView>>> {
    open_window(
        start,
        first_load,
        start_load,
        None,
        None,
        None,
        |_, _| {},
        |_, _| {},
        cx,
    )
}

/// The application's window: [`open_main_window_with_loader`] with the real details worker, work
/// tree reads and watcher. `adjust` may change the window options ([`main_window_options`]) before
/// the window is opened; the bench runs use it to pin the window and lift the frame-rate cap of an
/// inactive window, and the application passes nothing.
///
/// `opened` gets the window handle once, in the open's own task: after the window has drawn once,
/// and before any task the open started runs (see [`crate::main_window::when_opened`]). What the
/// application wires to the handle goes there, so start-up has no extra turn of the main thread's
/// queue between the open and that wiring.
pub fn open_main_window_with_options(
    start: StartState,
    first_load: Option<Session>,
    start_load: StartLoad,
    adjust: impl FnOnce(&mut WindowOptions, &App),
    opened: impl FnOnce(WindowHandle<MainView>, &mut App) + 'static,
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<MainView>>> {
    open_window_with(
        start,
        first_load,
        start_load,
        Starts {
            details: Some(real_worker()),
            work_tree: Some(real_work_tree()),
            watch: Some(crate::refresh::real_watch()),
            peek: Some(real_peek()),
        },
        adjust,
        opened,
        cx,
    )
}

/// [`open_main_window_with_options`], with the way the commit details and the file contents are
/// read given too: what a test of the diff view in the window uses.
pub fn open_main_window_with_worker(
    start: StartState,
    first_load: Option<Session>,
    start_load: StartLoad,
    start_worker: StartWorker,
    adjust: impl FnOnce(&mut WindowOptions, &App),
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<MainView>>> {
    open_window(
        start,
        first_load,
        start_load,
        Some(start_worker),
        None,
        None,
        adjust,
        |_, _| {},
        cx,
    )
}

/// [`open_main_window_with_worker`], with the way the uncommitted state is read given too (and
/// the details worker optional): what a test of the uncommitted changes in the window uses. The
/// application's window reads the work tree with [`real_work_tree`].
pub fn open_main_window_with_work_tree(
    start: StartState,
    first_load: Option<Session>,
    start_load: StartLoad,
    start_worker: Option<StartWorker>,
    start_work_tree: StartWorkTree,
    adjust: impl FnOnce(&mut WindowOptions, &App),
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<MainView>>> {
    open_window(
        start,
        first_load,
        start_load,
        start_worker,
        Some(start_work_tree),
        None,
        adjust,
        |_, _| {},
        cx,
    )
}

/// A window with the automatic refresh wired in: watchers started by `start_watch`, history
/// loads by `start_load`, the uncommitted state read by `start_work_tree`, the details worker
/// made by `start_details` if any. What a test of the refresh in the window uses; the
/// application's window refreshes with [`crate::refresh::real_watch`].
pub fn open_main_window_with_refresh(
    start: StartState,
    first_load: Option<Session>,
    start_load: StartLoad,
    start_details: Option<StartWorker>,
    start_work_tree: Option<StartWorkTree>,
    start_watch: crate::refresh::StartWatch,
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<MainView>>> {
    open_window(
        start,
        first_load,
        start_load,
        start_details,
        start_work_tree,
        Some(start_watch),
        |_, _| {},
        |_, _| {},
        cx,
    )
}

/// A window with the co-author reader wired in: [`open_main_window_with_work_tree`] with the
/// reader made by `start_peek` too (and the details worker optional). What a test of the hovers
/// of the graph and of the co-authors line of the details panel uses; the application's window
/// reads with [`real_peek`].
pub fn open_main_window_with_peek(
    start: StartState,
    first_load: Option<Session>,
    start_load: StartLoad,
    start_worker: Option<StartWorker>,
    start_work_tree: Option<StartWorkTree>,
    start_peek: StartPeek,
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<MainView>>> {
    open_window_with(
        start,
        first_load,
        start_load,
        Starts {
            details: start_worker,
            work_tree: start_work_tree,
            watch: None,
            peek: Some(start_peek),
        },
        |_, _| {},
        |_, _| {},
        cx,
    )
}

/// How the window starts what runs for a page: the history load, and when the window has them,
/// the details worker, the work tree's port and the watcher. Kept by the window
/// ([`MainView::starters`]) so that a page can be started any time after it is made.
pub(crate) struct Starters {
    pub(crate) start_load: StartLoad,
    pub(crate) start_details: Option<StartWorker>,
    pub(crate) start_work_tree: Option<StartWorkTree>,
    pub(crate) start_watch: Option<StartWatch>,
    pub(crate) start_peek: Option<StartPeek>,
}

/// [`open_window_with`] in a window with no co-author reader.
#[allow(clippy::too_many_arguments)]
fn open_window(
    start: StartState,
    first_load: Option<Session>,
    start_load: StartLoad,
    start_details: Option<StartWorker>,
    start_work_tree: Option<StartWorkTree>,
    start_watch: Option<StartWatch>,
    adjust: impl FnOnce(&mut WindowOptions, &App),
    opened: impl FnOnce(WindowHandle<MainView>, &mut App) + 'static,
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<MainView>>> {
    open_window_with(
        start,
        first_load,
        start_load,
        Starts {
            details: start_details,
            work_tree: start_work_tree,
            watch: start_watch,
            peek: None,
        },
        adjust,
        opened,
        cx,
    )
}

/// What a window can start for each repository, besides its history load.
struct Starts {
    details: Option<StartWorker>,
    work_tree: Option<StartWorkTree>,
    watch: Option<StartWatch>,
    peek: Option<StartPeek>,
}

fn open_window_with(
    start: StartState,
    first_load: Option<Session>,
    start_load: StartLoad,
    starts: Starts,
    adjust: impl FnOnce(&mut WindowOptions, &App),
    opened: impl FnOnce(WindowHandle<MainView>, &mut App) + 'static,
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<MainView>>> {
    let mut options = main_window_options(cx);
    let saved = match &start {
        StartState::Restored(remembered) => remembered.view.layout.window_size(),
        _ => None,
    };
    crate::main_window::restore_window_size(&mut options, saved, cx);
    adjust(&mut options, cx);
    cx.open_window(options, move |window, cx| {
        // The native title bar is made dark first of all, before the root view is built and
        // before the first draw. Test windows have no handle, so this does nothing there.
        #[cfg(windows)]
        crate::title_bar::install(window);
        let main = cx.new(|cx| MainView::new(start, cx));
        let starters = Starters {
            start_load,
            start_details: starts.details,
            start_work_tree: starts.work_tree,
            start_watch: starts.watch,
            start_peek: starts.peek,
        };
        main.update(cx, |main, cx| {
            attach(main, first_load, starters, window, cx)
        });
        when_opened(window, cx, opened);
        main
    })
}

/// Wires the loader into `main`: a folder the user opens gets its page started (its history
/// loaded into a graph view of its own and shown in the centre slot), and so does the folder given
/// at start, with `first_load`, the load started before the window existed.
fn attach(
    main: &mut MainView,
    first_load: Option<Session>,
    starters: Starters,
    window: &mut Window,
    cx: &mut Context<MainView>,
) {
    main.set_starters(starters);
    cx.subscribe_in(
        &cx.entity(),
        window,
        move |main, _, request: &OpenRequested, window, cx| {
            start_page(main, request.1, None, window, cx)
        },
    )
    .detach();
    if let (Some(session), Some(id)) = (first_load, main.active_page()) {
        start_page(main, id, Some(session), window, cx);
    }
}

/// Starts page `id`: makes its graph view, connects it and the panels to the page, starts the
/// history load (`session` when one was started already, else a new one), and the details worker,
/// the work tree's port and the watcher the window has. Does nothing for a page that was started
/// already or is gone, or in a window without a loader.
pub(crate) fn start_page(
    main: &mut MainView,
    id: PageId,
    session: Option<Session>,
    window: &mut Window,
    cx: &mut Context<MainView>,
) {
    let Some(starters) = main.starters() else {
        return;
    };
    let Some(path) = main
        .page(id)
        .filter(|page| !page.is_started())
        .map(|page| page.path().to_path_buf())
    else {
        return;
    };
    let Some(panels) = main.panels(id) else {
        return;
    };
    let columns = main.columns();
    let graph = cx.new(|cx| GraphView::with_columns(columns, cx));
    let mut subscriptions = Vec::new();
    connect_refresh(id, &panels, &graph, &mut subscriptions, window, cx);
    connect_details(id, &panels, &graph, &mut subscriptions, window, cx);
    connect_panel(id, &panels.left, &graph, &mut subscriptions, window, cx);
    // A column width that is final (a drag of an edge ended, a reset) is saved.
    subscriptions.push(cx.subscribe(&graph, |main, _, _: &ColumnsSettled, cx| {
        main.request_save(cx)
    }));
    // The graph's tooltip wants the co-authors of the commit under the pointer.
    subscriptions.push(cx.subscribe(&graph, move |main, _, event: &PeekWanted, _| {
        want_peek(main, id, Asker::Hover, event.0)
    }));
    subscriptions.push(
        cx.subscribe(&graph, move |main, graph, _: &GraphEvent, cx| {
            sync(main, id, &graph, cx)
        }),
    );
    // Hiding changes the count of commits shown.
    subscriptions.push(
        cx.subscribe(&graph, move |main, graph, _: &VisibilityChanged, cx| {
            sync(main, id, &graph, cx)
        }),
    );
    let mut session = session.unwrap_or_else(|| (starters.start_load)(&path, RunOrigin::User));
    let refresh = watched(
        id,
        &mut session,
        &starters.start_watch,
        &starters.start_load,
        window,
        cx,
    );
    let mut scope = open_scope(
        id,
        &path,
        &graph,
        &starters.start_details,
        &starters.start_work_tree,
        &starters.start_peek,
        &panels,
        cx,
    );
    scope.refresh = refresh;
    if let Some(page) = main.page_mut(id) {
        page.graph = Some(graph.clone());
        page.subscriptions = subscriptions;
        page.scope = Some(scope);
    }
    // A page started in the background holds its refreshes, as one put there does.
    if !main.is_active(id) {
        refreshing::page_shown(main, id, false, cx);
    }
    show_load(main, id, &graph, session, window, cx);
    arm_status_read(id, &graph, cx);
}

/// The automatic refresh of the repository `session` loads, when the window watches: the
/// session starts the watcher when it opens the repository (one started before the window, by
/// the command line, has been asked to already).
fn watched(
    id: PageId,
    session: &mut Session,
    start_watch: &Option<StartWatch>,
    start_load: &StartLoad,
    window: &Window,
    cx: &mut Context<MainView>,
) -> Option<RefreshScope> {
    let start_watch = start_watch.as_ref()?;
    let handoff = match session.take_watch() {
        Some(handoff) => handoff,
        None => {
            session.watch_with(start_watch.clone());
            session.take_watch()?
        }
    };
    let facts = WindowFacts {
        visible: window.is_visible(),
        active: window.is_window_active(),
    };
    Some(RefreshScope::new(
        id,
        handoff,
        start_load.clone(),
        facts,
        cx,
    ))
}

/// Feeds the refresh of page `id`: the graph's loads and refreshes, the status reads, and the
/// window's visibility and activation. What it listens to goes into `subscriptions`.
fn connect_refresh(
    id: PageId,
    panels: &PagePanels,
    graph: &Entity<GraphView>,
    subscriptions: &mut Vec<Subscription>,
    window: &mut Window,
    cx: &mut Context<MainView>,
) {
    subscriptions.push(cx.subscribe(graph, move |main, graph, _: &GraphEvent, cx| {
        refreshing::graph_changed(main, id, &graph, cx)
    }));
    subscriptions.push(
        cx.subscribe(graph, move |main, _, event: &RefreshEvent, cx| {
            refreshing::graph_refreshed(main, id, event, cx)
        }),
    );
    let uncommitted = &panels.uncommitted;
    subscriptions.push(
        cx.subscribe(uncommitted, move |main, _, applied: &StatusApplied, cx| {
            refreshing::status_read(main, id, Ok(applied.changed), cx)
        }),
    );
    subscriptions.push(
        cx.subscribe(uncommitted, move |main, _, failed: &StatusFailed, cx| {
            refreshing::status_read(main, id, Err(&failed.0), cx)
        }),
    );
    subscriptions.push(
        cx.observe_window_activation(window, move |main, window, cx| {
            refreshing::window_changed(main, id, window, cx)
        }),
    );
    subscriptions.push(
        cx.observe_window_visibility(window, move |main, _, window, cx| {
            refreshing::window_changed(main, id, window, cx)
        }),
    );
}

/// The owner of the repository of page `id` at `path`, whose loader runs in `graph`, with a
/// details worker made by `start_details` whose replies go to the page's details panel.
#[allow(clippy::too_many_arguments)]
fn open_scope(
    id: PageId,
    path: &Path,
    graph: &Entity<GraphView>,
    start_details: &Option<StartWorker>,
    start_work_tree: &Option<StartWorkTree>,
    start_peek: &Option<StartPeek>,
    panels: &PagePanels,
    cx: &mut Context<MainView>,
) -> RepositoryScope {
    let work_tree = start_work_tree.as_ref().map(|start| {
        let port = start(path);
        panels
            .uncommitted
            .update(cx, |panel, cx| panel.set_port(Some(port.clone()), cx));
        panels
            .stash
            .update(cx, |panel, cx| panel.set_port(Some(port.clone()), cx));
        WorkTreeScope {
            port,
            file: None,
            started: false,
        }
    });
    let details = start_details.as_ref().map(|start_details| {
        let panel = panels.details.clone();
        let (replies, mut inbox) = futures::channel::mpsc::unbounded();
        let (file_replies, mut file_inbox) = futures::channel::mpsc::unbounded();
        let worker = start_details(path, replies, file_replies);
        let weak = panel.downgrade();
        let task = cx.spawn(async move |_, cx| {
            while let Some(event) = inbox.next().await {
                if weak.update(cx, |panel, cx| panel.apply(event, cx)).is_err() {
                    break;
                }
            }
        });
        let file_task = cx.spawn(async move |main, cx| {
            while let Some(event) = file_inbox.next().await {
                if main
                    .update(cx, |main, cx| {
                        file_diff::apply_file_event(main, id, event, cx)
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        DetailsScope {
            worker,
            panel,
            _replies: task,
            file: None,
            _file_replies: file_task,
        }
    });
    let peeks = start_peek.as_ref().map(|start_peek| {
        let (replies, mut inbox) = futures::channel::mpsc::unbounded();
        let port = start_peek(PeekStart {
            folder: path.to_path_buf(),
            work_tree: work_tree.as_ref().map(|work_tree| work_tree.port.clone()),
            replies,
        });
        let task = cx.spawn(async move |main, cx| {
            while let Some(event) = inbox.next().await {
                if main
                    .update(cx, |main, cx| peek_answered(main, id, event, cx))
                    .is_err()
                {
                    break;
                }
            }
        });
        PeekScope {
            peeks: Peeks::new(port),
            _replies: task,
        }
    });
    RepositoryScope {
        path: path.to_path_buf(),
        graph: graph.clone(),
        details,
        work_tree,
        refresh: None,
        peeks,
    }
}

/// What `who` wants of the co-author reader of page `id` changed: the commit whose co-authors
/// it wants, or none.
fn want_peek(main: &mut MainView, id: PageId, who: Asker, commit: Option<ObjectId>) {
    if let Some(peeks) = main.scope_mut(id).and_then(|scope| scope.peeks.as_mut()) {
        peeks.peeks.want(who, commit);
    }
}

/// The co-author reader answered for page `id`: the answer goes to the graph's tooltip and the
/// details panel, whichever of them still wants it.
fn peek_answered(main: &mut MainView, id: PageId, event: PeekEvent, cx: &mut Context<MainView>) {
    let routed = match main.scope_mut(id).and_then(|scope| scope.peeks.as_mut()) {
        Some(peeks) => peeks.peeks.on_event(event),
        None => return,
    };
    let (Some(graph), Some(panels)) = (
        main.page(id).and_then(|page| page.graph.clone()),
        main.panels(id),
    ) else {
        return;
    };
    for (who, commit, answer) in routed {
        match who {
            Asker::Hover => {
                graph.update(cx, |graph, cx| graph.apply_co_authors(commit, answer, cx))
            }
            Asker::Panel => panels
                .details
                .update(cx, |panel, cx| panel.set_co_authors(commit, answer, cx)),
        }
    }
}

/// Reads the uncommitted state once the first rows are on screen: it never delays them. Armed
/// for each repository that is opened; the scope remembers that the read was started, so a hook
/// left over from a repository that was replaced before its rows came starts nothing twice.
fn arm_status_read(id: PageId, graph: &Entity<GraphView>, cx: &mut Context<MainView>) {
    let main = cx.weak_entity();
    graph.update(cx, |graph, cx| {
        graph.on_first_rows_presented(cx, move |app| {
            main.update(app, |main, cx| start_status_read(main, id, cx))
                .ok();
        })
    });
}

/// Starts the first read of the uncommitted state of page `id`, once for its scope.
fn start_status_read(main: &mut MainView, id: PageId, cx: &mut Context<MainView>) {
    let Some(work_tree) = main.scope_mut(id).and_then(|scope| scope.work_tree_mut()) else {
        return;
    };
    if std::mem::replace(&mut work_tree.started, true) {
        return;
    }
    if let Some(panels) = main.panels(id) {
        panels.uncommitted.update(cx, |panel, cx| panel.refresh(cx));
    }
}

/// Shows the comparison of several selected commits in page `id`'s details panel: one request
/// to the worker from the oldest end to the newest. The same ends with another count change only
/// the header; an open diff follows to the new file list as it does for another commit.
fn show_comparison(
    main: &mut MainView,
    id: PageId,
    graph: &Entity<GraphView>,
    comparison: Comparison,
    window: &mut Window,
    cx: &mut Context<MainView>,
) {
    let ends = graph.update(cx, |graph, _| {
        Some((
            graph.commit_summary(comparison.oldest)?,
            graph.commit_summary(comparison.newest)?,
        ))
    });
    let Some(details) = main.scope(id).and_then(|scope| scope.details.as_ref()) else {
        return;
    };
    let Some((oldest, newest)) = ends else {
        details.worker.supersede();
        details.panel.update(cx, |panel, cx| panel.clear(cx));
        main.clear_page_diff(id, window, cx);
        return;
    };
    let shown_ends = details.panel.read(cx).shown().and_then(|shown| {
        let compared = shown.comparison.as_ref()?;
        Some((compared.oldest.id, shown.summary.id))
    });
    if shown_ends == Some((oldest.id, newest.id)) {
        let panel = details.panel.clone();
        panel.update(cx, |panel, cx| {
            panel.set_comparison_count(comparison.count, cx)
        });
        return;
    }
    if !file_diff::follow(main, id, cx) {
        main.clear_page_diff(id, window, cx);
    }
    let Some(details) = main.scope(id).and_then(|scope| scope.details.as_ref()) else {
        return;
    };
    let generation = details.worker.request_compare(CompareRequest {
        oldest: oldest.id,
        newest: newest.id,
    });
    details.panel.update(cx, |panel, cx| {
        panel.show_comparison(newest, oldest, comparison.count, generation, unix_now(), cx)
    });
    file_diff::park(main, id, generation);
}

/// Gives `panel` the branches and tags that point at the commit `graph` has selected, with
/// whether each is hidden; none when no commit is selected, nor for several (a comparison shows
/// no chips).
fn feed_labels(
    graph: &Entity<GraphView>,
    panel: &Entity<crate::shell::commit_details::CommitDetailsPanel>,
    cx: &mut gpui::App,
) {
    let labels: Vec<(gitmedussa_core::GitRef, bool)> = {
        let graph = graph.read(cx);
        match graph.selected_commit_id() {
            Some(id) => graph
                .refs()
                .iter()
                .filter(|r| {
                    r.target == id
                        && matches!(
                            r.kind,
                            RefKind::LocalBranch | RefKind::RemoteBranch | RefKind::Tag
                        )
                })
                .map(|r| (r.clone(), graph.is_hidden(r)))
                .collect(),
            None => Vec::new(),
        }
    };
    panel.update(cx, |panel, cx| panel.set_labels(labels, cx));
}

/// Connects page `id`'s graph selection to the details panel, and what the user does in the panel
/// back to the graph. What it listens to goes into `subscriptions`.
fn connect_details(
    id: PageId,
    panels: &PagePanels,
    graph: &Entity<GraphView>,
    subscriptions: &mut Vec<Subscription>,
    window: &mut Window,
    cx: &mut Context<MainView>,
) {
    crate::main_window::connect_file_menus(id, panels, subscriptions, window, cx);
    let panel = panels.details.clone();
    let noted = panels.details.clone();
    let stash_panel = panels.stash.clone();
    subscriptions.push(cx.subscribe_in(
        graph,
        window,
        move |main, graph, event: &SelectionChanged, window, cx| {
            // A selection opens the right panel and none collapses it; a choice made by hand
            // ends here. First, before the branches below that return early. The right panel is
            // the window's: only the page shown moves it.
            if main.is_active(id) {
                main.selection_changed(event.0.is_some(), cx);
            }
            // A note of the commit shown before goes with it.
            noted.update(cx, |panel, cx| panel.set_note(None, cx));
            feed_labels(graph, &noted, cx);
            if let Some(page) = main.page_mut(id) {
                page.set_uncommitted_shown(matches!(event.0, Some(Selection::Wip)), cx);
            }
            if let Some(Selection::Several(comparison)) = event.0 {
                if let Some(page) = main.page_mut(id) {
                    page.set_stash_shown(false, cx);
                }
                stash_panel.update(cx, |panel, cx| panel.clear(cx));
                want_peek(main, id, Asker::Panel, None);
                show_comparison(main, id, graph, comparison, window, cx);
                return;
            }
            let summary = match event.0 {
                Some(Selection::Commit(row)) => {
                    graph.update(cx, |graph, _| graph.commit_summary(row))
                }
                _ => None,
            };
            // A stash row shows the stash panel, never the commit details.
            let stash = summary.as_ref().and_then(|summary| {
                let graph = graph.read(cx);
                graph.stashes().iter().find(|s| s.id == summary.id).cloned()
            });
            if let Some(page) = main.page_mut(id) {
                page.set_stash_shown(stash.is_some(), cx);
            }
            // The co-authors of the commit shown: none for a stash, none for no selection.
            want_peek(
                main,
                id,
                Asker::Panel,
                summary.as_ref().filter(|_| stash.is_none()).map(|s| s.id),
            );
            if let Some(stash) = stash {
                main.clear_page_diff(id, window, cx);
                if let Some(details) = main.scope(id).and_then(|scope| scope.details.as_ref()) {
                    details.worker.supersede();
                    details.panel.update(cx, |panel, cx| panel.clear(cx));
                }
                let offset = summary.map_or(0, |s| s.author_utc_offset_minutes);
                stash_panel.update(cx, |panel, cx| panel.show(stash, offset, cx));
                return;
            }
            stash_panel.update(cx, |panel, cx| panel.clear(cx));
            // The file shown belongs to the commit that was selected. Another commit keeps the
            // diff open, waiting for that commit's list to open the same path in it; the
            // work-tree row, a stash and no selection close it.
            let following =
                matches!(event.0, Some(Selection::Commit(_))) && file_diff::follow(main, id, cx);
            if !following {
                main.clear_page_diff(id, window, cx);
            }
            let Some(details) = main.scope(id).and_then(|scope| scope.details.as_ref()) else {
                return;
            };
            match summary {
                Some(summary) => {
                    let generation = details.worker.request(DetailsRequest {
                        commit: summary.id,
                        first_parent: summary.parents.first().map(|parent| parent.id),
                    });
                    details.panel.update(cx, |panel, cx| {
                        panel.show(summary, generation, unix_now(), cx)
                    });
                    file_diff::park(main, id, generation);
                }
                None => {
                    details.worker.supersede();
                    details.panel.update(cx, |panel, cx| panel.clear(cx));
                    if following {
                        main.clear_page_diff(id, window, cx);
                    }
                }
            }
        },
    ));
    // The labels of the commit shown follow what the graph hides, and the chips' icons act on it.
    let label_panel = panels.details.clone();
    subscriptions.push(
        cx.subscribe(graph, move |_, graph, _: &VisibilityChanged, cx| {
            feed_labels(&graph, &label_panel, cx)
        }),
    );
    let acted = graph.clone();
    subscriptions.push(
        cx.subscribe(&panels.details, move |_, _, command: &BranchCommand, cx| {
            crate::shell::branch_visibility::apply(&acted, command, cx)
        }),
    );
    // New refs (a refresh, a load that ends) change which branches and tags point at the commit
    // shown: the chips are made again when the refs' version moved, not on every batch.
    let refs_fed = Rc::new(std::cell::Cell::new(graph.read(cx).refs_version()));
    let refs_graph = graph.clone();
    let refs_panel = panels.details.clone();
    subscriptions.push(cx.subscribe(graph, move |_, _, _: &GraphEvent, cx| {
        let version = refs_graph.read(cx).refs_version();
        if version != refs_fed.get() {
            refs_fed.set(version);
            feed_labels(&refs_graph, &refs_panel, cx);
        }
    }));
    // After a rebuild that kept the selected commit, the rows the panel holds are taken again
    // from the new graph; the commit is not asked for again.
    let moved = graph.clone();
    let moved_panel = panels.details.clone();
    subscriptions.push(cx.subscribe(graph, move |_, _, event: &RefreshEvent, cx| {
        if *event != RefreshEvent::RowsMoved {
            return;
        }
        let Some(Selection::Commit(row)) = moved.read(cx).selection() else {
            return;
        };
        let Some(summary) = moved.update(cx, |graph, _| graph.commit_summary(row)) else {
            return;
        };
        moved_panel.update(cx, |panel, cx| {
            panel.update_parents(
                |shown| {
                    let same = shown.id == summary.id;
                    if same {
                        *shown = summary;
                    }
                    same
                },
                cx,
            )
        });
    }));
    // A parent that was not loaded when the commit was selected may be by now.
    let watched = graph.clone();
    let watched_panel = panels.details.clone();
    subscriptions.push(cx.subscribe(graph, move |_, _, _: &GraphEvent, cx| {
        let panel = &watched_panel;
        let Some(mut summary) = panel
            .read(cx)
            .shown()
            .map(|shown| shown.summary.clone())
            .filter(CommitSummary::has_unresolved_parent)
        else {
            return;
        };
        if watched.read(cx).resolve_parents(&mut summary) {
            panel.update(cx, |panel, cx| {
                panel.update_parents(|shown| (*shown = summary, true).1, cx)
            });
        }
    }));
    subscriptions.push(cx.subscribe_in(
        &panel,
        window,
        move |main, _, event: &FileSelected, window, cx| {
            file_diff::open_file(main, id, event, window, cx)
        },
    ));
    subscriptions.push(
        cx.subscribe(&panel, move |main, panel, event: &FileListUsed, cx| {
            file_list_keys::used(main, id, &panel, event, cx)
        }),
    );
    let (stash_list, work_list) = (panels.stash.clone(), panels.uncommitted.clone());
    subscriptions.push(
        cx.subscribe(&stash_list, move |main, panel, event: &FileListUsed, cx| {
            file_list_keys::used(main, id, &panel, event, cx)
        }),
    );
    subscriptions.push(
        cx.subscribe(&work_list, move |main, panel, event: &FileListUsed, cx| {
            file_list_keys::used(main, id, &panel, event, cx)
        }),
    );
    subscriptions.push(cx.subscribe_in(
        &panel,
        window,
        move |main, _, event: &FileHistoryRequested, window, cx| {
            main.open_file_history(&event.path, event.commit, ViewKind::Diff, window, cx);
        },
    ));
    subscriptions.push(cx.subscribe_in(
        &panel,
        window,
        move |main, _, _: &FilesArrived, window, cx| file_diff::files_arrived(main, id, window, cx),
    ));
    // The uncommitted state: the graph's row follows the panel's lists, a file of a list opens its
    // diff, and a press in the panel gives the keys back.
    let uncommitted = panels.uncommitted.clone();
    let row_graph = graph.clone();
    subscriptions.push(cx.subscribe_in(
        &uncommitted,
        window,
        move |main, panel, applied: &StatusApplied, window, cx| {
            let summary = panel.read(cx).summary();
            row_graph.update(cx, |graph, cx| graph.set_uncommitted(summary, cx));
            wip_diff::status_changed(main, id, applied.origin, window, cx);
        },
    ));
    subscriptions.push(cx.subscribe_in(
        &uncommitted,
        window,
        move |main, _, chosen: &FileChosen, window, cx| {
            wip_diff::open(main, id, chosen, window, cx)
        },
    ));
    subscriptions.push(cx.subscribe_in(
        &uncommitted,
        window,
        move |main, _, event: &WorkFileHistoryRequested, window, cx| {
            main.open_history_at_head(id, &event.path, window, cx)
        },
    ));
    // The history of a working file starts at HEAD: its icon and button show once HEAD is known.
    subscriptions.push(cx.subscribe(graph, move |main, _, _: &GraphEvent, cx| {
        sync_working_history(main, id, cx)
    }));
    let stashes = panels.stash.clone();
    subscriptions.push(cx.subscribe_in(
        &stashes,
        window,
        move |main, _, chosen: &StashFileChosen, window, cx| {
            stash_diff::open(main, id, chosen, window, cx)
        },
    ));
    let stash_graph = graph.clone();
    subscriptions.push(cx.subscribe_in(
        &stashes,
        window,
        move |main, _, _: &StashPressed, window, cx| {
            let focus = match main.page(id).and_then(|page| page.diff_view()) {
                Some(diff) => diff.focus_handle(cx),
                None => stash_graph.read(cx).focus_handle(cx),
            };
            window.focus(&focus, cx);
        },
    ));
    let press_graph = graph.clone();
    subscriptions.push(cx.subscribe_in(
        &uncommitted,
        window,
        move |main, _, _: &UncommittedPressed, window, cx| {
            let focus = match main.page(id).and_then(|page| page.diff_view()) {
                Some(diff) => diff.focus_handle(cx),
                None => press_graph.read(cx).focus_handle(cx),
            };
            window.focus(&focus, cx);
        },
    ));
    // Escape in the one-column graph closes the diff beside it.
    subscriptions.push(cx.subscribe_in(
        graph,
        window,
        move |main, _, _: &DiffCloseRequested, window, cx| main.clear_page_diff(id, window, cx),
    ));
    let jump_graph = graph.clone();
    subscriptions.push(cx.subscribe_in(
        &panel,
        window,
        move |_, _, event: &ParentSelected, window, cx| {
            // By id: the row the panel holds may belong to the graph before a rebuild.
            jump_graph.update(cx, |graph, cx| {
                graph.select_commit_id(&event.id, window, cx);
            });
        },
    ));
    // A click anywhere in the panel takes the keys from the graph; the arrow keys must go on from
    // the selected commit, so the graph gets them back.
    let focus_graph = graph.clone();
    // While a diff is shown, the keys belong to it (Escape closes it).
    subscriptions.push(cx.subscribe_in(
        &panel,
        window,
        move |main, _, _: &PanelPressed, window, cx| {
            let focus = match main.page(id).and_then(|page| page.diff_view()) {
                Some(diff) => diff.focus_handle(cx),
                None => focus_graph.read(cx).focus_handle(cx),
            };
            window.focus(&focus, cx);
        },
    ));
}

/// Starts showing `session` in `graph`, puts the graph in the centre slot and brings the status
/// bar up to date.
fn show_load(
    main: &mut MainView,
    id: PageId,
    graph: &Entity<GraphView>,
    session: Session,
    window: &mut Window,
    cx: &mut Context<MainView>,
) {
    graph.update(cx, |graph, cx| graph.start(session, cx));
    if let Some(page) = main.page_mut(id) {
        page.centre = Some(graph.clone().into());
        main.notify_page(id, cx);
    }
    if main.is_active(id) {
        let focus = graph.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
    }
    sync(main, id, graph, cx);
}

/// Copies what the load reports to page `id`. Idempotent: it may run after every drain.
fn sync(main: &mut MainView, id: PageId, graph: &Entity<GraphView>, cx: &mut Context<MainView>) {
    let (count, shown, missing, status, head, work_tree) = {
        let graph = graph.read(cx);
        let (loaded, shown) = graph.commit_counts();
        (
            loaded as usize,
            (graph.hidden_count() > 0).then_some(shown as usize),
            graph.commit_graph_missing(),
            graph.load_status().clone(),
            graph.head_label().map(str::to_string),
            graph.work_tree().map(Path::to_path_buf),
        )
    };
    let Some(page) = main.page_mut(id) else {
        return;
    };
    let named = work_tree
        .as_deref()
        .is_some_and(|top| page.set_work_tree(top, cx));
    page.set_branch(head.as_deref(), cx);
    page.set_commits_loaded(count, cx);
    page.set_commits_shown(shown, cx);
    // The count only grows, so once the threshold is passed the hint stays: no flicker.
    page.set_commit_graph_hint_visible(
        missing && count >= COMMIT_GRAPH_HINT_MIN_COMMITS as usize,
        cx,
    );
    match status {
        LoadStatus::Finished { .. } => {
            // A load that ended whole (a refresh replaced the rows that arrived before a failure)
            // leaves nothing incomplete: the page and the partial graph's note go.
            page.clear_error(cx);
            page.set_load_finished(true, cx);
            // A repository with no commit never has first rows to wait for.
            if count == 0 {
                start_status_read(main, id, cx);
            }
        }
        LoadStatus::Failed(error) if page.error.as_ref() != Some(&error) => {
            main.show_page_error(id, error, cx)
        }
        _ => {}
    }
    // A top just found may be the repository of another tab: one tab for each.
    if named {
        main.work_tree_found(id, cx);
        main.close_duplicate_of(id, cx);
    }
}

/// Tells the uncommitted panel and the open working file's diff whether `HEAD` is known, which
/// decides if their history icon and button are shown.
fn sync_working_history(main: &mut MainView, id: PageId, cx: &mut Context<MainView>) {
    let known = main.head_of_page(id, cx).is_some();
    if let Some(panels) = main.panels(id) {
        panels
            .uncommitted
            .update(cx, |panel, cx| panel.set_history_enabled(known, cx));
    }
    wip_diff::sync_history_button(main, id, cx);
}
