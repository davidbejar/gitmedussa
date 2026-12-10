//! What one FSEvents event means, from its flags and path. Compiled everywhere so the tests run on
//! every platform. Flag values are those of `FSEvents.h` (macOS SDK).

#![cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]

use std::path::Path;

use super::classify::{Classifier, IgnoredDirs};
use super::Changes;

/// `kFSEventStreamEventFlagMustScanSubDirs`.
pub(crate) const MUST_SCAN_SUB_DIRS: u32 = 0x0000_0001;
/// `kFSEventStreamEventFlagUserDropped`.
pub(crate) const USER_DROPPED: u32 = 0x0000_0002;
/// `kFSEventStreamEventFlagKernelDropped`.
pub(crate) const KERNEL_DROPPED: u32 = 0x0000_0004;
/// `kFSEventStreamEventFlagEventIdsWrapped`.
pub(crate) const EVENT_IDS_WRAPPED: u32 = 0x0000_0008;
/// `kFSEventStreamEventFlagHistoryDone`.
pub(crate) const HISTORY_DONE: u32 = 0x0000_0010;
/// `kFSEventStreamEventFlagRootChanged`.
pub(crate) const ROOT_CHANGED: u32 = 0x0000_0020;
/// `kFSEventStreamEventFlagMount`.
#[cfg(test)]
pub(crate) const MOUNT: u32 = 0x0000_0040;
/// `kFSEventStreamEventFlagUnmount`.
pub(crate) const UNMOUNT: u32 = 0x0000_0080;
/// `kFSEventStreamEventFlagItemCreated`.
pub(crate) const ITEM_CREATED: u32 = 0x0000_0100;
/// `kFSEventStreamEventFlagItemRemoved`.
#[cfg(test)]
pub(crate) const ITEM_REMOVED: u32 = 0x0000_0200;
/// `kFSEventStreamEventFlagItemRenamed`.
pub(crate) const ITEM_RENAMED: u32 = 0x0000_0800;
/// `kFSEventStreamEventFlagItemIsDir`.
#[cfg(test)]
pub(crate) const ITEM_IS_DIR: u32 = 0x0002_0000;
/// `kFSEventStreamEventFlagItemModified`.
#[cfg(test)]
pub(crate) const ITEM_MODIFIED: u32 = 0x0000_1000;
/// `kFSEventStreamEventFlagItemIsFile`.
#[cfg(test)]
pub(crate) const ITEM_IS_FILE: u32 = 0x0001_0000;

