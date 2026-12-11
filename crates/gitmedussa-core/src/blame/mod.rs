//! Blame: who last changed each line of a file, from `git blame --incremental`.

mod model;
mod parser;

pub use model::{BlameModel, BlamedCommit, GutterRun, LineBlame, PreviousFile};

pub use parser::{
    unquote, Attribution, Author, BlameBatch, CommitInfo, Entry, IncrementalParser, Origin,
    Previous, MAX_AUTHOR_BYTES, MAX_LINE_BYTES, MAX_SUMMARY_BYTES,
};
