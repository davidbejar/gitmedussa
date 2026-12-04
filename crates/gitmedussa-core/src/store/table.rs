//! The commit store the graph view owns.

use std::ops::Range;

use crate::commit::{CommitRows, CommitStore, CommitView, RowIndex};
use crate::refs::GitRef;
use crate::store::batch::CommitBatch;

/// The commits loaded so far, as a list of batches, with the authors and the ref labels.
/// Implements [`CommitRows`] and [`CommitStore`].
#[derive(Debug, Default)]
pub struct CommitTable {
    _todo: (),
}

impl CommitTable {
    /// An empty store.
    pub fn new() -> CommitTable {
        todo!()
    }

    /// The number of distinct authors seen.
    pub fn author_count(&self) -> usize {
        todo!()
    }

    /// The heap bytes the store holds, allocated rather than used: the batches, the authors and
    /// the labels.
    pub fn heap_bytes(&self) -> usize {
        todo!()
    }
}

impl CommitRows for CommitTable {
    fn row_count(&self) -> RowIndex {
        todo!()
    }
    fn commit(&self, row: RowIndex) -> Option<CommitView<'_>> {
        let _ = row;
        todo!()
    }
    fn labels(&self, row: RowIndex) -> &[GitRef] {
        let _ = row;
        todo!()
    }
}

