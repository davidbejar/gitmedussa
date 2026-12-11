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
//! never ends, a line longer than 64 KiB (except the free text of a subject, a name or a mail,
//! which is cut and not refused). What it does not know is the length of the file, so ranges past the end and
//! overlapping ranges are the model's to refuse. A key it does not know is skipped, as the
//! documentation of `git blame` asks.

use std::collections::HashMap;

use crate::error::{Error, Result};
use crate::oid::ObjectId;

const COMMAND: &str = "git blame";

/// The longest line the parser waits to see the end of. A file name is at most a few thousand
/// bytes even when quoted; a longer line is not blame output, except the free text of a commit
/// (its subject, and the names and mails of its author and committer), which is cut here.
pub const MAX_LINE_BYTES: usize = 64 * 1024;

/// The longest author name and mail kept, in bytes (longer ones are cut at a character).
pub const MAX_AUTHOR_BYTES: usize = 1024;

/// The longest summary kept, in bytes (cut at a character).
pub const MAX_SUMMARY_BYTES: usize = 2048;

/// Whether a line is one of the keys whose value is free text of any length: a commit's subject
/// and the names and mails of its author and committer. A very long one is cut, not refused, as
/// the blame of a file must not fail for what somebody wrote in a message.
fn is_free_text(line: &[u8]) -> bool {
    [
        &b"summary "[..],
        b"author ",
        b"author-mail ",
        b"committer ",
        b"committer-mail ",
    ]
    .iter()
    .any(|key| line.starts_with(key))
}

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
    /// The line being read is longer than [`MAX_LINE_BYTES`] and holds free text: `line` is its
    /// start, and the rest up to the line feed is dropped.
    cut: bool,
    pending: Option<Pending>,
    commits: HashMap<ObjectId, u32>,
    authors: HashMap<(Box<str>, Box<str>), u32>,
    files: HashMap<Box<[u8]>, u32>,
    origins: HashMap<Origin, u32>,
}

impl std::fmt::Debug for IncrementalParser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IncrementalParser")
            .field("commits", &self.commits.len())
            .field("in_entry", &self.pending.is_some())
            .finish()
    }
}

impl IncrementalParser {
    /// A parser at the start of the output.
    pub fn new() -> IncrementalParser {
        IncrementalParser::default()
    }

    /// Takes the next bytes of the output, cut anywhere, and adds what they complete to `out`.
    /// On an error the parser is not to be used again.
    pub fn feed(&mut self, mut bytes: &[u8], out: &mut BlameBatch) -> Result<()> {
        while !bytes.is_empty() {
            let (head, rest, ended) = match bytes.iter().position(|&b| b == b'\n') {
                Some(end) => (&bytes[..end], &bytes[end + 1..], true),
                None => (bytes, &bytes[bytes.len()..], false),
            };
            bytes = rest;
            if ended && self.line.is_empty() && !self.cut && head.len() <= MAX_LINE_BYTES {
                self.process(head, out)?;
                continue;
            }
            self.append(head)?;
            if ended {
                let mut line = std::mem::take(&mut self.line);
                self.cut = false;
                let done = self.process(&line, out);
                line.clear();
                self.line = line;
                done?;
            }
        }
        Ok(())
    }

    /// Adds the start of a line, or more of it. A line longer than [`MAX_LINE_BYTES`] is an
    /// error, except one that holds free text (see [`is_free_text`]): its first
    /// [`MAX_LINE_BYTES`] bytes are kept and the rest is dropped.
    fn append(&mut self, more: &[u8]) -> Result<()> {
        if self.cut {
            return Ok(());
        }
        let room = MAX_LINE_BYTES - self.line.len();
        if more.len() <= room {
            self.line.extend_from_slice(more);
            return Ok(());
        }
        self.line.extend_from_slice(&more[..room]);
        if !is_free_text(&self.line) {
            return Err(malformed("a line is longer than any name Git prints"));
        }
        self.cut = true;
        Ok(())
    }

    /// Tells the parser the output has ended: an error when it ended inside a line or an entry.
    pub fn finish(&mut self) -> Result<()> {
        if !self.line.is_empty() {
            return Err(malformed("the output ends inside a line"));
        }
        if self.pending.is_some() {
            return Err(malformed("the output ends inside an entry"));
        }
        Ok(())
    }

    /// How many commits, file names and origins the parser has made, for tests and sizes.
    pub fn table_sizes(&self) -> (usize, usize, usize) {
        (self.commits.len(), self.files.len(), self.origins.len())
    }

