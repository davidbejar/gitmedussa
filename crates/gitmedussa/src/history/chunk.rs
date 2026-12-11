//! The rows of the history list, in compact chunks the screen owns.
//!
//! The core hands out [`FileLogBatch`]es, whose entries cannot be made outside the core. The
//! screen converts each batch, on the worker that reads it, into a [`Chunk`]: the same idea (one
//! record per row, all text in one byte buffer, so a chunk is two allocations whatever its size)
//! with only what the screen shows and asks for: the commit, its first parent (the side of the
//! diff), the author time, the author's name, the subject, the status, and the two paths. The
//! chunk is also what a test makes by hand, to give the screen batches of any shape.

use gitmedussa_core::{FileLogBatch, FileLogStatus, ObjectId};

/// One row as stored: fixed size, pointing into the chunk's text.
#[derive(Clone, Copy, Debug)]
struct Record {
    id: ObjectId,
    /// The first parent; meaningful only when `has_parent`.
    parent: ObjectId,
    time: i64,
    text_at: u32,
    /// Where the path is in the text: after the name, the subject and the old path, or where
    /// the row before it keeps the same path.
    path_at: u32,
    path_len: u32,
    old_path_len: u32,
    utc_offset_minutes: i16,
    name_len: u16,
    subject_len: u16,
    status: FileLogStatus,
    has_parent: bool,
}

/// The fields of one row, as the caller has them.
#[derive(Clone, Copy, Debug)]
pub struct NewRow<'a> {
    /// The commit.
    pub id: ObjectId,
    /// Its first parent; `None` for a root commit.
    pub parent: Option<ObjectId>,
    /// The author time, seconds since 1970.
    pub time: i64,
    /// The author's offset from UTC in minutes, east positive.
    pub utc_offset_minutes: i16,
    /// The author's name (bytes, not necessarily UTF-8).
    pub author: &'a [u8],
    /// The first line of the message.
    pub subject: &'a [u8],
    /// What the commit did to the file, against its first parent.
    pub status: FileLogStatus,
    /// The path the file has at the commit.
    pub path: &'a [u8],
    /// For a rename or a copy, the path it came from.
    pub old_path: &'a [u8],
}

/// Some rows of the list, newest first.
#[derive(Clone, Debug, Default)]
pub struct Chunk {
    records: Vec<Record>,
    text: Vec<u8>,
}

/// One row of a [`Chunk`], borrowed from it.
#[derive(Clone, Copy, Debug)]
pub struct Row<'a> {
    chunk: &'a Chunk,
    record: &'a Record,
}

impl Chunk {
    /// The rows of `batch`, copied. Text longer than the fields hold is cut (a name or a subject
    /// is never that long in practice, and the core caps them already).
    pub fn from_batch(batch: &FileLogBatch) -> Chunk {
        Chunk::from_rows(batch.iter().map(|entry| {
            NewRow {
                id: entry.id(),
                parent: entry.parents().first().copied(),
                time: entry.time(),
                utc_offset_minutes: entry.utc_offset_minutes(),
                author: entry.author_name(),
                subject: entry.subject(),
                status: entry.status(),
                path: entry.path(),
                old_path: entry
                    .renamed_from()
                    .or(entry.copied_from())
                    .unwrap_or_default(),
            }
        }))
    }

