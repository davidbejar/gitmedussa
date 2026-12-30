//! Helpers shared by the integration tests: histories built in memory, as the loader's batches,
//! and the window open.
#![allow(dead_code)]

use gitmedussa_core::CommitGraph;
use gitmedussa_core::{
    CommitBatch, CommitBatchBuilder, CommitView, GitRef, LoadEvent, ObjectId, RefKind,
    RepositoryInfo,
};
use std::path::PathBuf;

/// The object id of commit number `n` of a test history.
pub fn oid(n: u32) -> ObjectId {
    let mut bytes = [0u8; 20];
    bytes[..4].copy_from_slice(&n.to_be_bytes());
    bytes[19] = 1;
    ObjectId::from_bytes(bytes)
}

/// A straight history of `total` commits, newest first: commit `k` has commit `k + 1` as its
/// only parent, and the last one has none. Returns commits `first..first + count` as a batch made
/// by `builder` (one builder serves one load).
pub fn chain_batch(
    builder: &mut CommitBatchBuilder,
    first: u32,
    count: u32,
    total: u32,
) -> CommitBatch {
    let author = ["Ada Lovelace", "Grace Hopper", "Linus Torvalds"];
    for k in first..first + count {
        let parents = if k + 1 < total {
            vec![oid(k + 1)]
        } else {
            vec![]
        };
        let subject = format!("Commit number {k}");
        let name = author[k as usize % author.len()];
        builder.push(CommitView {
            id: oid(k),
            parents: &parents,
            author_name: name,
            author_email: "someone@example.org",
            author_time: 1_700_000_000 - i64::from(k) * 3600,
            author_utc_offset_minutes: 60,
            subject: &subject,
        });
    }
    builder.take_batch()
}

pub fn info(work_tree: bool, commit_graph: CommitGraph) -> RepositoryInfo {
    info_of("repo", work_tree, commit_graph)
}

/// `events` with the repository they open renamed to `/work/<name>` (see [`info_of`]).
pub fn as_repo<B>(mut events: Vec<LoadEvent<B>>, name: &str) -> Vec<LoadEvent<B>> {
    for event in &mut events {
        if let LoadEvent::Opened(info) = event {
            *info = info_of(name, info.work_tree.is_some(), info.commit_graph);
        }
    }
    events
}

/// The facts of the repository `/work/<name>`: two windows' tabs with different names are two
/// repositories (the window keeps one tab for each).
pub fn info_of(name: &str, work_tree: bool, commit_graph: CommitGraph) -> RepositoryInfo {
    RepositoryInfo {
        work_tree: work_tree.then(|| PathBuf::from("/work").join(name)),
        git_dir: PathBuf::from("/work").join(name).join(".git"),
        common_dir: PathBuf::from("/work").join(name).join(".git"),
        is_bare: !work_tree,
        commit_graph,
        opened_inside_work_tree: work_tree,
    }
}

pub fn branch(name: &str, target: u32, checked_out: bool) -> GitRef {
    GitRef {
        kind: RefKind::LocalBranch,
        name: name.to_string(),
        target: oid(target),
        is_checked_out: checked_out,
    }
}

/// All the events of a load of `total` commits in batches of `per_batch`, ending in `Finished`.
pub fn whole_load(total: u32, per_batch: u32, work_tree: bool) -> Vec<LoadEvent<CommitBatch>> {
    let mut builder = CommitBatchBuilder::new();
    let mut events = vec![LoadEvent::Opened(info(work_tree, CommitGraph::Single))];
    let mut first = 0;
    while first < total {
        let count = per_batch.min(total - first);
        events.push(LoadEvent::Commits(chain_batch(
            &mut builder,
            first,
            count,
            total,
        )));
        first += count;
    }
    events.push(LoadEvent::RefsKnown(vec![branch("main", 0, true)]));
    events.push(LoadEvent::Finished {
        total,
        stashes_unresolved: false,
    });
    events
}

