//! The commit store the graph view owns.

use std::ops::Range;

use std::mem::size_of;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::commit::{CommitRows, CommitStore, CommitView, RowIndex};
use crate::oid::ObjectId;
use crate::refs::GitRef;
use crate::store::batch::CommitBatch;
use crate::store::labels::{LabelRow, Labels};

/// A batch in the store, and the row it starts at.
#[derive(Debug)]
struct Chunk {
    first: RowIndex,
    batch: CommitBatch,
}

/// The commits loaded so far, as a list of batches, with the authors and the ref labels.
/// Implements [`CommitRows`] and [`CommitStore`].
///
/// Lives on the main thread, inside the graph view's model. [`append`](CommitStore::append) moves
/// a batch in and copies only its few new authors; reading a row is a binary search over the
/// batches and allocates nothing.
#[derive(Debug)]
pub struct CommitTable {
    /// Different for every table made in the process, so that a reload's table is told apart.
    id: u64,
    chunks: Vec<Chunk>,
    rows: RowIndex,
    /// The text of every author: name then email, one after the other.
    author_text: String,
    /// For each author, where its name and its email start in `author_text`.
    authors: Vec<[u32; 2]>,
    labels: Labels,
}

/// The identity the next table gets.
static NEXT_TABLE_ID: AtomicU64 = AtomicU64::new(1);

impl Default for CommitTable {
    fn default() -> CommitTable {
        CommitTable {
            id: NEXT_TABLE_ID.fetch_add(1, Ordering::Relaxed),
            chunks: Vec::new(),
            rows: 0,
            author_text: String::new(),
            authors: Vec::new(),
            labels: Labels::default(),
        }
    }
}

impl CommitTable {
    /// An empty store.
    pub fn new() -> CommitTable {
        CommitTable::default()
    }

    /// A number that no other table of this process has (never 0): a search tells a reload's
    /// new table from the old one by it.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// The number of distinct authors seen.
    pub fn author_count(&self) -> usize {
        self.authors.len()
    }

    /// The heap bytes the store holds, allocated rather than used: the batches, the authors and
    /// the labels.
    pub fn heap_bytes(&self) -> usize {
        self.chunks.capacity() * size_of::<Chunk>()
            + self
                .chunks
                .iter()
                .map(|c| c.batch.heap_bytes())
                .sum::<usize>()
            + self.author_text.capacity()
            + self.authors.capacity() * size_of::<[u32; 2]>()
            + self.labels.heap_bytes()
    }

    /// Every ref of the load, as the last `set_refs` gave them (sorted by target). Empty before
    /// the refs are known. The left panel reads its input here, so no second listing is made.
    pub fn refs(&self) -> &[GitRef] {
        self.labels.refs()
    }

    /// The row of the commit `id`, when it is loaded. A commit that a ref points at is found
    /// through the labels; any other commit is found by scanning the loaded ids, which costs
    /// time in proportion to the rows loaded and is meant for a click, not for a frame.
    pub fn row_of_commit(&self, id: &ObjectId) -> Option<RowIndex> {
        match self.labels.row_of_target(id) {
            LabelRow::Row(row) => Some(row),
            LabelRow::TargetNotLoaded => None,
            LabelRow::NotATarget => self.chunks.iter().find_map(|chunk| {
                let i = chunk.batch.ids.iter().position(|x| x == id)?;
                Some(chunk.first + RowIndex::try_from(i).ok()?)
            }),
        }
    }

    /// The name and the email of author number `n`; empty for a number not in the list.
    pub(super) fn author(&self, n: u32) -> (&str, &str) {
        let Some([name_start, email_start]) = self.authors.get(n as usize).copied() else {
            return ("", "");
        };
        let end = self
            .authors
            .get(n as usize + 1)
            .map_or(self.author_text.len(), |next| next[0] as usize);
        let text = |from: u32, to: usize| self.author_text.get(from as usize..to).unwrap_or("");
        (
            text(name_start, email_start as usize),
            text(email_start, end),
        )
    }
}

impl CommitTable {
    /// The batch that holds `row`, and the row's place in it.
    pub(super) fn locate(&self, row: RowIndex) -> Option<(&CommitBatch, usize)> {
        let k = self
            .chunks
            .partition_point(|c| c.first <= row)
            .checked_sub(1)?;
        let chunk = self.chunks.get(k)?;
        let i = (row - chunk.first) as usize;
        (i < chunk.batch.len()).then_some((&chunk.batch, i))
    }
}

impl CommitTable {
    /// The batches that hold rows at or after `row`, each with the row it starts at.
    pub(super) fn batches_from(
        &self,
        row: RowIndex,
    ) -> impl Iterator<Item = (RowIndex, &CommitBatch)> + '_ {
        let k = self
            .chunks
            .partition_point(|c| c.first <= row)
            .saturating_sub(1);
        self.chunks
            .get(k..)
            .unwrap_or_default()
            .iter()
            .map(|c| (c.first, &c.batch))
    }

    /// The `i`th loaded row with labels (rows ascending), and its labels in display order.
    pub(super) fn labelled_row(&self, i: usize) -> Option<(RowIndex, &[GitRef])> {
        self.labels.labelled_row(i)
    }
}

impl CommitRows for CommitTable {
    fn row_count(&self) -> RowIndex {
        self.rows
    }

