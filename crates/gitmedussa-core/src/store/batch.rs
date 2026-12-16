//! The owned, compact batch the loader thread sends, and the builder that makes it.

use std::collections::HashMap;
use std::mem::size_of;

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

/// One row of a batch with its author as a number: what two loads are compared on.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct RawRow<'a> {
    pub(super) id: ObjectId,
    pub(super) parents: &'a [ObjectId],
    pub(super) author: u32,
    pub(super) time: i64,
    pub(super) utc_offset_minutes: i16,
    pub(super) subject: &'a str,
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
        self.ids.get(i).copied()
    }

    /// The `i`th row as the store keeps it: id, parents, author number, time, offset and subject.
    pub(super) fn raw(&self, i: usize) -> Option<RawRow<'_>> {
        let record = self.rows.get(i)?;
        let next = self.rows.get(i + 1);
        let parents_end = next.map_or(self.parents.len(), |n| n.parent_start as usize);
        let subject_end = next.map_or(self.subjects.len(), |n| n.subject_start as usize);
        Some(RawRow {
            id: *self.ids.get(i)?,
            parents: self
                .parents
                .get(record.parent_start as usize..parents_end)
                .unwrap_or_default(),
            author: record.author,
            time: record.time,
            utc_offset_minutes: record.utc_offset_minutes,
            subject: self
                .subjects
                .get(record.subject_start as usize..subject_end)
                .unwrap_or_default(),
        })
    }

    /// The parents of the `i`th commit, first parent first; empty for a row not in the batch.
    pub(super) fn parents_of(&self, i: usize) -> &[ObjectId] {
        let Some(record) = self.rows.get(i) else {
            return &[];
        };
        let end = self
            .rows
            .get(i + 1)
            .map_or(self.parents.len(), |n| n.parent_start as usize);
        self.parents
            .get(record.parent_start as usize..end)
            .unwrap_or_default()
    }

    /// The subject of the `i`th commit; empty for a row not in the batch.
    pub(super) fn subject(&self, i: usize) -> &str {
        let Some(record) = self.rows.get(i) else {
            return "";
        };
        let end = self
            .rows
            .get(i + 1)
            .map_or(self.subjects.len(), |n| n.subject_start as usize);
        self.subjects
            .get(record.subject_start as usize..end)
            .unwrap_or_default()
    }

    /// The name and the email of the `j`th author new in this batch.
    pub(super) fn new_author(&self, j: usize) -> Option<(&str, &str)> {
        let [name_start, email_start] = *self.author_starts.get(j)?;
        let end = self
            .author_starts
            .get(j + 1)
            .map_or(self.author_text.len(), |next| next[0] as usize);
        Some((
            self.author_text
                .get(name_start as usize..email_start as usize)?,
            self.author_text.get(email_start as usize..end)?,
        ))
    }

    /// The heap bytes the batch holds (allocated, not just used).
    pub fn heap_bytes(&self) -> usize {
        self.ids.capacity() * size_of::<ObjectId>()
            + self.rows.capacity() * size_of::<Row>()
            + self.parents.capacity() * size_of::<ObjectId>()
            + self.subjects.capacity()
            + self.author_text.capacity()
            + self.author_starts.capacity() * size_of::<[u32; 2]>()
    }
}

/// The most distinct authors the loader keeps a lookup table for. Past this, an author seen again
/// is stored again (a hostile repository with a different author on every commit must not make
/// the loader's table as big as the history).
const MAX_INTERNED_AUTHORS: usize = 50_000;

/// The most author text kept for one load, in bytes. Past this, commits get no author.
const MAX_AUTHOR_TEXT: usize = 256 << 20;

/// The author number of a commit whose author could not be stored.
pub(super) const NO_AUTHOR: u32 = u32::MAX;

