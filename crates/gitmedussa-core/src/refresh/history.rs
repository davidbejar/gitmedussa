//! The history load of a refresh, consumed by comparing it with the rows shown instead of
//! filling a new store: see [`HistoryCheck`].

use crate::commit::RowIndex;
use crate::error::Error;
use crate::event::LoadEvent;
use crate::refs::GitRef;
use crate::stash::Stash;
use crate::store::{CommitBatch, CommitTable, LoadComparison};

/// What one event of the refresh's history load means for the view.
#[derive(Debug)]
pub enum Step {
    /// Nothing to do yet.
    Continue,
    /// The load ended with every row equal to the rows shown, and as many: only the labels
    /// change, and the stash list (its numbers and messages come from the record, so they can
    /// change while the rows do not).
    Same {
        /// The refs the load listed (empty when it listed none).
        refs: Vec<GitRef>,
        /// The stashes the load announced last (empty when it announced none).
        stashes: Vec<Stash>,
    },
    /// The first batch already differs: nothing of the load was dropped, so the same load can
    /// fill a new store. The caller drops the graph shown, appends `first`, applies `refs` (when
    /// the load listed them before), and goes on with the rest of the same load.
    Rebuild {
        /// The batch that differs, the first of the load.
        first: CommitBatch,
        /// The refs listed before it, if any.
        refs: Option<Vec<GitRef>>,
        /// The stashes announced before it, if any.
        stashes: Option<Vec<Stash>>,
    },
    /// The rows differ after rows of the load were already dropped: the caller stops this load
    /// and starts a new one that fills a new store.
    Restart,
    /// The load says nothing may be built from it (the seam for a load whose stashes could not
    /// be resolved): the view stays as it is and the next refresh compares again.
    Retry,
    /// The load failed; the view stays as it is.
    Failed(Error),
}

/// The comparison of a refresh's history load with the rows shown. It keeps a position, the
/// count of batches compared and the refs the load listed; every batch is dropped after it is
/// compared, so it holds no rows.
#[derive(Debug, Default)]
pub struct HistoryCheck {
    comparison: LoadComparison,
    batches: u32,
    refs: Option<Vec<GitRef>>,
    stashes: Option<Vec<Stash>>,
    ended: bool,
}

impl HistoryCheck {
    /// A check at the start of a load.
    pub fn new() -> HistoryCheck {
        HistoryCheck::default()
    }

    /// Takes the next event of the load, comparing against `shown`.
    pub fn feed(&mut self, shown: &CommitTable, event: LoadEvent<CommitBatch>) -> Step {
        if self.ended {
            return Step::Continue;
        }
        let unusable = unusable_end(&event);
        let step = match event {
            // Stash rows are rows of the batches, so the comparison covers them. A list announced
            // before the first batch goes with a rebuild; a later one comes in the same stream.
            LoadEvent::Opened(_) => Step::Continue,
            LoadEvent::StashesKnown(stashes) => {
                self.stashes = Some(stashes);
                Step::Continue
            }
            LoadEvent::RefsKnown(refs) => {
                self.refs = Some(refs);
                Step::Continue
            }
            LoadEvent::Commits(batch) => {
                let first = self.batches == 0;
                self.batches += 1;
                if self.comparison.compare(shown, &batch) {
                    Step::Continue
                } else if first {
                    Step::Rebuild {
                        first: batch,
                        refs: self.refs.take(),
                        stashes: self.stashes.take(),
                    }
                } else {
                    Step::Restart
                }
            }
            LoadEvent::Finished { .. } if unusable => Step::Retry,
            LoadEvent::Finished { total, .. } => {
                if self.comparison.is_same(shown, total) {
                    Step::Same {
                        refs: self.refs.take().unwrap_or_default(),
                        stashes: self.stashes.take().unwrap_or_default(),
                    }
                } else {
                    Step::Restart
                }
            }
            LoadEvent::Failed(error) => Step::Failed(error),
        };
        self.ended = !matches!(step, Step::Continue);
        step
    }

    /// True once a final step was given; later events are ignored.
    pub fn has_ended(&self) -> bool {
        self.ended
    }

    /// The rows of the load found equal to the rows shown so far.
    pub fn rows_equal(&self) -> RowIndex {
        self.comparison.rows_equal()
    }
}

