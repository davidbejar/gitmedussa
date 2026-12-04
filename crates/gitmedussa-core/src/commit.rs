//! The commit record as the loader parses it.
//!
//! # Borrowed, not owned
//!
//! [`CommitView`] borrows everything: the parent ids as a slice and the four text fields as
//! `&str`. On the loader thread, the commit loader parses one `git log` record into a reused
//! scratch buffer and appends it to the batch it is building (a string arena plus flat arrays;
//! it may use a `CommitView` for that step, or not: the batch type is the loader's). On the main
//! thread, the store hands out a `CommitView` borrowed from its own compact form for each row it
//! is asked about. Nothing is allocated per commit on the way, and the type never forces 100,000
//! times several `String`s. The view is 96 bytes on the stack and is never stored.
//!
//! Most commits have one parent, merges two, octopus merges more; a slice covers all of them with
//! no heap allocation per commit and no extra crate.

use std::ops::Range;

use crate::oid::ObjectId;
use crate::refs::GitRef;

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

/// The read side of the commit store: the commit and the ref labels at any loaded row.
///
/// Implemented by the commit loader's store; read by the graph view when it builds the visible
/// rows, every frame. The store lives on the main thread, inside the graph view's model, next to
/// the layout (see [`LoadEvent`](crate::LoadEvent) for how batches reach it), so reading needs no
/// lock and never waits for the loader.
///
/// # Contract for implementors
///
/// * Reads allocate nothing and cost O(1) or O(log batches) per row; the view calls them for the
///   30 to 80 visible rows every frame. (GPUI text is a `SharedString`, so the view copies the
///   `&str` it shows into its own small cache of the visible rows; that copy is the view's, not
///   the store's.)
/// * [`commit`](CommitRows::commit) returns `None` for a row that is not loaded (yet).
/// * [`labels`](CommitRows::labels) returns the refs pointing at that row's commit, in display
///   order: the checked-out branch first, then by [`RefKind`](crate::RefKind) (a detached `HEAD`,
///   local branches, remote-tracking branches, tags) and then by name; or an empty slice. The store resolves ref
///   targets to rows itself, as batches arrive, from the latest `RefsKnown` event, whichever of the
///   two comes first; a ref whose commit has not arrived yet is kept aside, not dropped. It keeps
///   no map from every commit id to its row (that would cost several MB at 100,000 commits and
///   nothing in iteration 1 needs it).
pub trait CommitRows {
    /// The number of rows loaded so far.
    fn row_count(&self) -> RowIndex;

    /// The commit at `row`, borrowing from the store, or `None` past the loaded rows.
    fn commit(&self, row: RowIndex) -> Option<CommitView<'_>>;

    /// The ref labels of the commit at `row`, in display order; empty when it has none or the row
    /// is not loaded.
    fn labels(&self, row: RowIndex) -> &[GitRef];
}

/// The write side of the commit store, used on the main thread by the graph view's model.
///
/// Implemented by the commit loader's store. The model drains the loader's channel and, for each
/// [`LoadEvent`](crate::LoadEvent):
///
/// * `Commits(batch)`: `let rows = store.append(batch);` then, for each row in `rows`,
///   `layout.push_commit(c.id, c.parents)` with `c = store.commit(row)`.
/// * `RefsKnown(refs)`: `store.set_refs(refs);`.
///
/// After the queue is empty the model notifies the view once. When the model has handled every
/// event queued so far, `store.row_count()` equals `layout.row_count()`; each `push_commit`
/// returns the row `append` assigned (the model may `debug_assert` it).
///
/// Row indices are stable: row `n` is the `n`th commit of the load, its commit never changes and
/// it is never moved or removed. (Its labels can change when refs are set again.) Store and
/// layout are for one load; a reload builds a new store and a new layout.
///
/// The iteration 0 probe's whole lane layout took 3 to 5 ms for 100,000 commits
/// (`spikes/NOTES.md`), so this per-batch work on the main thread is small.
pub trait CommitStore: CommitRows {
    /// The owned batch the loader thread builds and sends in `LoadEvent::Commits`.
    type Batch: Send + 'static;

    /// Appends a batch below the loaded rows, by move (the commit text is not copied), and
    /// resolves the labels of known refs whose commits are in it. Returns the rows it added, which
    /// start at the previous `row_count()`. An empty batch is allowed: it adds nothing and returns
    /// an empty range (`n..n`). The loader should not send one, but the model must not break on it.
    fn append(&mut self, batch: Self::Batch) -> Range<RowIndex>;

    /// Replaces all refs. Labels of loaded rows are resolved at once; refs whose commits have not
    /// arrived yet are resolved by later `append` calls.
    fn set_refs(&mut self, refs: Vec<GitRef>);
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

    /// A minimal store for the contract test: one commit per row, labels on row 0 only.
    struct TwoRows {
        parents: [ObjectId; 1],
        labels: Vec<GitRef>,
    }

