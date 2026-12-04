//! Refs: the branch, tag and HEAD labels shown on graph rows.
//!
//! Produced by the commit loader (from `git log --decorate` or `git for-each-ref`) and the Git
//! engine; consumed by the view, which groups them per commit and paints them as labels.

use crate::oid::ObjectId;

/// What kind of ref a label is.
///
/// The declaration order is the display order on a row (`Ord` follows it): a detached HEAD
/// first, then local branches, remote-tracking branches, tags, and stashes last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RefKind {
    /// `HEAD` pointing straight at a commit (a detached HEAD). When HEAD is on a branch there is
    /// no `Head` ref: the branch carries [`GitRef::is_checked_out`] instead.
    Head,
    /// A local branch, `refs/heads/...`.
    LocalBranch,
    /// A remote-tracking branch, `refs/remotes/...`.
    RemoteBranch,
    /// A tag, `refs/tags/...`.
    Tag,
    /// A stash entry, `refs/stash`.
    Stash,
}

/// One ref and the commit it points at.
///
/// Owned: there are hundreds of refs, not hundreds of thousands, so a `String` each is fine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitRef {
    /// What kind of ref it is.
    pub kind: RefKind,
    /// The short name shown in the label, without `refs/heads/` and the like: `main`,
    /// `origin/feature/x`, `v1.2`, `HEAD`, `stash@{0}`.
    pub name: String,
    /// The commit the ref points at. For an annotated tag this is the peeled commit (the commit
    /// the tag object points at), never the tag object itself.
    pub target: ObjectId,
    /// True for the local branch that HEAD is on (the checked-out branch); false for everything
    /// else, including a detached HEAD, which is a [`RefKind::Head`] ref.
    pub is_checked_out: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_sort_in_display_order() {
        let mut kinds = [
            RefKind::Stash,
            RefKind::Tag,
            RefKind::RemoteBranch,
            RefKind::Head,
            RefKind::LocalBranch,
        ];
        kinds.sort();
        assert_eq!(
            kinds,
            [
                RefKind::Head,
                RefKind::LocalBranch,
                RefKind::RemoteBranch,
                RefKind::Tag,
                RefKind::Stash
            ]
        );
    }
}