/// True when a load's end says nothing may be built from it: the load could not decide which
/// commits are stash helpers, so its rows may differ from a load of the same repository.
fn unusable_end(event: &LoadEvent<CommitBatch>) -> bool {
    matches!(
        event,
        LoadEvent::Finished {
            stashes_unresolved: true,
            ..
        }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commit::{CommitStore, CommitView};
    use crate::oid::ObjectId;
    use crate::refs::RefKind;
    use crate::store::CommitBatchBuilder;

    fn oid(n: u32) -> ObjectId {
        let mut a = [0u8; 20];
        a[..4].copy_from_slice(&n.to_be_bytes());
        ObjectId::from_bytes(a)
    }

    /// The batches of a load of the line `top..top + n` (newest first), cut every `cut` rows.
    fn batches(top: u32, n: u32, cut: u32) -> Vec<CommitBatch> {
        let mut b = CommitBatchBuilder::new();
        let mut out = Vec::new();
        for i in top..top + n {
            let parents: Vec<ObjectId> = if i + 1 < top + n {
                vec![oid(i + 1)]
            } else {
                vec![]
            };
            b.push(CommitView {
                id: oid(i),
                parents: &parents,
                author_name: "A",
                author_email: "a@example.com",
                author_time: 1_700_000_000 - i64::from(i),
                author_utc_offset_minutes: 0,
                subject: "s",
            });
            if (i - top + 1).is_multiple_of(cut) {
                out.push(b.take_batch());
            }
        }
        if !b.is_empty() {
            out.push(b.take_batch());
        }
        out
    }

    fn shown(top: u32, n: u32) -> CommitTable {
        let mut t = CommitTable::new();
        for batch in batches(top, n, 10) {
            t.append(batch);
        }
        t
    }

    fn refs(target: u32) -> Vec<GitRef> {
        vec![GitRef {
            kind: RefKind::LocalBranch,
            name: "main".into(),
            target: oid(target),
            is_checked_out: true,
        }]
    }

    /// Feeds a whole load: refs first, then the batches, then the end. The steps that were not
    /// `Continue`, by name.
    fn run(check: &mut HistoryCheck, shown: &CommitTable, top: u32, n: u32) -> Vec<String> {
        let mut events = vec![LoadEvent::RefsKnown(refs(top))];
        events.extend(batches(top, n, 7).into_iter().map(LoadEvent::Commits));
        events.push(LoadEvent::Finished {
            total: n,
            stashes_unresolved: false,
        });
        events
            .into_iter()
            .map(|e| check.feed(shown, e))
            .filter(|s| !matches!(s, Step::Continue))
            .map(|s| match s {
                Step::Same { refs: r, .. } => format!("same {}", r.len()),
                Step::Rebuild { first, refs, .. } => {
                    format!("rebuild {} {}", first.len(), refs.map_or(0, |r| r.len()))
                }
                Step::Restart => "restart".into(),
                Step::Retry => "retry".into(),
                Step::Failed(_) => "failed".into(),
                Step::Continue => unreachable!(),
            })
            .collect()
    }

    #[test]
    fn the_same_rows_to_the_end_change_only_the_labels() {
        let table = shown(0, 30);
        let mut check = HistoryCheck::new();
        assert_eq!(run(&mut check, &table, 0, 30), ["same 1"]);
        assert!(check.has_ended());
    }

    #[test]
    fn a_load_that_left_its_stashes_unresolved_is_not_used() {
        let table = shown(0, 30);
        let mut check = HistoryCheck::new();
        for batch in batches(0, 30, 7) {
            assert!(matches!(
                check.feed(&table, LoadEvent::Commits(batch)),
                Step::Continue
            ));
        }
        let end = LoadEvent::Finished {
            total: 30,
            stashes_unresolved: true,
        };
        assert!(matches!(check.feed(&table, end), Step::Retry));
        assert!(check.has_ended());
    }

    #[test]
    fn a_stash_list_announced_before_the_rows_goes_with_the_rebuild() {
        let table = shown(5, 30);
        let mut check = HistoryCheck::new();
        let stash = Stash {
            id: oid(0),
            index: 0,
            message: b"WIP on main: top".to_vec().into(),
            time: 0,
            branch: None,
            base: oid(1),
            index_commit: oid(900),
            untracked_commit: None,
        };
        let step = check.feed(&table, LoadEvent::StashesKnown(vec![stash.clone()]));
        assert!(matches!(step, Step::Continue));
        let first = batches(0, 35, 7).remove(0);
        match check.feed(&table, LoadEvent::Commits(first)) {
            Step::Rebuild { stashes, .. } => assert_eq!(stashes, Some(vec![stash])),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn new_commits_on_top_rebuild_from_the_same_load() {
        let table = shown(5, 30);
        let mut check = HistoryCheck::new();
        assert_eq!(run(&mut check, &table, 0, 35), ["rebuild 7 1"]);
        assert!(check.has_ended(), "the rest of the load is the caller's");
    }

    #[test]
    fn a_difference_after_a_dropped_batch_restarts_the_load() {
        let table = shown(0, 30);
        let mut check = HistoryCheck::new();
        // The same top, but the history is longer below row 20.
        let steps = run(&mut check, &table, 0, 40);
        assert_eq!(steps, ["restart"]);
        assert_eq!(check.rows_equal(), 29, "row 29 now has a parent");
    }

    #[test]
    fn rows_removed_at_the_end_restart_the_load() {
        // Shown: the line 0..20 and below it a branch of its own, 100..110, which a deleted
        // branch reached. The new load lists the line alone: equal rows, fewer of them.
        let mut b = CommitBatchBuilder::new();
        for (i, parent) in (0..20u32)
            .map(|i| (i, (i < 19).then_some(i + 1)))
            .chain((100..110u32).map(|i| (i, (i < 109).then_some(i + 1))))
        {
            let parents: Vec<ObjectId> = parent.map(oid).into_iter().collect();
            b.push(CommitView {
                id: oid(i),
                parents: &parents,
                author_name: "A",
                author_email: "a@example.com",
                author_time: 1_700_000_000 - i64::from(i),
                author_utc_offset_minutes: 0,
                subject: "s",
            });
        }
        let mut table = CommitTable::new();
        table.append(b.take_batch());
        let mut check = HistoryCheck::new();
        let steps = run(&mut check, &table, 0, 20);
        assert_eq!(steps, ["restart"]);
        assert_eq!(check.rows_equal(), 20);
    }

    #[test]
    fn a_failed_load_leaves_the_view_and_ends_the_check() {
        let table = shown(0, 30);
        let mut check = HistoryCheck::new();
        let step = check.feed(
            &table,
            LoadEvent::Failed(Error::GitIo {
                command: "git log".into(),
                detail: "gone".into(),
            }),
        );
        assert!(matches!(step, Step::Failed(_)), "{step:?}");
        assert!(check.has_ended());
        assert!(matches!(
            check.feed(
                &table,
                LoadEvent::Finished {
                    total: 0,
                    stashes_unresolved: false
                }
            ),
            Step::Continue
        ));
    }

    #[test]
    fn an_empty_history_against_no_rows_is_the_same() {
        let table = CommitTable::new();
        let mut check = HistoryCheck::new();
        let step = check.feed(
            &table,
            LoadEvent::Finished {
                total: 0,
                stashes_unresolved: false,
            },
        );
        assert!(
            matches!(step, Step::Same { ref refs, .. } if refs.is_empty()),
            "{step:?}"
        );
    }

    #[test]
    fn the_last_stash_list_announced_goes_with_the_same_rows() {
        let table = shown(0, 5);
        let mut check = HistoryCheck::new();
        let stash = |index: usize, message: &[u8]| Stash {
            id: oid(1),
            index,
            message: message.to_vec().into(),
            time: 0,
            branch: None,
            base: oid(2),
            index_commit: oid(900),
            untracked_commit: None,
        };
        check.feed(&table, LoadEvent::StashesKnown(vec![stash(0, b"old")]));
        for batch in batches(0, 5, 10) {
            check.feed(&table, LoadEvent::Commits(batch));
        }
        check.feed(&table, LoadEvent::StashesKnown(vec![stash(1, b"renamed")]));
        let end = LoadEvent::Finished {
            total: 5,
            stashes_unresolved: false,
        };
        match check.feed(&table, end) {
            Step::Same { stashes, .. } => assert_eq!(stashes, vec![stash(1, b"renamed")]),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_last_refs_listed_are_the_ones_reported() {
        let table = shown(0, 5);
        let mut check = HistoryCheck::new();
        check.feed(&table, LoadEvent::RefsKnown(refs(3)));
        for batch in batches(0, 5, 10) {
            check.feed(&table, LoadEvent::Commits(batch));
        }
        check.feed(&table, LoadEvent::RefsKnown(refs(0)));
        let step = check.feed(
            &table,
            LoadEvent::Finished {
                total: 5,
                stashes_unresolved: false,
            },
        );
        assert!(
            matches!(step, Step::Same { ref refs, .. } if refs[0].target == oid(0)),
            "{step:?}"
        );
    }
}
