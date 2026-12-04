//! The commit record as the loader parses it.
//!
//! # Borrowed, not owned
//!
//! [`CommitView`] borrows everything: the parent ids as a slice and the four text fields as
//! `&str`. The commit loader parses one `git log` record into a reused scratch buffer, hands the
//! view to its store (a string arena plus flat arrays), and parses the next record. Nothing is
//! allocated per commit on the way, and the type never forces 100,000 times several `String`s.
//! The view is 96 bytes on the stack and is never stored; the store owns the compact form.
//!
//! Most commits have one parent, merges two, octopus merges more; a slice covers all of them with
//! no heap allocation per commit and no extra crate.

use crate::oid::ObjectId;

/// Position of a commit in the display order, row 0 at the top. 100,000 commits fit a `u32`.
pub type RowIndex = u32;

/// One commit as parsed from `git log`, borrowing its data from the loader's scratch buffer.
///
/// Produced by the commit loader; consumed by the loader's own store and, through it, by the view
/// (author, subject, date) and the layout (`id` and `parents`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommitView<'a> {
    /// The commit's object id.
    pub id: ObjectId,
    /// Parent ids, first parent first. Empty for a root commit.
    pub parents: &'a [ObjectId],
    /// Author name, with invalid UTF-8 replaced (U+FFFD).
    pub author_name: &'a str,
    /// Author email address, without the angle brackets.
    pub author_email: &'a str,
    /// Author time, in seconds since 1970-01-01 00:00:00 UTC.
    pub author_time: i64,
    /// The author's UTC offset in minutes, east positive (`+0530` is 330, `-0800` is -480).
    pub author_utc_offset_minutes: i16,
    /// The first line of the commit message.
    pub subject: &'a str,
}

impl CommitView<'_> {
    /// True when the commit has two or more parents (the view draws a merge dot).
    pub fn is_merge(&self) -> bool {
        self.parents.len() >= 2
    }

    /// True when the commit has no parent.
    pub fn is_root(&self) -> bool {
        self.parents.is_empty()
    }

    /// The first parent, if any: the line the layout keeps in the commit's own lane.
    pub fn first_parent(&self) -> Option<ObjectId> {
        self.parents.first().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn oid(n: u8) -> ObjectId {
        ObjectId::from_bytes([n; 20])
    }

    fn commit<'a>(parents: &'a [ObjectId]) -> CommitView<'a> {
        CommitView {
            id: oid(9),
            parents,
            author_name: "Ada",
            author_email: "ada@example.com",
            author_time: 1_700_000_000,
            author_utc_offset_minutes: 330,
            subject: "Add things",
        }
    }

    #[test]
    fn a_root_commit_has_no_parent() {
        let c = commit(&[]);
        assert!(c.is_root());
        assert!(!c.is_merge());
        assert_eq!(c.first_parent(), None);
    }

    #[test]
    fn an_ordinary_commit_has_one_parent() {
        let parents = [oid(1)];
        let c = commit(&parents);
        assert!(!c.is_root());
        assert!(!c.is_merge());
        assert_eq!(c.first_parent(), Some(oid(1)));
    }

    #[test]
    fn two_or_more_parents_make_a_merge_with_the_first_parent_first() {
        let two = [oid(1), oid(2)];
        let octopus = [oid(3), oid(4), oid(5)];
        assert!(commit(&two).is_merge());
        assert_eq!(commit(&two).first_parent(), Some(oid(1)));
        assert!(commit(&octopus).is_merge());
        assert_eq!(commit(&octopus).first_parent(), Some(oid(3)));
    }

    #[test]
    fn the_view_is_small_enough_to_pass_around() {
        // 20 id + 16 parents slice + 3 * 16 strings + 8 time + 2 offset = 94, padded to 96.
        assert_eq!(std::mem::size_of::<CommitView<'_>>(), 96);
    }
}
