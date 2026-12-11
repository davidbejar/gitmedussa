//! The reader of `git blame --incremental`.
//!
//! The output is a series of entries. Each starts with `<40 hex> <source line> <result line>
//! <lines>`, then, the first time a commit shows up, its metadata (`author`, `author-mail`,
//! `author-time`, `author-tz`, `committer*`, `summary`, `boundary`), then `previous <hex> <name>`
//! when the file was changed before, then `filename <name>`, which ends the entry. Names are
//! quoted in the C style when they hold a newline, a tab, a quote or a backslash. Lines are
//! numbered from 1 in the output; here they are numbered from 0.
//!
//! The parser is incremental: [`IncrementalParser::feed`] takes the bytes as they arrive, cut
//! anywhere (a chunk may end inside a line), and adds what is complete to a [`BlameBatch`].
//! It keeps tables so that a batch holds each author, commit, file name and origin once, in the
//! order of first appearance, and an entry names them by index. The model
//! ([`BlameModel`](super::BlameModel)) keeps the same tables.
//!
//! What it checks: the shape of every line, numbers that are not numbers or do not fit, a line
//! count of 0, line numbers that overflow, a name that cannot be unquoted, an entry that
//! never ends. What it does not know is the length of the file, so ranges past the end and
//! overlapping ranges are the model's to refuse. A key it does not know is skipped, as the
//! documentation of `git blame` asks.

use std::collections::HashMap;

use crate::error::{Error, Result};
use crate::oid::ObjectId;

const COMMAND: &str = "git blame";

/// The longest line the parser waits to see the end of. A file name is at most a few thousand
/// bytes even when quoted; a longer line is not blame output.
pub const MAX_LINE_BYTES: usize = 64 * 1024;

/// The longest author name and mail kept, in bytes (longer ones are cut at a character).
pub const MAX_AUTHOR_BYTES: usize = 1024;

/// The longest summary kept, in bytes (cut at a character).
pub const MAX_SUMMARY_BYTES: usize = 2048;

/// A commit's author, once for all the commits that have it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Author {
    /// The name, as Git printed it (invalid UTF-8 replaced).
    pub name: Box<str>,
    /// The mail, without the angle brackets.
    pub mail: Box<str>,
}

/// What blame says about a commit, the first time the commit shows up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitInfo {
    /// The commit.
    pub id: ObjectId,
    /// Index into the authors of the run (see [`BlameBatch::authors`]).
    pub author: u32,
    /// The author time, in seconds since 1970.
    pub time: i64,
    /// The author's time zone, in minutes east of UTC.
    pub tz_minutes: i16,
    /// The first line of the message.
    pub summary: Box<str>,
    /// Git's mark for a commit at the edge of what it walked: a root commit, or the oldest
    /// commit of a shallow history.
    pub boundary: bool,
}

/// What a line is blamed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Attribution {
    /// The line is not in any commit yet (blame of the file on disk: the all-zero id).
    NotCommitted,
    /// The line comes from this commit: an index into the commits of the run.
    Commit(u32),
}

/// The file the file before this commit had, as blame prints it in a `previous` line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Previous {
    /// The parent commit that had the lines before.
    pub commit: ObjectId,
    /// Index into the file names of the run: the name it had there.
    pub file: u32,
}

/// Where a run of lines came from: a commit, the name the file had in it, and the previous
/// version of the file. Many entries share one origin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Origin {
    /// What the lines are blamed on.
    pub attribution: Attribution,
    /// Index into the file names of the run: the name the file had in that commit (a rename
    /// shows here).
    pub file: u32,
    /// The `previous` line, if there was one.
    pub previous: Option<Previous>,
}

/// One entry: `count` lines from `source_start` of the file as it was in the origin's commit are
/// lines `result_start..` of the blamed file. Both are counted from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Index into the origins of the run.
    pub origin: u32,
    /// The first line in the origin's version of the file.
    pub source_start: u32,
    /// The first line in the blamed file.
    pub result_start: u32,
    /// How many lines, at least 1.
    pub count: u32,
}

/// What a parse step found: new table rows and entries. Rows are numbered from the first one the
/// parser ever made; a batch holds the rows that are new since the batch before.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BlameBatch {
    /// New authors.
    pub authors: Vec<Author>,
    /// New commits.
    pub commits: Vec<CommitInfo>,
    /// New file names, bytes as Git has them.
    pub files: Vec<Box<[u8]>>,
    /// New origins.
    pub origins: Vec<Origin>,
    /// New entries, in the order Git printed them.
    pub entries: Vec<Entry>,
}

impl BlameBatch {
    /// True when the batch holds nothing.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
            && self.origins.is_empty()
            && self.files.is_empty()
            && self.commits.is_empty()
            && self.authors.is_empty()
    }
}

/// The entry being read.
struct Pending {
    id: ObjectId,
    source_start: u32,
    result_start: u32,
    count: u32,
    author: Option<Vec<u8>>,
    mail: Option<Vec<u8>>,
    time: Option<i64>,
    tz_minutes: Option<i16>,
    summary: Option<Vec<u8>>,
    boundary: bool,
    previous: Option<(ObjectId, Vec<u8>)>,
}

/// Reads `git blame --incremental` output in pieces. See the module documentation.
#[derive(Default)]
pub struct IncrementalParser {
    /// The start of a line whose end has not arrived.
    line: Vec<u8>,
    pending: Option<Pending>,
    commits: HashMap<ObjectId, u32>,
    authors: HashMap<(Box<str>, Box<str>), u32>,
    files: HashMap<Box<[u8]>, u32>,
    origins: HashMap<Origin, u32>,
}

impl IncrementalParser {
    /// A parser at the start of the output.
    pub fn new() -> IncrementalParser {
        IncrementalParser::default()
    }

    /// Takes the next bytes of the output, cut anywhere, and adds what they complete to `out`.
    /// On an error the parser is not to be used again.
    pub fn feed(&mut self, bytes: &[u8], out: &mut BlameBatch) -> Result<()> {
        let _ = (bytes, out);
        unimplemented!()
    }

    /// Tells the parser the output has ended: an error when it ended inside a line or an entry.
    pub fn finish(&mut self) -> Result<()> {
        unimplemented!()
    }

    /// How many commits, file names and origins the parser has made, for tests and sizes.
    pub fn table_sizes(&self) -> (usize, usize, usize) {
        (self.commits.len(), self.files.len(), self.origins.len())
    }
}

/// Undoes Git's C-style quoting of a name (`"a\nb"`, `"\303\251"`), as `write_name_quoted` makes
/// it. A text that does not start with a quote is the name itself. `None` when the quoting is
/// not valid.
pub fn unquote(text: &[u8]) -> Option<Vec<u8>> {
    let _ = text;
    unimplemented!()
}

#[cfg(test)]
mod tests;
