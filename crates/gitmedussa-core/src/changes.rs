//! What one commit changed: the changed files, read from one short `git diff-tree` run.
//!
//! [`changed_files`] lists the files a commit changed against its first parent (or against the
//! empty tree for a root commit). [`ChangedFilesRun`] is the same in two steps, so that the
//! user clicking on to the next commit can stop the run from another thread: start it, hand
//! [`ChangedFilesRun::canceller`] to whoever may cancel, then [`ChangedFilesRun::collect`] on the
//! worker thread.
//!
//! # The runs
//!
//! One list needs two short `git diff-tree` runs, started together:
//!
//! ```text
//! git diff-tree --no-ext-diff --no-textconv --submodule=short --no-relative
//!               --ignore-submodules=none -z -r --raw     -M50% -l1000 <parent> <commit> --
//! git diff-tree --no-ext-diff --no-textconv --submodule=short --no-relative
//!               --ignore-submodules=none -z -r --numstat -M50% -l1000 <parent> <commit> --
//! (a root commit: `--root --no-commit-id <commit>` instead of `<parent> <commit>`)
//! ```
//!
//! Why two and not one run with `--raw --numstat`: Git computes every file's line counts (it reads
//! both blobs of every file) before it prints the first numstat byte, and the end of the raw group
//! can only be recognised by that first byte. Measured on a commit of 20,000 files, the raw group
//! is complete after about 60 ms but, in a single run, reaches the reader together with the
//! counts, after about 700 ms. Two runs let the list appear at once; the price is a second short
//! process and a second rename detection (cheap: rename detection reads blobs only for inexact
//! matches, which the counts run needs to do anyway).
//!
//! Both are typed runs of the Git engine (`--no-ext-diff --no-textconv --submodule=short` right
//! after `diff-tree`), so the repository's config and attributes can never start an external
//! diff or textconv program. Only typed [`ObjectId`]s are passed, never a
//! revision string. Two explicit ids give the plain two-tree diff: **a merge commit is compared
//! with its first parent only**, never as a combined diff. `--no-relative` and
//! `--ignore-submodules=none` keep `diff.relative` and `diff.ignoreSubmodules` (or a
//! submodule's `ignore` setting) from hiding files; `-M50%` overrides `diff.renames`. Both runs
//! use the same options, so they list the same files in the same order.
//!
//! # Two phases
//!
//! [`ChangedFilesRun::collect_with`] reads the raw run to its end, hands the list to a callback
//! (phase one: paths, statuses, ids, modes, the added, modified, deleted and renamed counts; line
//! counts still [`LineCounts::Pending`], the summary's [`ChangeSummary::lines_final`] false), then
//! reads the numstat run and returns the final value (phase two). Storage is single: the list
//! (paths and records) is in an `Arc` that phase one and the final value share
//! ([`ChangedFiles::shares_list_with`]); the final value only adds the line counts, 12 bytes
//! per file. A consumer on a worker thread sends the phase-one value to the UI and, when
//! `collect_with` returns, sends the final value, which replaces it (the same paths, the same
//! order, so the file selected in the list stays selected). If `collect_with` returns an error
//! after the callback ran (cancelled, a failing `git`, malformed counts), the counts will not
//! come: the consumer keeps the phase-one value and shows the lines as unavailable. If the
//! raw run fails, the callback is never called. For an empty commit the callback is called once
//! with an empty list whose counts are already known.
//!
//! # Output format
//!
//! With `-z`, every field ends in NUL:
//!
//! ```text
//! :<mode> <mode> <old id> <new id> <status>\0<path>\0                 --raw
//! :<mode> <mode> <old id> <new id> R<score>\0<old path>\0<new path>\0 --raw, a rename
//! <added>\t<removed>\t<path>\0                                         --numstat
//! <added>\t<removed>\t\0<old path>\0<new path>\0                       --numstat, a rename
//! ```
//!
//! `-` for both counts means a binary file. Both streams are parsed as they arrive, in blocks;
//! the raw output is never held. Each numstat record must name the path (both paths for a
//! rename) of the raw record at the same position, so a mismatch is an error rather than wrong
//! counts.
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
//! - **Storage.** All paths live in one byte buffer; a file is a fixed-size record of about 60
//!   bytes pointing into it (no allocation per file or per path, and no `String`). Paths are
//!   bytes: convert lossily for display.
//! - **Blob ids.** [`ChangedFile::old_blob`] and [`ChangedFile::new_blob`] are `None` for the
//!   absent side of an added or deleted file; otherwise they are what [`ObjectReader::read`]
//!   takes. For a submodule entry they are commit ids of the *submodule*, which the
//!   repository's object store does not hold: check [`ChangedFile::is_submodule`] first.
//!
//! [`ObjectReader::read`]: crate::ObjectReader::read

