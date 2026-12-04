//! The diff engine: bytes in, diff out. See the items below; nothing here runs `git`, reads a
//! file or touches the UI.

mod binary;
mod limit;
mod lines;
mod md5;
mod tokens;

pub use binary::{is_binary, BINARY_SNIFF_LEN};
pub use limit::{Exceeded, SizeCheck, SizeLimit, DEFAULT_MAX_BYTES, DEFAULT_MAX_LINES};
pub use md5::{md5_of_reader, Md5Digest, MD5_CHUNK_BYTES};

pub use lines::{count_lines, Line, LineEnding, LineIndex, MAX_SIDE_BYTES};

use std::fmt;

/// Why a diff could not be computed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffError {
    /// One side is larger than [`MAX_SIDE_BYTES`], the most the line tables can address.
    InputTooLarge {
        /// The length of the offending side in bytes.
        bytes: usize,
    },
}

impl fmt::Display for DiffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DiffError::InputTooLarge { bytes } => write!(
                f,
                "this file is too large to compare ({bytes} bytes; the limit is {MAX_SIDE_BYTES})"
            ),
        }
    }
}

impl std::error::Error for DiffError {}

mod file;

pub use file::{
    ChangeBlock, Context, DiffOptions, DiffStats, FileDiff, FileStatus, Hunk, HunkHeader, SplitRow,
    UnifiedRow, DEFAULT_CONTEXT_LINES,
};
