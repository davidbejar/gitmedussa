//! Cheap comparisons that tell a refresh what moved, so that it rebuilds only that.
//!
//! - [`same_refs`]: the refs listed now against the refs the view shows, whatever the order
//!   of either list.
//! - [`rows_match_refs`]: whether the loaded rows are exactly the commits that `refs` reach, so
//!   that moving the labels in place is enough. It looks at the rows themselves, not at the
//!   listing the rows were loaded with, so it holds however late that listing was read: every
//!   ref's commit must be a loaded row, and every *tip* (a loaded row that no loaded row names
//!   as a parent, see `LaneLayout::tips`) must be a ref's commit. The loaded rows are closed
//!   under parents (the log walks every ancestor), so then the commits the refs reach are the
//!   loaded rows and no other.
//!
//! What these cannot see, and the refresh must check by other means: the inputs of the history
//! outside the listing (replace refs, `shallow`, grafts), a tag of a tag (the log reaches its
//! commit, the listing leaves it out), and the order of rows when two tips have the same commit
//! time and their refs now list in another order (the log breaks such a tie by the order of its
//! starts).

use std::collections::HashSet;

use crate::commit::{CommitRows, RowIndex};
use crate::oid::ObjectId;
use crate::refs::GitRef;

/// True when `a` and `b` hold the same refs: kind, name, commit and the checked-out mark,
/// whatever their order.
pub fn same_refs(a: &[GitRef], b: &[GitRef]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let key = |r: &GitRef| (r.target, r.kind, r.is_checked_out, r.name.clone());
    let mut a: Vec<_> = a.iter().map(key).collect();
    let mut b: Vec<_> = b.iter().map(key).collect();
    a.sort_unstable();
    b.sort_unstable();
    a == b
}

