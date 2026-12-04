//! The owned, compact batch the loader thread sends, and the builder that makes it.

use crate::commit::CommitView;
use crate::load::RawCommit;
use crate::oid::ObjectId;

/// One commit's fixed-size record inside a batch.
#[derive(Clone, Copy, Debug)]
pub(super) struct Row {
    /// Author time, seconds since the epoch.
    pub(super) time: i64,
    /// Start of the subject in the batch's text; it ends where the next row's starts.
    pub(super) subject_start: u32,
    /// Start of the parents in the batch's parent array; they end where the next row's start.
    pub(super) parent_start: u32,
    /// The author's number in the load's author list.
    pub(super) author: u32,
    /// The author's UTC offset in minutes.
    pub(super) utc_offset_minutes: i16,
}

/// A chunk of the history, as the loader builds it and the store keeps it. Owned and `Send`; its
/// parts are shared buffers, never a `String` per commit.
///
/// Made by [`CommitBatchBuilder`], sent in `LoadEvent::Commits`, and handed to
/// [`CommitStore::append`](crate::CommitStore::append) by move. Batches of one load must be
/// appended in the order they were made, to the one store of that load: a batch carries only the
/// authors that are new since the batch before it.
#[derive(Debug, Default)]
pub struct CommitBatch {
    /// How many authors the load had before this batch's own.
    pub(super) author_base: u32,
    /// The text of the authors new in this batch: name then email, one after the other.
    pub(super) author_text: String,
    /// For each new author, where its name and its email start in `author_text`.
    pub(super) author_starts: Vec<[u32; 2]>,
    pub(super) ids: Vec<ObjectId>,
    pub(super) rows: Vec<Row>,
    pub(super) parents: Vec<ObjectId>,
    pub(super) subjects: String,
}

impl CommitBatch {
    /// The number of commits.
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    /// True when the batch holds no commit.
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// The object id of the `i`th commit.
    pub fn id(&self, i: usize) -> Option<ObjectId> {
        let _ = i;
        todo!()
    }

    /// The heap bytes the batch holds (allocated, not just used).
    pub fn heap_bytes(&self) -> usize {
        todo!()
    }
}

/// Builds [`CommitBatch`]es from commits, on the loader thread. Interns authors across the
/// batches it makes.
#[derive(Debug, Default)]
pub struct CommitBatchBuilder {
    _todo: (),
}

impl CommitBatchBuilder {
    /// An empty builder.
    pub fn new() -> CommitBatchBuilder {
        todo!()
    }

    /// Adds a commit to the batch being built.
    pub fn push(&mut self, commit: CommitView<'_>) {
        let _ = commit;
        todo!()
    }

    /// Adds a commit parsed from `git log`: names and subject as raw bytes, converted to text
    /// with invalid UTF-8 replaced.
    pub(crate) fn push_raw(&mut self, commit: &RawCommit<'_>) {
        let _ = commit;
        todo!()
    }

    /// The number of commits in the batch being built.
    pub fn len(&self) -> usize {
        todo!()
    }

    /// True when no commit has been added since the last batch was taken.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Takes the batch built so far and starts the next one. The buffers are trimmed to size.
    pub fn take_batch(&mut self) -> CommitBatch {
        todo!()
    }
}