    /// A chunk of `rows`, holding no more memory than they need.
    pub fn from_rows<'a>(rows: impl ExactSizeIterator<Item = NewRow<'a>>) -> Chunk {
        let mut chunk = Chunk::with_capacity(rows.len());
        for row in rows {
            chunk.push(&row);
        }
        chunk.shrink();
        chunk
    }

    /// An empty chunk with room for `rows` rows.
    pub fn with_capacity(rows: usize) -> Chunk {
        Chunk {
            records: Vec::with_capacity(rows),
            text: Vec::with_capacity(rows * 96),
        }
    }

    /// Adds a row.
    pub fn push(&mut self, row: &NewRow<'_>) {
        let name = &row.author[..row.author.len().min(usize::from(u16::MAX))];
        let subject = &row.subject[..row.subject.len().min(usize::from(u16::MAX))];
        let text_at = self.text.len() as u32;
        self.text.extend_from_slice(name);
        self.text.extend_from_slice(subject);
        self.text.extend_from_slice(row.old_path);
        // Rows of one file mostly share the path: keep it once.
        let path_at = match self.records.last() {
            Some(last)
                if self
                    .text
                    .get(last.path_at as usize..last.path_at as usize + last.path_len as usize)
                    == Some(row.path) =>
            {
                last.path_at
            }
            _ => {
                let at = self.text.len() as u32;
                self.text.extend_from_slice(row.path);
                at
            }
        };
        let record = Record {
            id: row.id,
            parent: row.parent.unwrap_or(row.id),
            time: row.time,
            text_at,
            path_at,
            path_len: row.path.len() as u32,
            old_path_len: row.old_path.len() as u32,
            utc_offset_minutes: row.utc_offset_minutes,
            name_len: name.len() as u16,
            subject_len: subject.len() as u16,
            status: row.status,
            has_parent: row.parent.is_some(),
        };
        self.records.push(record);
    }

    /// The number of rows.
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// True when there is no row.
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// The row at `index`.
    pub fn get(&self, index: usize) -> Option<Row<'_>> {
        let record = self.records.get(index)?;
        Some(Row {
            chunk: self,
            record,
        })
    }

    /// The bytes of text the chunk keeps.
    pub fn text_len(&self) -> usize {
        self.text.len()
    }

    /// The bytes of heap memory the chunk holds.
    pub fn retained_bytes(&self) -> usize {
        self.records.capacity() * std::mem::size_of::<Record>() + self.text.capacity()
    }

    /// Gives back what the chunk holds beyond its rows.
    pub fn shrink(&mut self) {
        self.records.shrink_to_fit();
        self.text.shrink_to_fit();
    }
}

