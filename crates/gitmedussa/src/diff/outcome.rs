//! What the file pipeline answers, turned into what the diff view shows: one [`DiffDocument`]
//! per [`DiffOutcome`], and an [`Md5State`] per MD5 answer. Pure functions, no GPUI.
//!
//! Nothing is copied: the two contents of a text diff move into the document's shared buffers
//! (`Arc::new` of a `Vec` takes the vector's buffer as it is).

use super::messages;
use super::model::{
    BinaryDiff, BinarySide, ChangeStatus, DiffBody, DiffDocument, DiffHeader, Md5State,
    SubmoduleDiff, TextDiff, TooLargeDiff, UnchangedReason,
};
use gitmedussa_core::diff::{DiffOptions, Exceeded, Md5Digest, SizeLimit};
use gitmedussa_core::{
    DiffOutcome, FileRequest, LineCounts, ObjectId, WorkTreeDiff, WorkTreeFileRequest,
};
use gpui::SharedString;
use std::sync::Arc;

/// The status of the header for a status of the changed-file list.
pub fn status_of(status: gitmedussa_core::ChangeStatus) -> ChangeStatus {
    use gitmedussa_core::ChangeStatus as Core;
    match status {
        Core::Added => ChangeStatus::Added,
        Core::Modified => ChangeStatus::Modified,
        Core::Deleted => ChangeStatus::Deleted,
        Core::Renamed => ChangeStatus::Renamed,
        Core::TypeChanged => ChangeStatus::TypeChanged,
    }
}

fn lossy(bytes: &[u8]) -> SharedString {
    String::from_utf8_lossy(bytes).into_owned().into()
}

/// The header of a file: its path (bytes shown lossily), where a rename came from, and how it
/// changed. No line counts: a text diff brings its own.
pub fn header_for(
    path: &[u8],
    old_path: Option<&[u8]>,
    status: gitmedussa_core::ChangeStatus,
) -> DiffHeader {
    let header = DiffHeader::new(lossy(path), status_of(status));
    match old_path {
        Some(old) => header.with_old_path(lossy(old)),
        None => header,
    }
}

/// A mode as Git writes it (`100644`).
fn mode_text(mode: u32) -> SharedString {
    format!("{mode:06o}").into()
}

/// The two modes when both sides exist and they differ.
fn mode_change(request: &FileRequest) -> Option<(SharedString, SharedString)> {
    (request.old_mode != 0 && request.new_mode != 0 && request.old_mode != request.new_mode)
        .then(|| (mode_text(request.old_mode), mode_text(request.new_mode)))
}

/// A blob id that names a real side: not absent, not the all-zero id of a side that does not
/// exist (the rule of the pipeline's own reads).
fn real_blob(id: Option<ObjectId>, mode: u32) -> Option<ObjectId> {
    id.filter(|id| mode != 0 && id.as_bytes() != &[0; 20])
}

/// The document for `outcome`, the answer to `request`, under `header`.
pub fn document_for(
    header: DiffHeader,
    request: &FileRequest,
    outcome: DiffOutcome,
) -> DiffDocument {
    let body = match outcome {
        DiffOutcome::Text(text) => {
            let gitmedussa_core::TextDiff { diff, old, new } = *text;
            let options = DiffOptions {
                ignore_whitespace: request.ignore_whitespace,
                ..DiffOptions::default()
            };
            let text = TextDiff::new(Arc::new(old), Arc::new(new), Arc::new(diff), options);
            return DiffDocument::text(header, text);
        }
        DiffOutcome::Unchanged(gitmedussa_core::UnchangedReason::SameBlob) => {
            DiffBody::Unchanged(match mode_change(request) {
                Some((old, new)) => UnchangedReason::ModeChanged { old, new },
                None if request.status == gitmedussa_core::ChangeStatus::Renamed => {
                    UnchangedReason::Renamed
                }
                None => UnchangedReason::Same,
            })
        }
        DiffOutcome::Unchanged(gitmedussa_core::UnchangedReason::Whitespace) => {
            DiffBody::Unchanged(UnchangedReason::Whitespace {
                mode: mode_change(request),
            })
        }
        DiffOutcome::Binary { old_size, new_size } => {
            let side = |size: Option<u64>, blob| {
                size.map(|size| BinarySide {
                    size,
                    blob,
                    md5: Md5State::NotComputed,
                })
            };
            DiffBody::Binary(BinaryDiff {
                old: side(old_size, real_blob(request.old_blob, request.old_mode)),
                new: side(new_size, real_blob(request.new_blob, request.new_mode)),
            })
        }
        DiffOutcome::TooLarge {
            old_size,
            new_size,
            lines,
            forcible,
        } => DiffBody::TooLarge(TooLargeDiff {
            old_size,
            new_size,
            old_lines: None,
            new_lines: None,
            limit: SizeLimit::default(),
            exceeded: if lines.is_some() {
                Exceeded::Lines
            } else {
                Exceeded::Bytes
            },
            lines,
            forcible,
        }),
        DiffOutcome::Submodule { old, new } => DiffBody::Submodule(SubmoduleDiff { old, new }),
        DiffOutcome::Missing => DiffBody::Missing,
        DiffOutcome::Failed(error) => DiffBody::Error(error.to_string().into()),
    };
    DiffDocument::new(header, body)
}

