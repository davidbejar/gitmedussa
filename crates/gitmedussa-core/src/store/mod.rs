//! The commit store: compact batches built on the loader thread and the table that holds them on
//! the main thread.
//!
//! # Layout
//!
//! A [`CommitBatch`] holds the commits of one chunk of the history in flat arrays: the object ids,
//! one 24-byte record per commit (time, offsets, author number), one shared array of parent ids
//! (a commit with one parent costs 20 bytes there), and one text buffer for the subjects. Authors
//! are interned: the loader numbers each distinct name and email pair once and every batch carries
//! only the pairs new since the batch before. Nothing is a `String` or `Vec` per commit.
//!
//! The [`CommitTable`] is the store the graph view owns. Appending a batch moves it in (the
//! vectors are not copied or parsed again; only the few new authors are copied). A row is found by
//! a binary search over the batches, and reading it allocates nothing.
//!
//! # Memory
//!
//! About 100 bytes per commit at 100,000 commits: 20 (id) + 24 (record) + 20 to 24 (parents) +
//! the subject (about 35 on the benchmark data) plus a few kilobytes of authors. See
//! [`CommitTable::heap_bytes`].

mod batch;
mod compare;
mod labels;
pub use labels::IdSet;
mod matchset;
mod needle;
mod search;
mod table;
mod visible;

pub use batch::{CommitBatch, CommitBatchBuilder};
pub use compare::LoadComparison;
pub use search::{Advance, CommitSearch};
pub use table::CommitTable;
pub use visible::{HiddenRefs, ShownRows, VisibleRows};
