//! What one commit changed: the changed files, read from one short `git diff-tree` run.
//!
//! [`changed_files`] lists the files a commit changed against its first parent (or against the
//! empty tree for a root commit). [`ChangedFilesRun`] is the same in two steps, so that the
//! user clicking on to the next commit can stop the run from another thread: start it, hand
//! [`ChangedFilesRun::canceller`] to whoever may cancel, then [`ChangedFilesRun::collect`] on the
//! worker thread.
//!
//! # The run
//!
//! ```text
//! git diff-tree --no-ext-diff --no-textconv --submodule=short --no-relative
//!               --ignore-submodules=none -z -r --raw --numstat -M50% -l1000 <parent> <commit> --
//! git diff-tree ... -l1000 --root --no-commit-id <commit> --          (a root commit)
//! ```
//!
//! It goes through [`Repository::diff_command`], so the repository's config and attributes can
//! never start an external diff or textconv program. Only typed [`ObjectId`]s are passed, never a
//! revision string. Two explicit ids give the plain two-tree diff: **a merge commit is compared
//! with its first parent only**, never as a combined diff. `--no-relative` and
//! `--ignore-submodules=none` keep `diff.relative` and `diff.ignoreSubmodules` (or a
//! submodule's `ignore` setting) from hiding files; `-M50%` overrides `diff.renames`.
//!
//! # Output format
//!
//! With `-z`, `--raw` and `--numstat` print two groups, all raw records first, then one numstat
//! record per raw record in the same order. Every field ends in NUL:
//!
//! ```text
//! :<mode> <mode> <old id> <new id> <status>\0<path>\0                 raw
//! :<mode> <mode> <old id> <new id> R<score>\0<old path>\0<new path>\0 raw, a rename
//! <added>\t<removed>\t<path>\0                                         numstat
//! <added>\t<removed>\t\0<old path>\0<new path>\0                       numstat, a rename
//! ```
//!
//! `-` for both counts means a binary file. The parser reads the stream as it arrives, in blocks,
//! and never holds the raw output; it checks that each numstat record names the path of its raw
//! record, so a mismatch is an error rather than wrong counts.
//!
//! # Choices
//!
//! - **Rename limit 1000** (`-l1000`, Git's long-standing default, written out so a user's
//!   `diff.renameLimit` cannot change it). Inexact rename detection compares every added file
//!   with every deleted one and reads their blobs, so its cost grows with the product of the two
//!   counts: 1000 allows about a million comparisons, a fraction of a second. When more than
//!   1000 files were added and more than 1000 deleted, Git silently skips the inexact part (a
//!   warning on stderr, which is not shown here): renames with edits then appear as one deleted
//!   and one added file. Exact renames (same content) are still found.
//! - **Copies are not detected**: no `-C`. `diff.renames=copies` in the config is overridden by
//!   the explicit `-M`. A copied file is an added file. Detecting copies would read many more
//!   blobs, and the view has no use for it.
//! - **Status.** Added, modified, deleted, renamed and type-changed (a file becoming a symlink or
//!   a submodule or back). A change of the executable bit alone is `Modified` with the same blob
//!   on both sides ([`ChangedFile::is_mode_only_change`]).
//! - **Storage.** All paths live in one byte buffer; a file is a fixed-size record of about 70
//!   bytes pointing into it (no allocation per file or per path, and no `String`). Paths are
//!   bytes: convert lossily for display.
//! - **Blob ids.** [`ChangedFile::old_blob`] and [`ChangedFile::new_blob`] are `None` for the
//!   absent side of an added or deleted file; otherwise they are what [`ObjectReader::read`]
//!   takes. For a submodule entry they are commit ids of the *submodule*, which the
//!   repository's object store does not hold: check [`ChangedFile::is_submodule`] first.
//!
//! [`ObjectReader::read`]: crate::ObjectReader::read