/// Builds [`CommitBatch`]es from commits, on the loader thread. Interns authors across the
/// batches it makes: one builder serves one load.
#[derive(Debug, Default)]
pub struct CommitBatchBuilder {
    current: CommitBatch,
    /// Distinct authors so far, by name, a NUL, and email (no field can hold a NUL).
    known: HashMap<Box<[u8]>, u32>,
    /// Authors numbered so far, and the byte length of their text.
    authors: u32,
    author_text_len: usize,
    /// The number of authors before the batch being built.
    base: u32,
    key: Vec<u8>,
}

impl CommitBatchBuilder {
    /// An empty builder.
    pub fn new() -> CommitBatchBuilder {
        CommitBatchBuilder::default()
    }

    /// Adds a commit to the batch being built.
    pub fn push(&mut self, commit: CommitView<'_>) {
        self.push_raw(&RawCommit {
            id: commit.id,
            parents: commit.parents,
            time: commit.author_time,
            utc_offset_minutes: commit.author_utc_offset_minutes,
            name: commit.author_name.as_bytes(),
            email: commit.author_email.as_bytes(),
            subject: commit.subject.as_bytes(),
        });
    }

    /// Adds a commit parsed from `git log`: names and subject as raw bytes, converted to text
    /// with invalid UTF-8 replaced.
    pub(crate) fn push_raw(&mut self, commit: &RawCommit<'_>) {
        let author = self.author(commit.name, commit.email);
        let cur = &mut self.current;
        cur.rows.push(Row {
            time: commit.time,
            subject_start: u32::try_from(cur.subjects.len()).unwrap_or(u32::MAX),
            parent_start: u32::try_from(cur.parents.len()).unwrap_or(u32::MAX),
            author,
            utc_offset_minutes: commit.utc_offset_minutes,
        });
        cur.ids.push(commit.id);
        cur.parents.extend_from_slice(commit.parents);
        cur.subjects
            .push_str(&String::from_utf8_lossy(commit.subject));
    }

    /// The number of the author with this name and email, adding it to the batch if new.
    fn author(&mut self, name: &[u8], email: &[u8]) -> u32 {
        self.key.clear();
        self.key.extend_from_slice(name);
        self.key.push(0);
        self.key.extend_from_slice(email);
        if let Some(&n) = self.known.get(self.key.as_slice()) {
            return n;
        }
        let name = String::from_utf8_lossy(name);
        let email = String::from_utf8_lossy(email);
        let added = name.len() + email.len();
        let batch_text = self.current.author_text.len();
        if self.author_text_len + added > MAX_AUTHOR_TEXT
            || self.authors == NO_AUTHOR - 1
            || u32::try_from(batch_text + added).is_err()
        {
            return NO_AUTHOR;
        }
        let name_start = batch_text as u32;
        let email_start = name_start + name.len() as u32;
        self.current.author_text.push_str(&name);
        self.current.author_text.push_str(&email);
        self.current.author_starts.push([name_start, email_start]);
        self.author_text_len += added;
        let number = self.authors;
        self.authors += 1;
        if self.known.len() < MAX_INTERNED_AUTHORS {
            self.known.insert(self.key.as_slice().into(), number);
        }
        number
    }

    /// The number of commits in the batch being built.
    pub fn len(&self) -> usize {
        self.current.ids.len()
    }

    /// True when no commit has been added since the last batch was taken.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Takes the batch built so far and starts the next one. The buffers are trimmed to size.
    pub fn take_batch(&mut self) -> CommitBatch {
        let next = CommitBatch {
            ids: Vec::with_capacity(self.current.ids.len()),
            rows: Vec::with_capacity(self.current.rows.len()),
            parents: Vec::with_capacity(self.current.parents.len()),
            subjects: String::with_capacity(self.current.subjects.len()),
            ..CommitBatch::default()
        };
        let mut batch = std::mem::replace(&mut self.current, next);
        batch.author_base = self.base;
        self.base = self.authors;
        batch.ids.shrink_to_fit();
        batch.rows.shrink_to_fit();
        batch.parents.shrink_to_fit();
        batch.subjects.shrink_to_fit();
        batch.author_text.shrink_to_fit();
        batch.author_starts.shrink_to_fit();
        batch
    }
}
