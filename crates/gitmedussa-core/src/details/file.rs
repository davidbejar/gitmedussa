//! File contents for the diff view: "diff this changed file" and "MD5 of this blob".
//!
//! See the module documentation of [`crate::details`] for the threads and the generation rule.

use crate::changes::{ChangeStatus, ChangedFile, LineCounts};
use crate::diff::{FileDiff, Md5Digest};
use crate::error::{Error, Result};
use crate::oid::ObjectId;

use super::Generation;

/// The mode of a submodule entry (a "gitlink").
pub const MODE_SUBMODULE: u32 = 0o160000;

/// "Diff this file": one changed file of a commit, as the changed-file list has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRequest {
    /// The commit the file belongs to (for the caller's bookkeeping; the worker reads only the
    /// blobs).
    pub commit: ObjectId,
    /// The path, bytes as Git has them (for the caller's bookkeeping).
    pub path: Box<[u8]>,
    /// How the file changed.
    pub status: ChangeStatus,
    /// The blob before the commit; `None` for an added file.
    pub old_blob: Option<ObjectId>,
    /// The blob after the commit; `None` for a deleted file.
    pub new_blob: Option<ObjectId>,
    /// The mode before the commit; 0 for an added file.
    pub old_mode: u32,
    /// The mode after the commit; 0 for a deleted file.
    pub new_mode: u32,
    /// The line counts as the list has them: [`LineCounts::Binary`] or [`LineCounts::Text`] are
    /// final and trusted (a binary file is not read at all); [`LineCounts::Pending`] means the
    /// content is looked at.
    pub counts: LineCounts,
    /// Compare lines ignoring whitespace (`git diff -w`).
    pub ignore_whitespace: bool,
    /// "Load anyway": skip the size and line limits.
    pub force: bool,
}

impl FileRequest {
    /// The request for one file of the changed-file list of `commit`, without ignoring
    /// whitespace and within the limits.
    pub fn new(commit: ObjectId, file: &ChangedFile<'_>) -> FileRequest {
        FileRequest {
            commit,
            path: file.path().into(),
            status: file.status(),
            old_blob: file.old_blob(),
            new_blob: file.new_blob(),
            old_mode: file.old_mode(),
            new_mode: file.new_mode(),
            counts: file.line_counts(),
            ignore_whitespace: false,
            force: false,
        }
    }
}

/// Why a file shows no difference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnchangedReason {
    /// Both sides are the same blob (a mode-only change): nothing was read.
    SameBlob,
    /// The contents differ only in whitespace, and whitespace is ignored.
    Whitespace,
}

/// A computed text diff and the two contents it was computed from. [`FileDiff`] holds no text:
/// its accessors take these buffers.
#[derive(Debug)]
pub struct TextDiff {
    /// The diff, computed with the default context ([`FileDiff::set_context`] changes it).
    pub diff: FileDiff,
    /// The old content; empty when there is no old side ([`FileDiff::status`] tells).
    pub old: Vec<u8>,
    /// The new content; empty when there is no new side.
    pub new: Vec<u8>,
}

/// What a file request ends with: exactly one per request that is not superseded.
#[derive(Debug)]
pub enum DiffOutcome {
    /// The text diff.
    Text(Box<TextDiff>),
    /// Nothing to show; see the reason.
    Unchanged(UnchangedReason),
    /// A binary file: sizes only (`None` for an absent side).
    Binary {
        /// The old size in bytes.
        old_size: Option<u64>,
        /// The new size in bytes.
        new_size: Option<u64>,
    },
    /// Over the size or line limit: not computed.
    TooLarge {
        /// The old size in bytes.
        old_size: Option<u64>,
        /// The new size in bytes.
        new_size: Option<u64>,
        /// The lines of both sides together, when they were counted (over the line limit).
        lines: Option<u64>,
        /// Whether "Load anyway" can help: `false` when a side is too large for the diff engine
        /// at all.
        forcible: bool,
    },
    /// A submodule entry: two commit ids of another repository.
    Submodule {
        /// The old commit of the submodule.
        old: Option<ObjectId>,
        /// The new commit of the submodule.
        new: Option<ObjectId>,
    },
    /// A blob is not in the repository (a shallow or partial clone): show nothing loud.
    Missing,
    /// Git failed. Never [`Error::Cancelled`].
    Failed(Error),
}

