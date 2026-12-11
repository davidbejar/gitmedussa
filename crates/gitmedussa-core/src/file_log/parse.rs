//! Reads the output of the two file-log runs (`git log -z --name-status`, see the module
//! documentation of `file_log`): per commit the six NUL-terminated fields of the history run,
//! then a line feed and the status records of the commit, each a status field and one path field,
//! or two for a rename or a copy.
//!
//! ```text
//! <id> NUL <parents> NUL <date> NUL <name> NUL <email> NUL <subject> NUL LF R091 NUL <old> NUL <new> NUL
//! ```
//!
//! The reader works one field at a time and never waits for more than the entry in hand needs:
//! an entry is complete as soon as its first status record has been read and nothing more is
//! buffered (Git writes a commit whole, and flushes after each one), or when the next commit's id
//! arrives, or at the end. A status record that comes later for a commit already handed out (a
//! path that was a folder at that commit lists more than one) is skipped, not an error. A status
//! field cannot be taken for the next commit's id: it is a capital letter and up to four digits
//! (`R091`), an id is 40 hex digits.

use std::io::Read;

use crate::error::Error;
use crate::file_log::batch::{FileLogBatch, FileLogStatus, NewEntry};
use crate::load::fields::{Field, FieldReader};
use crate::load::record::{parse_raw_date, EMAIL_CAP, NAME_CAP, PARENTS_CAP, SUBJECT_CAP};
use crate::oid::ObjectId;

/// The longest path accepted, in bytes. A longer one is an error, never a cut path.
pub(crate) const PATH_CAP: usize = 1 << 16;
/// Longest id, date or status accepted.
const SHORT_CAP: usize = 128;

const LABEL: &str = "git log";

/// Why the reading stopped.
#[derive(Debug)]
pub(crate) enum ParseError {
    /// The output ended inside a record. If `git` died, its exit status says why, so the caller
    /// asks `git` first.
    Truncated,
    /// Something to tell the user.
    Fatal(Error),
}

/// What one step of the parser found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Next {
    /// An entry was added to the batch.
    Entry,
    /// The output has ended.
    End,
    /// The header of a commit has been read and nothing more of it is buffered: reading on waits
    /// for `git`, and the commit may turn out to be no entry (a merge with no record about the
    /// file), so a caller with entries to send may send them first. Call `step` again to go on.
    Wait,
}

/// The outcome of reading one commit.
enum Commit {
    Added,
    End,
    /// The commit had no record about the file.
    NoEntry,
    Wait,
}

/// What the diff part of a commit said.
struct Change {
    status: FileLogStatus,
    path: Vec<u8>,
    old_path: Vec<u8>,
}

/// A commit whose header has been read.
struct Header {
    id: ObjectId,
    parents: Vec<ObjectId>,
    time: i64,
    utc_offset_minutes: i16,
    name: Vec<u8>,
    email: Vec<u8>,
    subject: Vec<u8>,
}

pub(crate) struct Parser<R> {
    fields: FieldReader<R>,
    /// A field read ahead: the first field of the next commit.
    held: Option<Vec<u8>>,
    /// The header of a commit whose records have not been read: `step` stopped there to let the
    /// caller send what it has (see [`Next::Wait`]).
    open: Option<Header>,
    /// The last entry was handed out: status records that follow are its own, and are skipped.
    skipping: bool,
    /// The name the file has at the point the walk has reached, going back in time.
    current: Vec<u8>,
}

impl<R: Read> Parser<R> {
    /// A parser for the output of a run of the file `path` (its name at the newest commit).
    pub(crate) fn new(src: R, block: usize, path: &[u8]) -> Parser<R> {
        Parser {
            fields: FieldReader::new(src, block),
            held: None,
            open: None,
            skipping: false,
            current: path.to_vec(),
        }
    }

    /// The source, for a caller that waits on it.
    pub(crate) fn source_mut(&mut self) -> &mut R {
        self.fields.source_mut()
    }

    /// Gives the source back.
    pub(crate) fn into_inner(self) -> R {
        self.fields.into_inner()
    }

    /// True when reading on would have to wait for Git.
    pub(crate) fn is_drained(&self) -> bool {
        self.held.is_none() && self.open.is_none() && self.fields.is_drained()
    }

    /// Reads one field; `None` at a clean end of the output.
    fn field(&mut self, cap: usize) -> Result<Option<(Vec<u8>, bool)>, ParseError> {
        let mut out = Vec::new();
        match self.fields.next_field(&mut out, cap) {
            Ok(Field::Complete { truncated }) => Ok(Some((out, truncated))),
            Ok(Field::End) => Ok(None),
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => Err(ParseError::Truncated),
            Err(e) => Err(ParseError::Fatal(Error::git_io(LABEL, &e))),
        }
    }

