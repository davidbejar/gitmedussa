//! Puts the graph view into the main window and connects the commit loader to it.

use super::session::{LoadStatus, Session};
use super::view::{GraphEvent, GraphView};
use crate::main_window::{main_window_options, MainView, OpenRequested, StartState};
use futures::channel::mpsc::UnboundedSender;
use gitmedussa_core::{DetailsEvent, DetailsWorker, Git, LoadOptions};
use gpui::{App, AppContext, Context, Entity, Focusable, Window, WindowHandle, WindowOptions};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// How a load is started for a folder. The application uses [`real_loader`]; tests inject one
/// that returns a session fed by hand.
pub type StartLoad = Rc<dyn Fn(&Path) -> Session>;

/// How the details worker of a folder is made: given the folder and the sender that the worker's
/// replies go to. The application uses [`real_details`]; tests inject one that sends by hand.
pub type StartDetails = Rc<dyn Fn(&Path, UnboundedSender<DetailsEvent>) -> DetailsWorker>;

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
}

impl RepositoryScope {
    /// The repository folder this scope is for.
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// Stops everything of the repository: the commit loader (thread and `git` process) and the
    /// graph view's state. Nothing the old loader still sends is applied afterwards.
    pub(crate) fn close(self, cx: &mut App) {
        self.graph.update(cx, |graph, cx| graph.stop(cx));
    }
}

/// The loader that runs the installed `git`.
pub fn real_loader() -> StartLoad {
    Rc::new(|folder| Session::start(folder, LoadOptions::default()))
}

/// The details worker that reads the repository with the installed `git`.
pub fn real_details() -> StartDetails {
    Rc::new(|folder, replies| {
        let folder = folder.to_path_buf();
        DetailsWorker::new(
            move || Git::start(None)?.open(&folder),
            move |event| replies.unbounded_send(event).is_ok(),
        )
    })
}

/// Opens the main window showing `start`, with the graph view and the loader wired in.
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
    open_main_window_with_options(start, first_load, start_load, |_, _| {}, cx)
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
    open_main_window_with_details(start, first_load, start_load, real_details(), adjust, cx)
}

/// [`open_main_window_with_options`], with the way the commit details are read given too.
pub fn open_main_window_with_details(
    start: StartState,
    first_load: Option<Session>,
    start_load: StartLoad,
    start_details: StartDetails,
    adjust: impl FnOnce(&mut WindowOptions, &App),
    cx: &mut App,
) -> WindowHandle<MainView> {
    let _ = start_details;
    let mut options = main_window_options(cx);
    adjust(&mut options, cx);
    cx.open_window(options, |window, cx| {
        let main = cx.new(|cx| MainView::new(start, cx));
        let graph = cx.new(GraphView::new);
        main.update(cx, |main, cx| {
            attach(main, graph, first_load, start_load, window, cx)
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
    window: &mut Window,
    cx: &mut Context<MainView>,
) {
    main.set_graph(graph.clone());
    let graph_for_scope = graph.clone();
    cx.subscribe(&graph, |main, graph, _: &GraphEvent, cx| {
        sync(main, &graph, cx)
    })
    .detach();
    let graph_for_opens = graph.clone();
    cx.subscribe_in(
        &cx.entity(),
        window,
        move |main, _, request: &OpenRequested, window, cx| {
            let session = start_load(&request.0);
            main.set_scope(open_scope(&request.0, &graph_for_opens));
            show_load(main, &graph_for_opens, session, window, cx);
        },
    )
    .detach();
    if let Some(session) = first_load {
        if let Some(path) = main.repository_path() {
            main.set_scope(open_scope(path, &graph_for_scope));
        }
        show_load(main, &graph, session, window, cx);
    }
}

/// The owner of the repository at `path`, whose loader runs in `graph`.
fn open_scope(path: &Path, graph: &Entity<GraphView>) -> RepositoryScope {
    RepositoryScope {
        path: path.to_path_buf(),
        graph: graph.clone(),
    }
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
