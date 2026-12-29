//! The rig of the diff wiring tests: the main window with a hand in place of the details worker.
//! The hand records what the window asks (commit requests, file requests, MD5 requests, releases)
//! and hands out generations the way the worker does; the test answers through the two senders.

#![allow(dead_code)]

#[path = "../common/mod.rs"]
mod common;

use common::keep::IntoMut as _;

pub use common::*;
use futures::channel::mpsc::UnboundedSender;
use gitmedussa::{
    open_main_window_with_worker, CommitDetailsPanel, DetailsPort, DiffView, GraphView, MainView,
    Session, StartState, StartWorker,
};
use gitmedussa_core::{
    changed_files_from_output, CommitBatch, CommitBatchBuilder, CommitGraph, CompareRequest,
    DetailsEvent, DetailsReply, DetailsRequest, DiffOptions, DiffOutcome, FileDiff, FileEvent,
    FileListing, FileReply, FileRequest, Generation, LoadEvent, ObjectId,
};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

/// What the window asked of the worker, in order, with the generations handed out.
#[derive(Default)]
pub struct Log {
    counter: Cell<Generation>,
    file_latest: Cell<Generation>,
    /// Commit requests (`None` for a supersede).
    pub commits: RefCell<Vec<(Generation, Option<DetailsRequest>)>>,
    /// Comparison requests.
    pub compares: RefCell<Vec<(Generation, CompareRequest)>>,
    pub files: RefCell<Vec<(Generation, FileRequest)>>,
    pub md5: RefCell<Vec<(Option<Generation>, ObjectId)>>,
    pub releases: Cell<usize>,
    /// While set, `request_md5` takes nothing (as the worker with its queue full).
    pub refuse_md5: Cell<bool>,
}

impl Log {
    fn next(&self) -> Generation {
        self.counter.set(self.counter.get() + 1);
        self.counter.get()
    }

    /// The last file request and its generation.
    pub fn last_file(&self) -> (Generation, FileRequest) {
        self.files.borrow().last().cloned().expect("a file request")
    }

    pub fn file_count(&self) -> usize {
        self.files.borrow().len()
    }
}

struct Hand(Rc<Log>);

impl DetailsPort for Hand {
    fn request(&self, request: DetailsRequest) -> Generation {
        let generation = self.0.next();
        self.0.file_latest.set(generation);
        self.0
            .commits
            .borrow_mut()
            .push((generation, Some(request)));
        generation
    }

    fn request_compare(&self, request: CompareRequest) -> Generation {
        let generation = self.0.next();
        self.0.file_latest.set(generation);
        self.0.compares.borrow_mut().push((generation, request));
        generation
    }

    fn supersede(&self) -> Generation {
        let generation = self.0.next();
        self.0.file_latest.set(generation);
        self.0.commits.borrow_mut().push((generation, None));
        generation
    }

    fn request_file(&self, request: FileRequest) -> Generation {
        let generation = self.0.next();
        self.0.file_latest.set(generation);
        self.0.files.borrow_mut().push((generation, request));
        generation
    }

    fn request_md5(&self, blob: ObjectId) -> Option<Generation> {
        let answer = (!self.0.refuse_md5.get()).then(|| self.0.file_latest.get());
        self.0.md5.borrow_mut().push((answer, blob));
        answer
    }

    fn release_file(&self) -> Generation {
        let generation = self.0.next();
        self.0.file_latest.set(generation);
        self.0.releases.set(self.0.releases.get() + 1);
        generation
    }
}

pub struct Rig {
    pub main: Entity<MainView>,
    pub graph: Entity<GraphView>,
    pub panel: Entity<CommitDetailsPanel>,
    /// The log of the worker of the open repository (a new one per repository).
    pub logs: Rc<RefCell<Vec<Rc<Log>>>>,
    pub details: Rc<RefCell<Vec<UnboundedSender<DetailsEvent>>>>,
    pub files: Rc<RefCell<Vec<UnboundedSender<FileEvent>>>>,
    pub loads: UnboundedSender<LoadEvent<CommitBatch>>,
}

