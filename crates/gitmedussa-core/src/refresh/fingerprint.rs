//! Whether two ref listings hold the same refs: the window's catch-up decides from it whether
//! the history needs loading again when the watch heard nothing.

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::oid::ObjectId;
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
