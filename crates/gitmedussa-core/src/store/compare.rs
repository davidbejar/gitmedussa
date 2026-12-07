//! Comparing a new load of the history with the rows already loaded, batch by batch, without
//! keeping the new rows: what a refresh does before it decides to rebuild anything.

use crate::commit::{CommitRows, RowIndex};
use crate::store::batch::CommitBatch;
use crate::store::table::CommitTable;

/// Where the comparison of a new load with a [`CommitTable`] stands. It keeps only a position:
/// each batch of the new load is compared with the rows at the same places and then dropped.
///
/// Every field the store keeps for a row is compared: the id, the parents, the author (by its
/// number in the load and the text of each author when it first appears), the time and its
/// offset, and the subject. So a new load that matches row for row to the end, with the same
/// count, would build the same store; anything that changes the history (new or removed commits,
/// another order, replace refs, grafts, `shallow`) shows as a difference, whatever the refs say.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadComparison {
    /// The rows of the new load compared so far, all equal to the store's.
    rows: RowIndex,
    /// The authors of the new load seen so far.
    authors: u32,
    /// A difference was found; nothing compares equal after it.
    differs: bool,
}

impl LoadComparison {
    /// A comparison at the first row.
    pub fn new() -> LoadComparison {
        LoadComparison::default()
    }

    /// Compares the next batch of the new load with the rows of `store` at the same places. True
    /// while every row so far is equal; false from the first difference on.
    pub fn compare(&mut self, store: &CommitTable, batch: &CommitBatch) -> bool {
        if batch.author_base != self.authors {
            self.differs = true;
        }
        let mut i = 0;
        while !self.differs && i < batch.len() {
            let same = match (batch.raw(i), store.locate(self.rows)) {
                (Some(new), Some((old, j))) => {
                    self.authors_known(store, batch, new.author)
                        && old.raw(j).is_some_and(|old| old == new)
                }
                _ => false,
            };
            if same {
                self.rows += 1;
                i += 1;
            } else {
                self.differs = true;
            }
        }
        let every_author = batch
            .author_base
            .saturating_add(batch.author_starts.len() as u32);
        if !self.differs && !self.authors_known(store, batch, every_author.wrapping_sub(1)) {
            self.differs = true;
        }
        !self.differs
    }

    /// True when every author of the new load up to number `upto` has the text of the store's
    /// author of the same number, checking the ones `batch` brings that were not checked yet.
    /// Authors are numbered as they are first met, so then an equal number is an equal author.
    fn authors_known(&mut self, store: &CommitTable, batch: &CommitBatch, upto: u32) -> bool {
        while upto != u32::MAX && self.authors <= upto {
            let Some(j) = self.authors.checked_sub(batch.author_base) else {
                return false;
            };
            let known = (self.authors as usize) < store.author_count()
                && batch.new_author(j as usize) == Some(store.author(self.authors));
            if !known {
                return false;
            }
            self.authors += 1;
        }
        true
    }

    /// The rows of the new load found equal so far: the place of the first difference once
    /// [`LoadComparison::compare`] has returned false.
    pub fn rows_equal(&self) -> RowIndex {
        self.rows
    }

