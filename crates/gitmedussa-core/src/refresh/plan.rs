//! Which reads a change on disk needs: the smallest refresh that is correct.

use std::fmt;
use std::ops::{BitOr, BitOrAssign};

use crate::watch::Changes;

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