use std::io::{self, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::error::{Error, Result};
use crate::git::{DiffSubcommand, GitCancel, GitStream, Repository};
use crate::oid::ObjectId;

/// Rename detection: minimum similarity, percent. Git's own default.
const RENAME_SCORE: &str = "-M50%";
/// Rename limit; see the module documentation.
const RENAME_LIMIT: &str = "-l1000";
/// Size of one read from `git`.
const READ_BLOCK: usize = 64 * 1024;
/// Longest single field (a path) accepted, a guard against an endless field.
const MAX_FIELD: usize = 1 << 20;

const MODE_SYMLINK: u32 = 0o120000;
const MODE_GITLINK: u32 = 0o160000;

/// How a file changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeStatus {
    /// The file is new.
    Added,
    /// The content or the mode changed, and it is still the same kind of entry.
    Modified,
    /// The file is gone.
    Deleted,
    /// The file moved, with or without edits (see [`ChangedFile::similarity`]).
    Renamed,
    /// The kind of entry changed: a file became a symlink or a submodule, or the other way
    /// round.
    TypeChanged,
}

/// Lines added and removed in one file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineCounts {
    /// A text file.
    Text {
        /// Lines added.
        added: u32,
        /// Lines removed.
        removed: u32,
    },
    /// A binary file: Git has no line counts for it.
    Binary,
    /// A submodule entry: it has no lines, only two commit ids.
    Submodule,
}

/// The totals over all files of a commit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChangeSummary {
    /// Added files.
    pub added: usize,
    /// Modified files (including mode-only changes).
    pub modified: usize,
    /// Deleted files.
    pub deleted: usize,
    /// Renamed files.
    pub renamed: usize,
    /// Files that changed kind.
    pub type_changed: usize,
    /// Binary files among them (they add nothing to the line totals).
    pub binary: usize,
    /// Lines added in all text files.
    pub lines_added: u64,
    /// Lines removed in all text files.
    pub lines_removed: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Text,
    Binary,
    Submodule,
}

/// One file's record. Paths are in the shared buffer: the new path at `path_start`, then, for
/// a rename, the old path right behind it.
#[derive(Clone, Copy, Debug)]
struct Entry {
    old_id: ObjectId,
    new_id: ObjectId,
    path_start: u32,
    path_len: u32,
    old_path_len: u32,
    added: u32,
    removed: u32,
    old_mode: u16,
    new_mode: u16,
    status: ChangeStatus,
    score: u8,
    kind: Kind,
}

/// The files one commit changed, in Git's order (by path). Compact: one buffer for all paths
/// and one fixed-size record per file.
#[derive(Debug, Default)]
pub struct ChangedFiles {
    paths: Vec<u8>,
    entries: Vec<Entry>,
    summary: ChangeSummary,
}

impl ChangedFiles {
    /// The totals.
    pub fn summary(&self) -> &ChangeSummary {
        &self.summary
    }

    /// Number of changed files.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when the commit changed nothing (an empty commit).
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The file at `index`.
    pub fn get(&self, index: usize) -> Option<ChangedFile<'_>> {
        self.entries.get(index).map(|entry| ChangedFile {
            paths: &self.paths,
            entry,
        })
    }

    /// All files, in order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = ChangedFile<'_>> + '_ {
        self.entries.iter().map(|entry| ChangedFile {
            paths: &self.paths,
            entry,
        })
    }

    /// The bytes of heap memory this list holds (paths and records).
    pub fn retained_bytes(&self) -> usize {
        self.paths.capacity() + self.entries.capacity() * std::mem::size_of::<Entry>()
    }
}

/// One changed file, borrowed from its [`ChangedFiles`].
#[derive(Clone, Copy, Debug)]
pub struct ChangedFile<'a> {
    paths: &'a [u8],
    entry: &'a Entry,
}

impl<'a> ChangedFile<'a> {
    /// How it changed.
    pub fn status(&self) -> ChangeStatus {
        self.entry.status
    }