use std::io::{self, Read};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::error::{Error, Result};
use crate::git::{GitCancel, GitStream, Repository, Run, TreeDiffOutput};
use crate::oid::ObjectId;

/// The rename limit; see the module documentation.
const RENAME_LIMIT: u32 = 1000;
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
    /// A submodule entry: it has no lines, only two commit ids. Known from the modes alone, so
    /// also in phase one.
    Submodule,
    /// Not known yet: the list of phase one is shown while the counts are still being computed.
    /// If the counts never come (an error ended the run), the consumer shows nothing for it.
    Pending,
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
    /// True once the line counts have been read: only then are `binary`, `lines_added` and
    /// `lines_removed` final. Before that they are 0.
    pub lines_final: bool,
    /// Binary files among them (they add nothing to the line totals). Final only with
    /// `lines_final`.
    pub binary: usize,
    /// Lines added in all text files. Final only with `lines_final`.
    pub lines_added: u64,
    /// Lines removed in all text files. Final only with `lines_final`.
    pub lines_removed: u64,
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
    old_mode: u16,
    new_mode: u16,
    status: ChangeStatus,
    score: u8,
}

impl Entry {
    fn gitlink(&self) -> bool {
        u32::from(self.old_mode) == MODE_GITLINK || u32::from(self.new_mode) == MODE_GITLINK
    }
}

/// The line counts of one file, in the same position as its [`Entry`].
#[derive(Clone, Copy, Debug)]
struct Count {
    added: u32,
    removed: u32,
    binary: bool,
}

/// Paths and records: the part both phases share.
#[derive(Debug, Default)]
struct FileList {
    paths: Vec<u8>,
    entries: Vec<Entry>,
}

impl FileList {
    fn path(&self, entry: &Entry) -> &[u8] {
        let start = entry.path_start as usize;
        &self.paths[start..start + entry.path_len as usize]
    }

    fn old_path(&self, entry: &Entry) -> &[u8] {
        let start = entry.path_start as usize + entry.path_len as usize;
        &self.paths[start..start + entry.old_path_len as usize]
    }
}

/// The files one commit changed, in Git's order (by path). Compact: one buffer for all paths
/// and one fixed-size record per file. Cloning is cheap (it shares the storage).
///
/// There are two kinds of value (see the module documentation): the list of phase one, whose
/// line counts are [`LineCounts::Pending`] ([`ChangedFiles::counts_known`] is false), and the
/// final one.
#[derive(Clone, Debug, Default)]
pub struct ChangedFiles {
    list: Arc<FileList>,
    counts: Option<Arc<Vec<Count>>>,
    summary: ChangeSummary,
    /// Files counted in the summary but not kept: the list ran past its cap (see
    /// [`changed_files_capped`]). Zero for every list that is not capped.
    omitted: usize,
}

impl ChangedFiles {
    /// The totals. Check [`ChangeSummary::lines_final`] before showing the line totals.
    pub fn summary(&self) -> &ChangeSummary {
        &self.summary
    }

    /// True once the line counts have been read (the final value).
    pub fn counts_known(&self) -> bool {
        self.counts.is_some()
    }

    /// True when both values use the same storage for paths and records: the final value of a
    /// run and the list it delivered in phase one.
    pub fn shares_list_with(&self, other: &ChangedFiles) -> bool {
        Arc::ptr_eq(&self.list, &other.list)
    }

    /// Number of changed files kept in the list: all of them, unless the list was capped.
    pub fn len(&self) -> usize {
        self.list.entries.len()
    }

    /// How many more files the commit changed than the list keeps (zero unless the list was
    /// capped, see [`changed_files_capped`]). They are in the summary's counts.
    pub fn omitted(&self) -> usize {
        self.omitted
    }

    /// The number of files the commit changed: those kept and those omitted.
    pub fn total(&self) -> usize {
        self.list.entries.len() + self.omitted
    }

    /// True when the commit changed nothing (an empty commit).
    pub fn is_empty(&self) -> bool {
        self.list.entries.is_empty()
    }

