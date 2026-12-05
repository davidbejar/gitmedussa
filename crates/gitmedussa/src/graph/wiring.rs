//! Puts the graph view into the main window and connects the commit loader to it.

use super::file_diff::{self, OpenFile};
use super::session::{LoadStatus, Session};
use super::summary::CommitSummary;
use super::view::{unix_now, GraphEvent, GraphView, Selection, SelectionChanged};
use crate::main_window::{main_window_options, MainView, OpenRequested, StartState};
use crate::shell::commit_details::{
    CommitDetailsPanel, FileSelected, PanelPressed, ParentSelected,
};
use futures::channel::mpsc::UnboundedSender;
use futures::StreamExt;
use gitmedussa_core::{
    DetailsEvent, DetailsRequest, DetailsWorker, FileEvent, FileRequest, Generation, Git,
    LoadOptions, ObjectId,
};
use gpui::{
    App, AppContext, Context, Entity, Focusable, Task, Window, WindowHandle, WindowOptions,
};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// How a load is started for a folder. The application uses [`real_loader`]; tests inject one
/// that returns a session fed by hand.
pub type StartLoad = Rc<dyn Fn(&Path) -> Session>;

/// How the details worker of a folder is made, for the commit details only: given the folder and
/// the sender that the worker's replies go to. Tests of the panel inject one that sends by hand
/// (the application uses [`real_worker`], which serves the diff view's file contents too).
pub type StartDetails = Rc<dyn Fn(&Path, UnboundedSender<DetailsEvent>) -> DetailsWorker>;

/// What the window asks of the details worker of a repository: the commit details and the file
/// contents of the diff view. [`DetailsWorker`] is the one the application uses; tests put a hand
/// in its place to see what was asked and to answer by hand. See [`DetailsWorker`] for what each
/// call means.
pub trait DetailsPort {
    /// [`DetailsWorker::request`].
    fn request(&self, request: DetailsRequest) -> Generation;
    /// [`DetailsWorker::supersede`].
    fn supersede(&self) -> Generation;
    /// [`DetailsWorker::request_file`].
    fn request_file(&self, request: FileRequest) -> Generation;
    /// [`DetailsWorker::request_md5`].
    fn request_md5(&self, blob: ObjectId) -> Option<Generation>;
    /// [`DetailsWorker::release_file`].
    fn release_file(&self) -> Generation;
    /// [`DetailsWorker::file_generation`].
    fn file_generation(&self) -> Generation;
    /// Whether file replies reach the window at all. A worker made from a [`StartDetails`] has no
    /// file sender, so a diff would wait forever: the window opens none.
    fn serves_files(&self) -> bool {
        true
    }
}

