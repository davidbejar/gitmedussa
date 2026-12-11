//! The long file of the blame benchmark: one text file of thousands of lines that many commits of
//! the trunk change, and that is moved to another folder once.
//!
//! It rides on commits the history already makes, so the commit count, the graph and every
//! author, date and message stay as they are. It has a random stream of its own, so no choice of
//! the history shifts when the file is switched on or off. Only the trunk (`main`) commits carry
//! it: a merge keeps the tree of its first parent, so a change made on a topic branch would never
//! reach `main`.

/// What to put in the long file. The default is what the benchmark dataset has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LongFile {
    /// The path the file has at the end of the history (after the rename).
    pub path: String,
    /// The path the file has until the rename: the folder it was moved out of.
    pub old_path: String,
    /// Lines when the file is created, in the root commit. Edits keep it near this size.
    pub lines: u32,
    /// Of every thousand trunk commits (merges apart), how many change the file.
    pub edit_permille: u32,
}

impl Default for LongFile {
    /// About 5,000 lines, changed by about one trunk commit in five: with the 100,000-commit
    /// history that is about 2,000 commits, spread over the whole of it.
    fn default() -> Self {
        LongFile {
            path: "src/graph/layout.rs".to_owned(),
            old_path: "src/core/graph_layout.rs".to_owned(),
            lines: 5_000,
            edit_permille: 200,
        }
    }
}

/// What the generator made of the file (see [`crate::Summary::long_file`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LongFileSummary {
    /// The path at the head.
    pub path: String,
    /// The path before the rename, when the file was renamed.
    pub old_path: Option<String>,
    /// Lines at the head.
    pub lines: u32,
    /// Commits that change the file, the one that creates it and the one that renames it included.
    /// `git log --follow` of the path lists this many.
    pub commits: u32,
}