impl CommitStore for CommitTable {
    type Batch = CommitBatch;
    fn append(&mut self, batch: CommitBatch) -> Range<RowIndex> {
        let _ = batch;
        todo!()
    }
    fn set_refs(&mut self, refs: Vec<GitRef>) {
        let _ = refs;
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::load::RawCommit;
    use crate::refs::RefKind;
    use crate::store::batch::CommitBatchBuilder;

    fn oid(n: u32) -> ObjectId {
        let mut a = [0u8; 20];
        a[..4].copy_from_slice(&n.to_be_bytes());
        a[19] = 7;
        ObjectId::from_bytes(a)
    }

    use crate::oid::ObjectId;

    /// A commit whose fields depend on `n`: parent is `n + 1` (none for the last of 1000).
    fn view<'a>(
        n: u32,
        parents: &'a [ObjectId],
        author: &'a str,
        subject: &'a str,
    ) -> CommitView<'a> {
        CommitView {
            id: oid(n),
            parents,
            author_name: author,
            author_email: "who@example.com",
            author_time: 1_700_000_000 + i64::from(n),
            author_utc_offset_minutes: if n % 2 == 0 { 330 } else { -480 },
            subject,
        }
    }

    /// A batch of commits `first..first + n`, each with the parent `i + 1`.
    fn batch(builder: &mut CommitBatchBuilder, first: u32, n: u32) -> CommitBatch {
        for i in first..first + n {
            let parents = [oid(i + 1)];
            builder.push(view(
                i,
                &parents,
                &format!("Author {}", i % 3),
                &format!("subject {i}"),
            ));
        }
        builder.take_batch()
    }

    fn git_ref(kind: RefKind, name: &str, target: ObjectId, checked_out: bool) -> GitRef {
        GitRef {
            kind,
            name: name.into(),
            target,
            is_checked_out: checked_out,
        }
    }

    fn names(rows: &CommitTable, row: RowIndex) -> Vec<&str> {
        rows.labels(row).iter().map(|r| r.name.as_str()).collect()
    }

    #[test]
    fn an_empty_store_has_no_rows() {
        let table = CommitTable::new();
        assert_eq!(table.row_count(), 0);
        assert!(table.commit(0).is_none());
        assert!(table.labels(0).is_empty());
        assert_eq!(table.author_count(), 0);
    }

    #[test]
    fn a_commit_reads_back_exactly() {
        let mut b = CommitBatchBuilder::new();
        let parents = [oid(11), oid(12), oid(13)];
        b.push(view(1, &parents, "Ada Lovelace", "Add engine"));
        b.push(view(2, &[], "Grace", ""));
        b.push(view(3, &[oid(9)], "Zoë 名前", "tab\there \u{1f600}"));
        let mut table = CommitTable::new();
        assert_eq!(table.append(b.take_batch()), 0..3);
        assert_eq!(
            table.commit(0),
            Some(view(1, &parents, "Ada Lovelace", "Add engine"))
        );
        assert_eq!(table.commit(1), Some(view(2, &[], "Grace", "")));
        assert_eq!(
            table.commit(2),
            Some(view(3, &[oid(9)], "Zoë 名前", "tab\there \u{1f600}"))
        );
        assert!(table.commit(3).is_none());
    }

    #[test]
    fn invalid_utf8_from_git_is_replaced_not_refused() {
        let mut b = CommitBatchBuilder::new();
        b.push_raw(&RawCommit {
            id: oid(1),
            parents: &[],
            time: 5,
            utc_offset_minutes: 60,
            name: b"Jos\xe9 \xff",
            email: b"j@\xc3",
            subject: b"caf\xe9 ok \xe2\x82",
        });
        let mut table = CommitTable::new();
        table.append(b.take_batch());
        let c = table.commit(0).unwrap();
        assert_eq!(c.author_name, "Jos\u{fffd} \u{fffd}");
        assert_eq!(c.author_email, "j@\u{fffd}");
        assert_eq!(c.subject, "caf\u{fffd} ok \u{fffd}");
        assert_eq!((c.author_time, c.author_utc_offset_minutes), (5, 60));
    }

    #[test]
    fn rows_continue_across_batches() {
        let mut b = CommitBatchBuilder::new();
        let mut table = CommitTable::new();
        assert_eq!(table.append(batch(&mut b, 0, 1)), 0..1);
        assert_eq!(table.append(batch(&mut b, 1, 5)), 1..6);
        assert_eq!(table.append(batch(&mut b, 6, 64)), 6..70);
        assert_eq!(table.row_count(), 70);
        for row in 0..70 {
            let c = table.commit(row).unwrap();
            assert_eq!(c.id, oid(row), "row {row}");
            assert_eq!(c.parents, [oid(row + 1)]);
            assert_eq!(c.subject, format!("subject {row}"));
            assert_eq!(c.author_name, format!("Author {}", row % 3));
        }
        assert!(table.commit(70).is_none());
        assert!(table.commit(u32::MAX).is_none());
    }

    #[test]
    fn an_empty_batch_adds_nothing() {
        let mut b = CommitBatchBuilder::new();
        let mut table = CommitTable::new();
        assert_eq!(table.append(b.take_batch()), 0..0);
        table.append(batch(&mut b, 0, 3));
        assert_eq!(table.append(b.take_batch()), 3..3);
        assert_eq!(table.row_count(), 3);
        table.append(batch(&mut b, 3, 2));
        assert_eq!(table.commit(4).unwrap().id, oid(4));
    }

    #[test]
    fn the_builder_starts_a_fresh_batch_after_take() {
        let mut b = CommitBatchBuilder::new();
        assert!(b.is_empty());
        let one = batch(&mut b, 0, 4);
        assert_eq!((one.len(), b.len()), (4, 0));
        assert!(b.is_empty());
        assert_eq!(one.id(3), Some(oid(3)));
        assert_eq!(one.id(4), None);
    }

    #[test]
    fn authors_are_shared_across_rows_and_batches() {
        let mut b = CommitBatchBuilder::new();
        let mut table = CommitTable::new();
        table.append(batch(&mut b, 0, 6));
        table.append(batch(&mut b, 6, 6));
        assert_eq!(table.author_count(), 3);
        // The same author in two batches is one string in the store.
        let first = table.commit(0).unwrap().author_name;
        let later = table.commit(9).unwrap().author_name;
        assert_eq!(first, later);
        assert_eq!(first.as_ptr(), later.as_ptr());
        // Name and email are a pair: the same name with another email is another author.
        let mut b2 = CommitBatchBuilder::new();
        let p = [oid(2)];
        b2.push(view(1, &p, "Ada", "s"));
        b2.push(CommitView {
            author_email: "ada@other.org",
            ..view(2, &p, "Ada", "s")
        });
        let mut t2 = CommitTable::new();
        t2.append(b2.take_batch());
        assert_eq!(t2.author_count(), 2);
        assert_eq!(t2.commit(1).unwrap().author_email, "ada@other.org");
        assert_eq!(t2.commit(0).unwrap().author_email, "who@example.com");
    }

    #[test]
    fn a_batch_out_of_order_is_refused_without_a_panic() {
        let mut b = CommitBatchBuilder::new();
        let first = batch(&mut b, 0, 2);
        let second = batch(&mut b, 2, 2);
        let mut table = CommitTable::new();
        // The second batch's authors start after the first's: the store has not seen those.
        assert_eq!(table.append(second), 0..0);
        assert_eq!(table.row_count(), 0);
        assert_eq!(table.append(first), 0..2);
    }

    #[test]
    fn a_hostile_number_of_distinct_authors_still_reads_back() {
        let mut b = CommitBatchBuilder::new();
        let mut table = CommitTable::new();
        for i in 0..2000u32 {
            b.push(view(i, &[], &format!("Author {i}"), "s"));
        }
        table.append(b.take_batch());
        for i in [0u32, 1, 999, 1999] {
            assert_eq!(table.commit(i).unwrap().author_name, format!("Author {i}"));
        }
        assert_eq!(table.author_count(), 2000);
    }

    #[test]
    fn labels_resolve_when_refs_come_before_the_commits() {
        let mut b = CommitBatchBuilder::new();
        let mut table = CommitTable::new();
        table.set_refs(vec![
            git_ref(RefKind::Tag, "v1", oid(2), false),
            git_ref(RefKind::LocalBranch, "late", oid(7), false),
        ]);
        table.append(batch(&mut b, 0, 5));
        assert_eq!(names(&table, 2), ["v1"]);
        assert!(table.labels(0).is_empty());
        // `late` points at a commit that has not arrived: kept aside, resolved by its batch.
        table.append(batch(&mut b, 5, 5));
        assert_eq!(names(&table, 7), ["late"]);
        assert_eq!(names(&table, 2), ["v1"]);
    }

    #[test]
    fn labels_resolve_when_refs_come_after_the_commits() {
        let mut b = CommitBatchBuilder::new();
        let mut table = CommitTable::new();
        table.append(batch(&mut b, 0, 5));
        table.append(batch(&mut b, 5, 5));
        table.set_refs(vec![
            git_ref(RefKind::Tag, "v1", oid(2), false),
            git_ref(RefKind::Tag, "v2", oid(9), false),
            git_ref(RefKind::Tag, "gone", oid(1000), false),
        ]);
        assert_eq!(names(&table, 2), ["v1"]);
        assert_eq!(names(&table, 9), ["v2"]);
        assert!(table.labels(3).is_empty());
        assert!(table.labels(10).is_empty());
    }

    #[test]
    fn a_later_set_of_refs_replaces_the_earlier_one() {
        let mut b = CommitBatchBuilder::new();
        let mut table = CommitTable::new();
        table.append(batch(&mut b, 0, 5));
        table.set_refs(vec![git_ref(RefKind::Tag, "old", oid(1), false)]);
        table.set_refs(vec![git_ref(RefKind::Tag, "new", oid(3), false)]);
        assert!(table.labels(1).is_empty());
        assert_eq!(names(&table, 3), ["new"]);
        table.set_refs(Vec::new());
        assert!(table.labels(3).is_empty());
        // The refs that came before commits also give way to a newer set.
        let mut t = CommitTable::new();
        t.set_refs(vec![git_ref(RefKind::Tag, "old", oid(1), false)]);
        t.set_refs(vec![git_ref(RefKind::Tag, "new", oid(2), false)]);
        t.append(batch(&mut CommitBatchBuilder::new(), 0, 4));
        assert!(t.labels(1).is_empty());
        assert_eq!(names(&t, 2), ["new"]);
    }

    #[test]
    fn labels_of_one_commit_come_checked_out_first_then_local_remote_tag_by_name() {
        let mut b = CommitBatchBuilder::new();
        let mut table = CommitTable::new();
        let target = oid(1);
        table.set_refs(vec![
            git_ref(RefKind::Tag, "v2", target, false),
            git_ref(RefKind::RemoteBranch, "origin/main", target, false),
            git_ref(RefKind::LocalBranch, "zeta", target, false),
            git_ref(RefKind::Tag, "v1", target, false),
            git_ref(RefKind::LocalBranch, "main", target, true),
            git_ref(RefKind::LocalBranch, "alpha", target, false),
            git_ref(RefKind::RemoteBranch, "origin/dev", target, false),
            git_ref(RefKind::Tag, "elsewhere", oid(2), false),
        ]);
        table.append(batch(&mut b, 0, 3));
        assert_eq!(
            names(&table, 1),
            [
                "main",
                "alpha",
                "zeta",
                "origin/dev",
                "origin/main",
                "v1",
                "v2"
            ]
        );
        assert_eq!(names(&table, 2), ["elsewhere"]);
        assert!(table.labels(1)[0].is_checked_out);
    }

    #[test]
    fn a_detached_head_label_comes_first() {
        let mut b = CommitBatchBuilder::new();
        let mut table = CommitTable::new();
        table.set_refs(vec![
            git_ref(RefKind::LocalBranch, "main", oid(0), false),
            git_ref(RefKind::Head, "HEAD", oid(0), false),
        ]);
        table.append(batch(&mut b, 0, 1));
        assert_eq!(names(&table, 0), ["HEAD", "main"]);
    }

    #[test]
    fn refs_set_between_batches_label_rows_on_both_sides() {
        let mut b = CommitBatchBuilder::new();
        let mut table = CommitTable::new();
        table.append(batch(&mut b, 0, 3));
        table.set_refs(vec![
            git_ref(RefKind::Tag, "a", oid(1), false),
            git_ref(RefKind::Tag, "b", oid(4), false),
        ]);
        table.append(batch(&mut b, 3, 3));
        assert_eq!(names(&table, 1), ["a"]);
        assert_eq!(names(&table, 4), ["b"]);
    }

    #[test]
    fn a_row_is_the_same_before_and_after_more_batches() {
        let mut b = CommitBatchBuilder::new();
        let mut table = CommitTable::new();
        table.append(batch(&mut b, 0, 3));
        let before = table.commit(1).map(|c| (c.id, c.subject.to_string()));
        table.append(batch(&mut b, 3, 3));
        assert_eq!(
            table.commit(1).map(|c| (c.id, c.subject.to_string())),
            before
        );
    }

    #[test]
    fn the_record_is_24_bytes_and_batches_cross_threads() {
        assert_eq!(std::mem::size_of::<super::super::batch::Row>(), 24);
        fn send<T: Send + 'static>() {}
        send::<CommitBatch>();
    }

    #[test]
    fn a_taken_batch_holds_no_slack() {
        let mut b = CommitBatchBuilder::new();
        let one = batch(&mut b, 0, 1000);
        // 1000 commits: ids 20, parents 20, records 24, subjects about 12, plus authors.
        let per_commit = one.heap_bytes() as f64 / 1000.0;
        assert!(per_commit < 90.0, "{per_commit} bytes per commit");
        assert!(per_commit > 60.0, "{per_commit} bytes per commit");
    }

    #[test]
    fn the_table_reports_its_heap_bytes() {
        let mut b = CommitBatchBuilder::new();
        let mut table = CommitTable::new();
        let empty = table.heap_bytes();
        table.append(batch(&mut b, 0, 1000));
        assert!(table.heap_bytes() > empty + 60_000);
    }
}