    /// The path, as the commit has it (for a deleted file, as the parent had it). Bytes, relative
    /// to the repository root, `/`-separated; not necessarily UTF-8.
    pub fn path(&self) -> &'a [u8] {
        let start = self.entry.path_start as usize;
        &self.paths[start..start + self.entry.path_len as usize]
    }

    /// For a rename, the path before the commit.
    pub fn old_path(&self) -> Option<&'a [u8]> {
        if self.entry.status != ChangeStatus::Renamed {
            return None;
        }
        let start = self.entry.path_start as usize + self.entry.path_len as usize;
        Some(&self.paths[start..start + self.entry.old_path_len as usize])
    }

    /// For a rename, how similar the two files are, in percent (100 for a pure rename).
    pub fn similarity(&self) -> Option<u8> {
        (self.entry.status == ChangeStatus::Renamed).then_some(self.entry.score)
    }

    /// The blob before the commit; `None` for an added file. For a submodule it is a commit id.
    pub fn old_blob(&self) -> Option<ObjectId> {
        (self.entry.old_mode != 0).then_some(self.entry.old_id)
    }

    /// The blob after the commit; `None` for a deleted file. For a submodule it is a commit id.
    pub fn new_blob(&self) -> Option<ObjectId> {
        (self.entry.new_mode != 0).then_some(self.entry.new_id)
    }

    /// The file mode before the commit (`0o100644`, `0o100755`, `0o120000`, `0o160000`); 0 for an
    /// added file.
    pub fn old_mode(&self) -> u32 {
        u32::from(self.entry.old_mode)
    }

    /// The file mode after the commit; 0 for a deleted file.
    pub fn new_mode(&self) -> u32 {
        u32::from(self.entry.new_mode)
    }

    /// True when the entry is a symlink before or after the commit.
    pub fn is_symlink(&self) -> bool {
        self.old_mode() == MODE_SYMLINK || self.new_mode() == MODE_SYMLINK
    }

    /// True when the entry is a submodule before or after the commit. Its blob ids are commit
    /// ids of the submodule and cannot be read from this repository.
    pub fn is_submodule(&self) -> bool {
        self.old_mode() == MODE_GITLINK || self.new_mode() == MODE_GITLINK
    }

    /// True when only the mode changed (the executable bit): the same blob on both sides.
    pub fn is_mode_only_change(&self) -> bool {
        self.entry.status == ChangeStatus::Modified
            && self.entry.old_id == self.entry.new_id
            && self.entry.old_mode != self.entry.new_mode
    }

    /// Lines added and removed, or why there are none.
    pub fn line_counts(&self) -> LineCounts {
        match self.entry.kind {
            Kind::Text => LineCounts::Text {
                added: self.entry.added,
                removed: self.entry.removed,
            },
            Kind::Binary => LineCounts::Binary,
            Kind::Submodule => LineCounts::Submodule,
        }
    }
}

/// Stops a [`ChangedFilesRun`] from any thread. Cheap to clone; `Send` and `Sync`.
#[derive(Clone, Debug)]
pub struct ChangesCancel {
    cancelled: Arc<AtomicBool>,
    git: GitCancel,
}

impl ChangesCancel {
    /// Kills the `git` run; [`ChangedFilesRun::collect`] then returns [`Error::Cancelled`].
    /// Returns at once. After the run has ended it changes nothing.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.git.cancel();
    }
}

/// A started `git diff-tree` run. Dropping it kills `git`.
#[derive(Debug)]
pub struct ChangedFilesRun {
    stream: GitStream,
    cancelled: Arc<AtomicBool>,
    cancel: ChangesCancel,
}

impl ChangedFilesRun {
    /// Starts the run for `commit`, compared with `first_parent` (a commit with no parent: `None`,
    /// compared with the empty tree). For a merge pass its first parent. Returns at once.
    pub fn start(
        repo: &Repository,
        commit: ObjectId,
        first_parent: Option<ObjectId>,
    ) -> Result<ChangedFilesRun> {
        let stream = command(repo, commit, first_parent).stream()?;
        let cancelled = Arc::new(AtomicBool::new(false));
        let cancel = ChangesCancel {
            cancelled: Arc::clone(&cancelled),
            git: stream.canceller(),
        };
        Ok(ChangedFilesRun {
            stream,
            cancelled,
            cancel,
        })
    }