    fn commit(&self, row: RowIndex) -> Option<CommitView<'_>> {
        let k = self
            .chunks
            .partition_point(|c| c.first <= row)
            .checked_sub(1)?;
        let chunk = self.chunks.get(k)?;
        let i = (row - chunk.first) as usize;
        let batch = &chunk.batch;
        let record = batch.rows.get(i)?;
        let next = batch.rows.get(i + 1);
        let parents_end = next.map_or(batch.parents.len(), |n| n.parent_start as usize);
        let subject_end = next.map_or(batch.subjects.len(), |n| n.subject_start as usize);
        let (author_name, author_email) = self.author(record.author);
        Some(CommitView {
            id: *batch.ids.get(i)?,
            parents: batch
                .parents
                .get(record.parent_start as usize..parents_end)
                .unwrap_or_default(),
            author_name,
            author_email,
            author_time: record.time,
            author_utc_offset_minutes: record.utc_offset_minutes,
            subject: batch
                .subjects
                .get(record.subject_start as usize..subject_end)
                .unwrap_or_default(),
        })
    }

    fn labels(&self, row: RowIndex) -> &[GitRef] {
        self.labels.get(row)
    }
}

impl CommitStore for CommitTable {
    type Batch = CommitBatch;

    /// Appends the batch. A batch that does not follow the ones before it (its authors do not
    /// start where the store's end, or the rows would pass `u32::MAX`) is refused: nothing is
    /// added and the range is empty. That cannot happen when the batches of one load arrive in
    /// order.
    fn append(&mut self, batch: CommitBatch) -> Range<RowIndex> {
        let start = self.rows;
        let Ok(added) = RowIndex::try_from(batch.len()) else {
            return start..start;
        };
        let Some(end) = start.checked_add(added) else {
            return start..start;
        };
        if added == 0 || batch.author_base as usize != self.authors.len() {
            return start..start;
        }
        let text_base = u32::try_from(self.author_text.len()).unwrap_or(u32::MAX);
        self.author_text.push_str(&batch.author_text);
        self.authors.extend(
            batch
                .author_starts
                .iter()
                .map(|[n, e]| [n.saturating_add(text_base), e.saturating_add(text_base)]),
        );
        self.labels.resolve(start, &batch.ids);
        self.chunks.push(Chunk {
            first: start,
            batch,
        });
        self.rows = end;
        start..end
    }

    fn set_refs(&mut self, refs: Vec<GitRef>) {
        self.labels.set(refs);
        for chunk in &self.chunks {
            self.labels.resolve(chunk.first, &chunk.batch.ids);
        }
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
            author_utc_offset_minutes: if n.is_multiple_of(2) { 330 } else { -480 },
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
    fn every_table_has_an_identity_of_its_own() {
        let (a, b) = (CommitTable::new(), CommitTable::default());
        assert!(a.id() != 0 && b.id() != 0);
        assert_ne!(a.id(), b.id());
    }

    #[test]
    fn a_batch_gives_the_subject_of_a_row_and_nothing_past_its_end() {
        let mut b = CommitBatchBuilder::new();
        b.push(view(1, &[], "A", "first"));
        b.push(view(2, &[], "A", ""));
        b.push(view(3, &[], "A", "third ✓"));
        let batch = b.take_batch();
        assert_eq!(
            [batch.subject(0), batch.subject(1), batch.subject(2)],
            ["first", "", "third ✓"]
        );
        assert_eq!(batch.subject(3), "");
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

    #[test]
    fn the_store_gives_back_the_refs_it_was_given() {
        let mut table = CommitTable::new();
        assert!(table.refs().is_empty());
        table.set_refs(vec![
            git_ref(RefKind::LocalBranch, "main", oid(3), true),
            git_ref(RefKind::Tag, "v1", oid(1), false),
        ]);
        let mut names: Vec<_> = table.refs().iter().map(|r| r.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["main", "v1"]);
    }

    #[test]
    fn a_commit_is_found_by_id_with_or_without_a_ref_on_it() {
        let mut table = CommitTable::new();
        let mut builder = CommitBatchBuilder::new();
        table.append(batch(&mut builder, 0, 5));
        table.append(batch(&mut builder, 5, 5));
        table.set_refs(vec![git_ref(RefKind::Tag, "v1", oid(7), false)]);
        // With a ref on it, and without one, in the first batch and in the second.
        assert_eq!(table.row_of_commit(&oid(7)), Some(7));
        assert_eq!(table.row_of_commit(&oid(2)), Some(2));
        assert_eq!(table.row_of_commit(&oid(9)), Some(9));
        assert_eq!(table.row_of_commit(&oid(500)), None);
    }

    #[test]
    fn a_ref_on_a_commit_that_is_not_loaded_yet_has_no_row_until_it_arrives() {
        let mut table = CommitTable::new();
        let mut builder = CommitBatchBuilder::new();
        table.append(batch(&mut builder, 0, 3));
        table.set_refs(vec![git_ref(RefKind::LocalBranch, "late", oid(4), false)]);
        assert_eq!(table.row_of_commit(&oid(4)), None);
        table.append(batch(&mut builder, 3, 3));
        assert_eq!(table.row_of_commit(&oid(4)), Some(4));
    }
}
