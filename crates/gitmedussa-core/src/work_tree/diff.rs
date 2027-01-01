//! The diff of one file of the work tree: staged, unstaged or untracked.

use crate::changes::{ChangeStatus, LineCounts};
use crate::details::{
    ComputeJob, DiffOutcome, FileRequest, MODE_SUBMODULE, UnchangedReason, compute,
    decide_from_lines, decide_from_sizes, diff_blobs,
};
use crate::diff::{DEFAULT_MAX_BYTES, MAX_SIDE_BYTES, count_lines, is_binary};
use crate::error::{Error, Result};
use crate::git::{Attribute, ConversionConfig, ObjectKind, ObjectRead, ObjectReader, Repository};
use crate::oid::ObjectId;

use super::attrs::{AttrValue, check_attrs};
use super::disk::{Bounded, OnDisk, link_target, look, open_regular, read_bounded};
use super::eol::{conversion, to_git};
use super::status::StatusEntry;

/// Which list a file to diff comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkTreeSide {
    /// The index against `HEAD`: two blobs.
    Staged,
    /// The file on disk against the index (for a conflict, against "ours").
    Unstaged,
    /// A file Git does not track: all of it is added.
    Untracked,
}

/// "Diff this file of the work tree". Make it from a status entry with
/// [`WorkTreeFileRequest::staged`], [`WorkTreeFileRequest::unstaged`] or
/// [`WorkTreeFileRequest::untracked`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkTreeFileRequest {
    /// Which list the file is in.
    pub side: WorkTreeSide,
    /// The path, bytes as Git has them, relative to the top of the work tree.
    pub path: Box<[u8]>,
    /// The blob on the old side (`HEAD` for staged, the index or "ours" for unstaged); `None`
    /// when there is none.
    pub old_blob: Option<ObjectId>,
    /// The mode on the old side; 0 when there is none.
    pub old_mode: u32,
    /// The blob on the new side of a staged file; `None` otherwise (the new side of an unstaged
    /// or untracked file is the file on disk).
    pub new_blob: Option<ObjectId>,
    /// The mode on the new side; 0 when there is none (deleted).
    pub new_mode: u32,
    /// Compare lines ignoring whitespace (`git diff -w`).
    pub ignore_whitespace: bool,
    /// "Load anyway": skip the size and line limits.
    pub force: bool,
}

impl WorkTreeFileRequest {
    /// The staged diff of `entry` (from [`WorkTreeStatus::staged`](super::WorkTreeStatus::staged)).
    pub fn staged(entry: &StatusEntry<'_>) -> WorkTreeFileRequest {
        WorkTreeFileRequest {
            side: WorkTreeSide::Staged,
            path: entry.path().into(),
            old_blob: entry.old_blob(),
            old_mode: entry.old_mode(),
            new_blob: entry.new_blob(),
            new_mode: entry.new_mode(),
            ignore_whitespace: false,
            force: false,
        }
    }

    /// The unstaged diff of `entry` (from
    /// [`WorkTreeStatus::unstaged`](super::WorkTreeStatus::unstaged)).
    pub fn unstaged(entry: &StatusEntry<'_>) -> WorkTreeFileRequest {
        WorkTreeFileRequest {
            side: WorkTreeSide::Unstaged,
            path: entry.path().into(),
            old_blob: entry.old_blob(),
            old_mode: entry.old_mode(),
            new_blob: None,
            new_mode: entry.new_mode(),
            ignore_whitespace: false,
            force: false,
        }
    }

    /// An untracked file (not a folder: list a folder with
    /// [`untracked_files`](super::untracked_files)).
    pub fn untracked(path: &[u8]) -> WorkTreeFileRequest {
        WorkTreeFileRequest {
            side: WorkTreeSide::Untracked,
            path: path.into(),
            old_blob: None,
            old_mode: 0,
            new_blob: None,
            new_mode: 0o100644,
            ignore_whitespace: false,
            force: false,
        }
    }
}

