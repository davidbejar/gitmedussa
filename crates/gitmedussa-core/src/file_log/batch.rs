//! The entries of a file's history, in compact batches.
//!
//! A batch keeps all its text in one byte buffer and all its parents in one list; an entry is a
//! fixed-size record that points into them, so a batch is three allocations whatever its size
//! and an entry costs no allocation of its own. Fields are bytes (a name or a path need not be
//! UTF-8).

use crate::oid::ObjectId;

/// What a commit did to the file, against its first parent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileLogStatus {
    /// The file appeared.
    Added,
    /// The contents or the mode changed.
    Modified,
    /// The file is gone (see [`FileLogEntry::path`] for the name it had). In the earlier history
    /// of a followed file, a row of this status that is not the newest is the file moved away on
    /// another branch: Git keeps one name for the whole walk.
    Deleted,
    /// The file moved, with or without edits: the old name is [`FileLogEntry::renamed_from`].
    Renamed,
    /// The file was made as a copy of another that stays: the source is
    /// [`FileLogEntry::copied_from`], and the rows after this one in the earlier history are the
    /// source's, under its name.
    Copied,
    /// The kind of entry changed: a file became a symlink or a submodule, or the other way round.
    TypeChanged,
}

/// One commit of a file's history, borrowed from its [`FileLogBatch`].
#[derive(Clone, Copy, Debug)]
pub struct FileLogEntry<'a> {
    batch: &'a FileLogBatch,
    record: &'a Record,
}

#[derive(Clone, Copy, Debug)]
struct Record {
    id: ObjectId,
    time: i64,
    parents_at: u32,
    text_at: u32,
    path_len: u32,
    old_path_len: u32,
    parent_count: u16,
    utc_offset_minutes: i16,
    name_len: u16,
    email_len: u16,
    subject_len: u16,
    status: FileLogStatus,
}

impl<'a> FileLogEntry<'a> {
    /// The commit.
    pub fn id(&self) -> ObjectId {
        self.record.id
    }

    /// The commit's parents, first parent first.
    pub fn parents(&self) -> &'a [ObjectId] {
        let start = self.record.parents_at as usize;
        self.batch
            .parents
            .get(start..start + usize::from(self.record.parent_count))
            .unwrap_or_default()
    }

    /// The author time, in seconds since the epoch.
    pub fn time(&self) -> i64 {
        self.record.time
    }

    /// The author's offset from UTC in minutes, east positive.
    pub fn utc_offset_minutes(&self) -> i16 {
        self.record.utc_offset_minutes
    }

    fn text(&self, skip: usize, len: usize) -> &'a [u8] {
        let start = self.record.text_at as usize + skip;
        self.batch.text.get(start..start + len).unwrap_or_default()
    }

    /// The author's name (bytes; not necessarily UTF-8).
    pub fn author_name(&self) -> &'a [u8] {
        self.text(0, usize::from(self.record.name_len))
    }

    /// The author's email address.
    pub fn author_email(&self) -> &'a [u8] {
        self.text(
            usize::from(self.record.name_len),
            usize::from(self.record.email_len),
        )
    }

    /// The first line of the message.
    pub fn subject(&self) -> &'a [u8] {
        self.text(
            usize::from(self.record.name_len) + usize::from(self.record.email_len),
            usize::from(self.record.subject_len),
        )
    }

    /// What the commit did to the file, against its first parent.
    pub fn status(&self) -> FileLogStatus {
        self.record.status
    }

    /// The path the file has at this commit (for a deletion, the path it had before). Bytes,
    /// relative to the top of the work tree, `/`-separated; not necessarily UTF-8.
    pub fn path(&self) -> &'a [u8] {
        self.text(self.fixed_len(), self.record.path_len as usize)
    }

    /// When the commit renamed the file, the path it had before.
    pub fn renamed_from(&self) -> Option<&'a [u8]> {
        (self.record.status == FileLogStatus::Renamed).then(|| self.source())
    }

    /// When the commit made the file as a copy of another, the path of that file.
    pub fn copied_from(&self) -> Option<&'a [u8]> {
        (self.record.status == FileLogStatus::Copied).then(|| self.source())
    }

    fn source(&self) -> &'a [u8] {
        self.text(
            self.fixed_len() + self.record.path_len as usize,
            self.record.old_path_len as usize,
        )
    }

    fn fixed_len(&self) -> usize {
        usize::from(self.record.name_len)
            + usize::from(self.record.email_len)
            + usize::from(self.record.subject_len)
    }
}

