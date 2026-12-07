//! Which reads a change on disk needs: the smallest refresh that is correct.

use std::fmt;
use std::ops::{BitOr, BitOrAssign};

use crate::watch::Changes;

use super::schedule::Start;

/// The reads one refresh makes. A set: several can be present at once.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Reads(u8);

impl Reads {
    /// Nothing to read.
    pub const NONE: Reads = Reads(0);
    /// The status of the work tree: the uncommitted row, its lists and counts, the notice of an
    /// operation in progress, and the commit `HEAD` names.
    pub const STATUS: Reads = Reads(1);
    /// The refs and `HEAD`, compared with what the graph was built from: labels move in place
    /// when that is exact, else the history is loaded again.
    pub const REFS: Reads = Reads(1 << 1);
    /// The names of the remotes (the remote groups of the left panel).
    pub const REMOTES: Reads = Reads(1 << 2);
    /// The stash list. The seam for the stash rows: a changed list needs a new history load.
    pub const STASHES: Reads = Reads(1 << 3);
    /// The inputs of the history that the ref listing does not show (`shallow`, grafts, replace
    /// refs): when one changed, the history is loaded again.
    pub const HISTORY_INPUTS: Reads = Reads(1 << 4);
    /// Every read.
    pub const ALL: Reads = Reads(0b1_1111);

    const NAMES: [(Reads, &'static str); 5] = [
        (Reads::STATUS, "STATUS"),
        (Reads::REFS, "REFS"),
        (Reads::REMOTES, "REMOTES"),
        (Reads::STASHES, "STASHES"),
        (Reads::HISTORY_INPUTS, "HISTORY_INPUTS"),
    ];

    /// True when nothing is to be read.
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// True when every read of `other` is present.
    pub fn contains(self, other: Reads) -> bool {
        self.0 & other.0 == other.0
    }
}

impl BitOr for Reads {
    type Output = Reads;
    fn bitor(self, rhs: Reads) -> Reads {
        Reads(self.0 | rhs.0)
    }
}

impl BitOrAssign for Reads {
    fn bitor_assign(&mut self, rhs: Reads) {
        self.0 |= rhs.0;
    }
}

impl fmt::Debug for Reads {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_empty() {
            return f.write_str("NONE");
        }
        let names: Vec<&str> = Reads::NAMES
            .iter()
            .filter(|(read, _)| self.contains(*read))
            .map(|(_, name)| *name)
            .collect();
        f.write_str(&names.join("|"))
    }
}

/// Whether a refresh loads the history again to compare it with the rows shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum History {
    /// No history load: nothing that can change the history was heard.
    Skip,
    /// Read the refs alone; load the history only when they differ from the refs the graph was
    /// built with (and then treat the watch as deaf: everything is read).
    IfRefsDiffer,
    /// Load the history and compare it with the rows shown.
    Compare,
}

/// Whether the repository's watcher can be trusted to have reported every change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatchState {
    /// A watcher runs, has not been lost, and its paths are still valid.
    Watching,
    /// No watcher (it could not start, was lost, or its paths are no longer valid).
    Off,
}

/// The reads of one refresh and whether it loads the history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The reads besides the history. [`Reads::REFS`] is the refs-only read; a history load
    /// lists the refs itself, so a plan that compares the history never has it.
    pub reads: Reads,
    /// Whether and when the history is loaded and compared.
    pub history: History,
}

/// The plan for `start`, with the watch in `watch`. `history_owed` is true when an earlier
/// refresh could not use its history load (a load that left stashes unresolved): the next one
/// compares again.
pub fn plan(_start: &Start, _watch: WatchState, _history_owed: bool) -> Plan {
    Plan {
        reads: Reads::NONE,
        history: History::Skip,
    }
}