    /// One complete line, without its line feed.
    fn process(&mut self, line: &[u8], out: &mut BlameBatch) -> Result<()> {
        let Some(pending) = self.pending.as_mut() else {
            let (id, source, result, count) = parse_header(line)?;
            self.pending = Some(Pending {
                id,
                source_start: source,
                result_start: result,
                count,
                author: None,
                mail: None,
                time: None,
                tz_minutes: None,
                summary: None,
                boundary: false,
                previous: None,
            });
            return Ok(());
        };
        if is_header_like(line) {
            return Err(malformed("a new entry starts before the filename line"));
        }
        let (key, value) = match line.iter().position(|&b| b == b' ') {
            Some(space) => (&line[..space], &line[space + 1..]),
            None => (line, &line[line.len()..]),
        };
        match key {
            b"author" => pending.author = Some(value.to_vec()),
            b"author-mail" => {
                let mail = value.strip_prefix(b"<").unwrap_or(value);
                let mail = mail.strip_suffix(b">").unwrap_or(mail);
                pending.mail = Some(mail.to_vec());
            }
            b"author-time" => {
                let text = std::str::from_utf8(value).ok();
                pending.time = Some(
                    text.and_then(|t| t.parse::<i64>().ok())
                        .ok_or_else(|| malformed("an author time that is not a number"))?,
                );
            }
            b"author-tz" => pending.tz_minutes = Some(parse_zone(value)?),
            b"summary" => pending.summary = Some(value.to_vec()),
            b"boundary" => pending.boundary = true,
            b"previous" => {
                let space = value
                    .iter()
                    .position(|&b| b == b' ')
                    .ok_or_else(|| malformed("a previous line with no file name"))?;
                let commit = ObjectId::from_hex_bytes(&value[..space])
                    .map_err(|_| malformed("a previous line with a bad commit id"))?;
                let name = unquote(&value[space + 1..])
                    .filter(|n| !n.is_empty())
                    .ok_or_else(|| malformed("a previous line with a bad file name"))?;
                pending.previous = Some((commit, name));
            }
            b"filename" => {
                let name = unquote(value)
                    .filter(|n| !n.is_empty())
                    .ok_or_else(|| malformed("a filename line with a bad or empty name"))?;
                let pending = self.pending.take().expect("an entry is pending");
                self.finish_entry(pending, name, out);
            }
            // Unknown keys are skipped, as the documentation of `git blame` asks.
            _ => {}
        }
        Ok(())
    }

    /// The entry ends: put its tables rows and the entry itself in `out`.
    fn finish_entry(&mut self, pending: Pending, name: Vec<u8>, out: &mut BlameBatch) {
        let file = self.file(name, out);
        let previous = pending.previous.map(|(commit, name)| Previous {
            commit,
            file: self.file(name, out),
        });
        let attribution = if pending.id.as_bytes().iter().all(|&b| b == 0) {
            Attribution::NotCommitted
        } else if let Some(&index) = self.commits.get(&pending.id) {
            Attribution::Commit(index)
        } else {
            let author = self.author(
                text(
                    pending.author.as_deref().unwrap_or_default(),
                    MAX_AUTHOR_BYTES,
                ),
                text(
                    pending.mail.as_deref().unwrap_or_default(),
                    MAX_AUTHOR_BYTES,
                ),
                out,
            );
            let index = self.commits.len() as u32;
            self.commits.insert(pending.id, index);
            out.commits.push(CommitInfo {
                id: pending.id,
                author,
                time: pending.time.unwrap_or(0),
                tz_minutes: pending.tz_minutes.unwrap_or(0),
                summary: text(
                    pending.summary.as_deref().unwrap_or_default(),
                    MAX_SUMMARY_BYTES,
                ),
                boundary: pending.boundary,
            });
            Attribution::Commit(index)
        };
        let origin = Origin {
            attribution,
            file,
            previous,
        };
        let origin = match self.origins.get(&origin) {
            Some(&index) => index,
            None => {
                let index = self.origins.len() as u32;
                self.origins.insert(origin, index);
                out.origins.push(origin);
                index
            }
        };
        out.entries.push(Entry {
            origin,
            source_start: pending.source_start,
            result_start: pending.result_start,
            count: pending.count,
        });
    }

    fn file(&mut self, name: Vec<u8>, out: &mut BlameBatch) -> u32 {
        if let Some(&index) = self.files.get(name.as_slice()) {
            return index;
        }
        let index = self.files.len() as u32;
        let name: Box<[u8]> = name.into();
        self.files.insert(name.clone(), index);
        out.files.push(name);
        index
    }