impl<'a> Row<'a> {
    fn text(&self, skip: usize, len: usize) -> &'a [u8] {
        let start = self.record.text_at as usize + skip;
        self.chunk.text.get(start..start + len).unwrap_or_default()
    }

    /// The commit.
    pub fn id(&self) -> ObjectId {
        self.record.id
    }

    /// The first parent; `None` for a root commit.
    pub fn first_parent(&self) -> Option<ObjectId> {
        self.record.has_parent.then_some(self.record.parent)
    }

    /// The author time, seconds since 1970.
    pub fn time(&self) -> i64 {
        self.record.time
    }

    /// The author's offset from UTC in minutes, east positive.
    pub fn utc_offset_minutes(&self) -> i16 {
        self.record.utc_offset_minutes
    }

    /// The author's name.
    pub fn author(&self) -> &'a [u8] {
        self.text(0, usize::from(self.record.name_len))
    }

    /// The first line of the message.
    pub fn subject(&self) -> &'a [u8] {
        self.text(
            usize::from(self.record.name_len),
            usize::from(self.record.subject_len),
        )
    }

    /// What the commit did to the file.
    pub fn status(&self) -> FileLogStatus {
        self.record.status
    }

    /// The path the file has at the commit (for a deletion, the path it removed).
    pub fn path(&self) -> &'a [u8] {
        let start = self.record.path_at as usize;
        self.chunk
            .text
            .get(start..start + self.record.path_len as usize)
            .unwrap_or_default()
    }

    /// For a rename or a copy, the path the file came from; `None` otherwise.
    pub fn old_path(&self) -> Option<&'a [u8]> {
        (self.record.old_path_len > 0).then(|| {
            self.text(
                usize::from(self.record.name_len) + usize::from(self.record.subject_len),
                self.record.old_path_len as usize,
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u8) -> ObjectId {
        ObjectId::from_bytes([n; 20])
    }

    fn row<'a>(n: u8, path: &'a [u8], old: &'a [u8], status: FileLogStatus) -> NewRow<'a> {
        NewRow {
            id: id(n),
            parent: (n > 1).then(|| id(n - 1)),
            time: 1_700_000_000 + i64::from(n),
            utc_offset_minutes: 60,
            author: b"Ada Lovelace",
            subject: b"Fix the thing",
            status,
            path,
            old_path: old,
        }
    }

    #[test]
    fn a_row_gives_back_what_was_pushed() {
        let mut chunk = Chunk::default();
        chunk.push(&row(2, b"src/a.rs", b"", FileLogStatus::Modified));
        chunk.push(&row(1, b"src/b.rs", b"src/a.rs", FileLogStatus::Renamed));
        assert_eq!(chunk.len(), 2);
        let first = chunk.get(0).unwrap();
        assert_eq!(first.id(), id(2));
        assert_eq!(first.first_parent(), Some(id(1)));
        assert_eq!(first.author(), b"Ada Lovelace");
        assert_eq!(first.subject(), b"Fix the thing");
        assert_eq!(first.path(), b"src/a.rs");
        assert_eq!(first.old_path(), None);
        assert_eq!(first.status(), FileLogStatus::Modified);
        assert_eq!(first.time(), 1_700_000_002);
        assert_eq!(first.utc_offset_minutes(), 60);
        let second = chunk.get(1).unwrap();
        assert_eq!(second.first_parent(), None, "a root commit has no parent");
        assert_eq!(second.path(), b"src/b.rs");
        assert_eq!(second.old_path(), Some(&b"src/a.rs"[..]));
        assert!(chunk.get(2).is_none());
    }

    #[test]
    fn a_path_that_is_not_utf8_is_kept_byte_for_byte() {
        let mut chunk = Chunk::default();
        chunk.push(&row(1, b"caf\xe9.txt", b"", FileLogStatus::Added));
        assert_eq!(chunk.get(0).unwrap().path(), b"caf\xe9.txt");
    }

    #[test]
    fn a_row_takes_about_a_hundred_and_fifty_bytes() {
        let mut chunk = Chunk::with_capacity(100);
        for n in 0..100u8 {
            chunk.push(&row(n, b"src/sync/socket.ts", b"", FileLogStatus::Modified));
        }
        chunk.shrink();
        assert!(
            chunk.retained_bytes() / 100 <= 160,
            "{} bytes a row",
            chunk.retained_bytes() / 100
        );
    }

    fn realistic(n: u8) -> NewRow<'static> {
        NewRow {
            id: id(n),
            parent: Some(id(n.wrapping_add(1))),
            time: 1_700_000_000,
            utc_offset_minutes: 0,
            author: b"Ada Lovelace-Byron",
            subject: b"Fix the way the socket is closed when the peer goes away quietly now",
            status: FileLogStatus::Modified,
            path: b"packages/application/src/synchronisation/socket-connection/reader.ts",
            old_path: b"",
        }
    }

    #[test]
    fn a_chunk_of_realistic_rows_holds_little_more_than_its_rows() {
        // A 72 character subject, a 69 character path and a name: a batch of 500 rows and one of
        // 40. (A batch of one row holds all of it, about 226 bytes: nothing is shared.)
        for count in [500usize, 40] {
            let chunk = Chunk::from_rows((0..count).map(|n| realistic(n as u8)));
            let per_row = chunk.retained_bytes() / count;
            assert!(
                per_row <= 180,
                "{per_row} bytes a row in a chunk of {count}"
            );
        }
    }

    #[test]
    fn a_path_that_repeats_is_kept_once_and_both_rows_read_it() {
        let mut chunk = Chunk::default();
        chunk.push(&row(3, b"src/a.rs", b"", FileLogStatus::Modified));
        chunk.push(&row(2, b"src/a.rs", b"", FileLogStatus::Modified));
        chunk.push(&row(1, b"src/b.rs", b"src/a.rs", FileLogStatus::Renamed));
        assert_eq!(chunk.get(0).unwrap().path(), b"src/a.rs");
        assert_eq!(chunk.get(1).unwrap().path(), b"src/a.rs");
        assert_eq!(chunk.get(2).unwrap().path(), b"src/b.rs");
        assert_eq!(chunk.get(2).unwrap().old_path(), Some(&b"src/a.rs"[..]));
        assert_eq!(chunk.get(1).unwrap().subject(), b"Fix the thing");
        assert_eq!(
            chunk.text_len(),
            3 * 25 + 8 + 8 + 8,
            "the repeated path once"
        );
    }
}