    /// A handle that stops this run from another thread.
    pub fn canceller(&self) -> ChangesCancel {
        self.cancel.clone()
    }

    /// Reads the run to its end on the calling thread. Errors: [`Error::Cancelled`] after
    /// [`ChangesCancel::cancel`]; [`Error::GitFailed`] when `git` fails (an unknown object, for
    /// example) with its stderr excerpt; [`Error::MalformedOutput`] when the output cannot be
    /// read.
    pub fn collect(mut self) -> Result<ChangedFiles> {
        let label = self.stream.label().to_string();
        let was_cancelled = || self.cancelled.load(Ordering::SeqCst);
        let mut parser = Parser::new(label.clone());
        let mut block = vec![0u8; READ_BLOCK];
        loop {
            if was_cancelled() {
                return Err(Error::cancelled(label));
            }
            match self.stream.read(&mut block) {
                Ok(0) => break,
                Ok(n) => {
                    if let Err(e) = parser.feed(&block[..n]) {
                        return Err(if was_cancelled() {
                            Error::cancelled(label)
                        } else {
                            e
                        });
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => {
                    return Err(if was_cancelled() {
                        Error::cancelled(label)
                    } else {
                        Error::git_io(label, &e)
                    });
                }
            }
        }
        let finished = self.stream.finish();
        if self.cancelled.load(Ordering::SeqCst) {
            return Err(Error::cancelled(label));
        }
        finished?;
        parser.finish()
    }
}

/// Lists what `commit` changed against `first_parent` (see the module documentation), to the
/// end, on the calling thread. Not cancellable; use [`ChangedFilesRun`] for that.
pub fn changed_files(
    repo: &Repository,
    commit: ObjectId,
    first_parent: Option<ObjectId>,
) -> Result<ChangedFiles> {
    ChangedFilesRun::start(repo, commit, first_parent)?.collect()
}

fn command(
    repo: &Repository,
    commit: ObjectId,
    first_parent: Option<ObjectId>,
) -> crate::git::GitCommand {
    let mut cmd = repo.diff_command(DiffSubcommand::DiffTree).args([
        "--no-relative",
        "--ignore-submodules=none",
        "-z",
        "-r",
        "--raw",
        "--numstat",
        RENAME_SCORE,
        RENAME_LIMIT,
    ]);
    match first_parent {
        Some(parent) => cmd = cmd.arg(parent.to_hex().as_str()),
        None => cmd = cmd.args(["--root", "--no-commit-id"]),
    }
    cmd.arg(commit.to_hex().as_str()).arg("--")
}

// ---- the parser ----------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// A raw record's header, or (once the raw group is over) the first numstat field.
    RawHeader,
    /// The path of a raw record.
    RawPath,
    /// The old path of a raw rename record.
    RawOldPath,
    /// The new path of a raw rename record.
    RawNewPath,
    /// A numstat record.
    NumHeader,
    /// The old path of a numstat rename record.
    NumOldPath,
    /// The new path of a numstat rename record.
    NumNewPath,
}

/// Reads the NUL-delimited output in any chunking.
struct Parser {
    label: String,
    state: State,
    /// A field that is cut by the end of a chunk, until its end arrives.
    partial: Vec<u8>,
    /// The old path of a rename until the new one arrives.
    old_path: Vec<u8>,
    paths: Vec<u8>,
    entries: Vec<Entry>,
    /// The next entry a numstat record belongs to.
    counted: usize,
    summary: ChangeSummary,
}

impl Parser {
    fn new(label: String) -> Parser {
        Parser {
            label,
            state: State::RawHeader,
            partial: Vec::new(),
            old_path: Vec::new(),
            paths: Vec::with_capacity(4096),
            entries: Vec::new(),
            counted: 0,
            summary: ChangeSummary::default(),
        }
    }

    fn bad(&self, detail: impl std::fmt::Display) -> Error {
        Error::malformed_output(self.label.as_str(), detail)
    }

