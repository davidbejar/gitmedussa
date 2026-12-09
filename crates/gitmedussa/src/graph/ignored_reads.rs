//! The folders Git ignores as a whole, as the refresh hands them to the watcher (decision item
//! 16): which read's list is given, to which watcher, and when the status must be read once more.
//!
//! Reads run in the background and are numbered when they start; only the last one started is
//! given, and only to the watcher it was started for. A watcher started again starts with no list
//! and is owed a read of its own. A read that fails gives the empty list: the watcher then hears
//! everything. A list that no longer holds a folder the watcher's last list held means changes in
//! that folder were dropped while it was listed: the status is read once more. Not when Git did
//! not answer: that read would wait on it again, and the refresh it starts would take away the
//! note that says Git was stopped. The next change heard reads the status.

use gitmedussa_core::{Error, Result};
use std::collections::HashSet;
use std::path::PathBuf;

/// What a read of the ignored folders found: the folders, relative to the work tree; `None`
/// when there is no work tree.
pub(super) type Found = Result<Option<Vec<PathBuf>>>;

/// A list to give to the watcher.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Give {
    /// The folders whose changes the watcher drops.
    pub(super) dirs: Vec<PathBuf>,
    /// The list lost a folder the watcher's last list held: read the status once more.
    pub(super) stale: bool,
}

/// The reads of the ignored folders of one open repository. Watchers are told apart by their
/// number in the refresh's slot.
#[derive(Debug, Default)]
pub(super) struct IgnoredReads {
    /// The number of the last read started.
    started: u64,
    /// The watcher the last read was started for (or given the empty list for).
    read_for: Option<u32>,
    /// The last list given, and the watcher it was given to.
    given: Vec<PathBuf>,
    given_to: Option<u32>,
    /// The refresh that runs reads the folders after its status read.
    wanted: bool,
}

impl IgnoredReads {
    /// The refresh that starts reads the folders after its status read when `wanted`.
    pub(super) fn want(&mut self, wanted: bool) {
        self.wanted = wanted;
    }

    /// Whether the refresh that runs reads the folders; asked once, when its status read ends.
    pub(super) fn take_wanted(&mut self) -> bool {
        std::mem::take(&mut self.wanted)
    }

    /// True when no read was started for `watcher`: a watcher that started after the last read.
    pub(super) fn owed(&self, watcher: u32) -> bool {
        self.read_for != Some(watcher)
    }

    /// A read for `watcher` starts, in place of any read still running: its number.
    pub(super) fn start(&mut self, watcher: u32) -> u64 {
        self.started += 1;
        self.read_for = Some(watcher);
        self.started
    }

    /// True when `read` is the last read started: no newer one took its place.
    pub(super) fn is_current(&self, read: u64) -> bool {
        read == self.started
    }

    /// The read numbered `read`, started for `watcher`, found `found`; `current` is the watcher
    /// that runs now. The list to give it, if any: none for a read that a later one replaced,
    /// for a watcher that is no longer the one running, when there is no work tree, or when the
    /// watcher holds that list already.
    pub(super) fn ended(
        &mut self,
        read: u64,
        watcher: u32,
        current: Option<u32>,
        found: Found,
    ) -> Option<Give> {
        if read != self.started || current != Some(watcher) {
            return None;
        }
        let (dirs, stopped) = match found {
            Ok(Some(dirs)) => (dirs, false),
            Ok(None) => return None,
            Err(error) => (Vec::new(), matches!(error, Error::GitStopped { .. })),
        };
        self.give(watcher, dirs).map(|give| Give {
            stale: give.stale && !stopped,
            ..give
        })
    }

    /// No read for `watcher` (Git did not answer the status read): it is given the empty list
    /// (unless it holds no list), since the last one may be stale, and a read still running is
    /// not given. The status is
    /// not read once more for it: the refresh that was stopped reads everything when it is
    /// tried again.
    pub(super) fn clear(&mut self, watcher: u32) -> Option<Give> {
        self.started += 1;
        self.read_for = Some(watcher);
        self.give(watcher, Vec::new()).map(|give| Give {
            stale: false,
            ..give
        })
    }