    /// A field that must be there: the end of the output before it is a truncated record.
    fn required(&mut self, cap: usize) -> Result<(Vec<u8>, bool), ParseError> {
        self.field(cap)?.ok_or(ParseError::Truncated)
    }

    fn path(&mut self) -> Result<Vec<u8>, ParseError> {
        let (path, truncated) = self.required(PATH_CAP)?;
        if truncated {
            return Err(bad("a path is too long"));
        }
        Ok(path)
    }

    /// Reads the status records' paths for the status field `status` already read.
    fn change(&mut self, status: &[u8]) -> Result<Change, ParseError> {
        let letter = status_letter(status);
        let first = self.path()?;
        Ok(match letter {
            b'R' => {
                let second = self.path()?;
                Change {
                    status: FileLogStatus::Renamed,
                    path: second,
                    old_path: first,
                }
            }
            // `--follow` detects copies too, and goes on with the source's history.
            b'C' => {
                let second = self.path()?;
                Change {
                    status: FileLogStatus::Copied,
                    path: second,
                    old_path: first,
                }
            }
            b'A' => plain(FileLogStatus::Added, first),
            b'D' => plain(FileLogStatus::Deleted, first),
            b'T' => plain(FileLogStatus::TypeChanged, first),
            _ => plain(FileLogStatus::Modified, first),
        })
    }

    /// [`Parser::next_entry`] that stops where it would wait for `git` in the middle of a commit
    /// (see [`Next::Wait`]).
    pub(crate) fn step(&mut self, batch: &mut FileLogBatch) -> Result<Next, ParseError> {
        loop {
            match self.commit(batch, true)? {
                Commit::Added => return Ok(Next::Entry),
                Commit::End => return Ok(Next::End),
                Commit::Wait => return Ok(Next::Wait),
                Commit::NoEntry => {}
            }
        }
    }

    /// Reads the commits of the output into `batch` up to the next entry that is complete, and
    /// returns true when it added one; false at the end of the output.
    pub(crate) fn next_entry(&mut self, batch: &mut FileLogBatch) -> Result<bool, ParseError> {
        loop {
            match self.commit(batch, false)? {
                Commit::Added => return Ok(true),
                Commit::End => return Ok(false),
                Commit::NoEntry | Commit::Wait => {}
            }
        }
    }

    /// Reads one commit. `may_wait`: stop after the header when nothing more is buffered.
    fn commit(&mut self, batch: &mut FileLogBatch, may_wait: bool) -> Result<Commit, ParseError> {
        let header = match self.open.take() {
            Some(header) => header,
            None => {
                let first = loop {
                    let first = match self.held.take() {
                        Some(field) => field,
                        None => match self.field(SHORT_CAP)? {
                            Some((field, false)) => field,
                            Some((_, true)) => return Err(bad("an id is too long")),
                            None => return Ok(Commit::End),
                        },
                    };
                    if self.skipping && is_status(&first) {
                        self.change(&first)?; // another status record of the entry just handed out
                        continue;
                    }
                    break first;
                };
                self.skipping = false;
                let header = self.header(first)?;
                if may_wait && self.fields.is_drained() {
                    self.open = Some(header);
                    return Ok(Commit::Wait);
                }
                header
            }
        };

        let mut change: Option<Change> = None;
        loop {
            if change.is_some() && self.fields.is_drained() {
                self.skipping = true;
                break;
            }
            let Some((field, truncated)) = self.field(SHORT_CAP)? else {
                break;
            };
            if is_status(&field) {
                if truncated {
                    return Err(bad("a status is too long"));
                }
                let found = self.change(&field)?;
                // The record about the file, if the commit listed several.
                let wanted = change
                    .as_ref()
                    .is_none_or(|c| c.path != self.current && found.path == self.current);
                if wanted {
                    change = Some(found);
                }
            } else {
                self.held = Some(field);
                break;
            }
        }
        // A commit with no record about the file is no entry: with `--diff-merges=first-parent` Git
        // also prints a merge that equals its first parent in the file, with no status record.
        let Some(change) = change else {
            return Ok(Commit::NoEntry);
        };
        batch.push(&NewEntry {
            id: header.id,
            parents: &header.parents,
            time: header.time,
            utc_offset_minutes: header.utc_offset_minutes,
            name: &header.name,
            email: &header.email,
            subject: &header.subject,
            status: change.status,
            path: &change.path,
            old_path: &change.old_path,
        });
        self.current = if matches!(
            change.status,
            FileLogStatus::Renamed | FileLogStatus::Copied
        ) {
            change.old_path
        } else {
            change.path
        };
        Ok(Commit::Added)
    }