/// The classes one event changes.
///
/// - Events dropped by the user-space daemon or the kernel: a rescan, wherever they are (Apple:
///   the path of a dropped event says nothing about where the lost events were).
/// - The watched folder itself changed (deleted, moved) or its volume went away: a rescan.
/// - "Rescan below this folder" alone: when nothing below it can matter (the object store, an
///   ignored folder), the class of the folder's own path (nothing for the object store, the
///   work files for a listed ignored folder, which may itself have been replaced); a rescan
///   otherwise.
/// - Event ids wrapping and the end of a history replay: nothing (no history is asked for).
/// - Something created or renamed (either name of a rename: FSEvents does not say which): the
///   class of its path, plus the rules class on a listed folder or a folder that holds one
///   (see `Classifier::classify_made_or_moved`). A deletion alone, an edit and a change of
///   metadata do not add it.
/// - Anything else: the class of its path.
pub(crate) fn event_changes(
    flags: u32,
    path: &Path,
    classifier: &Classifier,
    ignored: &IgnoredDirs,
) -> Changes {
    if flags & (USER_DROPPED | KERNEL_DROPPED | ROOT_CHANGED | UNMOUNT) != 0 {
        return Changes::RESCAN;
    }
    if flags & MUST_SCAN_SUB_DIRS != 0 {
        return if classifier.subtree_is_noise(path, ignored) {
            classifier.classify(path, ignored)
        } else {
            Changes::RESCAN
        };
    }
    if flags & (EVENT_IDS_WRAPPED | HISTORY_DONE) != 0 {
        return Changes::NONE;
    }
    if flags & (ITEM_CREATED | ITEM_RENAMED) != 0 {
        return classifier.classify_made_or_moved(path, ignored);
    }
    classifier.classify(path, ignored)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn changes(flags: u32, path: &str) -> Changes {
        let c = Classifier::new(
            Some(PathBuf::from("/r")),
            PathBuf::from("/r/.git"),
            PathBuf::from("/r/.git"),
        );
        let ignored = IgnoredDirs::new([PathBuf::from("target")]);
        event_changes(flags, Path::new(path), &c, &ignored)
    }

    #[test]
    fn dropped_events_rescan_wherever_they_are() {
        for flags in [
            MUST_SCAN_SUB_DIRS | USER_DROPPED,
            MUST_SCAN_SUB_DIRS | KERNEL_DROPPED,
            USER_DROPPED,
            KERNEL_DROPPED,
        ] {
            assert_eq!(changes(flags, "/r/.git/objects/ab"), Changes::RESCAN);
            assert_eq!(changes(flags, "/r/target"), Changes::RESCAN);
        }
    }

    #[test]
    fn the_root_changing_or_its_volume_going_rescans() {
        assert_eq!(changes(ROOT_CHANGED, "/r"), Changes::RESCAN);
        assert_eq!(changes(UNMOUNT, "/r"), Changes::RESCAN);
    }

    #[test]
    fn a_subtree_rescan_inside_noise_is_dropped_elsewhere_rescans() {
        assert_eq!(
            changes(MUST_SCAN_SUB_DIRS, "/r/.git/objects/ab"),
            Changes::NONE
        );
        assert_eq!(
            changes(MUST_SCAN_SUB_DIRS, "/r/target/debug"),
            Changes::NONE
        );
        assert_eq!(changes(MUST_SCAN_SUB_DIRS, "/r/src"), Changes::RESCAN);
        assert_eq!(changes(MUST_SCAN_SUB_DIRS, "/r/.git/refs"), Changes::RESCAN);
    }

    #[test]
    fn a_listed_folder_deleted_or_replaced_is_heard() {
        let rules = Changes::WORK_FILES | Changes::IGNORE_RULES;
        assert_eq!(
            changes(ITEM_REMOVED | ITEM_IS_DIR, "/r/target"),
            Changes::WORK_FILES
        );
        assert_eq!(changes(ITEM_CREATED | ITEM_IS_FILE, "/r/target"), rules);
        assert_eq!(changes(ITEM_RENAMED | ITEM_IS_DIR, "/r/target"), rules);
        assert_eq!(
            changes(ITEM_REMOVED | ITEM_CREATED | ITEM_IS_DIR, "/r/target"),
            rules
        );
        // Below it everything is noise, but the folder itself may have changed: its own class,
        // never a rescan.
        assert_eq!(
            changes(MUST_SCAN_SUB_DIRS, "/r/target"),
            Changes::WORK_FILES
        );
        assert_eq!(
            changes(ITEM_CREATED | ITEM_IS_FILE, "/r/target/x.o"),
            Changes::NONE
        );
    }

    /// An event flagged created or renamed (FSEvents flags both paths of a move) on the path of
    /// a listed folder or of a folder above one can change what Git ignores there: the rules
    /// class asks for the list again. Removed alone it cannot, and an edit of the folder's own
    /// metadata does not move anything. Other folders keep their class.
    #[test]
    fn a_listed_folder_or_one_above_it_made_or_moved_raises_the_rules_class() {
        let c = Classifier::new(
            Some(PathBuf::from("/r")),
            PathBuf::from("/r/.git"),
            PathBuf::from("/r/.git"),
        );
        let ignored = IgnoredDirs::new([PathBuf::from("target"), PathBuf::from("web/deps/js")]);
        let at = |flags, path: &str| event_changes(flags, Path::new(path), &c, &ignored);
        let rules = Changes::WORK_FILES | Changes::IGNORE_RULES;
        const META: u32 = 0x0000_0400; // kFSEventStreamEventFlagItemInodeMetaMod
        for path in ["/r/target", "/r/web/deps/js", "/r/web/deps", "/r/web"] {
            for flags in [ITEM_CREATED, ITEM_RENAMED, ITEM_CREATED | ITEM_REMOVED] {
                assert_eq!(at(flags | ITEM_IS_DIR, path), rules, "{path} {flags:#x}");
            }
            for flags in [ITEM_REMOVED, ITEM_MODIFIED, META] {
                assert_eq!(
                    at(flags | ITEM_IS_DIR, path),
                    Changes::WORK_FILES,
                    "{path} {flags:#x}"
                );
            }
        }
        for path in ["/r/src", "/r/web/src", "/r/webs", "/r/web/deps/jsx"] {
            for flags in [ITEM_CREATED, ITEM_RENAMED, ITEM_REMOVED] {
                assert_eq!(at(flags | ITEM_IS_DIR, path), Changes::WORK_FILES, "{path}");
            }
        }
        assert_eq!(
            at(ITEM_CREATED | ITEM_IS_FILE, "/r/target/x.o"),
            Changes::NONE
        );
        assert_eq!(
            at(ITEM_RENAMED | ITEM_IS_DIR, "/r/web/deps/js/a"),
            Changes::NONE
        );
        // A subtree rescan on a listed folder stays a status read: what changed is inside it.
        assert_eq!(
            at(MUST_SCAN_SUB_DIRS, "/r/web/deps/js"),
            Changes::WORK_FILES
        );
        // Above a listed folder it is a rescan, as anywhere that is not noise.
        assert_eq!(at(MUST_SCAN_SUB_DIRS, "/r/web"), Changes::RESCAN);
        // The work tree itself stays a rescan.
        assert_eq!(at(ITEM_RENAMED | ITEM_IS_DIR, "/r"), Changes::RESCAN);
    }

    #[test]
    fn ordinary_events_go_by_their_path() {
        assert_eq!(
            changes(ITEM_MODIFIED | ITEM_IS_FILE, "/r/.git/index"),
            Changes::INDEX
        );
        assert_eq!(
            changes(ITEM_CREATED | ITEM_IS_FILE, "/r/.git/index.lock"),
            Changes::NONE
        );
        assert_eq!(
            changes(ITEM_MODIFIED | ITEM_IS_FILE, "/r/src/a.rs"),
            Changes::WORK_FILES
        );
        assert_eq!(changes(MOUNT, "/r/mnt"), Changes::WORK_FILES);
    }

    #[test]
    fn an_ignore_rule_file_created_changed_removed_or_renamed_adds_its_class() {
        let both = Changes::WORK_FILES | Changes::IGNORE_RULES;
        for flags in [ITEM_CREATED, ITEM_MODIFIED, ITEM_REMOVED, ITEM_RENAMED] {
            for path in ["/r/.gitignore", "/r/src/.gitignore", "/r/.git/info/exclude"] {
                assert_eq!(
                    changes(flags | ITEM_IS_FILE, path),
                    both,
                    "{path} {flags:#x}"
                );
            }
            assert_eq!(
                changes(flags | ITEM_IS_FILE, "/r/.git/info/sparse-checkout"),
                both
            );
            // Inside an ignored folder: silent.
            assert_eq!(
                changes(flags | ITEM_IS_FILE, "/r/target/.gitignore"),
                Changes::NONE
            );
        }
        // Dropped events stay a rescan, which stands for every class.
        assert_eq!(changes(KERNEL_DROPPED, "/r/.gitignore"), Changes::RESCAN);
    }

    #[test]
    fn bookkeeping_events_change_nothing() {
        assert_eq!(changes(EVENT_IDS_WRAPPED, "/"), Changes::NONE);
        assert_eq!(changes(HISTORY_DONE, ""), Changes::NONE);
    }
}