    /// The file at `index`.
    pub fn get(&self, index: usize) -> Option<ChangedFile<'_>> {
        let entry = self.list.entries.get(index)?;
        Some(ChangedFile {
            list: &self.list,
            entry,
            count: self.counts.as_ref().and_then(|c| c.get(index)),
        })
    }

    /// All files, in order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = ChangedFile<'_>> + '_ {
        let counts = self.counts.as_deref().map(Vec::as_slice);
        self.list
            .entries
            .iter()
            .enumerate()
            .map(move |(i, entry)| ChangedFile {
                list: &self.list,
                entry,
                count: counts.and_then(|c| c.get(i)),
            })
    }

    /// The bytes of heap memory this value holds (paths, records and line counts).
    pub fn retained_bytes(&self) -> usize {
        self.list.paths.capacity()
            + self.list.entries.capacity() * std::mem::size_of::<Entry>()
            + self
                .counts
                .as_ref()
                .map_or(0, |c| c.capacity() * std::mem::size_of::<Count>())
    }
}

/// One changed file, borrowed from its [`ChangedFiles`].
#[derive(Clone, Copy, Debug)]
pub struct ChangedFile<'a> {
    list: &'a FileList,
    entry: &'a Entry,
    count: Option<&'a Count>,
}

impl<'a> ChangedFile<'a> {
    /// How it changed.
    pub fn status(&self) -> ChangeStatus {
        self.entry.status
    }

    /// The path, as the commit has it (for a deleted file, as the parent had it). Bytes, relative
    /// to the repository root, `/`-separated; not necessarily UTF-8.
    pub fn path(&self) -> &'a [u8] {
        self.list.path(self.entry)
    }

    /// For a rename, the path before the commit.
    pub fn old_path(&self) -> Option<&'a [u8]> {
        (self.entry.status == ChangeStatus::Renamed).then(|| self.list.old_path(self.entry))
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
        self.entry.gitlink()
    }

    /// True when only the mode changed (the executable bit): the same blob on both sides.
    pub fn is_mode_only_change(&self) -> bool {
        self.entry.status == ChangeStatus::Modified
            && self.entry.old_id == self.entry.new_id
            && self.entry.old_mode != self.entry.new_mode
    }

    /// Lines added and removed, or why there are none (see [`LineCounts`]).
    pub fn line_counts(&self) -> LineCounts {
        if self.entry.gitlink() {
            return LineCounts::Submodule;
        }
        match self.count {
            None => LineCounts::Pending,
            Some(c) if c.binary => LineCounts::Binary,
            Some(c) => LineCounts::Text {
                added: c.added,
                removed: c.removed,
            },
        }
    }
}

/// Stops a [`ChangedFilesRun`] from any thread. Cheap to clone; `Send` and `Sync`.
#[derive(Clone, Debug)]
pub struct ChangesCancel {
    cancelled: Arc<AtomicBool>,
    list: GitCancel,
    counts: GitCancel,
}

impl ChangesCancel {
    /// Kills both `git` runs; [`ChangedFilesRun::collect_with`] then returns
    /// [`Error::Cancelled`], also when the list has been delivered already. Returns at once.
    /// After the run has ended it changes nothing.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.list.cancel();
        self.counts.cancel();
    }
}

/// A started pair of `git diff-tree` runs (see the module documentation). Dropping it kills
/// both.
#[derive(Debug)]
pub struct ChangedFilesRun {
    list: GitStream,
    counts: GitStream,
    cancelled: Arc<AtomicBool>,
    cancel: ChangesCancel,
}

impl ChangedFilesRun {
    /// Starts the runs for `commit`, compared with `first_parent` (a commit with no parent:
    /// `None`, compared with the empty tree). For a merge pass its first parent. Returns at
    /// once.
    pub fn start(
        repo: &Repository,
        commit: ObjectId,
        first_parent: Option<ObjectId>,
    ) -> Result<ChangedFilesRun> {
        ChangedFilesRun::start_with_rename_limit(repo, commit, first_parent, RENAME_LIMIT)
    }

