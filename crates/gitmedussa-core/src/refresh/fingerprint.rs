//! Whether two ref listings hold the same refs: the window's catch-up decides from it whether
//! the history needs loading again when the watch heard nothing.

use crate::oid::ObjectId;
use crate::refs::GitRef;
use crate::stash::Stash;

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

/// True when the stash record (`(id, n)` for each entry of `stash@{n}`, as the load reads it)
/// lists exactly the stashes the graph shows. An entry the load did not take for a stash makes
/// them differ, so such a repository compares its history on every catch-up.
pub fn same_stashes(record: &[(ObjectId, usize)], shown: &[Stash]) -> bool {
    if record.len() != shown.len() {
        return false;
    }
    let mut a: Vec<(ObjectId, usize)> = record.to_vec();
    let mut b: Vec<(ObjectId, usize)> = shown.iter().map(|s| (s.id, s.index)).collect();
    a.sort_unstable();
    b.sort_unstable();
    a == b
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::refs::RefKind;

    fn stash(id: u32, index: usize) -> Stash {
        Stash {
            id: oid(id),
            index,
            message: b"WIP on main: x".to_vec().into(),
            time: 0,
            branch: None,
            base: oid(100 + id),
            index_commit: oid(200 + id),
            untracked_commit: None,
        }
    }

    #[test]
    fn the_stash_record_is_compared_by_id_and_number() {
        let shown = [stash(1, 0), stash(2, 1)];
        assert!(same_stashes(&[(oid(2), 1), (oid(1), 0)], &shown));
        assert!(same_stashes(&[], &[]));
        assert!(!same_stashes(&[(oid(1), 0)], &shown), "one dropped");
        assert!(
            !same_stashes(&[(oid(3), 0), (oid(1), 1), (oid(2), 2)], &shown),
            "one made"
        );
        assert!(
            !same_stashes(&[(oid(1), 1), (oid(2), 0)], &shown),
            "numbered again"
        );
        assert!(
            !same_stashes(&[(oid(1), 0), (oid(2), 1), (oid(9), 2)], &shown),
            "not taken"
        );
    }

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