/// What a working-tree diff ends with.
#[derive(Debug)]
pub enum WorkTreeDiff {
    /// A diff in the model of a commit's file diff, with the same limits and "too large" rule.
    Diff(DiffOutcome),
    /// The file's `filter` attribute names a filter driver with a clean or process program (Git
    /// LFS, for example): the file cannot be compared without running it, so it is not. The
    /// diff area says the diff is not available because the file uses a filter.
    UsesFilter,
    /// The file's `working-tree-encoding` attribute asks Git to convert it from another
    /// encoding; gitMedussa does not convert it, so it shows no diff.
    UsesEncoding,
    /// The repository has no work tree gitMedussa reads (see
    /// [`Repository::readable_work_tree`]).
    NoWorkTree,
    /// The request expects a file on disk (an unstaged change that is not a deletion, or an
    /// untracked file) and there is none: it was deleted since the status was read, or a
    /// folder, a named pipe or a symlinked folder on the way is there instead. Read the status
    /// again.
    NotOnDisk,
}

/// The diff of one file of the work tree. Blocks the calling thread; call it off the UI thread.
///
/// - **Staged**: the two blobs through `reader`, exactly as a commit's file diff.
/// - **Unstaged and untracked**: the old side (the index blob, or "ours" for a conflict) through
///   `reader`, the new side read from disk by gitMedussa: a regular file within the limits, never
///   through a symlink, never a named pipe; a symlink's target; nothing for a deletion (a
///   request whose new mode is 0). A request that expects a file finds none:
///   [`WorkTreeDiff::NotOnDisk`]. The file's bytes are converted as Git converts them on the
///   way into the index (line endings, `ident`; see `eol.rs`), so the diff is the one
///   `git diff` shows. A file that uses a filter
///   driver with a clean or process program is [`WorkTreeDiff::UsesFilter`], one with a
///   `working-tree-encoding` other than UTF-8 is [`WorkTreeDiff::UsesEncoding`]: nothing is
///   run for them. A submodule is [`DiffOutcome::Submodule`] with the recorded commit and no new
///   one (the commit checked out in it is not read).
///
/// Runs, besides the object reader: for unstaged and untracked files,
/// `git config -z --includes --get-regexp ^(filter\..+|core\.autocrlf)$` and
/// `git check-attr -z --stdin filter working-tree-encoding text crlf eol ident`.
///
/// The limits are those of a commit's file diff (`force` lifts the soft ones). The file is read
/// once, at most to the limit plus one byte, so a file that grows while it is read is cut there
/// and reported as too large; one that shrinks or changes gives what was read.
///
/// If the reader is cancelled from another thread, the answer is
/// [`DiffOutcome::Failed`] with [`Error::Cancelled`].
///
/// **One reader for each call.** A ticket already on the reader
/// ([`ObjectReader::set_ticket`]) is kept: a caller that takes one before the call makes a
/// cancel that comes while the runs above are still going refuse the reads that follow. With
/// none, the diff takes the mark itself, and the reader keeps it. Either way the reader refuses
/// every request that comes after a later cancel, so a reader that is reused after a cancel
/// refuses the next diff too. Make a reader for each call.
pub fn work_tree_diff(
    repo: &Repository,
    reader: &mut ObjectReader,
    request: &WorkTreeFileRequest,
) -> WorkTreeDiff {
    let result = match request.side {
        WorkTreeSide::Staged => Ok(WorkTreeDiff::Diff(staged(reader, request))),
        WorkTreeSide::Unstaged | WorkTreeSide::Untracked => on_disk(repo, reader, request),
    };
    result.unwrap_or_else(|error| WorkTreeDiff::Diff(DiffOutcome::Failed(error)))
}

/// The commit-diff request with the same sides; its commit is not used.
fn file_request(request: &WorkTreeFileRequest, new_blob: Option<ObjectId>) -> FileRequest {
    let status = match (request.old_mode, request.new_mode) {
        (0, _) => ChangeStatus::Added,
        (_, 0) => ChangeStatus::Deleted,
        _ => ChangeStatus::Modified,
    };
    FileRequest {
        commit: ObjectId::from_bytes([0; 20]),
        path: request.path.clone(),
        status,
        old_blob: request.old_blob,
        new_blob,
        old_mode: request.old_mode,
        new_mode: request.new_mode,
        counts: LineCounts::Pending,
        ignore_whitespace: request.ignore_whitespace,
        force: request.force,
    }
}

