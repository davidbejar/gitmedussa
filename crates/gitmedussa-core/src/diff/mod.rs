//! The diff engine: bytes in, diff out. Nothing here runs `git`, reads a file or touches the UI;
//! the caller supplies the bytes.
//!
//! - [`FileDiff`]: the line diff of one file (histogram algorithm), as hunks, change blocks and
//!   addressable display rows, without copying the text. Options in [`DiffOptions`]: context lines
//!   or whole file (with or without the hunk headers), and ignore whitespace (`git diff -w`
//!   semantics; see [`FileDiff`] for the assumption).
//! - [`is_binary`]: Git's binary rule (a NUL byte in the first 8,000 bytes), on a prefix.
//! - [`SizeLimit`]: the "too large" limits (20,000 lines or 5 MiB, both sides together) and the
//!   cheap checks, from sizes alone first.
//! - [`md5_of_reader`]: a streamed MD5 of any `Read`, in 64 KiB chunks.
//! - [`word_diff`]: the word-level changes inside one pair of changed lines (byte ranges, plus the
//!   segment sequence the inline layout shows), with caps; [`FileDiff::pair_block`] says which
//!   removed line is compared with which added line; [`InlineLayout`] and [`AlignedSplitLayout`]
//!   are the inline and the aligned split row layouts. All of it is computed lazily, per block or
//!   per pair, except that the inline layout pairs the whole file once when it is built.

mod aligned;
mod binary;
mod file;
mod inline;
mod limit;
mod lines;
mod md5;
mod pairing;
mod tokens;
mod words;

pub use binary::{BINARY_SNIFF_LEN, is_binary};
pub use limit::{DEFAULT_MAX_BYTES, DEFAULT_MAX_LINES, Exceeded, SizeCheck, SizeLimit};
pub use md5::{MD5_CHUNK_BYTES, Md5Digest, md5_of_reader};

pub use aligned::{AlignedSplitLayout, AlignedSplitRow};
pub use inline::{InlineLayout, InlineRow};
pub use pairing::{
    BlockPairs, LinePair, MAX_PAIRING_BLOCK_LINES, MIN_PAIR_SIMILARITY_PERMILLE, PAIRING_WINDOW,
};
pub use words::{
    MAX_WORD_LINE_BYTES, MAX_WORD_TOKENS, SegmentKind, WordDiff, WordSegment, word_diff,
};

pub use lines::{Line, LineEnding, LineIndex, MAX_SIDE_BYTES, count_lines};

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

pub use file::{
    ChangeBlock, Context, DEFAULT_CONTEXT_LINES, DiffAlgorithm, DiffOptions, DiffStats, FileDiff,
    FileStatus, HISTOGRAM_MAX_LINES, Hunk, HunkHeader, SplitRow, UnifiedRow,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_error_message_names_the_size_and_the_limit() {
        let text = DiffError::InputTooLarge {
            bytes: 2_000_000_000,
        }
        .to_string();
        assert_eq!(
            text,
            "this file is too large to compare (2000000000 bytes; the limit is 1073741824)"
        );
    }
}