    /// [`ChangedFilesRun::start`] with another rename limit. For tests of the limit only.
    #[doc(hidden)]
    pub fn start_with_rename_limit(
        repo: &Repository,
        commit: ObjectId,
        first_parent: Option<ObjectId>,
        rename_limit: u32,
    ) -> Result<ChangedFilesRun> {
        let list = repo.stream(run(commit, first_parent, TreeDiffOutput::Raw, rename_limit))?;
        // If this one cannot start, dropping `list` kills the first.
        let counts = repo.stream(run(
            commit,
            first_parent,
            TreeDiffOutput::Numstat,
            rename_limit,
        ))?;
        let cancelled = Arc::new(AtomicBool::new(false));
        let cancel = ChangesCancel {
            cancelled: Arc::clone(&cancelled),
            list: list.canceller(),
            counts: counts.canceller(),
        };
        Ok(ChangedFilesRun {
            list,
            counts,
            cancelled,
            cancel,
        })
    }

    /// A handle that stops this run from another thread.
    pub fn canceller(&self) -> ChangesCancel {
        self.cancel.clone()
    }

    /// Reads the run to its end on the calling thread, giving the list as soon as it is read
    /// (phase one) and returning the final value (phase two). See the module documentation for
    /// what a consumer does with the two.
    ///
    /// `on_list` is called at most once, on this thread, with the list whose line counts are
    /// pending (an empty commit: an empty value whose counts are known). It is not called when
    /// the list run fails. Errors: [`Error::Cancelled`] after [`ChangesCancel::cancel`];
    /// [`Error::GitFailed`] when `git` fails (an unknown object, for example) with its stderr
    /// excerpt; [`Error::MalformedOutput`] when the output cannot be read. An error after
    /// `on_list` ran means the counts will not come. The order of the checks: a cancel wins over
    /// a failure, a failing `git` over unreadable output.
    pub fn collect_with(mut self, on_list: impl FnOnce(ChangedFiles)) -> Result<ChangedFiles> {
        let label = self.list.label().to_string();
        let cancelled = &*self.cancelled;
        let mut block = vec![0u8; READ_BLOCK];

        let mut raw = RawParser::new(label.clone());
        drain(&mut self.list, cancelled, &label, &mut block, |chunk| {
            raw.feed(chunk)
        })?;
        end(self.list, cancelled, &label)?;
        let first = raw.finish()?;
        if first.counts_known() {
            // Nothing changed: there are no counts to wait for.
            on_list(first.clone());
            return Ok(first);
        }
        on_list(first.clone());

        let mut counted = CountParser::new(label.clone(), Arc::clone(&first.list));
        drain(&mut self.counts, cancelled, &label, &mut block, |chunk| {
            counted.feed(chunk)
        })?;
        end(self.counts, cancelled, &label)?;
        counted.finish(first)
    }

    /// Reads the run to its end on the calling thread and returns the final value; see
    /// [`ChangedFilesRun::collect_with`].
    pub fn collect(self) -> Result<ChangedFiles> {
        self.collect_with(|_| {})
    }
}

/// A [`ChangedFiles`] made from the bytes of the two runs, without running `git`: `raw` is the
/// output of the `--raw` run and `numstat` that of the `--numstat` run (`None`: the list of phase
/// one, line counts pending). For tests of code that shows changed files (the details panel),
/// which need lists of every shape (renames, submodules, binary files, thousands of paths) that
/// would be slow or awkward to make in a repository. Not part of the product's API.
#[doc(hidden)]
pub fn changed_files_from_output(raw: &[u8], numstat: Option<&[u8]>) -> Result<ChangedFiles> {
    const LABEL: &str = "git diff-tree";
    let mut parser = RawParser::new(LABEL.to_string());
    parser.feed(raw)?;
    let first = parser.finish()?;
    let Some(numstat) = numstat else {
        return Ok(first);
    };
    if first.counts_known() {
        return Ok(first);
    }
    let mut counted = CountParser::new(LABEL.to_string(), Arc::clone(&first.list));
    counted.feed(numstat)?;
    counted.finish(first)
}