fn staged(reader: &mut ObjectReader, request: &WorkTreeFileRequest) -> DiffOutcome {
    diff_blobs(reader, &file_request(request, request.new_blob))
}

/// The words for errors of the reads from disk.
const COMMAND: &str = "read a working file";

/// The attributes read for a working file, in this order.
const ATTRIBUTES: [Attribute; 6] = [
    Attribute::Filter,
    Attribute::WorkingTreeEncoding,
    Attribute::Text,
    Attribute::Crlf,
    Attribute::Eol,
    Attribute::Ident,
];

fn on_disk(
    repo: &Repository,
    reader: &mut ObjectReader,
    request: &WorkTreeFileRequest,
) -> Result<WorkTreeDiff> {
    let Some(top) = repo.readable_work_tree() else {
        return Ok(WorkTreeDiff::NoWorkTree);
    };
    if request.old_mode == MODE_SUBMODULE || request.new_mode == MODE_SUBMODULE {
        return Ok(WorkTreeDiff::Diff(DiffOutcome::Submodule {
            old: request.old_blob,
            new: None,
        }));
    }
    let config = ConversionConfig::read(repo)?;
    let mut attrs = check_attrs(repo, &ATTRIBUTES, &[&request.path])?;
    let [filter, encoding, text, crlf, eol, ident]: [AttrValue; 6] = attrs
        .pop()
        .and_then(|values| values.try_into().ok())
        .ok_or_else(|| Error::malformed_output("git check-attr", "no answer"))?;
    let uses_filter = filter
        .value()
        .and_then(|name| config.driver(name))
        .is_some_and(|driver| driver.converts_on_the_way_in());
    if uses_filter {
        return Ok(WorkTreeDiff::UsesFilter);
    }
    if uses_encoding(&encoding) {
        return Ok(WorkTreeDiff::UsesEncoding);
    }
    let conversion = conversion(&text, &crlf, &eol, &ident, config.autocrlf());
    let old_blob = match request.side {
        WorkTreeSide::Untracked => None,
        _ => request.old_blob.filter(|_| request.old_mode != 0),
    };
    let proxy = file_request(request, None);
    // A caller that stops the read while the runs above are going has no request in flight to
    // cancel: the ticket it gave before the call is kept, so that its cancel refuses the reads
    // below. Without one, the mark is taken here.
    if !reader.has_ticket() {
        let canceller = reader.canceller();
        reader.set_ticket(canceller.ticket());
    }

    // Sizes first: the object header and `lstat`.
    let old_size = match old_blob {
        None => None,
        Some(id) => match reader.info(id) {
            Ok(None) => return Ok(WorkTreeDiff::Diff(DiffOutcome::Missing)),
            Ok(Some(info)) if info.kind != ObjectKind::Blob => {
                return Err(Error::malformed_output(
                    "git cat-file --batch",
                    format!("{} is a {}, not a blob", id.short_hex(7), info.kind),
                ));
            }
            Ok(Some(info)) => Some(info.size),
            Err(e) => return Err(e),
        },
    };
    // A deletion has no new side, whatever is on disk now. Any other request needs a file or a
    // symlink there.
    let expects_file = request.new_mode != 0;
    let disk = if expects_file {
        look(top, &request.path).map_err(|e| Error::git_io(COMMAND, &e))?
    } else {
        OnDisk::Absent
    };
    if expects_file && matches!(disk, OnDisk::Absent | OnDisk::Folder | OnDisk::Other) {
        return Ok(WorkTreeDiff::NotOnDisk);
    }
    let new_size = match &disk {
        OnDisk::File(_, meta) => Some(meta.len()),
        OnDisk::Symlink(_, meta) => Some(meta.len()),
        OnDisk::Absent | OnDisk::Folder | OnDisk::Other => None,
    };
    if let Some(outcome) = decide_from_sizes(&proxy, old_size, new_size) {
        return Ok(WorkTreeDiff::Diff(outcome));
    }

    // Then the contents.
    let old = match old_blob {
        None => None,
        Some(id) => match reader.read(id, old_size.unwrap_or(0))? {
            ObjectRead::Found { data, .. } => Some(data),
            ObjectRead::Missing => return Ok(WorkTreeDiff::Diff(DiffOutcome::Missing)),
            ObjectRead::TooLarge(_) => {
                return Err(Error::malformed_output(
                    "git cat-file --batch",
                    "the blob grew between two reads",
                ));
            }
        },
    };
    let cap = if request.force {
        MAX_SIDE_BYTES as u64
    } else {
        DEFAULT_MAX_BYTES
    };
    // Git converts regular files only; a symlink's target is stored as it is.
    let regular = matches!(disk, OnDisk::File(..));
    let new = match disk {
        OnDisk::File(path, _) => match read_file(&path, cap)? {
            Some(Bounded::Data(data)) => Some(data),
            Some(Bounded::TooLarge) => {
                return Ok(WorkTreeDiff::Diff(DiffOutcome::TooLarge {
                    old_size,
                    new_size,
                    lines: None,
                    forcible: !request.force,
                }));
            }
            // Gone, or no longer a regular file, between the look and the open.
            None => return Ok(WorkTreeDiff::NotOnDisk),
        },
        OnDisk::Symlink(path, _) => {
            Some(link_target(&path).map_err(|e| Error::git_io(COMMAND, &e))?)
        }
        OnDisk::Absent | OnDisk::Folder | OnDisk::Other => None,
    };
    let new_size = new.as_ref().map(|d| d.len() as u64);
    if let Some(outcome) = decide_from_sizes(&proxy, old_size, new_size) {
        return Ok(WorkTreeDiff::Diff(outcome));
    }
    if old.as_deref().is_some_and(is_binary) || new.as_deref().is_some_and(is_binary) {
        return Ok(WorkTreeDiff::Diff(DiffOutcome::Binary {
            old_size,
            new_size,
        }));
    }
    let new = match new {
        Some(data) if regular => Some(to_git(data, conversion, old.as_deref())),
        new => new,
    };
    if old.is_some() && old == new {
        return Ok(WorkTreeDiff::Diff(DiffOutcome::Unchanged(
            UnchangedReason::SameBlob,
        )));
    }
    let lines = old.as_deref().map_or(0, count_lines) + new.as_deref().map_or(0, count_lines);
    if let Some(outcome) = decide_from_lines(&proxy, old_size, new_size, lines) {
        return Ok(WorkTreeDiff::Diff(outcome));
    }
    Ok(WorkTreeDiff::Diff(compute(ComputeJob::new(
        old,
        new,
        request.ignore_whitespace,
    ))))
}

