//! The blame of a file as it fills: which lines are attributed so far, and to what.
//!
//! The view reads the model on its own thread while batches from the run
//! ([`BlameBatch`]) are applied to it. Nothing here runs `git` or waits.
//!
//! # What it keeps
//!
//! - One `u32` per line of the file: the entry that blames it, or 0 while it is not attributed.
//!   Out-of-order arrival, the normal case (newest commits first), costs nothing: an entry fills
//!   its lines wherever they are.
//! - The entries (16 bytes each), the origins (a commit, the name the file had in it, the
//!   previous version), the commits (each once, with its author, time and summary), the authors
//!   and the file names. Strings are stored once and named by index.
//!
//! # Runs
//!
//! Git may print two entries of one commit side by side (it merges only what it finds in one
//! pass; for a file where every other line was deleted it prints one entry for each line), and
//! the gutter shows one entry per run of consecutive lines of one commit.
//! [`BlameModel::gutter_run`] gives that run: the lines of the same attribution that touch the
//! line asked about, whatever entries they came in. The runs are kept in a map from the first
//! line of a run to its end and attribution, joined as entries are applied, so the lookup is a
//! search among the runs: logarithmic in their number, whatever the number of entries in one.
//! A run costs about 40 bytes (counted in [`BlameModel::heap_bytes`]); there are never more
//! runs than entries.
//!
//! # Not committed yet
//!
//! A line of the file on disk that is in no commit is [`Attribution::NotCommitted`], not a
//! commit of the table.

use std::collections::BTreeMap;
use std::mem::size_of;

use crate::error::{Error, Result};
use crate::oid::ObjectId;

use super::parser::{Attribution, Author, BlameBatch, Entry, Origin};

const COMMAND: &str = "git blame";

/// What a gutter run costs in the map, as an estimate (a key, a value and the tree's overhead).
const RUN_BYTES: usize = 40;

/// One commit of the table. The summary lives in the model's text buffer.
#[derive(Clone, Copy, Debug)]
struct CommitRecord {
    id: ObjectId,
    time: i64,
    author: u32,
    summary_start: u32,
    summary_len: u32,
    tz_minutes: i16,
    boundary: bool,
}

/// A commit as the model keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlamedCommit<'a> {
    /// The commit.
    pub id: ObjectId,
    /// The author's name.
    pub author: &'a str,
    /// The author's mail, without angle brackets.
    pub mail: &'a str,
    /// The author time, in seconds since 1970.
    pub time: i64,
    /// The author's time zone, in minutes east of UTC.
    pub tz_minutes: i16,
    /// The first line of the message.
    pub summary: &'a str,
    /// Git's mark for a commit at the edge of what it walked (a root commit).
    pub boundary: bool,
}

/// The previous version of the file, as blame names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreviousFile<'a> {
    /// The parent commit that had the lines before.
    pub commit: ObjectId,
    /// The name the file had there.
    pub file: &'a [u8],
}

/// What the model knows about one line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineBlame<'a> {
    /// What the line is blamed on.
    pub attribution: Attribution,
    /// The commit, unless the line is not committed yet.
    pub commit: Option<BlamedCommit<'a>>,
    /// The name the file had in that commit, bytes as Git has them (a rename shows here).
    pub file: &'a [u8],
    /// The line number in that commit's version of the file, from 0.
    pub source_line: u32,
    /// The previous version of the file there, if blame gave one.
    pub previous: Option<PreviousFile<'a>>,
}

/// A run of consecutive lines blamed on the same commit, or all not committed yet: one entry of
/// the gutter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GutterRun {
    /// The lines, from 0.
    pub lines: std::ops::Range<u32>,
    /// What they are blamed on.
    pub attribution: Attribution,
}

/// The blame of one file, filling as batches arrive. See the module documentation.
#[derive(Clone, Debug)]
pub struct BlameModel {
    line_count: u32,
    attributed: u32,
    /// Per line: the index of the entry that blames it plus one; 0 when not attributed yet.
    entry_of: Vec<u32>,
    entries: Vec<Entry>,
    origins: Vec<Origin>,
    commits: Vec<CommitRecord>,
    authors: Vec<Author>,
    files: Vec<Box<[u8]>>,
    /// The summaries of the commits, one after the other.
    text: String,
    /// The gutter runs: from the first line of a run to (its end, what it is blamed on). Runs
    /// that touch and have the same attribution are one, whatever entries they came in.
    runs: BTreeMap<u32, (u32, Attribution)>,
}