    fn feed(&mut self, mut chunk: &[u8]) -> Result<()> {
        while let Some(end) = chunk.iter().position(|&b| b == 0) {
            let (field, rest) = (&chunk[..end], &chunk[end + 1..]);
            if self.partial.is_empty() {
                self.field(field)?;
            } else {
                let mut whole = std::mem::take(&mut self.partial);
                whole.extend_from_slice(field);
                self.field(&whole)?;
                whole.clear();
                self.partial = whole;
            }
            chunk = rest;
        }
        if self.partial.len() + chunk.len() > MAX_FIELD {
            return Err(self.bad("a field is longer than 1 MiB"));
        }
        self.partial.extend_from_slice(chunk);
        Ok(())
    }

    fn finish(mut self) -> Result<ChangedFiles> {
        if !self.partial.is_empty() {
            return Err(self.bad("the output ends in the middle of a field"));
        }
        match self.state {
            State::RawHeader if self.entries.is_empty() => {}
            State::NumHeader if self.counted == self.entries.len() => {}
            _ => return Err(self.bad("the output ends in the middle of a record")),
        }
        self.paths.shrink_to_fit();
        self.entries.shrink_to_fit();
        Ok(ChangedFiles {
            paths: self.paths,
            entries: self.entries,
            summary: self.summary,
        })
    }

    fn field(&mut self, field: &[u8]) -> Result<()> {
        match self.state {
            State::RawHeader if field.first() == Some(&b':') => self.raw_header(&field[1..]),
            State::RawHeader | State::NumHeader => self.num_header(field),
            State::RawPath => {
                self.set_path(field)?;
                self.state = State::RawHeader;
                Ok(())
            }
            State::RawOldPath => {
                self.old_path.clear();
                self.old_path.extend_from_slice(field);
                self.state = State::RawNewPath;
                Ok(())
            }
            State::RawNewPath => {
                let old = std::mem::take(&mut self.old_path);
                self.set_path(field)?;
                let result = self.add_old_path(&old);
                self.old_path = old;
                self.state = State::RawHeader;
                result
            }
            State::NumOldPath => {
                if self.entry_old_path_is(field) {
                    self.state = State::NumNewPath;
                    Ok(())
                } else {
                    Err(self.bad("a line count names another old path than its file"))
                }
            }
            State::NumNewPath => {
                if self.entry_path_is(field) {
                    self.counted += 1;
                    self.state = State::NumHeader;
                    Ok(())
                } else {
                    Err(self.bad("a line count names another path than its file"))
                }
            }
        }
    }

    fn raw_header(&mut self, header: &[u8]) -> Result<()> {
        let mut parts = header.split(|&b| b == b' ');
        let (Some(old_mode), Some(new_mode), Some(old_id), Some(new_id), Some(status), None) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            return Err(self.bad("a record does not have five fields"));
        };
        let old_mode = self.mode(old_mode)?;
        let new_mode = self.mode(new_mode)?;
        let old_id = ObjectId::from_hex_bytes(old_id)
            .map_err(|e| Error::object_id(self.label.as_str(), e))?;
        let new_id = ObjectId::from_hex_bytes(new_id)
            .map_err(|e| Error::object_id(self.label.as_str(), e))?;
        let (letter, score) = status.split_first().ok_or_else(|| self.bad("no status"))?;
        let status = match letter {
            b'A' => ChangeStatus::Added,
            b'M' => ChangeStatus::Modified,
            b'D' => ChangeStatus::Deleted,
            b'T' => ChangeStatus::TypeChanged,
            b'R' => ChangeStatus::Renamed,
            other => {
                return Err(self.bad(format_args!(
                    "unexpected change status `{}`",
                    char::from(*other)
                )))
            }
        };
        let renamed = status == ChangeStatus::Renamed;
        let score = if renamed {
            match parse_number(score) {
                Some(n) if n <= 100 => n as u8,
                _ => return Err(self.bad("a rename without a similarity score")),
            }
        } else if score.is_empty() {
            0
        } else {
            return Err(self.bad("a score on a change that is not a rename"));
        };
        let sides_agree = match status {
            ChangeStatus::Added => old_mode == 0 && new_mode != 0,
            ChangeStatus::Deleted => old_mode != 0 && new_mode == 0,
            _ => old_mode != 0 && new_mode != 0,
        };
        if !sides_agree {
            return Err(self.bad("a record whose modes do not fit its status"));
        }
        if self.paths.len() > u32::MAX as usize - 2 * MAX_FIELD {
            return Err(self.bad("more path bytes than gitMedussa can hold"));
        }
        let gitlink = u32::from(old_mode) == MODE_GITLINK || u32::from(new_mode) == MODE_GITLINK;
        self.entries.push(Entry {
            old_id,
            new_id,
            path_start: self.paths.len() as u32,
            path_len: 0,
            old_path_len: 0,
            added: 0,
            removed: 0,
            old_mode,
            new_mode,
            status,
            score,
            kind: if gitlink { Kind::Submodule } else { Kind::Text },
        });
        match status {
            ChangeStatus::Added => self.summary.added += 1,
            ChangeStatus::Modified => self.summary.modified += 1,
            ChangeStatus::Deleted => self.summary.deleted += 1,
            ChangeStatus::Renamed => self.summary.renamed += 1,
            ChangeStatus::TypeChanged => self.summary.type_changed += 1,
        }
        self.state = if renamed {
            State::RawOldPath
        } else {
            State::RawPath
        };
        Ok(())
    }