/// The commit-diff request with the sides of a working-tree request, for [`document_for`]. Its
/// commit is not used.
fn file_request_of(
    request: &WorkTreeFileRequest,
    status: gitmedussa_core::ChangeStatus,
) -> FileRequest {
    FileRequest {
        commit: ObjectId::from_bytes([0; 20]),
        path: request.path.clone(),
        status,
        old_blob: request.old_blob,
        new_blob: request.new_blob,
        old_mode: request.old_mode,
        new_mode: request.new_mode,
        counts: LineCounts::Pending,
        ignore_whitespace: request.ignore_whitespace,
        force: request.force,
    }
}

/// The document for the answer `diff` to the working-tree `request` of a file that `status` says
/// changed. A diff is shown as a commit's is; a file that needs a program the repository names, or
/// that is gone, or a repository with no working folder, shows a quiet "not available" line.
pub fn work_tree_document(
    header: DiffHeader,
    request: &WorkTreeFileRequest,
    status: gitmedussa_core::ChangeStatus,
    diff: WorkTreeDiff,
) -> DiffDocument {
    let unavailable =
        |line: &'static str| DiffDocument::new(header.clone(), DiffBody::Unavailable(line.into()));
    match diff {
        WorkTreeDiff::Diff(outcome) => {
            document_for(header, &file_request_of(request, status), outcome)
        }
        WorkTreeDiff::UsesFilter => unavailable(messages::USES_FILTER_LINE),
        WorkTreeDiff::UsesEncoding => unavailable(messages::USES_ENCODING_LINE),
        WorkTreeDiff::NoWorkTree => unavailable(messages::NO_WORK_TREE_LINE),
        WorkTreeDiff::NotOnDisk => unavailable(messages::NOT_ON_DISK_LINE),
    }
}

/// The MD5 state for an answer of the pipeline.
pub fn md5_state(digest: gitmedussa_core::Result<Option<Md5Digest>>) -> Md5State {
    match digest {
        Ok(Some(digest)) => Md5State::Digest(digest),
        Ok(None) => Md5State::Failed("This blob is not in this repository.".into()),
        Err(error) => Md5State::Failed(error.to_string().into()),
    }
}

