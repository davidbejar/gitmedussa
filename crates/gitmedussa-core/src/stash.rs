//! The stashes of a repository: every entry of the `refs/stash` reflog, its helper commits, the
//! files it holds and their diffs.

use crate::changes::ChangedFiles;
use crate::details::{DiffOutcome, FileRequest};
use crate::error::Result;
use crate::git::{ObjectReader, Repository};
use crate::oid::ObjectId;

/// One stash.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stash {
    /// The stash commit itself: the work tree as it was (tracked files).
    pub id: ObjectId,
    /// Its place in the list, newest first: the `n` of `stash@{n}`.
    pub index: usize,
    /// The message as `git stash list` shows it, for example `WIP on main: 1a2b3c4 subject` or
    /// `On main: my message`. Bytes, not necessarily UTF-8.
    pub message: Box<[u8]>,
    /// When it was made: the stash commit's committer time, seconds since 1970.
    pub time: i64,
    /// The branch the message names; `None` for a stash made on a detached `HEAD` (`(no
    /// branch)`) or a message of another shape.
    pub branch: Option<Box<[u8]>>,
    /// The commit the stash was made on (its first parent).
    pub base: ObjectId,
    /// The helper commit that holds the index (its second parent). Never drawn.
    pub index_commit: ObjectId,
    /// The helper commit that holds the untracked files, if they were stashed (its third
    /// parent). Never drawn.
    pub untracked_commit: Option<ObjectId>,
}

/// The files one stash holds.
#[derive(Clone, Debug)]
pub struct StashFiles {
    /// The tracked files, against the commit the stash was made on.
    pub tracked: ChangedFiles,
    /// The untracked files it saved, all added; `None` when it saved none.
    pub untracked: Option<ChangedFiles>,
}

/// Every stash of `repo`, newest first.
pub fn list_stashes(_repo: &Repository) -> Result<Vec<Stash>> {
    Ok(Vec::new())
}

/// The files `stash` holds.
pub fn stash_files(_repo: &Repository, _stash: &Stash) -> Result<StashFiles> {
    Err(crate::error::Error::malformed_output(
        "git diff-tree",
        "not built yet",
    ))
}

/// The diff of one file of a stash.
pub fn stash_file_diff(_reader: &mut ObjectReader, _request: &FileRequest) -> DiffOutcome {
    DiffOutcome::Missing
}

/// The branch a stash message names.
fn branch_of(_message: &[u8]) -> Option<&[u8]> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_branch_comes_from_the_message() {
        assert_eq!(branch_of(b"WIP on main: 1234567 subject"), Some(&b"main"[..]));
        assert_eq!(branch_of(b"On feature/x: my: message"), Some(&b"feature/x"[..]));
        assert_eq!(branch_of(b"WIP on (no branch): 1234567 subject"), None);
        assert_eq!(branch_of(b"On (no branch): msg"), None);
        assert_eq!(branch_of(b"something else"), None);
        assert_eq!(branch_of(b"On : empty"), None);
    }
}
