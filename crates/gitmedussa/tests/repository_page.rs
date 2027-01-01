//! What the window keeps across the repositories it opens, and the repository page: the unit
//! that holds everything of one open repository (see `crates/README.md`, "Repository pages").
//!
//! The view choices belong to the window, not to a repository: opening another repository keeps
//! them. Folding in the left panel is remembered per repository folder while the program runs.

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use common::*;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{
    FileLayout, MainView, PanelBackend, Session, StartLoad, StartState, TrackingSink,
    open_main_window_with_loader,
};
use gitmedussa_core::panel::{Tracking, TrackingPolicy};
use gitmedussa_core::{
    CommitBatch, CommitBatchBuilder, CommitGraph, GitRef, LoadEvent, RefKind, RepositoryInfo,
};
use gpui::{Entity, Modifiers, TestAppContext};
use std::any::Any;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

type Tx = UnboundedSender<LoadEvent<CommitBatch>>;

/// A loader that makes injected sessions and keeps their senders, with the folder each was for.
#[derive(Clone, Default)]
struct Starts(Rc<RefCell<Vec<(PathBuf, Tx)>>>);

impl Starts {
    fn loader(&self) -> StartLoad {
        let starts = self.0.clone();
        Rc::new(move |folder, _| {
            let (tx, session) = Session::injected();
            starts.borrow_mut().push((folder.to_path_buf(), tx));
            session
        })
    }

    fn count(&self) -> usize {
        self.0.borrow().len()
    }

    /// Sends the whole history of the last load started.
    fn feed_last(&self, events: Vec<LoadEvent<CommitBatch>>) {
        let tx = self
            .0
            .borrow()
            .last()
            .expect("a load was started")
            .1
            .clone();
        for event in events {
            tx.unbounded_send(event).unwrap();
        }
    }
}

/// A panel backend that counts the folders it opens.
#[derive(Default)]
struct Backend {
    opened: Mutex<Vec<PathBuf>>,
}

impl PanelBackend for Backend {
    fn open(&self, folder: &Path) -> Option<Vec<String>> {
        self.opened.lock().unwrap().push(folder.to_path_buf());
        Some(vec!["origin".to_string()])
    }

    fn start_tracking(
        &self,
        _: &Path,
        _: Option<String>,
        _: TrackingPolicy,
        sink: TrackingSink,
    ) -> Option<Box<dyn Any>> {
        sink(Ok(Tracking::empty()));
        Some(Box::new(()))
    }
}

fn repo(name: &str) -> PathBuf {
    PathBuf::from("projects").join(name)
}

fn history() -> Vec<LoadEvent<CommitBatch>> {
    let mut builder = CommitBatchBuilder::new();
    vec![
        LoadEvent::Opened(info(true, CommitGraph::Single)),
        LoadEvent::Commits(chain_batch(&mut builder, 0, 40, 40)),
        LoadEvent::RefsKnown(vec![GitRef {
            kind: RefKind::LocalBranch,
            name: "main".to_string(),
            target: oid(0),
            is_checked_out: true,
        }]),
    ]
}

/// A window at the welcome screen whose loads are `starts`, with `backend` for the left panel.
fn open<'a>(
    cx: &'a mut TestAppContext,
    starts: &Starts,
    backend: Arc<Backend>,
) -> (Entity<MainView>, &'a mut VisualTestContext) {
    let loader = starts.loader();
    let window = open_now(cx, |cx| {
        gitmedussa::bind_graph_keys(cx);
        gitmedussa::bind_filter_keys(cx);
        open_main_window_with_loader(StartState::Welcome, None, loader, cx)
    });
    let main: Entity<MainView> = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    main.update(cx, |main, cx| main.set_panel_backend(backend, cx));
    cx.run_until_parked();
    (main, cx)
}