    impl CommitRows for TwoRows {
        fn row_count(&self) -> RowIndex {
            2
        }
        fn commit(&self, row: RowIndex) -> Option<CommitView<'_>> {
            match row {
                0 => Some(commit(&self.parents)),
                1 => Some(commit(&[])),
                _ => None,
            }
        }
        fn labels(&self, row: RowIndex) -> &[GitRef] {
            if row == 0 {
                &self.labels
            } else {
                &[]
            }
        }
    }

    #[test]
    fn the_view_reads_rows_through_a_trait_object_borrowing_from_the_store() {
        let store = TwoRows {
            parents: [oid(1)],
            labels: vec![GitRef {
                kind: crate::refs::RefKind::LocalBranch,
                name: "main".into(),
                target: oid(9),
                is_checked_out: true,
            }],
        };
        let rows: &dyn CommitRows = &store;
        assert_eq!(rows.row_count(), 2);
        let top = rows.commit(0).unwrap();
        assert_eq!((top.subject, top.parents), ("Add things", &[oid(1)][..]));
        assert!(rows.commit(1).unwrap().is_root());
        assert!(rows.commit(2).is_none());
        assert_eq!(rows.labels(0)[0].name, "main");
        assert!(rows.labels(1).is_empty());
    }

    /// A naive store for the write-side contract test: a batch is a list of (id, parent) pairs.
    #[derive(Default)]
    struct NaiveStore {
        ids: Vec<ObjectId>,
        parents: Vec<Vec<ObjectId>>,
        refs: Vec<GitRef>,
        labels: Vec<Vec<GitRef>>,
    }

    impl NaiveStore {
        fn resolve(&mut self) {
            self.labels = self
                .ids
                .iter()
                .map(|id| {
                    let mut l: Vec<GitRef> = self
                        .refs
                        .iter()
                        .filter(|r| r.target == *id)
                        .cloned()
                        .collect();
                    l.sort_by(|a, b| (a.kind, &a.name).cmp(&(b.kind, &b.name)));
                    l
                })
                .collect();
        }
    }

    impl CommitRows for NaiveStore {
        fn row_count(&self) -> RowIndex {
            self.ids.len() as RowIndex
        }
        fn commit(&self, row: RowIndex) -> Option<CommitView<'_>> {
            let i = row as usize;
            Some(CommitView {
                id: *self.ids.get(i)?,
                parents: &self.parents[i],
                ..commit(&[])
            })
        }
        fn labels(&self, row: RowIndex) -> &[GitRef] {
            self.labels.get(row as usize).map_or(&[], |l| &l[..])
        }
    }

    impl CommitStore for NaiveStore {
        type Batch = Vec<(ObjectId, Vec<ObjectId>)>;
        fn append(&mut self, batch: Self::Batch) -> Range<RowIndex> {
            let start = self.row_count();
            for (id, parents) in batch {
                self.ids.push(id);
                self.parents.push(parents);
            }
            self.resolve();
            start..self.row_count()
        }
        fn set_refs(&mut self, refs: Vec<GitRef>) {
            self.refs = refs;
            self.resolve();
        }
    }

    fn label(kind: crate::refs::RefKind, name: &str, target: ObjectId) -> GitRef {
        GitRef {
            kind,
            name: name.into(),
            target,
            is_checked_out: false,
        }
    }

    #[test]
    fn the_model_drains_batches_into_the_store_and_the_layout() {
        use crate::graph::{GraphLayout, RowWindow};
        use crate::refs::RefKind;

        /// Records what it was given; one row per commit.
        #[derive(Default)]
        struct Recorder(Vec<(ObjectId, usize)>);
        impl GraphLayout for Recorder {
            fn push_commit(&mut self, id: ObjectId, parents: &[ObjectId]) -> RowIndex {
                self.0.push((id, parents.len()));
                self.0.len() as RowIndex - 1
            }
            fn row_count(&self) -> RowIndex {
                self.0.len() as RowIndex
            }
            fn max_width(&self) -> u32 {
                1
            }
            fn fill_window(&mut self, _: Range<RowIndex>, out: &mut RowWindow) {
                out.clear();
            }
        }

        let mut store = NaiveStore::default();
        let mut layout = Recorder::default();
        let mut drain = |store: &mut NaiveStore, batch| {
            for row in store.append(batch) {
                let c = store.commit(row).unwrap();
                assert_eq!(layout.push_commit(c.id, c.parents), row);
            }
        };
        // A tag arrives before its commit, a branch after.
        store.set_refs(vec![label(RefKind::Tag, "v1", oid(2))]);
        drain(&mut store, vec![(oid(3), vec![oid(2)])]);
        // An empty batch adds nothing and returns an empty range at the end.
        assert_eq!(store.append(vec![]), 1..1);
        drain(&mut store, vec![(oid(2), vec![oid(1)]), (oid(1), vec![])]);
        assert_eq!(store.row_count(), 3);
        assert_eq!(layout.0, vec![(oid(3), 1), (oid(2), 1), (oid(1), 0)]);
        assert_eq!(store.labels(1)[0].name, "v1");
        store.set_refs(vec![
            label(RefKind::Tag, "v1", oid(2)),
            label(RefKind::LocalBranch, "main", oid(2)),
        ]);
        let names: Vec<_> = store.labels(1).iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["main", "v1"]);
        assert!(store.labels(0).is_empty());
    }

    #[test]
    fn the_view_is_small_enough_to_pass_around() {
        // 20 id + 16 parents slice + 3 * 16 strings + 8 time + 2 offset = 94, padded to 96.
        assert_eq!(std::mem::size_of::<CommitView<'_>>(), 96);
    }
}