impl DetailsPort for DetailsWorker {
    fn request(&self, request: DetailsRequest) -> Generation {
        DetailsWorker::request(self, request)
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

    fn file_generation(&self) -> Generation {
        DetailsWorker::file_generation(self)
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

/// A [`StartWorker`] made from a [`StartDetails`]: commit details only, no diffs.
fn details_only(start: StartDetails) -> StartWorker {
    Rc::new(move |folder, replies, _files| Box::new(DetailsOnly(start(folder, replies))))
}

/// A worker whose file replies go nowhere: it serves the commit details only.
struct DetailsOnly(DetailsWorker);

impl DetailsPort for DetailsOnly {
    fn request(&self, request: DetailsRequest) -> Generation {
        self.0.request(request)
    }

    fn supersede(&self) -> Generation {
        self.0.supersede()
    }

    fn request_file(&self, request: FileRequest) -> Generation {
        self.0.request_file(request)
    }

    fn request_md5(&self, blob: ObjectId) -> Option<Generation> {
        self.0.request_md5(blob)
    }

    fn release_file(&self) -> Generation {
        self.0.release_file()
    }

    fn file_generation(&self) -> Generation {
        self.0.file_generation()
    }

    fn serves_files(&self) -> bool {
        false
    }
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
    graph: Entity<GraphView>,
    /// The commit details worker of the repository and the task that carries its replies to the
    /// window's details panel.
    /// `None` when the window was opened without a details worker (the tests of the graph).
    details: Option<DetailsScope>,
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

    /// The diff in the centre was closed (by the user, another selection, or the window): the
    /// worker lets go of the file (its reads stop and its `git` processes close), and the panel no
    /// longer marks it.
    pub(crate) fn diff_closed(&mut self, cx: &mut App) {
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

    /// The commit details part, when the window has a details worker.
    pub(super) fn details_mut(&mut self) -> Option<&mut DetailsScope> {
        self.details.as_mut()
    }

    /// Stops everything of the repository: the commit loader (thread and `git` process) and the
    /// graph view's state. Nothing the old loader still sends is applied afterwards.
    pub(crate) fn close(self, cx: &mut App) {
        self.graph.update(cx, |graph, cx| graph.stop(cx));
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
    Rc::new(|folder| Session::start(folder, LoadOptions::default()))
}

/// The details worker that reads the repository with the installed `git`, for the commit details
/// only (see [`real_worker`] for the one with the diff view's file contents).
pub fn real_details() -> StartDetails {
    Rc::new(|folder, replies| {
        let folder = folder.to_path_buf();
        DetailsWorker::new(
            move || Git::start(None)?.open(&folder),
            move |event| replies.unbounded_send(event).is_ok(),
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
/// need details use [`open_main_window_with_details`].)
///
/// `first_load` is a load that was started before the window existed (the folder given on the
/// command line): the very first frame already shows what it has produced so far. Later folders
/// (the picker) arrive as [`OpenRequested`] and are started with `start_load`.
pub fn open_main_window_with_loader(
    start: StartState,
    first_load: Option<Session>,
    start_load: StartLoad,
    cx: &mut App,
) -> WindowHandle<MainView> {
    open_window(start, first_load, start_load, None, |_, _| {}, cx)
}

/// [`open_main_window_with_loader`], where `adjust` may change the window options
/// ([`main_window_options`]) before the window is opened. The bench runs use it to pin the window
/// and lift the frame-rate cap of an inactive window; the application passes nothing.
pub fn open_main_window_with_options(
    start: StartState,
    first_load: Option<Session>,
    start_load: StartLoad,
    adjust: impl FnOnce(&mut WindowOptions, &App),
    cx: &mut App,
) -> WindowHandle<MainView> {
    open_window(
        start,
        first_load,
        start_load,
        Some(real_worker()),
        adjust,
        cx,
    )
}

/// [`open_main_window_with_options`], with the way the commit details are read given too. Such a
/// worker has no file sender, so this window opens no diff: a click on a changed file only marks
/// it (see [`DetailsPort::serves_files`]).
pub fn open_main_window_with_details(
    start: StartState,
    first_load: Option<Session>,
    start_load: StartLoad,
    start_details: StartDetails,
    adjust: impl FnOnce(&mut WindowOptions, &App),
    cx: &mut App,
) -> WindowHandle<MainView> {
    open_window(
        start,
        first_load,
        start_load,
        Some(details_only(start_details)),
        adjust,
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
) -> WindowHandle<MainView> {
    open_window(
        start,
        first_load,
        start_load,
        Some(start_worker),
        adjust,
        cx,
    )
}

fn open_window(
    start: StartState,
    first_load: Option<Session>,
    start_load: StartLoad,
    start_details: Option<StartWorker>,
    adjust: impl FnOnce(&mut WindowOptions, &App),
    cx: &mut App,
) -> WindowHandle<MainView> {
    let mut options = main_window_options(cx);
    adjust(&mut options, cx);
    cx.open_window(options, |window, cx| {
        let main = cx.new(|cx| MainView::new(start, cx));
        let graph = cx.new(GraphView::new);
        main.update(cx, |main, cx| {
            attach(
                main,
                graph,
                first_load,
                start_load,
                start_details,
                window,
                cx,
            )
        });
        main
    })
    .expect("the main window can be opened")
}

/// Connects `graph` to `main`: the status bar follows the load, and a folder the user opens is
/// loaded into the graph and shown in the centre slot.
fn attach(
    main: &mut MainView,
    graph: Entity<GraphView>,
    first_load: Option<Session>,
    start_load: StartLoad,
    start_details: Option<StartWorker>,
    window: &mut Window,
    cx: &mut Context<MainView>,
) {
    main.set_graph(graph.clone());
    connect_details(main, &graph, window, cx);
    let graph_for_scope = graph.clone();
    cx.subscribe(&graph, |main, graph, _: &GraphEvent, cx| {
        sync(main, &graph, cx)
    })
    .detach();
    let graph_for_opens = graph.clone();
    let start_details_first = start_details.clone();
    cx.subscribe_in(
        &cx.entity(),
        window,
        move |main, _, request: &OpenRequested, window, cx| {
            let session = start_load(&request.0);
            let scope = open_scope(&request.0, &graph_for_opens, &start_details, main, cx);
            main.set_scope(scope);
            show_load(main, &graph_for_opens, session, window, cx);
        },
    )
    .detach();
    if let Some(session) = first_load {
        if let Some(path) = main.repository_path().map(Path::to_path_buf) {
            let scope = open_scope(&path, &graph_for_scope, &start_details_first, main, cx);
            main.set_scope(scope);
        }
        show_load(main, &graph, session, window, cx);
    }
}

/// The owner of the repository at `path`, whose loader runs in `graph`, with a details worker
/// made by `start_details` whose replies go to the window's details panel.
fn open_scope(
    path: &Path,
    graph: &Entity<GraphView>,
    start_details: &Option<StartWorker>,
    main: &MainView,
    cx: &mut Context<MainView>,
) -> RepositoryScope {
    let details = start_details.as_ref().map(|start_details| {
        let panel = main.details();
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
                    .update(cx, |main, cx| main.take_file_event(event, cx))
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
    RepositoryScope {
        path: path.to_path_buf(),
        graph: graph.clone(),
        details,
    }
}

/// Connects the graph's selection to the details panel, and what the user does in the panel back
/// to the graph.
fn connect_details(
    main: &mut MainView,
    graph: &Entity<GraphView>,
    window: &mut Window,
    cx: &mut Context<MainView>,
) {
    let panel = main.details();
    cx.subscribe_in(
        graph,
        window,
        |main, graph, event: &SelectionChanged, window, cx| {
            // The file shown belongs to the commit that was selected: its diff closes.
            main.clear_diff(window, cx);
            let Some(details) = main.scope().and_then(|scope| scope.details.as_ref()) else {
                return;
            };
            let summary = match event.0 {
                Some(Selection::Commit(row)) => {
                    graph.update(cx, |graph, _| graph.commit_summary(row))
                }
                _ => None,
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
                }
                None => {
                    details.worker.supersede();
                    details.panel.update(cx, |panel, cx| panel.clear(cx));
                }
            }
        },
    )
    .detach();
    // A parent that was not loaded when the commit was selected may be by now.
    let watched = graph.clone();
    cx.subscribe(graph, move |main, _, _: &GraphEvent, cx| {
        let panel = main.details();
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
    })
    .detach();
    cx.subscribe_in(
        &panel,
        window,
        |main, _, event: &FileSelected, window, cx| file_diff::open_file(main, event, window, cx),
    )
    .detach();
    let jump_graph = graph.clone();
    cx.subscribe_in(
        &panel,
        window,
        move |_, _, event: &ParentSelected, window, cx| {
            jump_graph.update(cx, |graph, cx| {
                graph.select_commit_row(event.row, window, cx)
            });
        },
    )
    .detach();
    // A click anywhere in the panel takes the keys from the graph; the arrow keys must go on from
    // the selected commit, so the graph gets them back.
    let focus_graph = graph.clone();
    // While a diff is shown, the keys belong to it (Escape closes it).
    cx.subscribe_in(
        &panel,
        window,
        move |main, _, _: &PanelPressed, window, cx| {
            let focus = match main.diff_view() {
                Some(diff) => diff.focus_handle(cx),
                None => focus_graph.read(cx).focus_handle(cx),
            };
            window.focus(&focus, cx);
        },
    )
    .detach();
}

/// Starts showing `session` in `graph`, puts the graph in the centre slot and brings the status
/// bar up to date.
fn show_load(
    main: &mut MainView,
    graph: &Entity<GraphView>,
    session: Session,
    window: &mut Window,
    cx: &mut Context<MainView>,
) {
    graph.update(cx, |graph, cx| graph.start(session, cx));
    main.set_centre(graph.clone(), cx);
    let focus = graph.read(cx).focus_handle(cx);
    window.focus(&focus, cx);
    sync(main, graph, cx);
}

/// Copies what the load reports to the main view. Idempotent: it may run after every drain.
fn sync(main: &mut MainView, graph: &Entity<GraphView>, cx: &mut Context<MainView>) {
    let (count, missing, status, head) = {
        let graph = graph.read(cx);
        (
            graph.row_count() as usize,
            graph.commit_graph_missing(),
            graph.load_status().clone(),
            graph.head_label().map(str::to_string),
        )
    };
    main.set_branch(head.as_deref(), cx);
    main.set_commits_loaded(count, cx);
    main.set_commit_graph_hint_visible(missing, cx);
    match status {
        LoadStatus::Finished { .. } => main.set_load_finished(true, cx),
        LoadStatus::Failed(error) if main.error() != Some(&error) => main.show_error(error, cx),
        _ => {}
    }
}