/// The MD5 state when the pipeline would not take the request (nothing was queued): the button
/// comes back with the reason, never a spinner that waits for nothing.
pub fn md5_not_queued() -> Md5State {
    Md5State::Failed("It could not be asked for just now.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitmedussa_core::diff::Context;
    use gitmedussa_core::{changed_files_from_output, ChangedFiles, Error, FileDiff, LineCounts};

    fn id(n: u8) -> ObjectId {
        ObjectId::from_bytes([n; 20])
    }

    fn list(raw: &str) -> ChangedFiles {
        changed_files_from_output(raw.as_bytes(), None).unwrap()
    }

    fn request_of(raw: &str) -> FileRequest {
        let files = list(raw);
        FileRequest::new(id(9), &files.get(0).unwrap())
    }

    fn modified() -> FileRequest {
        request_of(&format!(
            ":100644 100644 {} {} M\0src/lib.rs\0",
            "1".repeat(40),
            "2".repeat(40)
        ))
    }

    fn header() -> DiffHeader {
        DiffHeader::new("src/lib.rs", ChangeStatus::Modified)
    }

    fn core_text(old: &str, new: &str, ignore_whitespace: bool) -> gitmedussa_core::TextDiff {
        let options = DiffOptions {
            ignore_whitespace,
            ..DiffOptions::default()
        };
        gitmedussa_core::TextDiff {
            diff: FileDiff::compute(Some(old.as_bytes()), Some(new.as_bytes()), options).unwrap(),
            old: old.as_bytes().to_vec(),
            new: new.as_bytes().to_vec(),
        }
    }

    #[test]
    fn statuses_map_one_to_one() {
        use gitmedussa_core::ChangeStatus as Core;
        assert_eq!(status_of(Core::Added), ChangeStatus::Added);
        assert_eq!(status_of(Core::Modified), ChangeStatus::Modified);
        assert_eq!(status_of(Core::Deleted), ChangeStatus::Deleted);
        assert_eq!(status_of(Core::Renamed), ChangeStatus::Renamed);
        assert_eq!(status_of(Core::TypeChanged), ChangeStatus::TypeChanged);
    }

    #[test]
    fn a_header_shows_the_path_lossily_and_a_rename_with_where_it_came_from() {
        let plain = header_for(b"src/lib.rs", None, gitmedussa_core::ChangeStatus::Modified);
        assert_eq!(plain.path.as_ref(), "src/lib.rs");
        assert_eq!(plain.old_path, None);
        assert_eq!(plain.stats, None);
        let renamed = header_for(
            b"src/caf\xe9.rs",
            Some(b"src/old.rs"),
            gitmedussa_core::ChangeStatus::Renamed,
        );
        assert_eq!(renamed.path.as_ref(), "src/caf\u{fffd}.rs");
        assert_eq!(renamed.old_path.as_deref(), Some("src/old.rs"));
        assert_eq!(renamed.status, ChangeStatus::Renamed);
    }

    #[test]
    fn a_text_outcome_moves_its_contents_into_the_document_without_a_copy() {
        let text = core_text("a\nb\nc\n", "a\nB\nc\nd\n", false);
        let (old_at, new_at) = (text.old.as_ptr(), text.new.as_ptr());
        let doc = document_for(header(), &modified(), DiffOutcome::Text(Box::new(text)));
        let DiffBody::Text(shown) = &doc.body else {
            panic!("a text body: {:?}", doc.body)
        };
        assert_eq!(shown.old().as_ptr(), old_at, "the old buffer was copied");
        assert_eq!(
            shown.new_bytes().as_ptr(),
            new_at,
            "the new buffer was copied"
        );
        assert_eq!(shown.old(), b"a\nb\nc\n");
        assert_eq!(shown.options().context, Context::Lines(3));
        assert!(!shown.options().ignore_whitespace);
        let stats = doc.header.stats.expect("the counts come from the diff");
        assert_eq!((stats.added, stats.removed), (2, 1));
        assert_eq!(doc.header.path.as_ref(), "src/lib.rs");
    }

    #[test]
    fn a_text_outcome_keeps_the_whitespace_option_of_the_request_it_answers() {
        let mut request = modified();
        request.ignore_whitespace = true;
        let doc = document_for(
            header(),
            &request,
            DiffOutcome::Text(Box::new(core_text("a b\nx\n", "a  b\ny\n", true))),
        );
        let DiffBody::Text(shown) = &doc.body else {
            panic!()
        };
        assert!(shown.options().ignore_whitespace);
    }

    fn unchanged(request: &FileRequest, reason: gitmedussa_core::UnchangedReason) -> DiffBody {
        document_for(header(), request, DiffOutcome::Unchanged(reason)).body
    }

    #[test]
    fn the_same_blob_is_a_mode_change_a_rename_or_just_the_same() {
        let mode = request_of(&format!(
            ":100644 100755 {} {} M\0run.sh\0",
            "1".repeat(40),
            "1".repeat(40)
        ));
        assert!(matches!(
            unchanged(&mode, gitmedussa_core::UnchangedReason::SameBlob),
            DiffBody::Unchanged(UnchangedReason::ModeChanged { old, new })
                if old.as_ref() == "100644" && new.as_ref() == "100755"
        ));
        let renamed = request_of(&format!(
            ":100644 100644 {} {} R100\0old.rs\0new.rs\0",
            "1".repeat(40),
            "1".repeat(40)
        ));
        assert!(matches!(
            unchanged(&renamed, gitmedussa_core::UnchangedReason::SameBlob),
            DiffBody::Unchanged(UnchangedReason::Renamed)
        ));
        let mut same = modified();
        same.new_blob = same.old_blob;
        assert!(matches!(
            unchanged(&same, gitmedussa_core::UnchangedReason::SameBlob),
            DiffBody::Unchanged(UnchangedReason::Same)
        ));
    }

    #[test]
    fn equal_ignoring_whitespace_mentions_a_mode_change_when_there_is_one() {
        assert!(matches!(
            unchanged(&modified(), gitmedussa_core::UnchangedReason::Whitespace),
            DiffBody::Unchanged(UnchangedReason::Whitespace { mode: None })
        ));
        let mut mode = modified();
        mode.new_mode = 0o100755;
        assert!(matches!(
            unchanged(&mode, gitmedussa_core::UnchangedReason::Whitespace),
            DiffBody::Unchanged(UnchangedReason::Whitespace { mode: Some((old, new)) })
                if old.as_ref() == "100644" && new.as_ref() == "100755"
        ));
    }

    #[test]
    fn a_binary_outcome_has_sizes_blob_ids_and_md5_buttons() {
        let doc = document_for(
            header(),
            &modified(),
            DiffOutcome::Binary {
                old_size: Some(10),
                new_size: Some(12),
            },
        );
        let DiffBody::Binary(binary) = &doc.body else {
            panic!()
        };
        let old = binary.old.as_ref().unwrap();
        let new = binary.new.as_ref().unwrap();
        assert_eq!((old.size, new.size), (10, 12));
        assert_eq!(old.blob, Some(ObjectId::from_hex(&"1".repeat(40)).unwrap()));
        assert_eq!(new.blob, Some(ObjectId::from_hex(&"2".repeat(40)).unwrap()));
        assert_eq!(old.md5, Md5State::NotComputed);
        assert_eq!(doc.header.stats, None);
    }

    #[test]
    fn an_added_binary_file_has_no_old_side_and_never_the_zero_id() {
        let added = request_of(&format!(
            ":000000 100644 {} {} A\0logo.png\0",
            "0".repeat(40),
            "3".repeat(40)
        ));
        let doc = document_for(
            header(),
            &added,
            DiffOutcome::Binary {
                old_size: None,
                new_size: Some(7),
            },
        );
        let DiffBody::Binary(binary) = &doc.body else {
            panic!()
        };
        assert!(binary.old.is_none());
        assert_eq!(binary.new.as_ref().unwrap().size, 7);
        let mut odd = added.clone();
        odd.new_blob = Some(ObjectId::from_bytes([0; 20]));
        let doc = document_for(
            header(),
            &odd,
            DiffOutcome::Binary {
                old_size: None,
                new_size: Some(7),
            },
        );
        let DiffBody::Binary(binary) = &doc.body else {
            panic!()
        };
        assert_eq!(binary.new.as_ref().unwrap().blob, None);
    }

    #[test]
    fn too_large_by_bytes_or_by_lines_and_whether_load_anyway_helps() {
        let doc = document_for(
            header(),
            &modified(),
            DiffOutcome::TooLarge {
                old_size: Some(3_000_000),
                new_size: Some(4_000_000),
                lines: None,
                forcible: true,
            },
        );
        let DiffBody::TooLarge(large) = &doc.body else {
            panic!()
        };
        assert_eq!(
            *large,
            TooLargeDiff {
                old_size: Some(3_000_000),
                new_size: Some(4_000_000),
                old_lines: None,
                new_lines: None,
                limit: SizeLimit::default(),
                exceeded: Exceeded::Bytes,
                lines: None,
                forcible: true,
            }
        );
        let doc = document_for(
            header(),
            &modified(),
            DiffOutcome::TooLarge {
                old_size: Some(30),
                new_size: Some(40),
                lines: Some(612_000),
                forcible: false,
            },
        );
        let DiffBody::TooLarge(large) = &doc.body else {
            panic!()
        };
        assert_eq!(large.exceeded, Exceeded::Lines);
        assert_eq!(large.lines, Some(612_000));
        assert!(!large.forcible);
    }

    #[test]
    fn a_submodule_shows_its_two_commits() {
        let doc = document_for(
            header(),
            &modified(),
            DiffOutcome::Submodule {
                old: Some(id(1)),
                new: None,
            },
        );
        assert!(matches!(
            doc.body,
            DiffBody::Submodule(SubmoduleDiff { old: Some(old), new: None }) if old == id(1)
        ));
    }

    #[test]
    fn missing_is_quiet_and_failed_says_why() {
        let doc = document_for(header(), &modified(), DiffOutcome::Missing);
        assert!(matches!(doc.body, DiffBody::Missing));
        let doc = document_for(
            header(),
            &modified(),
            DiffOutcome::Failed(Error::malformed_output("git cat-file", "the pipe broke")),
        );
        let DiffBody::Error(text) = &doc.body else {
            panic!("{:?}", doc.body)
        };
        assert!(text.contains("the pipe broke"), "{text}");
        assert_eq!(doc.header.path.as_ref(), "src/lib.rs");
    }

    #[test]
    fn a_stopped_diff_says_git_did_not_answer() {
        let stopped = Error::git_stopped("git cat-file --batch", gitmedussa_core::RunOrigin::User);
        let doc = document_for(header(), &modified(), DiffOutcome::Failed(stopped));
        let DiffBody::Error(text) = &doc.body else {
            panic!("{:?}", doc.body)
        };
        assert!(text.contains("did not answer"), "{text}");
        assert!(text.contains("stopped"), "{text}");
    }

    /// The status bar says nothing of a stopped `git cat-file --batch` (the co-author reader's
    /// stops are not noted, see `GitSilence::apply`), so the diff of an uncommitted file, which
    /// is read again by every refresh with the same command, must say it itself.
    #[test]
    fn a_diff_stopped_during_a_refresh_says_so_in_the_diff() {
        let stopped =
            Error::git_stopped("git cat-file --batch", gitmedussa_core::RunOrigin::Refresh);
        let doc = document_for(header(), &modified(), DiffOutcome::Failed(stopped));
        let DiffBody::Error(text) = &doc.body else {
            panic!("{:?}", doc.body)
        };
        assert!(text.contains("refresh was stopped"), "{text}");
        assert!(text.contains("git cat-file --batch"), "{text}");
    }

    #[test]
    fn md5_answers_become_a_digest_or_a_reason() {
        let digest = gitmedussa_core::diff::md5_of_reader(&b"abc"[..]).unwrap();
        assert_eq!(md5_state(Ok(Some(digest))), Md5State::Digest(digest));
        assert!(matches!(
            md5_state(Ok(None)),
            Md5State::Failed(why) if why.contains("not in this repository")
        ));
        assert!(matches!(
            md5_state(Err(Error::malformed_output("git cat-file", "not a blob"))),
            Md5State::Failed(why) if why.contains("not a blob")
        ));
        assert!(matches!(md5_not_queued(), Md5State::Failed(_)));
    }

    #[test]
    fn line_counts_are_not_needed_to_map() {
        // The request's counts are a hint for the pipeline; the document does not depend on them.
        let mut request = modified();
        request.counts = LineCounts::Pending;
        let doc = document_for(
            header(),
            &request,
            DiffOutcome::Text(Box::new(core_text("a\n", "b\n", false))),
        );
        assert!(matches!(doc.body, DiffBody::Text(_)));
    }
}
