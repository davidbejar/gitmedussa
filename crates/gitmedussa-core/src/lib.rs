//! gitMedussa core. It has no UI dependency; the Git engine and the commit graph will live here.

#![warn(missing_docs)]

// The integration tests' helpers, for the engine's own unit tests (fixtures with plain `git`,
// the fake `git`, trap programs, snapshots). They name this crate `gitmedussa_core`.
#[cfg(test)]
extern crate self as gitmedussa_core;
#[cfg(test)]
#[path = "../tests/support/mod.rs"]
pub(crate) mod test_support;

pub mod blame;
pub mod changes;
pub mod commit;
pub mod commit_object;
pub mod details;
pub mod diff;
pub mod error;
pub mod event;
pub mod file_list;
pub mod file_log;
pub mod fuzzy;
pub mod git;
pub mod graph;
pub mod layout;
pub mod load;
pub mod oid;
pub mod panel;
pub mod peek;
pub mod refresh;
pub mod refs;
pub mod settings;
pub mod stash;
pub mod store;
pub mod version;
pub mod watch;
pub mod work_tree;

pub use blame::{
    blame_file_at, blame_file_on_disk, path_at, unquote as unquote_blame_name, Attribution,
    BlameBatch, BlameCancel, BlameFile, BlameModel, BlameOptions, BlameRun, BlameSource,
    BlamedCommit, FileText, GutterRun, IncrementalParser, LineBlame, PathAt, PreviousFile,
};
pub use changes::{
    changed_files, changed_files_capped, changed_files_from_output, ChangeStatus, ChangeSummary,
    ChangedFile, ChangedFiles, ChangedFilesRun, ChangesCancel, LineCounts,
};
pub use commit::{CommitRows, CommitStore, CommitView, RowIndex};
pub use commit_object::{
    CoAuthor, CoAuthors, CommitObject, MessageEncoding, Signature, MAX_COMMIT_READ,
    MAX_MESSAGE_BYTES,
};
pub use details::{
    CompareEnd, CompareEnds, CompareRequest, DetailsEvent, DetailsReply, DetailsRequest,
    DetailsWorker, DiffOutcome, FileEvent, FileReply, FileRequest, Generation, TextDiff,
    UnchangedReason,
};
pub use diff::{
    AlignedSplitLayout, DiffAlgorithm, DiffError, DiffOptions, FileDiff, InlineLayout, SizeLimit,
    WordDiff,
};
pub use error::{Error, Result, UnsupportedReason};
pub use event::{LoadEvent, RepositoryInfo};
pub use file_list::{folder_of, split_path, FileListing, TreeIndex, TreeRow};
pub use file_log::{
    FileLogBatch, FileLogCancel, FileLogEntry, FileLogRequest, FileLogRun, FileLogStatus,
    LaterCommitsRequest, FILE_LOG_BATCH,
};
#[cfg(feature = "test-support")]
pub use git::set_test_silence_limits;
pub use git::{
    answer_silence, find_git, set_silence_listener, CommitGraph, Git, GitCancel, GitStream,
    ObjectCancel, ObjectInfo, ObjectKind, ObjectRead, ObjectReader, ObjectStream, Repository,
    RunOrigin, SilenceAnswer, SilenceEvent, DRAIN_LIMIT, MINIMUM_GIT_VERSION, REFRESH_SILENCE,
    USER_SILENCE,
};
pub use graph::{ColorIndex, Edge, EdgeKind, GraphLayout, GraphRow, RowWindow, MAX_LANE};
pub use layout::{check_layout, check_window, LaneLayout, LayoutViolation, LANE_COLORS};
#[doc(hidden)]
pub use load::COMPARE_BATCH;
pub use load::{start_load, LoadHandle, LoadOptions};
pub use oid::{Hex, ObjectId, ParseObjectIdError};
pub use peek::{PeekAnswer, PeekEvent, PeekReader, PEEK_CACHE_ENTRIES, PEEK_CACHE_MAX_BYTES};
pub use refresh::{read_refs, read_stash_record};
pub use refs::{GitRef, RefKind};
pub use stash::{
    list_stashes, stash_file_diff, stash_files, stash_files_capped, Stash, StashFiles,
    STASH_FILES_CAP,
};
pub use store::{
    Advance, CommitBatch, CommitBatchBuilder, CommitSearch, CommitTable, HiddenRefs, IdSet,
    LoadComparison, ShownRows, VisibleRows,
};
pub use version::{GitVersion, ParseVersionError};
pub use watch::{CannotWatch, Changes, WatchRoots, WatchSignal, Watcher};
pub use work_tree::{ignored_folders, IgnoredFolders, MAX_IGNORED_FOLDERS};
pub use work_tree::{
    read_status, untracked_files, work_tree_diff, Conflict, Operation, StatusChange, StatusCounts,
    StatusEntry, UntrackedEntry, UntrackedFolder, WorkTreeDiff, WorkTreeFileRequest, WorkTreeSide,
    WorkTreeStatus,
};

/// The product name as shown to people. Note the double s.
pub const PRODUCT_NAME: &str = "gitMedussa";

/// The product version, taken from the package version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn product_name_is_spelled_with_a_double_s() {
        assert_eq!(PRODUCT_NAME, "gitMedussa");
    }

    #[test]
    fn version_is_the_package_version() {
        assert_eq!(VERSION, env!("CARGO_PKG_VERSION"));
        assert!(!VERSION.is_empty());
    }
}
