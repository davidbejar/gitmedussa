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
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use super::record::RawCommit;
use crate::oid::ObjectId;
use crate::refs::GitRef;
use crate::stash::{helper_ids, Stash};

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

/// Which helper commits a branch, a tag or `HEAD` points at. The refs thread knows it, the log
/// reader asks it, and only when a record turns out to be a helper that no row's parent has
/// named: the answer is usually there by then, and a repository without stashes never asks.
#[derive(Debug)]
pub(super) struct HelperRefs {
    helpers: HashSet<ObjectId>,
    state: Mutex<Known>,
    ready: Condvar,
}

#[derive(Debug)]
enum Known {
    Pending,
    /// The refs could not be read: no helper is dropped.
    Unknown,
    /// The helpers that a ref points at.
    Named(HashSet<ObjectId>),
}

impl HelperRefs {
    pub(super) fn new(stashes: &[Stash]) -> HelperRefs {
        HelperRefs {
            helpers: helper_ids(stashes).into_iter().collect(),
            state: Mutex::new(Known::Pending),
            ready: Condvar::new(),
        }
    }

    fn set(&self, known: Known) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(*state, Known::Pending) {
            *state = known;
            self.ready.notify_all();
        }
    }

    /// The refs are known: remembers which helpers they name.
    pub(super) fn publish(&self, refs: &[GitRef]) {
        if self.helpers.is_empty() {
            return self.set(Known::Named(HashSet::new()));
        }
        let named = refs
            .iter()
            .map(|r| r.target)
            .filter(|id| self.helpers.contains(id))
            .collect();
        self.set(Known::Named(named));
    }

    /// The refs will not come (a failure, or the load was stopped). Does nothing when they did.
    pub(super) fn publish_unknown(&self) {
        self.set(Known::Unknown);
    }

    /// Whether a ref points at `id`, waiting for the refs if they are not known yet. True when
    /// they cannot be known, so that nothing is hidden on a guess: `stop` says the wait is over.
    fn names(&self, id: &ObjectId, stop: &dyn Fn() -> bool) -> bool {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            match &*state {
                Known::Named(named) => return named.contains(id),
                Known::Unknown => return true,
                Known::Pending if stop() => return true,
                Known::Pending => {}
            }
            state = self
                .ready
                .wait_timeout(state, Duration::from_millis(20))
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
    }
}

/// The stashes of one load, as the log run needs them.
#[derive(Debug, Default)]
pub(super) struct StashRows {
    starts: Vec<ObjectId>,
    /// The stash commits, with the commit each was made on.
    bases: HashMap<ObjectId, ObjectId>,
    helpers: HashSet<ObjectId>,
    /// The helpers that a row's commit has as a parent: real commits. The log lists children
    /// before parents, so a helper is known to be one before its own record comes.
    parents_of_rows: HashSet<ObjectId>,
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

    /// What the record of `commit` is. A helper commit is dropped only if no ref points at it
    /// and no row has it as a parent: nothing a user can see in the history is ever hidden. (A
    /// helper that a row has as a parent is drawn as an ordinary commit, with its real parent.)
    pub(super) fn classify(
        &mut self,
        commit: &RawCommit<'_>,
        refs: &HelperRefs,
        stop: &dyn Fn() -> bool,
    ) -> Record {
        if let Some(base) = self.bases.get(&commit.id) {
            return Record::Stash(*base);
        }
        if self.helpers.contains(&commit.id)
            && !self.parents_of_rows.contains(&commit.id)
            && !refs.names(&commit.id, stop)
        {
            return Record::Skip;
        }
        for parent in commit.parents {
            if self.helpers.contains(parent) {
                self.parents_of_rows.insert(*parent);
            }
        }
        Record::Plain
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

    fn no_wait() -> bool {
        panic!("the refs are known: nobody waits for them")
    }

    fn named(helpers: &[Stash], ids: &[ObjectId]) -> HelperRefs {
        let refs = HelperRefs::new(helpers);
        let git_refs: Vec<GitRef> = ids
            .iter()
            .map(|&target| GitRef {
                kind: crate::refs::RefKind::LocalBranch,
                name: "b".into(),
                target,
                is_checked_out: false,
            })
            .collect();
        refs.publish(&git_refs);
        refs
    }

    #[test]
    fn a_stash_is_a_row_of_its_base_and_its_helpers_are_skipped() {
        let stashes = [stash(2, true), stash(3, false)];
        let mut rows = StashRows::new(&stashes);
        let refs = named(&stashes, &[]);
        assert_eq!(rows.starts(), [id(2), id(3)]);
        assert_eq!(
            rows.classify(&raw(id(2)), &refs, &no_wait),
            Record::Stash(id(1))
        );
        for helper in [12, 22, 13] {
            assert_eq!(
                rows.classify(&raw(id(helper)), &refs, &no_wait),
                Record::Skip
            );
        }
        assert_eq!(rows.classify(&raw(id(1)), &refs, &no_wait), Record::Plain);
        assert!(!rows.is_empty());
        assert!(StashRows::new(&[]).is_empty());
    }

    #[test]
    fn a_helper_that_a_ref_names_is_a_plain_commit() {
        let stashes = [stash(2, true)];
        let mut rows = StashRows::new(&stashes);
        let refs = named(&stashes, &[id(12)]);
        assert_eq!(rows.classify(&raw(id(12)), &refs, &no_wait), Record::Plain);
        assert_eq!(rows.classify(&raw(id(22)), &refs, &no_wait), Record::Skip);
    }

    #[test]
    fn a_helper_that_a_row_has_as_a_parent_is_a_plain_commit() {
        let stashes = [stash(2, false)];
        let mut rows = StashRows::new(&stashes);
        let refs = named(&stashes, &[]);
        let parents = [id(12)];
        let child = RawCommit {
            parents: &parents,
            ..raw(id(50))
        };
        assert_eq!(rows.classify(&child, &refs, &no_wait), Record::Plain);
        assert_eq!(rows.classify(&raw(id(12)), &refs, &no_wait), Record::Plain);
        // The stash's own parents do not count: they are what the helpers are.
        let stash_record = RawCommit {
            parents: &[id(1), id(12)],
            ..raw(id(2))
        };
        let mut other = StashRows::new(&stashes);
        other.classify(&stash_record, &refs, &no_wait);
        assert_eq!(other.classify(&raw(id(12)), &refs, &no_wait), Record::Skip);
    }

    #[test]
    fn nothing_is_dropped_when_the_refs_cannot_be_known() {
        let stashes = [stash(2, false)];
        let mut rows = StashRows::new(&stashes);
        let refs = HelperRefs::new(&stashes);
        refs.publish_unknown();
        assert_eq!(rows.classify(&raw(id(12)), &refs, &no_wait), Record::Plain);
        // A load that is stopped does not wait for refs that will not come.
        let refs = HelperRefs::new(&stashes);
        let mut rows = StashRows::new(&stashes);
        assert_eq!(rows.classify(&raw(id(12)), &refs, &|| true), Record::Plain);
    }

    #[test]
    fn a_helper_waits_for_the_refs_and_then_follows_them() {
        let stashes = [stash(2, false)];
        let refs = std::sync::Arc::new(HelperRefs::new(&stashes));
        let late = std::sync::Arc::clone(&refs);
        let thread = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(60));
            late.publish(&[]);
        });
        let mut rows = StashRows::new(&stashes);
        assert_eq!(rows.classify(&raw(id(12)), &refs, &|| false), Record::Skip);
        thread.join().unwrap();
    }
}