/// Leaks a string so that it can be used as a debug selector (`debug_bounds` wants `'static`).
pub fn leak(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

/// A history given as a table: `parents[k]` are the parents (by commit number) of commit `k`;
/// commits are listed newest first and every parent must have a larger number than its child.
/// All commits go in one batch.
pub fn history_from(parents: &[&[u32]], work_tree: bool) -> Vec<LoadEvent<CommitBatch>> {
    let mut builder = CommitBatchBuilder::new();
    for (k, ps) in parents.iter().enumerate() {
        let ids: Vec<ObjectId> = ps.iter().map(|&p| oid(p)).collect();
        let subject = format!("Commit number {k}");
        builder.push(CommitView {
            id: oid(k as u32),
            parents: &ids,
            author_name: "Ada Lovelace",
            author_email: "ada@example.org",
            author_time: 1_700_000_000 - k as i64 * 3600,
            author_utc_offset_minutes: 0,
            subject: &subject,
        });
    }
    vec![
        LoadEvent::Opened(info(work_tree, CommitGraph::Single)),
        LoadEvent::Commits(builder.take_batch()),
    ]
}

/// A dirty uncommitted state: 2 staged, 3 unstaged and 4 untracked files, `HEAD` at commit
/// `head` of a test history.
pub fn dirty(head: Option<u32>) -> gitmedussa::UncommittedSummary {
    gitmedussa::UncommittedSummary {
        counts: gitmedussa_core::StatusCounts {
            staged: 2,
            unstaged: 3,
            untracked: 4,
            conflicted: 0,
        },
        operation: None,
        head: head.map(oid),
    }
}

/// An uncommitted state with nothing in it.
pub fn clean(head: Option<u32>) -> gitmedussa::UncommittedSummary {
    let mut summary = dirty(head);
    summary.counts = Default::default();
    summary
}

/// Whether the load `events` opens a repository that has a work tree.
pub fn has_work_tree(events: &[LoadEvent<CommitBatch>]) -> bool {
    events.iter().any(|event| match event {
        LoadEvent::Opened(info) => info.work_tree.is_some(),
        _ => false,
    })
}

/// Makes the uncommitted row show in `graph`, with `HEAD` at the first commit, as a dirty work
/// tree would.
pub fn show_dirty(
    graph: &gpui::Entity<gitmedussa::GraphView>,
    cx: &mut crate::visual::VisualTestContext,
) {
    graph.update(cx, |g, cx| g.set_uncommitted(Some(dirty(Some(0))), cx));
    cx.run_until_parked();
}

/// A stash made on commit `base` of a test history, as the loader announces it: the stash's own
/// commit is commit number `id`. `index` is Git's `n` of `stash@{n}`.
pub fn stash(id: u32, base: u32, index: usize, message: &str) -> gitmedussa_core::Stash {
    gitmedussa_core::Stash {
        id: oid(id),
        index,
        message: message.as_bytes().into(),
        time: 1_700_000_000 - i64::from(id) * 3600,
        branch: message
            .strip_prefix("WIP on ")
            .or_else(|| message.strip_prefix("On "))
            .and_then(|rest| rest.split(':').next())
            .map(|b| b.as_bytes().into()),
        base: oid(base),
        index_commit: oid(9_000 + id),
        untracked_commit: None,
    }
}

/// Opens a window with `open` (one of the `open_main_window*` calls), runs that open and nothing
/// else, and returns the window.
///
/// GPUI opens a window in a foreground task of its own. This runs exactly that task (one scheduler
/// tick), so the window has been built and drawn once, the open's effects have been flushed, and
/// no other task has run: the moment a synchronous open used to return at. It panics if the open
/// was not the next task to run: a test that still has work queued lets it finish first.
pub fn open_now<V: 'static>(
    cx: &mut gpui::TestAppContext,
    open: impl FnOnce(&mut gpui::App) -> gpui::Task<gpui::Result<gpui::WindowHandle<V>>>,
) -> gpui::WindowHandle<V> {
    use futures::FutureExt as _;
    let task = cx.update(open);
    assert!(cx.tick(), "the open is queued as a task");
    task.now_or_never()
        .expect("the open was the next task to run")
        .expect("the window can be opened")
}