impl BlameModel {
    /// A model for a file of `line_count` lines, nothing attributed yet. `line_count` is the
    /// number the text shown agrees with (see [`FileText::lines`](super::FileText)).
    pub fn new(line_count: u32) -> BlameModel {
        BlameModel {
            line_count,
            attributed: 0,
            entry_of: vec![0; line_count as usize],
            entries: Vec::new(),
            origins: Vec::new(),
            commits: Vec::new(),
            authors: Vec::new(),
            files: Vec::new(),
            text: String::new(),
            runs: BTreeMap::new(),
        }
    }

    /// Adds what a batch holds. Batches must be applied in the order the run made them, each
    /// once. An entry that falls past the end of the file or on lines that are attributed
    /// already, or a row that names a row that does not exist, is an error (the file does not
    /// match the blame: for a file on disk, it changed in between). The entries before the bad
    /// one stay applied; after an error stop the run and do not apply more.
    pub fn apply(&mut self, batch: BlameBatch) -> Result<()> {
        self.authors.extend(batch.authors);
        self.files.extend(batch.files);
        for commit in batch.commits {
            if commit.author as usize >= self.authors.len() {
                return Err(malformed(
                    "a commit names an author that is not there".into(),
                ));
            }
            let start = u32::try_from(self.text.len())
                .map_err(|_| malformed("the summaries do not fit in 4 GiB".into()))?;
            self.text.push_str(&commit.summary);
            self.commits.push(CommitRecord {
                id: commit.id,
                time: commit.time,
                author: commit.author,
                summary_start: start,
                summary_len: commit.summary.len() as u32,
                tz_minutes: commit.tz_minutes,
                boundary: commit.boundary,
            });
        }
        let files = self.files.len();
        for origin in batch.origins {
            let commit_ok = match origin.attribution {
                Attribution::NotCommitted => true,
                Attribution::Commit(c) => (c as usize) < self.commits.len(),
            };
            let previous_ok = origin.previous.is_none_or(|p| (p.file as usize) < files);
            if !commit_ok || origin.file as usize >= files || !previous_ok {
                return Err(malformed(
                    "an origin names a commit or a file that is not there".into(),
                ));
            }
            self.origins.push(origin);
        }
        for entry in batch.entries {
            if entry.origin as usize >= self.origins.len() {
                return Err(malformed(
                    "an entry names an origin that is not there".into(),
                ));
            }
            let end = entry
                .result_start
                .checked_add(entry.count)
                .filter(|&end| end <= self.line_count)
                .ok_or_else(|| {
                    malformed(format!(
                        "a result of {} lines from line {} is past the end of the file, which has {} lines",
                        entry.count,
                        entry.result_start + 1,
                        self.line_count
                    ))
                })?;
            let lines = &mut self.entry_of[entry.result_start as usize..end as usize];
            if lines.iter().any(|&slot| slot != 0) {
                return Err(malformed(format!(
                    "lines {} to {} are blamed twice",
                    entry.result_start + 1,
                    end
                )));
            }
            let attribution = self.origins[entry.origin as usize].attribution;
            self.entries.push(entry);
            lines.fill(self.entries.len() as u32);
            self.attributed += entry.count;
            self.add_run(entry.result_start, end, attribution);
        }
        Ok(())
    }

    /// The number of lines of the file.
    pub fn line_count(&self) -> u32 {
        self.line_count
    }

    /// How many lines are attributed so far.
    pub fn attributed_lines(&self) -> u32 {
        self.attributed
    }

    /// True when every line is attributed: what a run that ended well must reach. A run that
    /// ended without it blamed a file that is not the one that is shown.
    pub fn is_complete(&self) -> bool {
        self.attributed == self.line_count
    }