/// A `working-tree-encoding` Git would convert from: any value but UTF-8 (`same_encoding` in
/// Git's `utf8.c` treats `UTF-8` and `UTF8` alike, in any case). Set or unset without a value,
/// Git refuses the file; it is not compared either.
pub(crate) fn uses_encoding(value: &AttrValue) -> bool {
    match value {
        AttrValue::Unspecified => false,
        AttrValue::Value(v) if v.is_empty() => false,
        AttrValue::Value(v) => {
            !(v.eq_ignore_ascii_case(b"utf-8") || v.eq_ignore_ascii_case(b"utf8"))
        }
        AttrValue::Set | AttrValue::Unset => true,
    }
}

/// Reads a regular file up to `cap` bytes. `None` when it is gone (or no longer a regular file)
/// by the time it is opened: Git would see it as deleted.
fn read_file(path: &std::path::Path, cap: u64) -> Result<Option<Bounded>> {
    let file = match open_regular(path) {
        Ok(file) => file,
        Err(e)
            if matches!(
                e.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::InvalidInput
            ) =>
        {
            return Ok(None);
        }
        Err(e) => return Err(Error::git_io(COMMAND, &e)),
    };
    read_bounded(file, cap)
        .map(Some)
        .map_err(|e| Error::git_io(COMMAND, &e))
}