/// Reads `stream` to its end in blocks, feeding each to `feed`.
fn drain(
    stream: &mut GitStream,
    cancelled: &AtomicBool,
    label: &str,
    block: &mut [u8],
    mut feed: impl FnMut(&[u8]) -> Result<()>,
) -> Result<()> {
    loop {
        if cancelled.load(Ordering::SeqCst) {
            return Err(Error::cancelled(label));
        }
        match stream.read(block) {
            Ok(0) => return Ok(()),
            Ok(n) => {
                if let Err(e) = feed(&block[..n]) {
                    return Err(if cancelled.load(Ordering::SeqCst) {
                        Error::cancelled(label)
                    } else {
                        e
                    });
                }
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => {
                return Err(if cancelled.load(Ordering::SeqCst) {
                    Error::cancelled(label)
                } else {
                    Error::git_io(label, &e)
                });
            }
        }
    }
}

/// Reaps a stream whose output has been read: a cancel wins, then a failing exit.
fn end(stream: GitStream, cancelled: &AtomicBool, label: &str) -> Result<()> {
    let finished = stream.finish();
    if cancelled.load(Ordering::SeqCst) {
        return Err(Error::cancelled(label));
    }
    finished
}

/// Lists what `commit` changed against `first_parent` (see the module documentation), to the
/// end, on the calling thread: the final value. Not cancellable and without the early list; use
/// [`ChangedFilesRun`] for those.
pub fn changed_files(
    repo: &Repository,
    commit: ObjectId,
    first_parent: Option<ObjectId>,
) -> Result<ChangedFiles> {
    ChangedFilesRun::start(repo, commit, first_parent)?.collect()
}

/// The first `cap` files `commit` changed against `first_parent`, from the list run alone (no line
/// counts: [`ChangedFiles::counts_known`] is false), on the calling thread. The run is read to
/// its end, but past `cap` files only their statuses are counted: [`ChangedFiles::omitted`] says
/// how many more there were, and the summary counts all of them. So a commit that changed
/// 500,000 files costs `cap` records and paths in memory, not 500,000. No other run is made:
/// this is the list run of [`changed_files`] and nothing more.
pub fn changed_files_capped(
    repo: &Repository,
    commit: ObjectId,
    first_parent: Option<ObjectId>,
    cap: usize,
) -> Result<ChangedFiles> {
    let mut stream = repo.stream(run(commit, first_parent, TreeDiffOutput::Raw, RENAME_LIMIT))?;
    let label = stream.label().to_string();
    let mut parser = RawParser::with_limit(label.clone(), cap);
    let never = AtomicBool::new(false);
    let mut block = vec![0u8; READ_BLOCK];
    drain(&mut stream, &never, &label, &mut block, |chunk| {
        parser.feed(chunk)
    })?;
    end(stream, &never, &label)?;
    parser.finish()
}

/// The typed run of one of the two groups.
fn run(
    commit: ObjectId,
    first_parent: Option<ObjectId>,
    output: TreeDiffOutput,
    rename_limit: u32,
) -> Run<'static> {
    Run::ChangedFiles {
        commit,
        first_parent,
        output,
        rename_limit,
    }
}

// ---- the parsers ---------------------------------------------------------------------------