    /// How many commits the table holds.
    pub fn commit_count(&self) -> usize {
        self.commits.len()
    }

    /// What blame says about `line` (from 0); `None` when it is past the end or not attributed
    /// yet.
    pub fn line(&self, line: u32) -> Option<LineBlame<'_>> {
        let entry = self.entry_at(line)?;
        let origin = &self.origins[entry.origin as usize];
        let commit = match origin.attribution {
            Attribution::NotCommitted => None,
            Attribution::Commit(index) => self.commit(index),
        };
        Some(LineBlame {
            attribution: origin.attribution,
            commit,
            file: &self.files[origin.file as usize],
            source_line: entry.source_start + (line - entry.result_start),
            previous: origin.previous.map(|p| PreviousFile {
                commit: p.commit,
                file: &self.files[p.file as usize],
            }),
        })
    }

    /// What `line` is blamed on; `None` when it is past the end or not attributed yet.
    pub fn attribution(&self, line: u32) -> Option<Attribution> {
        let entry = self.entry_at(line)?;
        Some(self.origins[entry.origin as usize].attribution)
    }

    /// The gutter run that holds `line`; `None` when it is past the end or not attributed yet.
    /// The cost is a search among the runs (logarithmic in their number), not a walk over the
    /// entries: a file where Git printed an entry for each line still has one run if one commit
    /// has them all.
    pub fn gutter_run(&self, line: u32) -> Option<GutterRun> {
        let (&start, &(end, attribution)) = self.runs.range(..=line).next_back()?;
        (line < end).then_some(GutterRun {
            lines: start..end,
            attribution,
        })
    }

    /// How many gutter runs the model holds so far (see [`BlameModel::gutter_run`]).
    pub fn gutter_run_count(&self) -> usize {
        self.runs.len()
    }

    /// A commit of the table, by the index [`Attribution::Commit`] holds.
    pub fn commit(&self, index: u32) -> Option<BlamedCommit<'_>> {
        let record = self.commits.get(index as usize)?;
        let author = &self.authors[record.author as usize];
        let start = record.summary_start as usize;
        Some(BlamedCommit {
            id: record.id,
            author: &author.name,
            mail: &author.mail,
            time: record.time,
            tz_minutes: record.tz_minutes,
            summary: &self.text[start..start + record.summary_len as usize],
            boundary: record.boundary,
        })
    }

    /// The bytes the model holds on the heap, by capacity.
    pub fn heap_bytes(&self) -> usize {
        let strings: usize = self
            .authors
            .iter()
            .map(|a| a.name.len() + a.mail.len())
            .sum::<usize>()
            + self.files.iter().map(|f| f.len()).sum::<usize>();
        self.entry_of.capacity() * size_of::<u32>()
            + self.entries.capacity() * size_of::<Entry>()
            + self.origins.capacity() * size_of::<Origin>()
            + self.commits.capacity() * size_of::<CommitRecord>()
            + self.authors.capacity() * size_of::<Author>()
            + self.files.capacity() * size_of::<Box<[u8]>>()
            + self.text.capacity()
            + self.runs.len() * RUN_BYTES
            + strings
    }

    /// Records that lines `start..end` are blamed on `attribution`, joined to the runs that touch
    /// them when those have the same attribution.
    fn add_run(&mut self, mut start: u32, mut end: u32, attribution: Attribution) {
        if let Some((&before, &(before_end, before_attribution))) =
            self.runs.range(..start).next_back()
        {
            if before_end == start && before_attribution == attribution {
                self.runs.remove(&before);
                start = before;
            }
        }
        if let Some(&(after_end, after_attribution)) = self.runs.get(&end) {
            if after_attribution == attribution {
                self.runs.remove(&end);
                end = after_end;
            }
        }
        self.runs.insert(start, (end, attribution));
    }

    fn entry_at(&self, line: u32) -> Option<&Entry> {
        let slot = *self.entry_of.get(line as usize)?;
        self.entries.get((slot as usize).checked_sub(1)?)
    }
}

/// The model's errors are the engine's.
fn malformed(detail: String) -> Error {
    Error::malformed_output(COMMAND, detail)
}

#[cfg(test)]
mod tests;