/// Some entries of a file's history, newest first, in the order Git walked them.
#[derive(Clone, Debug, Default)]
pub struct FileLogBatch {
    records: Vec<Record>,
    parents: Vec<ObjectId>,
    text: Vec<u8>,
}

/// The fields of one entry, as the parser read them.
pub(crate) struct NewEntry<'a> {
    pub(crate) id: ObjectId,
    pub(crate) parents: &'a [ObjectId],
    pub(crate) time: i64,
    pub(crate) utc_offset_minutes: i16,
    pub(crate) name: &'a [u8],
    pub(crate) email: &'a [u8],
    pub(crate) subject: &'a [u8],
    pub(crate) status: FileLogStatus,
    pub(crate) path: &'a [u8],
    pub(crate) old_path: &'a [u8],
}

impl FileLogBatch {
    /// The number of entries.
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// True when there is no entry.
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// The entry at `index`.
    pub fn get(&self, index: usize) -> Option<FileLogEntry<'_>> {
        let record = self.records.get(index)?;
        Some(FileLogEntry {
            batch: self,
            record,
        })
    }

    /// The entries, newest first.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = FileLogEntry<'_>> + '_ {
        self.records.iter().map(move |record| FileLogEntry {
            batch: self,
            record,
        })
    }

    /// The bytes of heap memory this batch holds.
    pub fn retained_bytes(&self) -> usize {
        self.records.capacity() * std::mem::size_of::<Record>()
            + self.parents.capacity() * std::mem::size_of::<ObjectId>()
            + self.text.capacity()
    }

    /// Adds a copy of `entry`.
    pub(crate) fn push_entry(&mut self, entry: FileLogEntry<'_>) {
        let old_path = entry
            .renamed_from()
            .or(entry.copied_from())
            .unwrap_or_default();
        self.push_changed(entry, entry.status(), entry.path(), old_path);
    }

    /// Adds a copy of `entry` with another status and paths.
    pub(crate) fn push_changed(
        &mut self,
        entry: FileLogEntry<'_>,
        status: FileLogStatus,
        path: &[u8],
        old_path: &[u8],
    ) {
        self.push(&NewEntry {
            id: entry.id(),
            parents: entry.parents(),
            time: entry.time(),
            utc_offset_minutes: entry.utc_offset_minutes(),
            name: entry.author_name(),
            email: entry.author_email(),
            subject: entry.subject(),
            status,
            path,
            old_path,
        });
    }

    /// Takes the last entry out again.
    pub(crate) fn pop(&mut self) {
        if let Some(record) = self.records.pop() {
            self.text.truncate(record.text_at as usize);
            self.parents.truncate(record.parents_at as usize);
        }
    }

    /// Adds an entry. The parser keeps every length within the sizes of the record fields.
    pub(crate) fn push(&mut self, e: &NewEntry<'_>) {
        let record = Record {
            id: e.id,
            time: e.time,
            parents_at: self.parents.len() as u32,
            text_at: self.text.len() as u32,
            path_len: e.path.len() as u32,
            old_path_len: e.old_path.len() as u32,
            parent_count: e.parents.len() as u16,
            utc_offset_minutes: e.utc_offset_minutes,
            name_len: e.name.len() as u16,
            email_len: e.email.len() as u16,
            subject_len: e.subject.len() as u16,
            status: e.status,
        };
        self.parents.extend_from_slice(e.parents);
        self.text.extend_from_slice(e.name);
        self.text.extend_from_slice(e.email);
        self.text.extend_from_slice(e.subject);
        self.text.extend_from_slice(e.path);
        self.text.extend_from_slice(e.old_path);
        self.records.push(record);
    }
}