/// Splits `chunk` into NUL-terminated fields, calling `field` for each; a field cut by the end of
/// the chunk waits in `partial`.
fn split_fields(
    partial: &mut Vec<u8>,
    mut chunk: &[u8],
    mut field: impl FnMut(&[u8]) -> Result<()>,
) -> Result<()> {
    while let Some(end) = chunk.iter().position(|&b| b == 0) {
        let (one, rest) = (&chunk[..end], &chunk[end + 1..]);
        if partial.is_empty() {
            field(one)?;
        } else {
            partial.extend_from_slice(one);
            field(partial)?;
            partial.clear();
        }
        chunk = rest;
    }
    partial.extend_from_slice(chunk);
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RawState {
    /// A record's header.
    Header,
    /// The path of a record.
    Path,
    /// The old path of a rename record.
    OldPath,
    /// The new path of a rename record.
    NewPath,
}

/// Reads the `--raw` output.
struct RawParser {
    label: String,
    state: RawState,
    partial: Vec<u8>,
    /// The old path of a rename until the new one arrives.
    old_path: Vec<u8>,
    paths: Vec<u8>,
    entries: Vec<Entry>,
    summary: ChangeSummary,
    /// The most records kept; the rest are only counted.
    limit: usize,
    omitted: usize,
    /// The record being read is one that is not kept: its paths are dropped.
    skipping: bool,
}

impl RawParser {
    fn new(label: String) -> RawParser {
        RawParser::with_limit(label, usize::MAX)
    }

    fn with_limit(label: String, limit: usize) -> RawParser {
        RawParser {
            label,
            state: RawState::Header,
            partial: Vec::new(),
            old_path: Vec::new(),
            paths: Vec::with_capacity(4096),
            entries: Vec::new(),
            summary: ChangeSummary::default(),
            limit,
            omitted: 0,
            skipping: false,
        }
    }

    fn bad(&self, detail: impl std::fmt::Display) -> Error {
        Error::malformed_output(self.label.as_str(), detail)
    }

    fn feed(&mut self, chunk: &[u8]) -> Result<()> {
        let mut partial = std::mem::take(&mut self.partial);
        let result = split_fields(&mut partial, chunk, |f| self.field(f));
        self.partial = partial;
        result?;
        if self.partial.len() > MAX_FIELD {
            return Err(self.bad("a field is longer than 1 MiB"));
        }
        Ok(())
    }

    /// The list; an empty one is complete (there are no counts to wait for).
    fn finish(mut self) -> Result<ChangedFiles> {
        if !self.partial.is_empty() {
            return Err(self.bad("the output ends in the middle of a field"));
        }
        if self.state != RawState::Header {
            return Err(self.bad("the output ends in the middle of a record"));
        }
        self.paths.shrink_to_fit();
        self.entries.shrink_to_fit();
        let none = self.entries.is_empty() && self.omitted == 0;
        let mut summary = self.summary;
        summary.lines_final = none;
        Ok(ChangedFiles {
            list: Arc::new(FileList {
                paths: self.paths,
                entries: self.entries,
            }),
            counts: none.then(|| Arc::new(Vec::new())),
            summary,
            omitted: self.omitted,
        })
    }

    fn field(&mut self, field: &[u8]) -> Result<()> {
        match self.state {
            RawState::Header => match field.split_first() {
                Some((b':', header)) => self.header(header),
                _ => Err(self.bad("a record that does not start with `:`")),
            },
            RawState::Path if self.skipping => {
                self.skipping = false;
                self.state = RawState::Header;
                Ok(())
            }
            RawState::OldPath if self.skipping => {
                self.state = RawState::NewPath;
                Ok(())
            }
            RawState::NewPath if self.skipping => {
                self.skipping = false;
                self.state = RawState::Header;
                Ok(())
            }
            RawState::Path => {
                self.set_path(field)?;
                self.state = RawState::Header;
                Ok(())
            }
            RawState::OldPath => {
                self.old_path.clear();
                self.old_path.extend_from_slice(field);
                self.state = RawState::NewPath;
                Ok(())
            }
            RawState::NewPath => {
                if self.old_path.is_empty() {
                    return Err(self.bad("a rename with an empty old path"));
                }
                self.set_path(field)?;
                let old = std::mem::take(&mut self.old_path);
                if let Some(entry) = self.entries.last_mut() {
                    entry.old_path_len = old.len() as u32;
                }
                self.paths.extend_from_slice(&old);
                self.old_path = old;
                self.state = RawState::Header;
                Ok(())
            }
        }
    }

    fn header(&mut self, header: &[u8]) -> Result<()> {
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
                )));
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
        if self.entries.len() >= self.limit {
            // Past the cap: counted, not kept.
            self.omitted += 1;
            self.skipping = true;
        } else {
            self.entries.push(Entry {
                old_id,
                new_id,
                path_start: self.paths.len() as u32,
                path_len: 0,
                old_path_len: 0,
                old_mode,
                new_mode,
                status,
                score,
            });
        }
        match status {
            ChangeStatus::Added => self.summary.added += 1,
            ChangeStatus::Modified => self.summary.modified += 1,
            ChangeStatus::Deleted => self.summary.deleted += 1,
            ChangeStatus::Renamed => self.summary.renamed += 1,
            ChangeStatus::TypeChanged => self.summary.type_changed += 1,
        }
        self.state = if renamed {
            RawState::OldPath
        } else {
            RawState::Path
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CountState {
    /// A record's first field.
    Header,
    /// The old path of a rename record.
    OldPath,
    /// The new path of a rename record.
    NewPath,
}

/// Reads the `--numstat` output against the list of the raw run.
struct CountParser {
    label: String,
    state: CountState,
    partial: Vec<u8>,
    list: Arc<FileList>,
    counts: Vec<Count>,
    lines_added: u64,
    lines_removed: u64,
    binary: usize,
}

impl CountParser {
    fn new(label: String, list: Arc<FileList>) -> CountParser {
        let counts = Vec::with_capacity(list.entries.len());
        CountParser {
            label,
            state: CountState::Header,
            partial: Vec::new(),
            list,
            counts,
            lines_added: 0,
            lines_removed: 0,
            binary: 0,
        }
    }

    fn bad(&self, detail: impl std::fmt::Display) -> Error {
        Error::malformed_output(self.label.as_str(), detail)
    }

    fn feed(&mut self, chunk: &[u8]) -> Result<()> {
        let mut partial = std::mem::take(&mut self.partial);
        let result = split_fields(&mut partial, chunk, |f| self.field(f));
        self.partial = partial;
        result?;
        if self.partial.len() > MAX_FIELD {
            return Err(self.bad("a field is longer than 1 MiB"));
        }
        Ok(())
    }

    /// The final value: the list of phase one plus the counts.
    fn finish(self, first: ChangedFiles) -> Result<ChangedFiles> {
        if !self.partial.is_empty() {
            return Err(self.bad("the output ends in the middle of a field"));
        }
        if self.state != CountState::Header || self.counts.len() != self.list.entries.len() {
            return Err(self.bad("fewer line counts than changed files"));
        }
        let mut summary = first.summary;
        summary.lines_final = true;
        summary.lines_added = self.lines_added;
        summary.lines_removed = self.lines_removed;
        summary.binary = self.binary;
        Ok(ChangedFiles {
            list: first.list,
            counts: Some(Arc::new(self.counts)),
            summary,
            omitted: first.omitted,
        })
    }

    /// The record being read: the last one started.
    fn current(&self) -> &Entry {
        &self.list.entries[self.counts.len() - 1]
    }

    fn field(&mut self, field: &[u8]) -> Result<()> {
        match self.state {
            CountState::Header => self.header(field),
            CountState::OldPath => {
                if self.list.old_path(self.current()) != field {
                    return Err(self.bad("a line count names another old path than its file"));
                }
                self.state = CountState::NewPath;
                Ok(())
            }
            CountState::NewPath => {
                if self.list.path(self.current()) != field {
                    return Err(self.bad("a line count names another path than its file"));
                }
                self.state = CountState::Header;
                Ok(())
            }
        }
    }

    /// `<added>\t<removed>\t<path>`; the path is empty for a rename, whose two paths follow as
    /// the next two fields.
    fn header(&mut self, field: &[u8]) -> Result<()> {
        let at = self.counts.len();
        if at >= self.list.entries.len() {
            return Err(self.bad("more line counts than changed files"));
        }
        let mut parts = field.splitn(3, |&b| b == b'\t');
        let (Some(added), Some(removed), Some(path)) = (parts.next(), parts.next(), parts.next())
        else {
            return Err(self.bad("a line count record without its fields"));
        };
        let entry = self.list.entries[at];
        let renamed = entry.status == ChangeStatus::Renamed;
        if renamed != path.is_empty() {
            return Err(self.bad("a line count record that does not fit its file"));
        }
        if !renamed && self.list.path(&entry) != path {
            return Err(self.bad("a line count names another path than its file"));
        }
        let mut count = Count {
            added: 0,
            removed: 0,
            binary: false,
        };
        if added == b"-" && removed == b"-" {
            if !entry.gitlink() {
                count.binary = true;
                self.binary += 1;
            }
        } else {
            let (Some(a), Some(r)) = (parse_number(added), parse_number(removed)) else {
                return Err(self.bad("a line count that is not a number"));
            };
            if !entry.gitlink() {
                count.added = a;
                count.removed = r;
                self.lines_added += u64::from(a);
                self.lines_removed += u64::from(r);
            }
        }
        self.counts.push(count);
        if renamed {
            self.state = CountState::OldPath;
        }
        Ok(())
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
    #[test]
    fn a_list_can_be_made_from_the_bytes_of_the_two_runs() {
        let mut bytes = raw("100644", "100644", "M", &["src/a.rs"]);
        bytes.extend(raw("000000", "100644", "A", &["b.txt"]));
        let first = changed_files_from_output(&bytes, None).unwrap();
        assert_eq!(first.len(), 2);
        assert!(!first.counts_known());
        assert_eq!(first.get(0).unwrap().path(), b"src/a.rs");
        assert_eq!(first.get(0).unwrap().line_counts(), LineCounts::Pending);

        let last =
            changed_files_from_output(&bytes, Some(b"3\t1\tsrc/a.rs\x00-\t-\tb.txt\x00")).unwrap();
        assert!(last.counts_known());
        assert_eq!(
            last.get(0).unwrap().line_counts(),
            LineCounts::Text {
                added: 3,
                removed: 1
            }
        );
        assert_eq!(last.get(1).unwrap().line_counts(), LineCounts::Binary);
        assert!(last.summary().lines_final);
    }

    #[test]
    fn output_that_does_not_parse_is_an_error() {
        assert!(changed_files_from_output(b"garbage", None).is_err());
    }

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

    #[test]
    fn a_list_past_its_limit_counts_the_rest_and_keeps_what_follows_the_renames_intact() {
        // 3,000 records, every third a rename; only the first 100 are kept.
        let mut bytes = Vec::new();
        for n in 0..3_000 {
            if n % 3 == 0 {
                bytes.extend(raw(
                    "100644",
                    "100644",
                    "R090",
                    &[&format!("old{n:04}"), &format!("new{n:04}")],
                ));
            } else {
                bytes.extend(raw("000000", "100644", "A", &[&format!("added{n:04}")]));
            }
        }
        let mut parser = RawParser::with_limit("git diff-tree".to_string(), 100);
        for chunk in bytes.chunks(777) {
            parser.feed(chunk).unwrap();
        }
        let list = parser.finish().unwrap();
        assert_eq!(
            (list.len(), list.omitted(), list.total()),
            (100, 2_900, 3_000)
        );
        assert_eq!(list.summary().renamed, 1_000);
        assert_eq!(list.summary().added, 2_000);
        let kept: Vec<_> = list.iter().collect();
        assert_eq!(kept[0].old_path(), Some(&b"old0000"[..]));
        assert_eq!(kept[0].path(), b"new0000");
        assert_eq!(kept[99].path(), b"new0099");
        assert_eq!(kept[98].path(), b"added0098");
        // The memory is the cap's worth, not the list's.
        let all = {
            let mut parser = RawParser::new("git diff-tree".to_string());
            parser.feed(&bytes).unwrap();
            parser.finish().unwrap()
        };
        assert_eq!(all.omitted(), 0);
        assert!(
            list.retained_bytes() * 10 < all.retained_bytes(),
            "{} against {}",
            list.retained_bytes(),
            all.retained_bytes()
        );
    }

    fn list_bytes() -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(raw("100644", "100644", "M", &["a b.txt"]));
        out.extend(raw("100644", "100644", "R087", &["old\tname", "new\nname"]));
        out.extend(raw("000000", "100644", "A", &["bin"]));
        out
    }

    fn count_bytes() -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(b"3\t1\ta b.txt\0");
        out.extend(b"2\t0\t\0old\tname\0new\nname\0");
        out.extend(b"-\t-\tbin\0");
        out
    }

    fn parse(list: &[u8], counts: &[u8], chunk: usize) -> Result<ChangedFiles> {
        let mut raw = RawParser::new("git diff-tree".into());
        for piece in list.chunks(chunk) {
            raw.feed(piece)?;
        }
        let first = raw.finish()?;
        let mut counted = CountParser::new("git diff-tree".into(), Arc::clone(&first.list));
        for piece in counts.chunks(chunk) {
            counted.feed(piece)?;
        }
        counted.finish(first)
    }

    #[test]
    fn any_chunking_gives_the_same_list() {
        let whole = parse(&list_bytes(), &count_bytes(), 1 << 20).unwrap();
        assert_eq!(whole.len(), 3);
        for chunk in [1, 2, 3, 5, 7, 64] {
            let parts = parse(&list_bytes(), &count_bytes(), chunk).unwrap();
            assert_eq!(parts.list.paths, whole.list.paths, "chunk {chunk}");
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
        assert!(whole.summary.lines_final && whole.counts_known());
    }

    #[test]
    fn the_list_alone_has_pending_counts_and_final_totals_are_not_claimed() {
        let mut raw = RawParser::new("git diff-tree".into());
        raw.feed(&list_bytes()).unwrap();
        let first = raw.finish().unwrap();
        assert!(!first.counts_known() && !first.summary.lines_final);
        assert_eq!(first.get(0).unwrap().line_counts(), LineCounts::Pending);
        assert_eq!(first.summary.renamed, 1);
    }

    #[test]
    fn records_stay_small() {
        assert!(std::mem::size_of::<Entry>() <= 60);
        assert_eq!(std::mem::size_of::<Count>(), 12);
    }

    #[test]
    fn a_field_over_the_limit_is_refused() {
        let mut parser = RawParser::new("git diff-tree".into());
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