    /// `dirs` for `watcher`; nothing when it holds that list already (most reads find the same
    /// list, and replacing it costs the watcher a new set).
    fn give(&mut self, watcher: u32, dirs: Vec<PathBuf>) -> Option<Give> {
        let same_watcher = self.given_to == Some(watcher);
        if same_watcher && self.given == dirs {
            return None;
        }
        let stale = same_watcher && {
            let now: HashSet<&PathBuf> = dirs.iter().collect();
            self.given.iter().any(|folder| !now.contains(folder))
        };
        self.given.clone_from(&dirs);
        self.given_to = Some(watcher);
        Some(Give { dirs, stale })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    fn found(names: &[&str]) -> Found {
        Ok(Some(list(names)))
    }

    fn failed() -> Found {
        Err(Error::malformed_output("git status", "test"))
    }

    fn give(names: &[&str], stale: bool) -> Option<Give> {
        Some(Give {
            dirs: list(names),
            stale,
        })
    }

    #[test]
    fn a_read_gives_its_list_to_the_watcher_it_was_started_for() {
        let mut reads = IgnoredReads::default();
        assert!(reads.owed(1));
        let read = reads.start(1);
        assert!(!reads.owed(1));
        assert_eq!(
            reads.ended(read, 1, Some(1), found(&["target"])),
            give(&["target"], false)
        );
    }

    #[test]
    fn only_the_last_read_started_is_current() {
        let mut reads = IgnoredReads::default();
        let older = reads.start(1);
        assert!(reads.is_current(older));
        let newer = reads.start(1);
        assert!(!reads.is_current(older));
        assert!(reads.is_current(newer));
        reads.clear(1);
        assert!(
            !reads.is_current(newer),
            "a clear replaces the read running"
        );
    }

    #[test]
    fn a_read_that_a_later_one_replaced_gives_nothing() {
        let mut reads = IgnoredReads::default();
        let older = reads.start(1);
        let newer = reads.start(1);
        assert_eq!(
            reads.ended(newer, 1, Some(1), found(&["b"])),
            give(&["b"], false)
        );
        assert_eq!(reads.ended(older, 1, Some(1), found(&["a"])), None);
        // The older one ending first gives nothing either.
        let older = reads.start(1);
        let newer = reads.start(1);
        assert_eq!(reads.ended(older, 1, Some(1), found(&["a"])), None);
        assert_eq!(
            reads.ended(newer, 1, Some(1), found(&["b", "c"])),
            give(&["b", "c"], false)
        );
    }

    #[test]
    fn a_read_for_a_watcher_that_was_replaced_gives_nothing_and_the_new_one_is_owed() {
        let mut reads = IgnoredReads::default();
        let read = reads.start(1);
        assert_eq!(reads.ended(read, 1, Some(2), found(&["a"])), None);
        assert_eq!(reads.ended(read, 1, None, found(&["a"])), None);
        assert!(reads.owed(2));
    }

    #[test]
    fn a_read_that_fails_gives_the_empty_list() {
        let mut reads = IgnoredReads::default();
        let read = reads.start(1);
        assert_eq!(reads.ended(read, 1, Some(1), failed()), give(&[], false));
    }

    #[test]
    fn a_read_that_git_stopped_gives_the_empty_list_and_is_never_stale() {
        let mut reads = IgnoredReads::default();
        let read = reads.start(1);
        reads.ended(read, 1, Some(1), found(&["target"]));
        let read = reads.start(1);
        let stopped = Err(Error::git_stopped(
            "git status",
            gitmedussa_core::RunOrigin::Refresh,
        ));
        assert_eq!(reads.ended(read, 1, Some(1), stopped), give(&[], false));
    }

    #[test]
    fn no_work_tree_gives_nothing() {
        let mut reads = IgnoredReads::default();
        let read = reads.start(1);
        assert_eq!(reads.ended(read, 1, Some(1), Ok(None)), None);
        assert!(!reads.owed(1), "read: it is not asked again");
    }

    #[test]
    fn a_list_that_lost_a_folder_is_stale_and_one_that_grew_is_not() {
        let mut reads = IgnoredReads::default();
        let read = reads.start(1);
        reads.ended(read, 1, Some(1), found(&["target", "out"]));
        let read = reads.start(1);
        assert_eq!(
            reads.ended(read, 1, Some(1), found(&["out", "target", "web"])),
            give(&["out", "target", "web"], false),
            "the same folders in another order, and one more"
        );
        let read = reads.start(1);
        assert_eq!(
            reads.ended(read, 1, Some(1), found(&["target"])),
            give(&["target"], true)
        );
        // A failure loses every folder held.
        let read = reads.start(1);
        assert_eq!(reads.ended(read, 1, Some(1), failed()), give(&[], true));
        // Nothing held, nothing lost, and nothing new to give.
        let read = reads.start(1);
        assert_eq!(reads.ended(read, 1, Some(1), failed()), None);
    }

    /// The danger direction: a list as long as the last one, with one folder replaced, lost a
    /// folder.
    #[test]
    fn a_list_with_one_folder_replaced_by_another_is_stale() {
        let mut reads = IgnoredReads::default();
        let read = reads.start(1);
        reads.ended(read, 1, Some(1), found(&["out"]));
        let read = reads.start(1);
        assert_eq!(
            reads.ended(read, 1, Some(1), found(&["web"])),
            give(&["web"], true)
        );
    }

    /// Most refreshes find the list they gave last time: the watcher is not handed it again.
    #[test]
    fn the_same_list_again_is_not_given_but_a_new_watcher_gets_it() {
        let mut reads = IgnoredReads::default();
        let read = reads.start(1);
        reads.ended(read, 1, Some(1), found(&["out", "target"]));
        let read = reads.start(1);
        assert_eq!(
            reads.ended(read, 1, Some(1), found(&["out", "target"])),
            None
        );
        let read = reads.start(2);
        assert_eq!(
            reads.ended(read, 2, Some(2), found(&["out", "target"])),
            give(&["out", "target"], false)
        );
        // A clear of a watcher that holds no list gives nothing either.
        let read = reads.start(2);
        reads.ended(read, 2, Some(2), Ok(Some(Vec::new())));
        assert_eq!(reads.clear(2), None);
    }

    #[test]
    fn a_new_watcher_starts_with_no_list_so_its_first_list_is_not_stale() {
        let mut reads = IgnoredReads::default();
        let read = reads.start(1);
        reads.ended(read, 1, Some(1), found(&["target", "out"]));
        let read = reads.start(2);
        assert_eq!(
            reads.ended(read, 2, Some(2), found(&["target"])),
            give(&["target"], false)
        );
    }

    #[test]
    fn a_clear_gives_the_empty_list_drops_the_read_running_and_reads_nothing_more() {
        let mut reads = IgnoredReads::default();
        let read = reads.start(1);
        reads.ended(read, 1, Some(1), found(&["target"]));
        let running = reads.start(1);
        assert_eq!(
            reads.clear(1),
            Some(Give {
                dirs: Vec::new(),
                stale: false
            })
        );
        assert_eq!(reads.ended(running, 1, Some(1), found(&["target"])), None);
        assert!(!reads.owed(1));
        // What was cleared is held: a later list is compared with the empty one.
        let read = reads.start(1);
        assert_eq!(
            reads.ended(read, 1, Some(1), found(&["target"])),
            give(&["target"], false)
        );
    }

    #[test]
    fn the_wish_of_a_refresh_is_taken_once() {
        let mut reads = IgnoredReads::default();
        assert!(!reads.take_wanted());
        reads.want(true);
        assert!(reads.take_wanted());
        assert!(!reads.take_wanted());
    }
}
