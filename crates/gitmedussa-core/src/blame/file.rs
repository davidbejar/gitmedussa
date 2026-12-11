//! The text of the file being blamed, and what the view needs to decide about showing it.
//!
//! The rules are the diff view's, reused and not written again: [`SizeLimit`] (5 MiB, 20,000
//! lines), the hard limits of "Load anyway" ([`MAX_SIDE_BYTES`], [`MAX_FORCED_LINES`]),
//! [`is_binary`] (a NUL in the first 8,000 bytes), [`count_lines`], and the sniffing read of the
//! details worker.

use std::io;

use crate::commit_object::CommitObject;
use crate::details::{read_commit, read_side, Side, MAX_FORCED_LINES};
use crate::diff::{
    count_lines, is_binary, SizeCheck, SizeLimit, DEFAULT_MAX_BYTES, MAX_SIDE_BYTES,
};
use crate::error::{Error, Result};
use crate::git::{Attribute, ConversionConfig, ObjectKind, ObjectRead, ObjectReader, Repository};
use crate::oid::{ObjectId, OBJECT_ID_LEN};
use crate::work_tree::attrs::check_attrs;
use crate::work_tree::disk::{link_target, look, open_regular, read_bounded, Bounded, OnDisk};
use crate::work_tree::uses_encoding;

const COMMAND: &str = "git cat-file --batch";

/// The most bytes of one folder listing read while looking a path up.
const TREE_CAP: u64 = 64 * 1024 * 1024;

/// A file's text and its number of lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileText {
    /// The bytes, as stored (for a file at a commit) or as on disk.
    pub data: Vec<u8>,
    /// How many lines the diff view counts in `data`, and Git blame covers.
    pub lines: u32,
    /// True for a symbolic link: the text is the path it points to, not file content.
    pub link: bool,
}

/// What a file turned out to be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlameFile {
    /// Text within the limits: show it and blame it.
    Text(FileText),
    /// A NUL byte in the first 8,000 bytes: the diff view's refusal, whatever "Load anyway".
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
    /// The path is not a file of `HEAD` (untracked, or new in the index only, or there is no
    /// commit yet): there is no history to blame.
    NotInHead,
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

/// The parts of a path, or `None` when it is not the name of one file (empty, a NUL, an empty
/// part, `.` or `..`): the rule of the run's command line.
fn parts(path: &[u8]) -> Option<Vec<&[u8]>> {
    if path.contains(&0) {
        return None;
    }
    let parts: Vec<&[u8]> = path.split(|&b| b == b'/').collect();
    parts
        .iter()
        .all(|p| !p.is_empty() && *p != b"." && *p != b"..")
        .then_some(parts)
}

fn malformed(detail: impl std::fmt::Display) -> Error {
    Error::malformed_output(COMMAND, detail)
}

/// The entry called `name` in a tree object: `<mode in octal> <name>\0<20 bytes>`, repeated.
fn find_entry(tree: &[u8], name: &[u8]) -> Result<Option<(u32, ObjectId)>> {
    let mut rest = tree;
    while !rest.is_empty() {
        let space = rest
            .iter()
            .position(|&b| b == b' ')
            .ok_or_else(|| malformed("a folder listing that is not valid"))?;
        let nul = rest[space..]
            .iter()
            .position(|&b| b == 0)
            .map(|n| space + n)
            .ok_or_else(|| malformed("a folder listing that is not valid"))?;
        let end = nul + 1 + OBJECT_ID_LEN;
        let id = rest
            .get(nul + 1..end)
            .ok_or_else(|| malformed("a folder listing that is cut short"))?;
        if &rest[space + 1..nul] == name {
            let mode = std::str::from_utf8(&rest[..space])
                .ok()
                .and_then(|m| u32::from_str_radix(m, 8).ok())
                .ok_or_else(|| malformed("a mode that is not a number"))?;
            let id: [u8; OBJECT_ID_LEN] = id.try_into().expect("20 bytes");
            return Ok(Some((mode, ObjectId::from_bytes(id))));
        }
        rest = &rest[end..];
    }
    Ok(None)
}

/// Looks `path` up in the tree of `commit`, through `reader`: the commit, then one folder
/// listing for each part of the path. No command line holds the path. A path that is not the
/// name of one file is [`PathAt::Absent`].
pub fn path_at(reader: &mut ObjectReader, commit: ObjectId, path: &[u8]) -> Result<PathAt> {
    let Some(parts) = parts(path) else {
        return Ok(PathAt::Absent);
    };
    let commit: CommitObject = read_commit(reader, commit)?;
    let mut tree = commit
        .tree
        .ok_or_else(|| malformed("a commit that names no tree"))?;
    for (i, part) in parts.iter().enumerate() {
        let data = match reader.read(tree, TREE_CAP)? {
            ObjectRead::Found {
                kind: ObjectKind::Tree,
                data,
            } => data,
            ObjectRead::Found { kind, .. } => {
                return Err(malformed(format!(
                    "{} is a {kind}, not a tree",
                    tree.short_hex(7)
                )))
            }
            ObjectRead::Missing => {
                return Err(malformed(format!(
                    "the repository has no tree {}",
                    tree.short_hex(7)
                )))
            }
            ObjectRead::TooLarge(_) => return Err(malformed("a folder listing that is too large")),
        };
        let Some((mode, id)) = find_entry(&data, part)? else {
            return Ok(PathAt::Absent);
        };
        let last = i + 1 == parts.len();
        match (mode, last) {
            (0o040000, true) => return Ok(PathAt::Directory),
            (0o040000, false) => tree = id,
            (0o160000, true) => return Ok(PathAt::Submodule),
            (_, true) => return Ok(PathAt::File { blob: id, mode }),
            (_, false) => return Ok(PathAt::Absent),
        }
    }
    Ok(PathAt::Absent)
}