    fn mode(&self, text: &[u8]) -> Result<u16> {
        let mut mode: u32 = 0;
        if text.is_empty() || text.len() > 6 {
            return Err(self.bad("a file mode is not up to six octal digits"));
        }
        for &digit in text {
            if !(b'0'..=b'7').contains(&digit) {
                return Err(self.bad("a file mode is not up to six octal digits"));
            }
            mode = mode * 8 + u32::from(digit - b'0');
        }
        u16::try_from(mode).map_err(|_| self.bad("a file mode is out of range"))
    }

    fn set_path(&mut self, path: &[u8]) -> Result<()> {
        if path.is_empty() {
            return Err(self.bad("a record with an empty path"));
        }
        let Some(entry) = self.entries.last_mut() else {
            return Err(Error::malformed_output(
                self.label.as_str(),
                "a path before any record",
            ));
        };
        entry.path_len = path.len() as u32;
        self.paths.extend_from_slice(path);
        Ok(())
    }

    fn add_old_path(&mut self, old: &[u8]) -> Result<()> {
        if old.is_empty() {
            return Err(self.bad("a rename with an empty old path"));
        }
        if let Some(entry) = self.entries.last_mut() {
            entry.old_path_len = old.len() as u32;
        }
        self.paths.extend_from_slice(old);
        Ok(())
    }

    /// The numstat record's first field: `<added>\t<removed>\t<path>`; the path is empty for a
    /// rename, whose two paths follow as the next two fields.
    fn num_header(&mut self, field: &[u8]) -> Result<()> {
        self.state = State::NumHeader;
        if self.counted >= self.entries.len() {
            return Err(self.bad("more line counts than changed files"));
        }
        let mut parts = field.splitn(3, |&b| b == b'\t');
        let (Some(added), Some(removed), Some(path)) = (parts.next(), parts.next(), parts.next())
        else {
            return Err(self.bad("a line count record without its fields"));
        };
        let at = self.counted;
        let renamed = self.entries[at].status == ChangeStatus::Renamed;
        if renamed != path.is_empty() {
            return Err(self.bad("a line count record that does not fit its file"));
        }
        if !renamed && !self.entry_path_is(path) {
            return Err(self.bad("a line count names another path than its file"));
        }
        let entry = &mut self.entries[at];
        if added == b"-" && removed == b"-" {
            if entry.kind != Kind::Submodule {
                entry.kind = Kind::Binary;
                self.summary.binary += 1;
            }
        } else {
            let (Some(a), Some(r)) = (parse_number(added), parse_number(removed)) else {
                return Err(Error::malformed_output(
                    self.label.as_str(),
                    "a line count that is not a number",
                ));
            };
            if entry.kind == Kind::Text {
                entry.added = a;
                entry.removed = r;
                self.summary.lines_added += u64::from(a);
                self.summary.lines_removed += u64::from(r);
            }
        }
        if renamed {
            self.state = State::NumOldPath;
        } else {
            self.counted += 1;
        }
        Ok(())
    }