/// True when the rows of `rows` are exactly the commits `refs` reach. `tips` are the rows no
/// loaded row names as a parent (`LaneLayout::tips`). One pass over the loaded ids, with a set of
/// the ref targets (hundreds); nothing per row is kept.
///
/// Only meaningful for a load that finished: a load that failed or was stopped has not got
/// every row, and must be loaded again. `refs` must hold every start of the log, so with stash
/// rows the stash entries are among them (a stash row is a tip).
pub fn rows_match_refs(rows: &impl CommitRows, tips: &[RowIndex], refs: &[GitRef]) -> bool {
    let targets: HashSet<ObjectId> = refs.iter().map(|r| r.target).collect();
    let tips_named = tips.iter().all(|&row| {
        rows.commit(row)
            .is_some_and(|commit| targets.contains(&commit.id))
    });
    if !tips_named {
        return false;
    }
    let mut unseen = targets;
    for row in 0..rows.row_count() {
        if unseen.is_empty() {
            break;
        }
        if let Some(commit) = rows.commit(row) {
            unseen.remove(&commit.id);
        }
    }
    unseen.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commit::CommitView;
    use crate::refs::RefKind;

    fn oid(n: u32) -> ObjectId {
        let mut bytes = [0u8; 20];
        bytes[..4].copy_from_slice(&n.to_be_bytes());
        ObjectId::from_bytes(bytes)
    }

    fn branch(name: &str, target: u32) -> GitRef {
        GitRef {
            kind: RefKind::LocalBranch,
            name: name.to_string(),
            target: oid(target),
            is_checked_out: false,
        }
    }

    /// Rows given as (id, parents), in display order.
    struct Rows(Vec<(ObjectId, Vec<ObjectId>)>);

    impl Rows {
        fn new(rows: &[(u32, &[u32])]) -> Rows {
            Rows(
                rows.iter()
                    .map(|(id, parents)| (oid(*id), parents.iter().map(|p| oid(*p)).collect()))
                    .collect(),
            )
        }

        /// The rows no row names as a parent, as the layout records them.
        fn tips(&self) -> Vec<RowIndex> {
            let named: HashSet<ObjectId> =
                self.0.iter().flat_map(|(_, p)| p.iter().copied()).collect();
            (0..self.0.len() as RowIndex)
                .filter(|&r| !named.contains(&self.0[r as usize].0))
                .collect()
        }
    }

    impl CommitRows for Rows {
        fn row_count(&self) -> RowIndex {
            self.0.len() as RowIndex
        }
        fn commit(&self, row: RowIndex) -> Option<CommitView<'_>> {
            let (id, parents) = self.0.get(row as usize)?;
            Some(CommitView {
                id: *id,
                parents,
                author_name: "",
                author_email: "",
                author_time: 0,
                author_utc_offset_minutes: 0,
                subject: "",
            })
        }
        fn labels(&self, _row: RowIndex) -> &[GitRef] {
            &[]
        }
    }

    /// main: 4 -> 3 -> 1; feature: 2 -> 1; 1 is the root.
    fn history() -> Rows {
        Rows::new(&[(4, &[3]), (2, &[1]), (3, &[1]), (1, &[])])
    }

    fn matches(rows: &Rows, refs: &[GitRef]) -> bool {
        rows_match_refs(rows, &rows.tips(), refs)
    }

    #[test]
    fn the_refs_the_rows_were_loaded_with_match_them() {
        let rows = history();
        assert!(matches(&rows, &[branch("main", 4), branch("feature", 2)]));
    }

    #[test]
    fn a_branch_created_on_a_loaded_commit_still_matches() {
        let rows = history();
        let refs = [branch("main", 4), branch("feature", 2), branch("new", 3)];
        assert!(matches(&rows, &refs));
    }

    #[test]
    fn a_ref_moved_onto_another_loaded_commit_that_keeps_every_tip_matches() {
        // A push: the remote branch moves up to a commit already loaded.
        let rows = history();
        let refs = [
            branch("main", 4),
            branch("feature", 2),
            GitRef {
                kind: RefKind::RemoteBranch,
                name: "origin/main".into(),
                target: oid(4),
                is_checked_out: false,
            },
        ];
        assert!(matches(&rows, &refs));
    }

    #[test]
    fn a_ref_on_a_commit_that_is_not_loaded_does_not_match() {
        // A new commit or a fetch: rows must be added.
        let rows = history();
        assert!(!matches(&rows, &[branch("main", 5), branch("feature", 2)]));
    }

    #[test]
    fn a_tip_that_no_ref_names_any_more_does_not_match() {
        // `reset --hard HEAD~1` on main, or the feature branch deleted: rows must go.
        let rows = history();
        assert!(!matches(&rows, &[branch("main", 3), branch("feature", 2)]));
        assert!(!matches(&rows, &[branch("main", 4)]));
    }

    #[test]
    fn a_deleted_branch_whose_commits_another_ref_reaches_still_matches() {
        let rows = Rows::new(&[(3, &[2]), (2, &[1]), (1, &[])]);
        let refs = [branch("main", 3)];
        assert!(matches(&rows, &[branch("main", 3), branch("done", 2)]));
        assert!(matches(&rows, &refs));
    }

    #[test]
    fn no_rows_match_no_refs_and_nothing_else() {
        let rows = Rows::new(&[]);
        assert!(matches(&rows, &[]));
        assert!(!matches(&rows, &[branch("main", 1)]));
    }

    #[test]
    fn the_same_refs_in_another_order_are_the_same() {
        let a = [branch("main", 4), branch("feature", 2)];
        let b = [branch("feature", 2), branch("main", 4)];
        assert!(same_refs(&a, &b));
    }

    #[test]
    fn a_moved_renamed_added_removed_or_checked_out_ref_is_a_change() {
        let base = [branch("main", 4), branch("feature", 2)];
        assert!(!same_refs(
            &base,
            &[branch("main", 3), branch("feature", 2)]
        ));
        assert!(!same_refs(&base, &[branch("main", 4), branch("topic", 2)]));
        assert!(!same_refs(&base, &[branch("main", 4)]));
        assert!(!same_refs(
            &base,
            &[branch("main", 4), branch("feature", 2), branch("x", 2)]
        ));
        let mut checked_out = branch("main", 4);
        checked_out.is_checked_out = true;
        assert!(!same_refs(&base, &[checked_out, branch("feature", 2)]));
        let mut tag = branch("main", 4);
        tag.kind = RefKind::Tag;
        assert!(!same_refs(&base, &[tag, branch("feature", 2)]));
    }

    #[test]
    fn a_repeated_ref_is_not_the_same_as_one() {
        let one = [branch("main", 4)];
        let two = [branch("main", 4), branch("main", 4)];
        assert!(!same_refs(&one, &two));
    }
}