/// The verdict of the size alone, before any content is read.
fn too_large_by_size(size: u64, force: bool) -> Option<BlameFile> {
    if size > MAX_SIDE_BYTES as u64 {
        return Some(BlameFile::TooLarge {
            size,
            lines: None,
            forcible: false,
        });
    }
    (!force
        && matches!(
            SizeLimit::default().check_sizes(size, 0),
            SizeCheck::TooLarge(_)
        ))
    .then_some(BlameFile::TooLarge {
        size,
        lines: None,
        forcible: true,
    })
}

/// The verdict of the text itself: its lines against the limits.
fn text_within_limits(data: Vec<u8>, force: bool) -> BlameFile {
    let size = data.len() as u64;
    let lines = count_lines(&data);
    if lines > MAX_FORCED_LINES {
        return BlameFile::TooLarge {
            size,
            lines: Some(lines),
            forcible: false,
        };
    }
    if !force && SizeLimit::default().check_lines(lines, 0) != SizeCheck::Fits {
        return BlameFile::TooLarge {
            size,
            lines: Some(lines),
            forcible: true,
        };
    }
    BlameFile::Text(FileText {
        data,
        lines: lines as u32,
        link: false,
    })
}

/// Reads a blob within the diff view's limits.
fn read_blob(reader: &mut ObjectReader, blob: ObjectId, force: bool) -> Result<BlameFile> {
    let Some(info) = reader.info(blob)? else {
        return Ok(BlameFile::Missing);
    };
    if info.kind != ObjectKind::Blob {
        return Err(malformed(format!(
            "{} is a {}, not a blob",
            blob.short_hex(7),
            info.kind
        )));
    }
    if let Some(verdict) = too_large_by_size(info.size, force) {
        return Ok(verdict);
    }
    Ok(match read_side(reader, blob, info.size, true)? {
        Side::Missing => BlameFile::Missing,
        Side::Binary => BlameFile::Binary { size: info.size },
        Side::Data(data) => text_within_limits(data, force),
    })
}

/// The file `path` as it is in `commit`: looked up with [`path_at`] and read through `reader`
/// within the diff view's limits. `force` is "Load anyway".
pub fn blame_file_at(
    reader: &mut ObjectReader,
    commit: ObjectId,
    path: &[u8],
    force: bool,
) -> Result<BlameFile> {
    match path_at(reader, commit, path)? {
        PathAt::Absent => Ok(BlameFile::Absent),
        PathAt::Directory => Ok(BlameFile::Directory),
        PathAt::Submodule => Ok(BlameFile::Submodule),
        PathAt::File { blob, .. } => read_blob(reader, blob, force),
    }
}

/// The file `path` on disk, for [`BlameSource::WorkTree`](super::BlameSource): read from the
/// work tree within the diff view's limits, never through a symbolic link on the way and never
/// from anything but a regular file. A file that a filter driver converts, or whose
/// `working-tree-encoding` is not UTF-8, is refused: blame without that conversion would not be
/// the blame of what Git stores. `force` is "Load anyway".
pub fn blame_file_on_disk(repo: &Repository, path: &[u8], force: bool) -> Result<BlameFile> {
    let Some(top) = repo.readable_work_tree() else {
        return Ok(BlameFile::NoWorkTree);
    };
    if parts(path).is_none() {
        return Ok(BlameFile::NotOnDisk);
    }
    let config = ConversionConfig::read(repo)?;
    let mut attrs = check_attrs(
        repo,
        &[Attribute::Filter, Attribute::WorkingTreeEncoding],
        &[path],
    )?;
    let [filter, encoding] = <[_; 2]>::try_from(attrs.pop().unwrap_or_default())
        .map_err(|_| Error::malformed_output("git check-attr", "no answer"))?;
    if filter
        .value()
        .and_then(|name| config.driver(name))
        .is_some_and(|driver| driver.converts_on_the_way_in())
    {
        return Ok(BlameFile::UsesFilter);
    }
    if uses_encoding(&encoding) {
        return Ok(BlameFile::UsesEncoding);
    }
    let io_error = |e: io::Error| Error::git_io("git blame", &e);
    match look(top, path).map_err(io_error)? {
        OnDisk::File(file, meta) => {
            if let Some(verdict) = too_large_by_size(meta.len(), force) {
                return Ok(verdict);
            }
            let cap = if force {
                MAX_SIDE_BYTES as u64
            } else {
                DEFAULT_MAX_BYTES
            };
            let handle = match open_regular(&file) {
                Ok(handle) => handle,
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::InvalidInput
                    ) =>
                {
                    return Ok(BlameFile::NotOnDisk)
                }
                Err(e) => return Err(io_error(e)),
            };
            match read_bounded(handle, cap).map_err(io_error)? {
                Bounded::TooLarge => Ok(BlameFile::TooLarge {
                    size: cap + 1,
                    lines: None,
                    forcible: !force,
                }),
                Bounded::Data(data) if is_binary(&data) => Ok(BlameFile::Binary {
                    size: data.len() as u64,
                }),
                Bounded::Data(data) => Ok(text_within_limits(data, force)),
            }
        }
        // Git blames a link's target as its text.
        OnDisk::Symlink(link, _) => {
            let data = link_target(&link).map_err(io_error)?;
            Ok(text_within_limits(data, force))
        }
        OnDisk::Absent | OnDisk::Folder | OnDisk::Other => Ok(BlameFile::NotOnDisk),
    }
}