    /// The six fields of a commit, the first of them already read.
    fn header(&mut self, first: Vec<u8>) -> Result<Header, ParseError> {
        let id = ObjectId::from_hex_bytes(&first)
            .map_err(|e| ParseError::Fatal(Error::object_id(LABEL, e)))?;
        let (parent_list, parents_cut) = self.required(PARENTS_CAP)?;
        let (date, date_cut) = self.required(SHORT_CAP)?;
        if parents_cut || date_cut {
            return Err(bad("a parent list or a date is too long"));
        }
        let (name, _) = self.required(NAME_CAP)?;
        let (email, _) = self.required(EMAIL_CAP)?;
        let (subject, _) = self.required(SUBJECT_CAP)?;
        let mut parents = Vec::new();
        for parent in parent_list.split(|&b| b == b' ').filter(|p| !p.is_empty()) {
            parents.push(
                ObjectId::from_hex_bytes(parent)
                    .map_err(|e| ParseError::Fatal(Error::object_id(LABEL, e)))?,
            );
        }
        if parents.len() > usize::from(u16::MAX) {
            return Err(bad("too many parents"));
        }
        let (time, utc_offset_minutes) = parse_raw_date(&date).ok_or_else(|| bad("a bad date"))?;
        Ok(Header {
            id,
            parents,
            time,
            utc_offset_minutes,
            name,
            email,
            subject,
        })
    }
}

fn plain(status: FileLogStatus, path: Vec<u8>) -> Change {
    Change {
        status,
        path,
        old_path: Vec::new(),
    }
}

fn bad(what: &str) -> ParseError {
    ParseError::Fatal(Error::malformed_output(LABEL, what))
}

/// A status field as `--name-status` prints it, with the line feed that precedes the first one:
/// a capital letter and up to four digits (the score of a rename).
fn is_status(field: &[u8]) -> bool {
    let field = field.strip_prefix(b"\n").unwrap_or(field);
    match field.split_first() {
        Some((letter, digits)) => {
            letter.is_ascii_uppercase()
                && digits.len() <= 4
                && digits.iter().all(u8::is_ascii_digit)
        }
        None => false,
    }
}