    fn entry_path(&self) -> &[u8] {
        let entry = &self.entries[self.counted];
        let start = entry.path_start as usize;
        &self.paths[start..start + entry.path_len as usize]
    }

    fn entry_path_is(&self, path: &[u8]) -> bool {
        self.entry_path() == path
    }

    fn entry_old_path_is(&self, path: &[u8]) -> bool {
        let entry = &self.entries[self.counted];
        let start = entry.path_start as usize + entry.path_len as usize;
        &self.paths[start..start + entry.old_path_len as usize] == path
    }
}

/// Decimal digits only, no sign, fits `u32`.
fn parse_number(text: &[u8]) -> Option<u32> {
    if text.is_empty() {
        return None;
    }
    let mut n: u32 = 0;
    for &digit in text {
        if !digit.is_ascii_digit() {
            return None;
        }
        n = n.checked_mul(10)?.checked_add(u32::from(digit - b'0'))?;
    }
    Some(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(old: &str, new: &str, status: &str, paths: &[&str]) -> Vec<u8> {
        let mut out = format!(
            ":{old} {new} {} {} {status}\0",
            "1".repeat(40),
            "2".repeat(40)
        )
        .into_bytes();
        for p in paths {
            out.extend_from_slice(p.as_bytes());
            out.push(0);
        }
        out
    }

    fn sample() -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(raw("100644", "100644", "M", &["a b.txt"]));
        out.extend(raw("100644", "100644", "R087", &["old\tname", "new\nname"]));
        out.extend(raw("000000", "100644", "A", &["bin"]));
        out.extend(b"3\t1\ta b.txt\0");
        out.extend(b"2\t0\t\0old\tname\0new\nname\0");
        out.extend(b"-\t-\tbin\0");
        out
    }

    fn parse(bytes: &[u8], chunk: usize) -> Result<ChangedFiles> {
        let mut parser = Parser::new("git diff-tree".into());
        for piece in bytes.chunks(chunk) {
            parser.feed(piece)?;
        }
        parser.finish()
    }

    #[test]
    fn any_chunking_gives_the_same_list() {
        let whole = parse(&sample(), 1 << 20).unwrap();
        assert_eq!(whole.len(), 3);
        for chunk in [1, 2, 3, 5, 7, 64] {
            let parts = parse(&sample(), chunk).unwrap();
            assert_eq!(parts.paths, whole.paths, "chunk {chunk}");
            assert_eq!(parts.summary, whole.summary, "chunk {chunk}");
            for (a, b) in parts.iter().zip(whole.iter()) {
                assert_eq!(a.path(), b.path());
                assert_eq!(a.old_path(), b.old_path());
                assert_eq!(a.line_counts(), b.line_counts());
            }
        }
        let renamed = whole.get(1).unwrap();
        assert_eq!(renamed.path(), b"new\nname");
        assert_eq!(renamed.old_path(), Some(&b"old\tname"[..]));
        assert_eq!(renamed.similarity(), Some(87));
        assert_eq!(whole.get(2).unwrap().line_counts(), LineCounts::Binary);
        assert_eq!(whole.summary.lines_added, 5);
    }

    #[test]
    fn a_record_entry_stays_small() {
        assert!(std::mem::size_of::<Entry>() <= 72);
    }

    #[test]
    fn a_field_over_the_limit_is_refused() {
        let mut parser = Parser::new("git diff-tree".into());
        let big = vec![b'x'; MAX_FIELD + 1];
        assert!(parser.feed(&big).is_err());
    }

    #[test]
    fn numbers_are_plain_decimal() {
        assert_eq!(parse_number(b"0"), Some(0));
        assert_eq!(parse_number(b"4294967295"), Some(u32::MAX));
        assert_eq!(parse_number(b"4294967296"), None);
        assert_eq!(parse_number(b"+1"), None);
        assert_eq!(parse_number(b""), None);
    }
}