    fn author(&mut self, name: Box<str>, mail: Box<str>, out: &mut BlameBatch) -> u32 {
        let key = (name, mail);
        if let Some(&index) = self.authors.get(&key) {
            return index;
        }
        let index = self.authors.len() as u32;
        out.authors.push(Author {
            name: key.0.clone(),
            mail: key.1.clone(),
        });
        self.authors.insert(key, index);
        index
    }
}

fn malformed(detail: &str) -> Error {
    Error::malformed_output(COMMAND, detail)
}

/// `<40 hex digits> ` at the start of a line.
fn is_header_like(line: &[u8]) -> bool {
    line.len() > 40 && line[40] == b' ' && line[..40].iter().all(|b| b.is_ascii_hexdigit())
}

/// `<id> <source line> <result line> <lines>`, with lines counted from 1 in the text and from 0
/// in the answer, and every range ending inside a `u32`.
fn parse_header(line: &[u8]) -> Result<(ObjectId, u32, u32, u32)> {
    let bad = || {
        malformed(&format!(
            "expected an entry line, got `{}`",
            String::from_utf8_lossy(&line[..line.len().min(60)])
        ))
    };
    let mut parts = line.split(|&b| b == b' ');
    let (Some(id), Some(source), Some(result), Some(count), None) = (
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
    ) else {
        return Err(bad());
    };
    let id = ObjectId::from_hex_bytes(id).map_err(|_| bad())?;
    let number = |digits: &[u8]| -> Result<u32> {
        if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
            return Err(bad());
        }
        std::str::from_utf8(digits)
            .ok()
            .and_then(|d| d.parse::<u32>().ok())
            .ok_or_else(|| malformed("a line number or count that does not fit in 32 bits"))
    };
    let (source, result, count) = (number(source)?, number(result)?, number(count)?);
    if source == 0 || result == 0 || count == 0 {
        return Err(malformed("a line number or a line count of 0"));
    }
    let (source, result) = (source - 1, result - 1);
    if source.checked_add(count).is_none() || result.checked_add(count).is_none() {
        return Err(malformed("a range of lines that does not fit in 32 bits"));
    }
    Ok((id, source, result, count))
}

/// `+hhmm` or `-hhmm` as minutes east of UTC.
fn parse_zone(value: &[u8]) -> Result<i16> {
    let bad = || malformed("an author time zone that is not +hhmm or -hhmm");
    let [sign @ (b'+' | b'-'), digits @ ..] = value else {
        return Err(bad());
    };
    if digits.len() != 4 || !digits.iter().all(u8::is_ascii_digit) {
        return Err(bad());
    }
    let n = |a: u8, b: u8| i16::from(a - b'0') * 10 + i16::from(b - b'0');
    let (hours, minutes) = (n(digits[0], digits[1]), n(digits[2], digits[3]));
    if hours > 23 || minutes > 59 {
        return Err(bad());
    }
    let total = hours * 60 + minutes;
    Ok(if *sign == b'-' { -total } else { total })
}

/// Bytes as text: invalid UTF-8 replaced, cut at a character to at most `cap` bytes.
fn text(bytes: &[u8], cap: usize) -> Box<str> {
    let text = String::from_utf8_lossy(bytes);
    if text.len() <= cap {
        return text.into();
    }
    let mut end = cap;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].into()
}

/// Undoes Git's C-style quoting of a name (`"a\nb"`, `"\303\251"`), as `write_name_quoted` makes
/// it. A text that does not start with a quote is the name itself. `None` when the quoting is
/// not valid.
pub fn unquote(text: &[u8]) -> Option<Vec<u8>> {
    let Some(inner) = text.strip_prefix(b"\"") else {
        return Some(text.to_vec());
    };
    let inner = inner.strip_suffix(b"\"")?;
    let mut out = Vec::with_capacity(inner.len());
    let mut bytes = inner.iter().copied();
    while let Some(b) = bytes.next() {
        match b {
            b'"' => return None,
            b'\\' => match bytes.next()? {
                b'a' => out.push(7),
                b'b' => out.push(8),
                b'f' => out.push(12),
                b'n' => out.push(b'\n'),
                b'r' => out.push(b'\r'),
                b't' => out.push(b'\t'),
                b'v' => out.push(11),
                b'"' => out.push(b'"'),
                b'\\' => out.push(b'\\'),
                first @ b'0'..=b'3' => {
                    // Git writes three octal digits.
                    let (second, third) = (bytes.next()?, bytes.next()?);
                    if !(b'0'..=b'7').contains(&second) || !(b'0'..=b'7').contains(&third) {
                        return None;
                    }
                    out.push((first - b'0') << 6 | (second - b'0') << 3 | (third - b'0'));
                }
                _ => return None,
            },
            _ => out.push(b),
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests;