impl Rig {
    pub fn log(&self) -> Rc<Log> {
        self.logs
            .borrow()
            .last()
            .cloned()
            .expect("a worker was made")
    }

    /// Sends a reply of the commit details.
    pub fn details_reply(
        &self,
        cx: &mut VisualTestContext,
        generation: Generation,
        reply: DetailsReply,
    ) {
        let sender = self.details.borrow().last().cloned().expect("a worker");
        sender
            .unbounded_send(DetailsEvent { generation, reply })
            .unwrap();
        cx.run_until_parked();
    }

    /// Sends a file reply.
    pub fn file_reply(&self, cx: &mut VisualTestContext, generation: Generation, reply: FileReply) {
        let sender = self.files.borrow().last().cloned().expect("a worker");
        sender
            .unbounded_send(FileEvent { generation, reply })
            .unwrap();
        cx.run_until_parked();
    }

    /// Answers the last file request with `outcome`.
    pub fn answer(&self, cx: &mut VisualTestContext, outcome: DiffOutcome) {
        let (generation, _) = self.log().last_file();
        self.file_reply(cx, generation, FileReply::Diff(outcome));
    }

    pub fn diff(&self, cx: &mut VisualTestContext) -> Option<Entity<DiffView>> {
        self.main.read_with(cx, |m, _| m.diff_view())
    }

    pub fn has_diff(&self, cx: &mut VisualTestContext) -> bool {
        self.main.read_with(cx, |m, _| m.has_diff())
    }

    pub fn selected_file(&self, cx: &mut VisualTestContext) -> Option<usize> {
        self.panel
            .read_with(cx, |p, _| p.shown().and_then(|s| s.selected_file))
    }
}

pub fn open(cx: &mut TestAppContext) -> (Rig, &mut VisualTestContext) {
    open_with(cx, chain(50, 50))
}

pub fn open_with(
    cx: &mut TestAppContext,
    events: Vec<LoadEvent<CommitBatch>>,
) -> (Rig, &mut VisualTestContext) {
    open_full(cx, events, None)
}

/// [`open_with`], with the uncommitted state read through `start_work_tree` when it is given.
pub fn open_full(
    cx: &mut TestAppContext,
    events: Vec<LoadEvent<CommitBatch>>,
    start_work_tree: Option<gitmedussa::StartWorkTree>,
) -> (Rig, &mut VisualTestContext) {
    open_full_peek(cx, events, start_work_tree, None)
}

