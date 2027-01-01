//! Which reads a refresh makes, and whether it loads the history: the smallest refresh that is
//! correct.
//!
//! The history is loaded and compared with the rows shown only when something that can change
//! it may have changed: a ref or stash change, a rescan, a window catch-up whose refs listing
//! differs, or any refresh of a repository that is not watched. The comparison is exact (see
//! `LoadComparison`); the refs listing alone is not (replace refs, `shallow` and grafts change
//! the history without changing it), so it only decides when the watch says nothing changed.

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
    /// The refs alone (the ref listing, and `HEAD` when it is detached) and the stash record,
    /// compared with what the graph was built from. A history load lists them itself.
    pub const REFS: Reads = Reads(1 << 1);
    /// The names of the remotes (the remote groups of the left panel).
    pub const REMOTES: Reads = Reads(1 << 2);
    /// The stash list (the left panel's stashes). The seam for the stash package.
    pub const STASHES: Reads = Reads(1 << 3);

    const NAMES: [(Reads, &'static str); 4] = [
        (Reads::STATUS, "STATUS"),
        (Reads::REFS, "REFS"),
        (Reads::REMOTES, "REMOTES"),
        (Reads::STASHES, "STASHES"),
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
/// compares again. A window catch-up always reads the status, also when it compares.
pub fn plan(start: &Start, watch: WatchState, history_owed: bool) -> Plan {
    let history_classes = Changes::REFS | Changes::STASH | Changes::RESCAN;
    let everything = Plan {
        reads: Reads::STATUS | Reads::REMOTES | Reads::STASHES,
        history: History::Compare,
    };
    if watch == WatchState::Off || start.changes.contains(Changes::RESCAN) {
        return everything;
    }
    let mut reads = Reads::NONE;
    if start
        .changes
        .intersects(Changes::WORK_FILES | Changes::INDEX | Changes::OPERATION | Changes::REFS)
    {
        reads |= Reads::STATUS;
    }
    if start.changes.contains(Changes::REFS) {
        reads |= Reads::REMOTES;
    }
    if start.changes.contains(Changes::STASH) {
        reads |= Reads::STASHES;
    }
    let history = if start.changes.intersects(history_classes) || history_owed {
        if start.catch_up {
            // The catch-up covers what a deaf watch missed in the work tree too.
            reads |= Reads::STATUS;
        }
        History::Compare
    } else if start.catch_up {
        // The catch-up covers a deaf or missing watch: what it may have missed in the work
        // tree (the status) and in the history (the refs and the stash record).
        reads |= Reads::REFS | Reads::STATUS;
        History::IfRefsDiffer
    } else {
        History::Skip
    };
    Plan { reads, history }
}

/// Whether a refresh that starts as `start` reads the folders Git ignores as a whole again, for
/// the watcher's list (decision item 16): on a change of the index, of an ignore-rule file, on a
/// rescan, on the window's catch-up and on a manual refresh (a rescan). An ordinary change of
/// working files, refs or the stash does not. The read follows the status read of the refresh,
/// and only a repository with a watcher makes it.
pub fn reads_ignored_folders(start: &Start) -> bool {
    start.catch_up
        || start.manual
        || start
            .changes
            .intersects(Changes::INDEX | Changes::IGNORE_RULES | Changes::RESCAN)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changes(changes: Changes) -> Start {
        Start {
            changes,
            catch_up: false,
            manual: false,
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

    /// The watcher sends the ignore-rules class only with the work files. Its reads are a
    /// work-file change's; what it adds is the read of the ignored folders
    /// ([`reads_ignored_folders`]).
    #[test]
    fn an_ignore_rule_change_plans_as_a_work_file_change() {
        let rules = Changes::WORK_FILES | Changes::IGNORE_RULES;
        assert_eq!(
            watched(changes(rules)),
            watched(changes(Changes::WORK_FILES))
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
    fn a_catch_up_with_a_trusted_watch_and_nothing_heard_reads_the_status_and_the_refs() {
        // The catch-up covers a deaf watch: the status and the refs (with the stash record),
        // never the history unless they moved.
        let start = Start {
            catch_up: true,
            ..changes(Changes::NONE)
        };
        assert_eq!(
            watched(start),
            Plan {
                reads: Reads::REFS | Reads::STATUS,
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

    /// The catch-up covers what a deaf watch missed in the work tree too: it reads the status
    /// also when it compares the history (a held change of the stash, or a comparison owed).
    #[test]
    fn a_catch_up_that_compares_the_history_still_reads_the_status() {
        for (what, held, owed) in [
            ("a held stash change", Changes::STASH, false),
            ("a comparison owed", Changes::NONE, true),
            ("a held ref change", Changes::REFS, false),
        ] {
            let start = Start {
                catch_up: true,
                ..changes(held)
            };
            let plan = plan(&start, WatchState::Watching, owed);
            assert_eq!(plan.history, History::Compare, "{what}");
            assert!(plan.reads.contains(Reads::STATUS), "{what}");
            assert!(!plan.reads.contains(Reads::REFS), "{what}");
        }
        // Without the catch-up, a stash change alone still reads no status.
        assert!(
            !watched(changes(Changes::STASH))
                .reads
                .contains(Reads::STATUS)
        );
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
    fn a_history_load_that_could_not_be_used_is_owed_to_the_next_refresh() {
        let plan = plan(&changes(Changes::WORK_FILES), WatchState::Watching, true);
        assert_eq!(plan.history, History::Compare);
        assert!(plan.reads.contains(Reads::STATUS));
    }

    #[test]
    fn the_index_the_ignore_rules_and_a_rescan_read_the_ignored_folders() {
        for class in [
            Changes::INDEX,
            Changes::WORK_FILES | Changes::IGNORE_RULES,
            Changes::IGNORE_RULES,
            Changes::RESCAN,
            Changes::WORK_FILES | Changes::INDEX,
            Changes::REFS | Changes::RESCAN,
        ] {
            assert!(reads_ignored_folders(&changes(class)), "{class:?}");
        }
    }

    /// An ordinary file edit costs one status read and no read of the ignored folders.
    #[test]
    fn work_files_refs_the_stash_and_an_operation_alone_do_not() {
        for class in [
            Changes::NONE,
            Changes::WORK_FILES,
            Changes::REFS,
            Changes::STASH,
            Changes::OPERATION,
            Changes::WORK_FILES | Changes::REFS | Changes::STASH | Changes::OPERATION,
        ] {
            assert!(!reads_ignored_folders(&changes(class)), "{class:?}");
        }
    }

    /// The global excludes file and the configuration outside the repository are not watched:
    /// the window's catch-up and a manual refresh read the folders again.
    #[test]
    fn a_catch_up_and_a_manual_refresh_read_the_ignored_folders() {
        for class in [Changes::NONE, Changes::WORK_FILES] {
            let catch_up = Start {
                catch_up: true,
                ..changes(class)
            };
            assert!(reads_ignored_folders(&catch_up), "catch-up {class:?}");
            let manual = Start {
                manual: true,
                ..changes(class)
            };
            assert!(reads_ignored_folders(&manual), "manual {class:?}");
        }
    }

    /// What the schedule starts for the user's request, and for what a watcher held in its
    /// debounce when it was taken (`resume()`): both are judged by the same test.
    #[test]
    fn the_schedules_manual_refresh_and_merged_classes_are_judged_the_same() {
        use crate::refresh::{Outcome, RefreshRule, RefreshSchedule, WindowFacts};
        let facts = WindowFacts {
            visible: true,
            active: true,
        };
        let mut schedule = RefreshSchedule::new(RefreshRule::for_this_platform(), facts);
        assert_eq!(schedule.first_load_finished(), None);
        let manual = schedule.refresh_now().expect("a manual refresh starts");
        assert!(reads_ignored_folders(&manual));
        assert_eq!(schedule.signal(Changes::WORK_FILES), None, "one runs");
        assert_eq!(schedule.signal(Changes::IGNORE_RULES), None, "merged");
        let next = schedule.refresh_finished(Outcome::Done).unwrap();
        assert!(reads_ignored_folders(&next));
    }

    #[test]
    fn reads_print_their_names() {
        assert_eq!(format!("{:?}", Reads::NONE), "NONE");
        assert_eq!(
            format!("{:?}", Reads::STATUS | Reads::STASHES),
            "STATUS|STASHES"
        );
        assert!((Reads::STATUS | Reads::REFS).contains(Reads::REFS));
    }
}