fn status_letter(field: &[u8]) -> u8 {
    field
        .strip_prefix(b"\n")
        .unwrap_or(field)
        .first()
        .copied()
        .unwrap_or(b'M')
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{self, Cursor};

    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const C: &str = "cccccccccccccccccccccccccccccccccccccccc";

    type Row = (String, FileLogStatus, Vec<u8>, Vec<u8>);

    /// A reader that returns at most `n` bytes per call, like a slow pipe.
    struct Dribble<R>(R, usize);
    impl<R: Read> Read for Dribble<R> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let n = buf.len().min(self.1);
            self.0.read(&mut buf[..n])
        }
    }

    /// The header of a commit as `git log -z` prints it, ending in the NUL of the format.
    fn head(id: &str, parents: &str, subject: &str) -> Vec<u8> {
        format!("{id}\0{parents}\x001700000000 +0530\0Ann\0ann@example.org\0{subject}\0")
            .into_bytes()
    }

    fn rows(data: &[u8], path: &[u8]) -> Result<Vec<Row>, ParseError> {
        rows_of(Cursor::new(data.to_vec()), path)
    }

    fn rows_of<R: Read>(src: R, path: &[u8]) -> Result<Vec<Row>, ParseError> {
        let mut parser = Parser::new(src, 16, path);
        let mut out = Vec::new();
        loop {
            let mut batch = FileLogBatch::default();
            if !parser.next_entry(&mut batch)? {
                return Ok(out);
            }
            let e = batch.get(0).unwrap();
            out.push((
                e.id().to_hex().as_str().to_string(),
                e.status(),
                e.path().to_vec(),
                e.renamed_from()
                    .or(e.copied_from())
                    .unwrap_or_default()
                    .to_vec(),
            ));
        }
    }

    fn two_commits() -> Vec<u8> {
        let mut d = head(A, B, "edit");
        d.extend_from_slice(b"\nM\0g.txt\0");
        d.extend(head(B, "", "move"));
        d.extend_from_slice(b"\nR091\0f.txt\0g.txt\0");
        d
    }

    #[test]
    fn commits_and_their_status_records_are_read_in_order() {
        let got = rows(&two_commits(), b"g.txt").unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(
            got[0],
            (A.into(), FileLogStatus::Modified, b"g.txt".to_vec(), vec![])
        );
        assert_eq!(
            got[1],
            (
                B.into(),
                FileLogStatus::Renamed,
                b"g.txt".to_vec(),
                b"f.txt".to_vec()
            )
        );
    }

    #[test]
    fn the_size_of_the_reads_does_not_change_the_entries() {
        let want = rows(&two_commits(), b"g.txt").unwrap();
        for n in [1, 2, 3, 7, 40] {
            let src = Dribble(Cursor::new(two_commits()), n);
            assert_eq!(rows_of(src, b"g.txt").unwrap(), want, "reads of {n}");
        }
    }

    #[test]
    fn a_header_has_every_field() {
        let mut parser = Parser::new(Cursor::new(two_commits()), 64, b"g.txt");
        let mut batch = FileLogBatch::default();
        assert!(parser.next_entry(&mut batch).unwrap());
        let e = batch.get(0).unwrap();
        assert_eq!(e.parents(), [ObjectId::from_hex(B).unwrap()]);
        assert_eq!(e.time(), 1_700_000_000);
        assert_eq!(e.utc_offset_minutes(), 330);
        assert_eq!(e.author_name(), b"Ann");
        assert_eq!(e.author_email(), b"ann@example.org");
        assert_eq!(e.subject(), b"edit");
    }

    #[test]
    fn a_second_status_record_of_a_commit_is_skipped_not_taken_for_a_commit() {
        // A path that was a folder: the commit lists several records. The one about the file
        // (the name the walk has) is kept.
        let mut d = head(A, "", "folder to file");
        d.extend_from_slice(b"\nD\0f/one\0D\0f/two\0A\0f\0");
        d.extend(head(B, "", "next"));
        d.extend_from_slice(b"\nA\0f/one\0");
        let got = rows(&d, b"f").unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].1, FileLogStatus::Added);
        assert_eq!(got[0].2, b"f");
        assert_eq!(got[1].0, B);
        // The same, when the first record alone had been handed out before the others came.
        let mut data = head(A, "", "folder to file");
        data.extend_from_slice(b"\nA\0f\0D\0f/one\0");
        data.extend(head(B, "", "next"));
        data.extend_from_slice(b"\nA\0f/one\0");
        let src = Dribble(Cursor::new(data), 5);
        let got = rows_of(src, b"f").unwrap();
        assert_eq!(got.len(), 2, "{got:?}");
        assert_eq!(
            (got[0].1, got[0].2.clone()),
            (FileLogStatus::Added, b"f".to_vec())
        );
    }

    #[test]
    fn a_commit_without_a_status_record_is_no_entry_and_leaves_the_name_alone() {
        // Git prints a merge that equals its first parent in the file, with no status record.
        let mut d = head(A, "", "no diff");
        d.extend(head(B, "", "next"));
        d.extend_from_slice(b"\nR100\0old\0new\0");
        d.extend(head(C, "", "older"));
        d.extend_from_slice(b"\nA\0old\0");
        let got = rows(&d, b"new").unwrap();
        assert_eq!(got.len(), 2, "{got:?}");
        assert_eq!(got[0].0, B);
        assert_eq!(got[0].1, FileLogStatus::Renamed);
        assert_eq!(got[1].2, b"old", "after a rename the walk has the old name");
        // The same when the commit without a record is the last one of the output.
        let mut d = head(A, "", "edit");
        d.extend_from_slice(b"\nM\0f\0");
        d.extend(head(B, "", "no diff"));
        assert_eq!(rows(&d, b"f").unwrap().len(), 1);
        for n in [1, 3, 7] {
            let src = Dribble(Cursor::new(d.clone()), n);
            assert_eq!(rows_of(src, b"f").unwrap().len(), 1, "reads of {n}");
        }
    }

    #[test]
    fn a_copy_is_told_with_its_source_and_the_walk_goes_on_under_the_source_name() {
        let mut d = head(A, "", "copy");
        d.extend_from_slice(b"\nC075\0src\0dst\0");
        // Two records: the one about `src` is the file, so the walk has moved to the source.
        d.extend(head(B, "", "edit src"));
        d.extend_from_slice(b"\nM\0other\0M\0src\0");
        d.extend(head(C, "", "link"));
        d.extend_from_slice(b"\nT\0src\0");
        let got = rows(&d, b"dst").unwrap();
        assert_eq!(got.len(), 3, "{got:?}");
        assert_eq!(got[0].1, FileLogStatus::Copied);
        assert_eq!(got[0].2, b"dst");
        assert_eq!(got[0].3, b"src", "the source is given as the old path");
        assert_eq!(got[1].2, b"src");
        assert_eq!(got[2].1, FileLogStatus::TypeChanged);
        let mut parser = Parser::new(Cursor::new(d), 64, b"dst");
        let mut batch = FileLogBatch::default();
        assert!(parser.next_entry(&mut batch).unwrap());
        let e = batch.get(0).unwrap();
        assert_eq!(e.copied_from(), Some(&b"src"[..]));
        assert_eq!(e.renamed_from(), None, "a copy is not a rename");
    }

    #[test]
    fn a_status_without_the_line_feed_is_read_as_well() {
        let mut d = head(A, "", "x");
        d.extend_from_slice(b"M\0f\0");
        assert_eq!(rows(&d, b"f").unwrap().len(), 1);
    }

    #[test]
    fn output_that_stops_inside_a_record_is_truncated() {
        let data = two_commits();
        for cut in [10, 80, data.len() - 3] {
            assert!(
                matches!(rows(&data[..cut], b"g.txt"), Err(ParseError::Truncated)),
                "cut at {cut}"
            );
        }
        assert!(rows(b"", b"f").unwrap().is_empty());
    }

    #[test]
    fn a_path_longer_than_the_cap_is_an_error_and_never_a_cut_path() {
        let mut d = head(A, "", "x");
        d.extend_from_slice(b"\nM\0");
        d.extend(std::iter::repeat_n(b'p', PATH_CAP + 1));
        d.push(0);
        assert!(matches!(rows(&d, b"f"), Err(ParseError::Fatal(_))));
    }

    #[test]
    fn bad_ids_and_dates_are_errors() {
        for bad in [
            &b"nothex\0\x001700000000 +0000\0n\0e\0s\0\nM\0f\0"[..],
            b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\0\0notadate\0n\0e\0s\0\nM\0f\0",
        ] {
            assert!(matches!(rows(bad, b"f"), Err(ParseError::Fatal(_))));
        }
    }

    #[test]
    fn status_fields_are_told_from_ids() {
        for yes in ["M", "\nM", "R100", "\nR091", "C075", "A", "D", "T"] {
            assert!(is_status(yes.as_bytes()), "{yes}");
        }
        for no in ["", "\n", A, "m", "R10000", "Rxx", "\n\nM"] {
            assert!(!is_status(no.as_bytes()), "{no}");
        }
    }

    #[test]
    fn a_header_with_nothing_after_it_is_a_wait_and_the_commit_is_read_on_when_asked_again() {
        let mut d = head(A, B, "edit");
        d.extend_from_slice(b"\nM\0f\0");
        d.extend(head(B, "", "no record"));
        let mut parser = Parser::new(Cursor::new(d), 1 << 16, b"f");
        let mut batch = FileLogBatch::default();
        assert_eq!(parser.step(&mut batch).unwrap(), Next::Entry);
        assert_eq!(batch.len(), 1);
        // The second commit's header is read, nothing of it follows: the caller may send first.
        assert_eq!(parser.step(&mut batch).unwrap(), Next::Wait);
        assert_eq!(batch.len(), 1, "nothing was added by a wait");
        // Asked again, it reads on: the end of the output, so the commit is no entry.
        assert_eq!(parser.step(&mut batch).unwrap(), Next::End);
        assert_eq!(batch.len(), 1);
    }

    #[test]
    fn a_commit_whose_record_is_buffered_is_no_wait() {
        let mut d = head(A, "", "edit");
        d.extend_from_slice(b"\nM\0f\0");
        let mut parser = Parser::new(Cursor::new(d), 1 << 16, b"f");
        let mut batch = FileLogBatch::default();
        assert_eq!(parser.step(&mut batch).unwrap(), Next::Entry);
        assert_eq!(parser.step(&mut batch).unwrap(), Next::End);
    }

    #[test]
    fn it_tells_when_everything_read_has_been_handed_out() {
        let mut parser = Parser::new(Cursor::new(two_commits()), 1 << 16, b"g.txt");
        let mut batch = FileLogBatch::default();
        assert!(parser.is_drained(), "nothing read yet");
        assert!(parser.next_entry(&mut batch).unwrap());
        assert!(!parser.is_drained(), "the second commit is buffered");
        assert!(parser.next_entry(&mut batch).unwrap());
        assert!(parser.is_drained());
        assert!(!parser.next_entry(&mut batch).unwrap());
    }
}
