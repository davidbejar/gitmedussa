//! The text of the file being blamed, and what the view needs to decide about showing it.

use crate::error::Result;
use crate::git::{ObjectReader, Repository};
use crate::oid::ObjectId;

/// A file's text and its number of lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileText {
    /// The bytes, as stored (for a file at a commit) or as on disk.
    pub data: Vec<u8>,
    /// How many lines the diff view counts in `data`, and Git blame covers.
    pub lines: u32,
}

/// What a file turned out to be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlameFile {
    /// Text within the limits: show it and blame it.
    Text(FileText),
    /// A NUL byte in the first 8,000 bytes: the diff view's refusal.
    Binary {
        /// The size in bytes.
        size: u64,
    },
    /// Over the diff view's size limit: show "too large" with "Load anyway" when `forcible`.
    TooLarge {
        /// The size in bytes.
        size: u64,
        /// The lines, when they were counted.
        lines: Option<u64>,
        /// Whether asking again with `force` shows it (false past the hard limits).
        forcible: bool,
    },
    /// The path is not in the commit.
    Absent,
    /// The path is a folder.
    Directory,
    /// The path is a submodule.
    Submodule,
    /// The blob is not in the repository (a shallow or partial clone).
    Missing,
    /// There is no work tree gitMedussa may read.
    NoWorkTree,
    /// The file uses a filter driver that converts it: it cannot be blamed without running it.
    UsesFilter,
    /// The file has a `working-tree-encoding` Git converts from.
    UsesEncoding,
    /// The file is not on disk (deleted since, or not a file).
    NotOnDisk,
}

/// What a path is in a commit's tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathAt {
    /// Nothing is there.
    Absent,
    /// A folder.
    Directory,
    /// A submodule.
    Submodule,
    /// A file (or a symbolic link, mode 120000, whose text is its target).
    File {
        /// The blob.
        blob: ObjectId,
        /// The mode, as Git stores it.
        mode: u32,
    },
}

/// Looks `path` up in the tree of `commit`, through `reader`: the commit, then one tree for each
/// part of the path. No command line holds the path.
pub fn path_at(reader: &mut ObjectReader, commit: ObjectId, path: &[u8]) -> Result<PathAt> {
    let _ = (reader, commit, path);
    unimplemented!()
}

/// The file `path` as it is in `commit`: looked up with [`path_at`] and read through `reader`
/// within the diff view's limits. `force` is "Load anyway".
pub fn blame_file_at(
    reader: &mut ObjectReader,
    commit: ObjectId,
    path: &[u8],
    force: bool,
) -> Result<BlameFile> {
    let _ = (reader, commit, path, force);
    unimplemented!()
}

/// The file `path` on disk, for [`BlameSource::WorkTree`](super::BlameSource): read from the
/// work tree within the diff view's limits. `force` is "Load anyway".
pub fn blame_file_on_disk(repo: &Repository, path: &[u8], force: bool) -> Result<BlameFile> {
    let _ = (repo, path, force);
    unimplemented!()
}
