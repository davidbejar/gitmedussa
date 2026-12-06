//! The stashes in a load: whether to look for them, what the log run is told about them, and how
//! the log's records are changed for them.
//!
//! A stash commit has the commit it was made on as its first parent, then a helper commit for
//! the index and, when untracked files were saved, a second one for them. The stash commit is
//! one row, drawn with the commit it was made on as its only parent. The helpers are never rows:
//! the log is started from the stash commits (so a stash made on a commit no branch reaches still
//! has its row and its base), Git walks the helpers too, and their records are dropped here.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use super::record::RawCommit;
use crate::oid::ObjectId;
use crate::stash::Stash;

/// Whether the repository may have stashes, from one look at the files of the shared git dir: the
/// reflog of `refs/stash` exists exactly while there are stash entries. A repository with the
/// newer ref storage keeps no such file, so it is always asked. This costs no `git` run: a
/// repository without stashes pays one `stat`.
pub(super) fn may_have_stashes(common_dir: &Path) -> bool {
    common_dir.join("logs").join("refs").join("stash").is_file()
        || common_dir.join("reftable").is_dir()
}

/// What to do with one record of the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Record {
    /// A commit like any other.
    Plain,
    /// A helper commit of a stash: not a row.
    Skip,
    /// A stash commit: a row whose only parent is this commit.
    Stash(ObjectId),
}

/// The stashes of one load, as the log run needs them.
#[derive(Debug, Default)]
pub(super) struct StashRows {
    starts: Vec<ObjectId>,
    /// The stash commits, with the commit each was made on.
    bases: HashMap<ObjectId, ObjectId>,
    helpers: HashSet<ObjectId>,
}

impl StashRows {
    pub(super) fn new(stashes: &[Stash]) -> StashRows {
        let mut rows = StashRows::default();
        for stash in stashes {
            if rows.bases.insert(stash.id, stash.base).is_none() {
                rows.starts.push(stash.id);
            }
            rows.helpers.insert(stash.index_commit);
            rows.helpers.extend(stash.untracked_commit);
        }
        rows
    }

    pub(super) fn is_empty(&self) -> bool {
        self.starts.is_empty()
    }

    /// The stash commits the log is started from.
    pub(super) fn starts(&self) -> &[ObjectId] {
        &self.starts
    }

    /// What the record of `commit` is.
    pub(super) fn classify(&self, commit: &RawCommit<'_>) -> Record {
        if let Some(base) = self.bases.get(&commit.id) {
            Record::Stash(*base)
        } else if self.helpers.contains(&commit.id) {
            Record::Skip
        } else {
            Record::Plain
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u8) -> ObjectId {
        ObjectId::from_bytes([n; 20])
    }

    fn stash(n: u8, untracked: bool) -> Stash {
        Stash {
            id: id(n),
            index: 0,
            message: b"On main: x"[..].into(),
            time: 1,
            branch: None,
            base: id(1),
            index_commit: id(n + 10),
            untracked_commit: untracked.then(|| id(n + 20)),
        }
    }

    fn raw(id: ObjectId) -> RawCommit<'static> {
        RawCommit {
            id,
            parents: &[],
            time: 0,
            utc_offset_minutes: 0,
            name: b"",
            email: b"",
            subject: b"",
        }
    }

    #[test]
    fn a_stash_is_a_row_of_its_base_and_its_helpers_are_skipped() {
        let rows = StashRows::new(&[stash(2, true), stash(3, false)]);
        assert_eq!(rows.starts(), [id(2), id(3)]);
        assert_eq!(rows.classify(&raw(id(2))), Record::Stash(id(1)));
        for helper in [12, 22, 13] {
            assert_eq!(rows.classify(&raw(id(helper))), Record::Skip);
        }
        assert_eq!(rows.classify(&raw(id(1))), Record::Plain);
        assert!(!rows.is_empty());
        assert!(StashRows::new(&[]).is_empty());
    }
}