    /// True when the new load ended with `total` rows, each equal to the store's, and the store
    /// has no row more: a load from scratch would build the same rows.
    pub fn is_same(&self, store: &CommitTable, total: RowIndex) -> bool {
        !self.differs && self.rows == total && store.row_count() == total
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commit::{CommitStore, CommitView};
    use crate::oid::ObjectId;
    use crate::store::batch::CommitBatchBuilder;

    fn oid(n: u32) -> ObjectId {
        let mut a = [0u8; 20];
        a[..4].copy_from_slice(&n.to_be_bytes());
        ObjectId::from_bytes(a)
    }

    /// One commit of a test history: its number, its parents' numbers, an author and a subject.
    #[derive(Clone)]
    struct C {
        n: u32,
        parents: Vec<u32>,
        author: String,
        email: String,
        time: i64,
        offset: i16,
        subject: String,
    }

    /// `n` commits in a line, newest first, three authors taking turns.
    fn line(n: u32) -> Vec<C> {
        (0..n)
            .map(|i| C {
                n: i,
                parents: if i + 1 < n { vec![i + 1] } else { vec![] },
                author: format!("Author {}", i % 3),
                email: format!("a{}@example.com", i % 3),
                time: 1_700_000_000 - i64::from(i),
                offset: 60,
                subject: format!("subject {i}"),
            })
            .collect()
    }

    /// The batches a load of `commits` would send, cut after the rows in `cuts`.
    fn batches(commits: &[C], cuts: &[usize]) -> Vec<CommitBatch> {
        let mut builder = CommitBatchBuilder::new();
        let mut out = Vec::new();
        for (i, c) in commits.iter().enumerate() {
            let parents: Vec<ObjectId> = c.parents.iter().map(|p| oid(*p)).collect();
            builder.push(CommitView {
                id: oid(c.n),
                parents: &parents,
                author_name: &c.author,
                author_email: &c.email,
                author_time: c.time,
                author_utc_offset_minutes: c.offset,
                subject: &c.subject,
            });
            if cuts.contains(&(i + 1)) {
                out.push(builder.take_batch());
            }
        }
        if !builder.is_empty() {
            out.push(builder.take_batch());
        }
        out
    }

    fn store(commits: &[C], cuts: &[usize]) -> CommitTable {
        let mut table = CommitTable::new();
        for batch in batches(commits, cuts) {
            table.append(batch);
        }
        table
    }

    /// Compares a load of `new` (cut at `cuts`) with `table`: the result of the last batch,
    /// whether it is the same, and the rows found equal.
    fn compare(table: &CommitTable, new: &[C], cuts: &[usize]) -> (bool, RowIndex) {
        let mut comparison = LoadComparison::new();
        for batch in batches(new, cuts) {
            comparison.compare(table, &batch);
        }
        (
            comparison.is_same(table, new.len() as RowIndex),
            comparison.rows_equal(),
        )
    }

    #[test]
    fn the_same_history_is_the_same_however_its_batches_are_cut() {
        let history = line(200);
        let table = store(&history, &[64, 100]);
        assert_eq!(compare(&table, &history, &[64, 100]), (true, 200));
        assert_eq!(compare(&table, &history, &[1, 7, 150]), (true, 200));
        assert_eq!(compare(&table, &history, &[]), (true, 200));
    }

    #[test]
    fn no_rows_compare_the_same_as_no_rows() {
        let table = CommitTable::new();
        assert_eq!(compare(&table, &[], &[]), (true, 0));
    }

    #[test]
    fn every_field_of_a_row_counts() {
        let history = line(50);
        let table = store(&history, &[20]);
        let changes: [fn(&mut C); 7] = [
            |c| c.n += 1000,
            |c| c.parents.push(999),
            |c| c.author = "Someone else".into(),
            |c| c.email = "else@example.com".into(),
            |c| c.time += 1,
            |c| c.offset = -60,
            |c| c.subject.push('!'),
        ];
        for (k, change) in changes.iter().enumerate() {
            let mut new = history.clone();
            change(&mut new[30]);
            assert_eq!(compare(&table, &new, &[20]), (false, 30), "change {k}");
        }
    }

    #[test]
    fn new_commits_on_top_differ_at_the_first_row() {
        let history = line(50);
        let table = store(&history, &[]);
        let mut new = vec![C {
            n: 777,
            parents: vec![0],
            ..history[0].clone()
        }];
        new.extend(history);
        assert_eq!(compare(&table, &new, &[10]), (false, 0));
    }

    #[test]
    fn rows_more_or_rows_fewer_are_not_the_same() {
        let history = line(50);
        let table = store(&history, &[20]);
        assert_eq!(compare(&table, &history[..49], &[20]), (false, 49));
        let longer = line(51);
        let mut new = history.clone();
        new.push(longer[50].clone());
        new[49].parents = vec![50];
        assert_eq!(compare(&table, &new, &[20]), (false, 49));
    }

    #[test]
    fn two_rows_in_another_order_differ_where_the_order_does() {
        // Two tips of the same time that the log lists the other way round.
        let history = line(10);
        let table = store(&history, &[]);
        let mut new = history.clone();
        new.swap(3, 4);
        assert_eq!(compare(&table, &new, &[]), (false, 3));
    }

    #[test]
    fn a_new_author_in_another_place_of_the_author_list_differs() {
        // The same rows, but the second author is met first: its number in the load differs.
        let history = line(6);
        let table = store(&history, &[]);
        let mut new = history.clone();
        for c in new.iter_mut() {
            if c.author == "Author 1" {
                c.author = "Author 2".into();
                c.email = "a2@example.com".into();
            } else if c.author == "Author 2" {
                c.author = "Author 1".into();
                c.email = "a1@example.com".into();
            }
        }
        assert_eq!(compare(&table, &new, &[]), (false, 1));
    }

    #[test]
    fn after_a_difference_nothing_compares_equal() {
        let history = line(30);
        let table = store(&history, &[10, 20]);
        let mut new = history.clone();
        new[5].subject = "other".into();
        let mut comparison = LoadComparison::new();
        let results: Vec<bool> = batches(&new, &[10, 20])
            .iter()
            .map(|b| comparison.compare(&table, b))
            .collect();
        assert_eq!(results, [false, false, false]);
        assert_eq!(comparison.rows_equal(), 5);
        assert!(!comparison.is_same(&table, 30));
    }
}
