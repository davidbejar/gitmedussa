//! Events from the background loader to the main thread.
//!
//! # Ownership and threads
//!
//! The loader thread only runs `git` and parses its output. It packs commits into owned batches
//! and sends them, as [`LoadEvent::Commits`], over a channel to the main thread. The main thread
//! owns everything that is read when painting: the graph view's model holds the commit store
//! (which implements [`CommitStore`](crate::CommitStore) and [`CommitRows`](crate::CommitRows))
//! and the layout ([`GraphLayout`](crate::GraphLayout)). A foreground task drains the channel:
//! it appends each batch to the store by move (no copy of the commit text) and calls
//! [`GraphLayout::push_commit`](crate::GraphLayout::push_commit) once per row the append returns;
//! it hands `RefsKnown` to the store; then it
//! notifies the view. Painting reads the store and calls
//! [`GraphLayout::fill_window`](crate::GraphLayout::fill_window) on the same thread: no lock and
//! no waiting for the loader. The core reads allocate nothing; the view keeps its own small cache
//! of the strings it shows for the visible rows (GPUI text is a `SharedString`). A loaded
//! commit never changes, so its cached text stays valid; the labels of a row can change when
//! `RefsKnown` is handled, so the view drops cached labels then.
//!
//! # Batches
//!
//! The batch type `B` belongs to the commit loader: an owned, `Send`, compact chunk of the store
//! (fixed-size records, one text buffer, one parent-id array; never a `String` per field). The
//! first batch is small and sent at once (about a screenful) so the first rows can be drawn long
//! before the load ends; later batches are large (thousands of commits) so the main thread's work
//! per batch stays a fraction of a frame. The receiving task handles every event already queued
//! before it notifies, so a slow frame does not let batches pile up into many repaints.

use std::path::PathBuf;

use crate::commit::RowIndex;
use crate::error::Error;
use crate::git::CommitGraph;
use crate::refs::GitRef;
use crate::stash::Stash;

/// Facts about the opened repository that the window wants before the first row: sent once, as
/// [`LoadEvent::Opened`], before any commit batch.
///
/// Produced by the commit loader from [`Repository`](crate::Repository) (so no extra Git run);
/// consumed by the window (the missing-commit-graph hint, the title and the tab).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepositoryInfo {
    /// The top folder of the work tree; `None` for a bare repository or a folder inside `.git`.
    pub work_tree: Option<PathBuf>,
    /// This checkout's git dir.
    pub git_dir: PathBuf,
    /// The common dir: refs, objects and configuration shared by every worktree. The git dir
    /// itself, except in a linked worktree.
    pub common_dir: PathBuf,
    /// True for a bare repository.
    pub is_bare: bool,
    /// Whether the opened folder is inside the work tree (or is it) and the work tree claims
    /// this git dir as its own (see [`Repository::readable_work_tree`](crate::Repository)). False
    /// when there is no work tree, and when `core.worktree` names a folder elsewhere: the work
    /// tree is not where the user opened, so nothing is named, saved or opened by it.
    pub opened_inside_work_tree: bool,
    /// Whether a commit-graph file exists. When it is [`CommitGraph::Missing`] the first rows come
    /// late (over 500 ms at 100,000 commits) and the window shows a hint.
    pub commit_graph: CommitGraph,
}

/// One message from the loading thread to the main thread. Owned data; `Send` when `B` is.
///
/// Produced by the commit loader; consumed by the graph view's model. For one load the events
/// come in order: [`LoadEvent::Opened`] first (unless opening failed), and the last one is either
/// [`LoadEvent::Finished`] or [`LoadEvent::Failed`]; nothing follows it. The one exception is a
/// load that is stopped (the sink returned `false`, or the load handle was cancelled or dropped):
/// it ends without a final event, because nobody is listening any more. If the sender is dropped
/// without one of them (the loader thread ended abnormally), the receiving side must treat the load
/// as failed, not as finished. One load is one sender, one receiver, one store and one layout; a
/// reload starts all four afresh. The channel is created by the owner of the model, which hands the
/// sender to the loader; its type is not fixed here (the briefs of the loader and the view must
/// name it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadEvent<B> {
    /// The repository was opened. Sent once, first: before any batch and before `RefsKnown`.
    Opened(RepositoryInfo),
    /// The next commits in display order, in a batch of the loader's store type. Their rows
    /// follow the rows of the batches sent before.
    Commits(B),
    /// The refs of the repository, all of them. A later `RefsKnown` replaces an earlier one. It
    /// may come before, between or after commit batches; the store resolves labels either way.
    RefsKnown(Vec<GitRef>),
    /// The stashes of the repository that have a row, newest first. Sent only when there is at
    /// least one, after the batch that holds their rows, and again (longer) after a later batch if
    /// more of them proved to be stashes; each replaces the one before. Each stash commit is also
    /// a row of the batches (with the commit it was made on as its only parent); the helper
    /// commits Git makes for a stash are not, unless a ref or a row needs them.
    StashesKnown(Vec<Stash>),
    /// The history is complete. Every batch has been sent before it (refs may have been sent
    /// before or between batches, never after this).
    Finished {
        /// The total number of commits (rows): the sum of the sizes of all batches, which the
        /// store's `row_count()` equals once this event is handled.
        total: RowIndex,
        /// True when this load could not decide which commits are the helpers of a stash, so
        /// it hid none and rewrote no row: it came from a state in which the refs were late
        /// (or are not all commits Git could resolve), or the log had to be run again without
        /// the stashes. The rows are then the plain history, helper commits included, and
        /// they are not what an ordinary load of the same repository gives. Set once, at the
        /// end; false in every ordinary load, a repository without stashes included. While it
        /// is false, the rows are a function of the repository's state alone.
        stashes_unresolved: bool,
    },
    /// Loading stopped. Rows received before stay valid.
    Failed(Error),
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stand-in for the loader's batch type.
    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Batch {
        subjects: String,
        count: u32,
    }

    #[test]
    fn the_opened_event_carries_what_the_window_needs_to_know_early() {
        let info = RepositoryInfo {
            work_tree: Some(std::path::PathBuf::from("/work/repo")),
            git_dir: std::path::PathBuf::from("/work/repo/.git"),
            common_dir: std::path::PathBuf::from("/work/repo/.git"),
            is_bare: false,
            commit_graph: CommitGraph::Missing,
            opened_inside_work_tree: true,
        };
        let event: LoadEvent<Batch> = LoadEvent::Opened(info.clone());
        assert_eq!(event.clone(), LoadEvent::Opened(info));
    }

    #[test]
    fn events_can_be_sent_to_another_thread() {
        fn assert_send<T: Send + 'static>() {}
        assert_send::<LoadEvent<Batch>>();
    }

    #[test]
    fn batches_pass_through_a_channel_by_move() {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            tx.send(LoadEvent::Commits(Batch {
                subjects: "a\nb".into(),
                count: 2,
            }))
            .unwrap();
            tx.send(LoadEvent::Finished {
                total: 2,
                stashes_unresolved: false,
            })
            .unwrap();
        });
        let events: Vec<_> = rx.iter().collect();
        assert_eq!(
            events,
            vec![
                LoadEvent::Commits(Batch {
                    subjects: "a\nb".into(),
                    count: 2
                }),
                LoadEvent::Finished {
                    total: 2,
                    stashes_unresolved: false
                }
            ]
        );
    }
}