/// The reads that the classes in `changes` need.
///
/// - The working files, the index and an operation's markers change only the status.
/// - A ref change also reads the status: `HEAD` is a ref, and when it moves the staged list and
///   the uncommitted row's link change although the index may not have been written. It reads
///   the remotes (their groups in the left panel) and the inputs of the history outside the
///   listing (`shallow` and replace refs are refs to the watcher).
/// - A stash change reads the refs and `HEAD` and the stash list: the stash entries are labels
///   (and, once the stash rows land, rows) compared like the other refs.
/// - A rescan reads everything, whatever other classes come with it.
pub fn reads_for(changes: Changes) -> Reads {
    if changes.contains(Changes::RESCAN) {
        return Reads::ALL;
    }
    let mut reads = Reads::NONE;
    if changes.intersects(Changes::WORK_FILES | Changes::INDEX | Changes::OPERATION) {
        reads |= Reads::STATUS;
    }
    if changes.contains(Changes::REFS) {
        reads |= Reads::REFS | Reads::REMOTES | Reads::HISTORY_INPUTS | Reads::STATUS;
    }
    if changes.contains(Changes::STASH) {
        reads |= Reads::REFS | Reads::STASHES;
    }
    reads
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_changed_reads_nothing() {
        assert_eq!(reads_for(Changes::NONE), Reads::NONE);
    }

    #[test]
    fn working_files_the_index_and_an_operation_need_only_a_new_status() {
        for class in [Changes::WORK_FILES, Changes::INDEX, Changes::OPERATION] {
            assert_eq!(reads_for(class), Reads::STATUS, "{class:?}");
        }
        assert_eq!(
            reads_for(Changes::WORK_FILES | Changes::INDEX | Changes::OPERATION),
            Reads::STATUS
        );
    }

    #[test]
    fn a_ref_change_reads_the_refs_the_remotes_the_history_inputs_and_the_status() {
        // `HEAD` is a ref: when it moves, the staged list and the uncommitted row's link change
        // although the index may not have been written.
        assert_eq!(
            reads_for(Changes::REFS),
            Reads::REFS | Reads::REMOTES | Reads::HISTORY_INPUTS | Reads::STATUS
        );
    }

    #[test]
    fn a_stash_change_reads_the_refs_and_the_stashes() {
        // The stash entries are refs of their own (labels and, once the stash rows land, rows).
        assert_eq!(reads_for(Changes::STASH), Reads::REFS | Reads::STASHES);
    }

    #[test]
    fn a_rescan_reads_everything_whatever_comes_with_it() {
        assert_eq!(reads_for(Changes::RESCAN), Reads::ALL);
        assert_eq!(reads_for(Changes::RESCAN | Changes::INDEX), Reads::ALL);
    }

    #[test]
    fn classes_together_need_the_union_of_their_reads() {
        assert_eq!(
            reads_for(Changes::STASH | Changes::WORK_FILES),
            Reads::REFS | Reads::STASHES | Reads::STATUS
        );
    }

    fn changes(changes: Changes) -> Start {
        Start {
            changes,
            heard_during_load: Changes::NONE,
            catch_up: false,
        }
    }

    fn watched(start: Start) -> Plan {
        plan(&start, WatchState::Watching, false)
    }

    #[test]
    fn work_files_the_index_and_an_operation_read_the_status_and_no_history() {
        for class in [Changes::WORK_FILES, Changes::INDEX, Changes::OPERATION] {
            assert_eq!(
                watched(changes(class)),
                Plan {
                    reads: Reads::STATUS,
                    history: History::Skip
                },
                "{class:?}"
            );
        }
    }

    #[test]
    fn a_ref_change_compares_the_history_and_reads_the_remotes_and_the_status() {
        // `HEAD` is a ref: when it moves the staged list changes. `shallow` and replace refs are
        // refs to the watcher and change the history without changing the ref listing, so the
        // history is always compared.
        assert_eq!(
            watched(changes(Changes::REFS)),
            Plan {
                reads: Reads::REMOTES | Reads::STATUS,
                history: History::Compare
            }
        );
    }

    #[test]
    fn a_stash_change_compares_the_history_and_reads_the_stashes() {
        assert_eq!(
            watched(changes(Changes::STASH)),
            Plan {
                reads: Reads::STASHES,
                history: History::Compare
            }
        );
    }

    #[test]
    fn a_rescan_reads_everything_and_compares_the_history() {
        let everything = Plan {
            reads: Reads::STATUS | Reads::REMOTES | Reads::STASHES,
            history: History::Compare,
        };
        assert_eq!(watched(changes(Changes::RESCAN)), everything);
        assert_eq!(
            watched(changes(Changes::RESCAN | Changes::INDEX)),
            everything
        );
    }

    #[test]
    fn a_catch_up_with_a_trusted_watch_and_nothing_heard_reads_the_refs_alone() {
        let start = Start {
            catch_up: true,
            ..changes(Changes::NONE)
        };
        assert_eq!(
            watched(start),
            Plan {
                reads: Reads::REFS,
                history: History::IfRefsDiffer
            }
        );
        let with_files = Start {
            catch_up: true,
            ..changes(Changes::WORK_FILES)
        };
        assert_eq!(
            watched(with_files),
            Plan {
                reads: Reads::REFS | Reads::STATUS,
                history: History::IfRefsDiffer
            }
        );
    }

    #[test]
    fn a_catch_up_with_a_ref_change_held_compares_the_history() {
        let start = Start {
            catch_up: true,
            ..changes(Changes::REFS)
        };
        assert_eq!(watched(start).history, History::Compare);
        assert!(!watched(start).reads.contains(Reads::REFS));
    }

    #[test]
    fn without_a_trusted_watch_every_refresh_reads_everything_and_compares() {
        let everything = Plan {
            reads: Reads::STATUS | Reads::REMOTES | Reads::STASHES,
            history: History::Compare,
        };
        for start in [
            Start {
                catch_up: true,
                ..changes(Changes::NONE)
            },
            changes(Changes::WORK_FILES),
        ] {
            assert_eq!(plan(&start, WatchState::Off, false), everything);
        }
    }

    #[test]
    fn a_history_class_heard_during_a_load_compares_the_history() {
        // The refs were listed beside the log: what the graph was built from may not show it.
        for class in [Changes::REFS, Changes::STASH, Changes::RESCAN] {
            let start = Start {
                changes: Changes::WORK_FILES | class,
                heard_during_load: class,
                catch_up: false,
            };
            assert_eq!(watched(start).history, History::Compare, "{class:?}");
        }
    }

    #[test]
    fn a_history_load_that_could_not_be_used_is_owed_to_the_next_refresh() {
        let plan = plan(&changes(Changes::WORK_FILES), WatchState::Watching, true);
        assert_eq!(plan.history, History::Compare);
        assert!(plan.reads.contains(Reads::STATUS));
    }

    #[test]
    fn reads_print_their_names() {
        assert_eq!(format!("{:?}", Reads::NONE), "NONE");
        assert_eq!(
            format!("{:?}", Reads::STATUS | Reads::STASHES),
            "STATUS|STASHES"
        );
        assert!(Reads::ALL.contains(Reads::HISTORY_INPUTS));
    }
}