/// Opens `folder` in the window and loads its history.
fn open_and_load(
    main: &Entity<MainView>,
    starts: &Starts,
    cx: &mut VisualTestContext,
    folder: PathBuf,
) {
    let name = folder.file_name().unwrap().to_string_lossy().into_owned();
    main.update(cx, |m, cx| m.open_repository(folder, cx));
    cx.run_until_parked();
    starts.feed_last(as_repo(history(), &name));
    cx.run_until_parked();
    // The panel reads the refs after a frame has drawn the rows.
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

fn labels(main: &Entity<MainView>, cx: &mut VisualTestContext) -> Vec<String> {
    let panel = main.read_with(cx, |m, _| m.left_panel().unwrap());
    panel.read_with(cx, |p, _| {
        p.rows().iter().map(|r| r.label.clone()).collect()
    })
}

fn click_row(main: &Entity<MainView>, cx: &mut VisualTestContext, label: &str) {
    let panel = main.read_with(cx, |m, _| m.left_panel().unwrap());
    let ix = panel.read_with(cx, |p, _| {
        p.rows()
            .iter()
            .position(|r| r.label == label)
            .unwrap_or_else(|| panic!("no row {label}"))
    });
    let selector: &'static str = Box::leak(format!("lp-row-{ix}").into_boxed_str());
    let at = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("row {label} is not drawn"))
        .center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn the_layouts_of_the_right_panels_outlive_the_repository(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (main, cx) = open(cx, &starts, Arc::default());
    open_and_load(&main, &starts, cx, repo("one"));
    let (uncommitted, stash) = main.read_with(cx, |m, _| {
        (m.uncommitted().unwrap(), m.stash_panel().unwrap())
    });
    uncommitted.update(cx, |p, cx| p.set_layout(FileLayout::Tree, cx));
    stash.update(cx, |p, cx| p.set_layout(FileLayout::Tree, cx));
    open_and_load(&main, &starts, cx, repo("two"));
    let (uncommitted, stash) = main.read_with(cx, |m, _| {
        (m.uncommitted().unwrap(), m.stash_panel().unwrap())
    });
    assert_eq!(
        uncommitted.read_with(cx, |p, _| p.layout()),
        FileLayout::Tree
    );
    assert_eq!(stash.read_with(cx, |p, _| p.layout()), FileLayout::Tree);
}

#[gpui::test]
fn folding_is_remembered_per_repository_folder_across_opens(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (main, cx) = open(cx, &starts, Arc::default());
    open_and_load(&main, &starts, cx, repo("one"));
    assert_eq!(
        labels(&main, cx),
        ["LOCAL", "main", "REMOTE", "STASHES", "TAGS"]
    );
    click_row(&main, cx, "LOCAL");
    assert_eq!(labels(&main, cx), ["LOCAL", "REMOTE", "STASHES", "TAGS"]);
    open_and_load(&main, &starts, cx, repo("two"));
    assert_eq!(
        labels(&main, cx),
        ["LOCAL", "main", "REMOTE", "STASHES", "TAGS"],
        "another repository starts as new"
    );
    open_and_load(&main, &starts, cx, repo("one"));
    assert_eq!(labels(&main, cx), ["LOCAL", "REMOTE", "STASHES", "TAGS"]);
}

#[gpui::test]
fn the_panel_backend_given_to_the_window_serves_the_next_repository(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let backend = Arc::new(Backend::default());
    let (main, cx) = open(cx, &starts, Arc::clone(&backend));
    open_and_load(&main, &starts, cx, repo("one"));
    open_and_load(&main, &starts, cx, repo("two"));
    assert_eq!(starts.count(), 2);
    assert_eq!(*backend.opened.lock().unwrap(), [repo("one"), repo("two")]);
}

/// A page made without a start opens nothing: no load, and the left panel does not open its
/// repository (its Git work is the backend's, which counts every folder it opens).
#[gpui::test]
fn a_page_made_without_a_start_opens_nothing(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let backend = Arc::new(Backend::default());
    let (main, cx) = open(cx, &starts, Arc::clone(&backend));
    main.update(cx, |m, cx| m.add_page(repo("one"), cx));
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert_eq!(starts.count(), 0, "no load");
    assert!(
        backend.opened.lock().unwrap().is_empty(),
        "the panel opens nothing"
    );
    assert!(main.read_with(cx, |m, _| m.graph().is_none()));
}

/// The open request starts the page it made, and no other: a page made after it in the same turn
/// (a restored tab that was never selected) stays unstarted.
#[gpui::test]
fn an_open_request_starts_the_page_it_made_and_no_other(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (main, cx) = open(cx, &starts, Arc::new(Backend::default()));
    main.update(cx, |m, cx| {
        m.open_repository(repo("one"), cx);
        m.add_page(repo("two"), cx);
    });
    cx.run_until_parked();
    assert_eq!(
        starts.count(),
        1,
        "the page of the request starts; the other does not"
    );
    assert_eq!(starts.0.borrow()[0].0, repo("one"));
    assert!(main.read_with(cx, |m, _| m.graph().is_some()));
    main.read_with(cx, |m, _| {
        assert_eq!(m.tabs().len(), 2);
        assert!(!m.tabs()[1].started);
    });
}

/// Two folders opened in the same turn: each open request starts the page it made, not the page
/// shown when the request is handled (the second, for both).
#[gpui::test]
fn two_open_requests_in_one_turn_start_their_own_pages(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (main, cx) = open(cx, &starts, Arc::new(Backend::default()));
    main.update(cx, |m, cx| {
        m.open_repository(repo("one"), cx);
        m.open_repository(repo("two"), cx);
    });
    cx.run_until_parked();
    let folders: Vec<PathBuf> = starts.0.borrow().iter().map(|(f, _)| f.clone()).collect();
    assert_eq!(folders, [repo("one"), repo("two")]);
    main.read_with(cx, |m, _| {
        assert!(m.tabs().iter().all(|tab| tab.started));
        assert_eq!(m.repository_path(), Some(repo("two").as_path()));
    });
}

/// A folder is in the repository of a page when it is the top of the page's work tree or inside
/// it: opening it again switches to that page (iteration 4). Before the loader found the top of the
/// work tree, the folder that was opened stands for the repository.
#[gpui::test]
fn a_folder_inside_an_open_repository_belongs_to_its_page(cx: &mut TestAppContext) {
    let starts = Starts::default();
    let (main, cx) = open(cx, &starts, Arc::new(Backend::default()));
    main.update(cx, |m, cx| m.open_repository(repo("one").join("src"), cx));
    cx.run_until_parked();
    let id = main.read_with(cx, |m, _| m.active_page()).unwrap();
    let found = |cx: &mut VisualTestContext, folder: PathBuf| {
        main.read_with(cx, |m, _| m.page_for_folder(&folder))
    };
    assert_eq!(found(cx, repo("one").join("src")), Some(id));
    assert_eq!(found(cx, repo("one").join("src").join("deep")), Some(id));
    assert_eq!(found(cx, repo("one")), None, "the top is not known yet");
    starts.feed_last(vec![LoadEvent::Opened(RepositoryInfo {
        work_tree: Some(repo("one")),
        git_dir: repo("one").join(".git"),
        common_dir: repo("one").join(".git"),
        is_bare: false,
        commit_graph: CommitGraph::Single,
        opened_inside_work_tree: true,
    })]);
    cx.run_until_parked();
    main.read_with(cx, |m, _| {
        assert_eq!(m.repository_identity(), Some(repo("one").as_path()));
    });
    assert_eq!(found(cx, repo("one")), Some(id));
    assert_eq!(found(cx, repo("one").join("docs")), Some(id));
    assert_eq!(
        found(cx, repo("one-two")),
        None,
        "a name that only starts the same"
    );
    assert_eq!(found(cx, repo("two")), None);
}

/// The top of the work tree Git names may be spelled otherwise than the folder that was opened (a
/// link, such as `/tmp` on macOS): the folder opened, and what is inside it, still belong to the
/// page after the load named the top.
#[gpui::test]
fn the_folder_opened_still_belongs_to_its_page_when_git_names_the_top_otherwise(
    cx: &mut TestAppContext,
) {
    let starts = Starts::default();
    let (main, cx) = open(cx, &starts, Arc::new(Backend::default()));
    let opened = PathBuf::from("links").join("one");
    main.update(cx, |m, cx| m.open_repository(opened.clone(), cx));
    cx.run_until_parked();
    let id = main.read_with(cx, |m, _| m.active_page()).unwrap();
    starts.feed_last(vec![LoadEvent::Opened(RepositoryInfo {
        work_tree: Some(repo("one")),
        git_dir: repo("one").join(".git"),
        common_dir: repo("one").join(".git"),
        is_bare: false,
        commit_graph: CommitGraph::Single,
        opened_inside_work_tree: true,
    })]);
    cx.run_until_parked();
    let found = |cx: &mut VisualTestContext, folder: PathBuf| {
        main.read_with(cx, |m, _| m.page_for_folder(&folder))
    };
    assert_eq!(found(cx, repo("one").join("docs")), Some(id));
    assert_eq!(found(cx, opened.clone()), Some(id));
    assert_eq!(found(cx, opened.join("src")), Some(id));
    assert_eq!(found(cx, PathBuf::from("links")), None);
}