/// One reply about file contents.
#[derive(Debug)]
pub enum FileReply {
    /// The answer to [`DetailsWorker::request_file`](super::DetailsWorker::request_file).
    Diff(DiffOutcome),
    /// The answer to [`DetailsWorker::request_md5`](super::DetailsWorker::request_md5): the
    /// digest, `None` if the repository has no such blob.
    Md5 {
        /// The blob asked about.
        blob: ObjectId,
        /// Its MD5.
        digest: Result<Option<Md5Digest>>,
    },
}

/// A file reply and the generation of the file request it belongs to.
#[derive(Debug)]
pub struct FileEvent {
    /// The generation of the file request ([`DetailsWorker::request_file`](super::DetailsWorker::request_file)).
    pub generation: Generation,
    /// The reply.
    pub reply: FileReply,
}

/// The decision from the sizes alone (`None` for an absent side), before any content is read:
/// `Some` answers the request, `None` means read the contents. Stub.
pub(super) fn decide_from_sizes(
    request: &FileRequest,
    old_size: Option<u64>,
    new_size: Option<u64>,
) -> Option<DiffOutcome> {
    let _ = (request, old_size, new_size);
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::{DEFAULT_MAX_BYTES, MAX_SIDE_BYTES};

    fn request(counts: LineCounts, force: bool) -> FileRequest {
        FileRequest {
            commit: ObjectId::from_bytes([1; 20]),
            path: b"f".as_slice().into(),
            status: ChangeStatus::Modified,
            old_blob: Some(ObjectId::from_bytes([2; 20])),
            new_blob: Some(ObjectId::from_bytes([3; 20])),
            old_mode: 0o100644,
            new_mode: 0o100644,
            counts,
            ignore_whitespace: false,
            force,
        }
    }

    const TEXT: LineCounts = LineCounts::Text {
        added: 1,
        removed: 1,
    };

    #[test]
    fn within_the_byte_limit_the_contents_are_read() {
        let half = DEFAULT_MAX_BYTES / 2;
        assert!(decide_from_sizes(&request(TEXT, false), Some(half), Some(half)).is_none());
        assert!(decide_from_sizes(&request(LineCounts::Pending, false), None, Some(10)).is_none());
    }

    #[test]
    fn over_the_byte_limit_is_too_large_unless_forced() {
        let half = DEFAULT_MAX_BYTES / 2;
        let outcome = decide_from_sizes(&request(TEXT, false), Some(half), Some(half + 1));
        assert!(
            matches!(
                outcome,
                Some(DiffOutcome::TooLarge {
                    old_size: Some(o),
                    new_size: Some(n),
                    lines: None,
                    forcible: true,
                }) if o == half && n == half + 1
            ),
            "{outcome:?}"
        );
        assert!(decide_from_sizes(&request(TEXT, true), Some(half), Some(half + 1)).is_none());
    }

    #[test]
    fn a_binary_hint_answers_from_the_sizes_even_over_the_limit_and_when_forced() {
        for force in [false, true] {
            let outcome = decide_from_sizes(
                &request(LineCounts::Binary, force),
                None,
                Some(50 * 1024 * 1024),
            );
            assert!(
                matches!(
                    outcome,
                    Some(DiffOutcome::Binary {
                        old_size: None,
                        new_size: Some(n)
                    }) if n == 50 * 1024 * 1024
                ),
                "{outcome:?}"
            );
        }
    }

    #[test]
    fn a_side_the_engine_cannot_hold_is_too_large_even_when_forced() {
        let huge = MAX_SIDE_BYTES as u64 + 1;
        let outcome = decide_from_sizes(&request(TEXT, true), Some(1), Some(huge));
        assert!(
            matches!(
                outcome,
                Some(DiffOutcome::TooLarge {
                    forcible: false,
                    ..
                })
            ),
            "{outcome:?}"
        );
    }
}