/// [`open_full`], with the co-author reader made by `start_peek` when it is given.
pub fn open_full_peek(
    cx: &mut TestAppContext,
    events: Vec<LoadEvent<CommitBatch>>,
    start_work_tree: Option<gitmedussa::StartWorkTree>,
    start_peek: Option<gitmedussa::StartPeek>,
) -> (Rig, &mut VisualTestContext) {
    cx.update(|cx| {
        gitmedussa::bind_graph_keys(cx);
        gitmedussa::bind_diff_keys(cx);
    });
    let (tx, session) = Session::injected();
    let with_port = start_work_tree.is_some();
    let work_tree = has_work_tree(&events);
    for event in events {
        tx.unbounded_send(event).unwrap();
    }
    let logs: Rc<RefCell<Vec<Rc<Log>>>> = Rc::default();
    let details: Rc<RefCell<Vec<UnboundedSender<DetailsEvent>>>> = Rc::default();
    let files: Rc<RefCell<Vec<UnboundedSender<FileEvent>>>> = Rc::default();
    let (made_logs, made_details, made_files) =
        (Rc::clone(&logs), Rc::clone(&details), Rc::clone(&files));
    let start_worker: StartWorker = Rc::new(move |_, details, files| {
        let log = Rc::new(Log::default());
        made_logs.borrow_mut().push(Rc::clone(&log));
        made_details.borrow_mut().push(details);
        made_files.borrow_mut().push(files);
        Box::new(Hand(log))
    });
    let window = common::open_now(cx, |cx| match (start_work_tree, start_peek) {
        (start_work_tree, Some(start_peek)) => gitmedussa::open_main_window_with_peek(
            StartState::Repository(PathBuf::from("projects").join("lumen-notes")),
            Some(session),
            Rc::new(|_, _| Session::injected().1),
            Some(start_worker),
            start_work_tree,
            start_peek,
            cx,
        ),
        (None, None) => open_main_window_with_worker(
            StartState::Repository(PathBuf::from("projects").join("lumen-notes")),
            Some(session),
            Rc::new(|_, _| Session::injected().1),
            start_worker,
            |_, _| {},
            cx,
        ),
        (Some(start_work_tree), None) => gitmedussa::open_main_window_with_work_tree(
            StartState::Repository(PathBuf::from("projects").join("lumen-notes")),
            Some(session),
            Rc::new(|_, _| Session::injected().1),
            Some(start_worker),
            start_work_tree,
            |_, _| {},
            cx,
        ),
    });
    let main: Entity<MainView> = window.root(cx).expect("the window is open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    let (graph, panel) = main.read_with(cx, |m, _| (m.graph().unwrap(), m.details().unwrap()));
    if work_tree && !with_port {
        show_dirty(&graph, cx);
    }
    (
        Rig {
            main,
            graph,
            panel,
            logs,
            details,
            files,
            loads: tx,
        },
        cx,
    )
}

pub fn chain(commits: u32, total: u32) -> Vec<LoadEvent<CommitBatch>> {
    let mut builder = CommitBatchBuilder::new();
    vec![
        LoadEvent::Opened(info(true, CommitGraph::Single)),
        LoadEvent::Commits(chain_batch(&mut builder, 0, commits, total)),
    ]
}

pub fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let at = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is drawn"))
        .center();
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

pub fn drawn(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    cx.debug_bounds(selector).is_some()
}

/// Two files: `src/lib.rs` modified (blobs 1 and 2), `src/new.rs` added (blob 3), and with
/// `counts` the line counts Git gave them.
pub fn files(counts: bool) -> FileListing {
    let raw = format!(
        ":100644 100644 {} {} M\0src/lib.rs\0:000000 100644 {} {} A\0src/new.rs\0",
        "1".repeat(40),
        "2".repeat(40),
        "0".repeat(40),
        "3".repeat(40)
    );
    let numstat: &[u8] = b"3\t1\tsrc/lib.rs\x002\t0\tsrc/new.rs\x00";
    FileListing::new(changed_files_from_output(raw.as_bytes(), counts.then_some(numstat)).unwrap())
}

pub fn blob(digit: char) -> ObjectId {
    ObjectId::from_hex(&digit.to_string().repeat(40)).unwrap()
}

/// Selects commit row 3 and lists its two files (counts still pending).
pub fn select_commit(rig: &Rig, cx: &mut VisualTestContext) -> Generation {
    click(cx, "graph-row-3");
    let generation = rig
        .panel
        .read_with(cx, |p, _| p.shown().map(|s| s.generation))
        .expect("a commit is shown");
    rig.details_reply(cx, generation, DetailsReply::Files(files(false)));
    generation
}

pub fn text(old: &str, new: &str) -> DiffOutcome {
    text_with(old, new, false)
}

pub fn text_with(old: &str, new: &str, ignore_whitespace: bool) -> DiffOutcome {
    let options = DiffOptions {
        ignore_whitespace,
        ..DiffOptions::default()
    };
    DiffOutcome::Text(Box::new(gitmedussa_core::TextDiff {
        diff: FileDiff::compute(Some(old.as_bytes()), Some(new.as_bytes()), options).unwrap(),
        old: old.as_bytes().to_vec(),
        new: new.as_bytes().to_vec(),
    }))
}

pub fn numbered(n: usize) -> String {
    (1..=n).map(|i| format!("line {i}\n")).collect()
}

/// [`open_with`], with the co-author reader made by `start_peek`.
pub fn open_with_peek(
    cx: &mut TestAppContext,
    events: Vec<LoadEvent<CommitBatch>>,
    start_peek: gitmedussa::StartPeek,
) -> (Rig, &mut VisualTestContext) {
    open_full_peek(cx, events, None, Some(start_peek))
}
