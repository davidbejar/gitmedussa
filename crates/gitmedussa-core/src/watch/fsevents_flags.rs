//! What one FSEvents event means, from its flags and path. Compiled everywhere so the tests run on
//! every platform. Flag values are those of `FSEvents.h` (macOS SDK).
//!
//! Stub.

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
pub(crate) const MOUNT: u32 = 0x0000_0040;
/// `kFSEventStreamEventFlagUnmount`.
pub(crate) const UNMOUNT: u32 = 0x0000_0080;
/// `kFSEventStreamEventFlagItemCreated`.
pub(crate) const ITEM_CREATED: u32 = 0x0000_0100;
/// `kFSEventStreamEventFlagItemModified`.
pub(crate) const ITEM_MODIFIED: u32 = 0x0000_1000;
/// `kFSEventStreamEventFlagItemIsFile`.
pub(crate) const ITEM_IS_FILE: u32 = 0x0001_0000;

/// The classes one event changes.
pub(crate) fn event_changes(
    _flags: u32,
    _path: &Path,
    _classifier: &Classifier,
    _ignored: &IgnoredDirs,
) -> Changes {
    Changes::NONE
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
    fn bookkeeping_events_change_nothing() {
        assert_eq!(changes(EVENT_IDS_WRAPPED, "/"), Changes::NONE);
        assert_eq!(changes(HISTORY_DONE, ""), Changes::NONE);
    }
}
