//! The "Uncommitted changes" row of a file's history: whether the file has any, and the request
//! that reads them. Plain data and pure functions, no GPUI; the window's side is
//! `main_window/history_uncommitted.rs`.
//!
//! The row is about the file as it is at `HEAD` and on disk, staged and unstaged changes
//! together. Both sides are found in the state the uncommitted-changes panel already holds (the
//! automatic refresh keeps it current), so asking costs no Git run. The diff itself is a
//! working-tree request whose old side is `HEAD`'s blob.

use crate::shell::uncommitted::{List, Snapshot, TrackedEntry};
use gitmedussa_core::{ChangeStatus, ObjectId, StatusChange, WorkTreeFileRequest, WorkTreeSide};

/// The mode of a regular file, for a file that is on disk and not tracked (its real mode is not
/// known and not needed: a diff only asks whether there is a file).
const MODE_FILE: u32 = 0o100644;

/// A file with uncommitted changes, as the row shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UncommittedFile {
    /// The diff of `HEAD`'s file against the file on disk.
    pub request: WorkTreeFileRequest,
    /// How the file differs, for the diff view's header.
    pub status: ChangeStatus,
    /// Set when the index renamed the file and it lives on under another name: that name. The
    /// request then reads `HEAD`'s file under the old name against the disk under this one.
    pub renamed_to: Option<Vec<u8>>,
}

/// The file at `path` (as `HEAD` and the disk name it) in `snapshot`, when it has uncommitted
/// changes; `None` when it has none, when `HEAD` does not have it and it is not in the index
/// (an untracked file), or when the snapshot does not list it. The snapshot keeps at most
/// [`crate::shell::uncommitted::LIST_LIMIT`] entries of each list, so a file past the cut of its
/// list is not found.
pub fn file_of(snapshot: &Snapshot, path: &[u8]) -> Option<UncommittedFile> {
    let staged = snapshot.tracked_at(List::Staged, path);
    let unstaged = snapshot.tracked_at(List::Unstaged, path);
    // On disk and not tracked: a file of the list, or inside a folder the status lists as one
    // item (nothing else of that folder is tracked).
    let untracked = || on_disk_untracked(snapshot, path);
    // What `HEAD` has under this name, and what the disk has (its mode; 0 for no file).
    let mut renamed_to = None;
    let mut read_path: &[u8] = path;
    let (head, disk_mode) = if let Some(staged) = staged {
        let head = match staged.change {
            // New in the index under this name (a rename's or a copy's new name too).
            StatusChange::Added | StatusChange::Renamed | StatusChange::Copied => None,
            _ => head_side(staged),
        };
        let disk_mode = match unstaged {
            // Edited or deleted on disk since it was staged.
            Some(unstaged) => unstaged.request.new_mode,
            // The disk is the index; a deletion staged and the file back as untracked is a file.
            None if staged.request.new_mode == 0 && untracked() => MODE_FILE,
            None => staged.request.new_mode,
        };
        (head, disk_mode)
    } else if let Some(renamed) = snapshot.staged.iter().find(|entry| {
        entry.change == StatusChange::Renamed && entry.old_path.as_deref() == Some(path)
    }) {
        // Renamed in the index: `HEAD` has this name, the index no longer does. The file lives on
        // under the new name, so that is where the disk is read; a file back under the old name
        // is read there instead.
        let new_mode = snapshot
            .tracked_at(List::Unstaged, renamed.path())
            .map_or(renamed.request.new_mode, |unstaged| {
                unstaged.request.new_mode
            });
        let disk_mode = if untracked() {
            MODE_FILE
        } else {
            if new_mode != 0 {
                renamed_to = Some(renamed.path().to_vec());
                read_path = renamed.path();
            }
            new_mode
        };
        (head_side(renamed), disk_mode)
    } else {
        let unstaged = unstaged?;
        // Nothing staged under this name: the index is `HEAD` (a conflict's old side is "ours",
        // which is `HEAD` in a merge, a cherry-pick and a rebase step; `git add -N` has no
        // blob at `HEAD`).
        let head = match unstaged.change {
            StatusChange::Added => None,
            _ => head_side(unstaged),
        };
        (head, unstaged.request.new_mode)
    };
    if head.is_none() && disk_mode == 0 {
        return None;
    }
    let (old_blob, old_mode) = match head {
        Some((blob, mode)) => (Some(blob), mode),
        None => (None, 0),
    };
    let status = match (old_mode, disk_mode) {
        (0, _) => ChangeStatus::Added,
        (_, 0) => ChangeStatus::Deleted,
        _ => ChangeStatus::Modified,
    };
    Some(UncommittedFile {
        request: WorkTreeFileRequest {
            side: WorkTreeSide::Unstaged,
            path: read_path.into(),
            old_blob,
            old_mode,
            new_blob: None,
            new_mode: disk_mode,
            ignore_whitespace: false,
            force: false,
        },
        status,
        renamed_to,
    })
}

/// Whether `path` is on disk and untracked: listed itself, or inside a listed untracked folder.
fn on_disk_untracked(snapshot: &Snapshot, path: &[u8]) -> bool {
    snapshot.untracked.iter().any(|item| {
        if item.is_folder {
            path.strip_prefix(&*item.path)
                .is_some_and(|rest| rest.first() == Some(&b'/'))
        } else {
            &*item.path == path
        }
    })
}

/// The old side of an entry: the blob and the mode it compares against.
fn head_side(entry: &TrackedEntry) -> Option<(ObjectId, u32)> {
    let blob = entry.request.old_blob?;
    (entry.request.old_mode != 0).then_some((blob, entry.request.old_mode))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::uncommitted::UntrackedItem;
    use gitmedussa_core::Conflict;

    fn id(n: u8) -> ObjectId {
        ObjectId::from_bytes([n; 20])
    }

    fn entry(
        list: List,
        path: &str,
        change: StatusChange,
        old: Option<u8>,
        new: Option<u8>,
        old_mode: u32,
        new_mode: u32,
    ) -> TrackedEntry {
        let side = match list {
            List::Staged => WorkTreeSide::Staged,
            _ => WorkTreeSide::Unstaged,
        };
        TrackedEntry {
            request: WorkTreeFileRequest {
                side,
                path: path.as_bytes().into(),
                old_blob: old.map(id),
                old_mode,
                new_blob: new.map(id),
                new_mode,
                ignore_whitespace: false,
                force: false,
            },
            old_path: None,
            change,
            conflict: None,
            submodule: false,
        }
    }

    fn staged(
        path: &str,
        change: StatusChange,
        head: Option<u8>,
        index: Option<u8>,
    ) -> TrackedEntry {
        let old_mode = if head.is_some() { 0o100644 } else { 0 };
        let new_mode = if index.is_some() { 0o100644 } else { 0 };
        entry(List::Staged, path, change, head, index, old_mode, new_mode)
    }

    fn unstaged(path: &str, change: StatusChange, index: Option<u8>, disk: bool) -> TrackedEntry {
        let old_mode = if index.is_some() { 0o100644 } else { 0 };
        let new_mode = if disk { 0o100644 } else { 0 };
        entry(
            List::Unstaged,
            path,
            change,
            index,
            None,
            old_mode,
            new_mode,
        )
    }

    fn snapshot(staged: Vec<TrackedEntry>, unstaged: Vec<TrackedEntry>) -> Snapshot {
        Snapshot {
            staged,
            unstaged,
            ..Snapshot::default()
        }
    }

    #[test]
    fn an_unstaged_edit_is_the_index_blob_against_the_disk() {
        // Nothing is staged, so the index is `HEAD`.
        let snap = snapshot(
            vec![],
            vec![unstaged("a.txt", StatusChange::Modified, Some(1), true)],
        );
        let file = file_of(&snap, b"a.txt").expect("a row");
        assert_eq!(file.status, ChangeStatus::Modified);
        assert_eq!(file.request.side, WorkTreeSide::Unstaged);
        assert_eq!(file.request.old_blob, Some(id(1)));
        assert_eq!(file.request.old_mode, 0o100644);
        assert_eq!(file.request.new_mode, 0o100644);
        assert_eq!(&*file.request.path, b"a.txt");
    }

    #[test]
    fn a_staged_edit_is_head_against_the_disk_which_is_the_index() {
        let snap = snapshot(
            vec![staged("a.txt", StatusChange::Modified, Some(1), Some(2))],
            vec![],
        );
        let file = file_of(&snap, b"a.txt").expect("a row");
        assert_eq!(file.request.old_blob, Some(id(1)), "HEAD's blob");
        assert_eq!(file.request.new_mode, 0o100644, "the file is on disk");
        assert_eq!(file.status, ChangeStatus::Modified);
    }

    #[test]
    fn both_lists_make_one_row_against_head() {
        // Staged (HEAD blob 1, index blob 2), then edited again on disk (index blob 2).
        let snap = snapshot(
            vec![staged("a.txt", StatusChange::Modified, Some(1), Some(2))],
            vec![unstaged("a.txt", StatusChange::Modified, Some(2), true)],
        );
        let file = file_of(&snap, b"a.txt").expect("a row");
        assert_eq!(
            file.request.old_blob,
            Some(id(1)),
            "HEAD's, not the index's"
        );
    }

    #[test]
    fn a_file_deleted_on_disk_is_all_removed() {
        let snap = snapshot(
            vec![],
            vec![unstaged("a.txt", StatusChange::Deleted, Some(1), false)],
        );
        let file = file_of(&snap, b"a.txt").expect("a row");
        assert_eq!(file.status, ChangeStatus::Deleted);
        assert_eq!(file.request.new_mode, 0);
        assert_eq!(file.request.old_blob, Some(id(1)));
    }

    #[test]
    fn a_file_staged_for_deletion_is_all_removed() {
        let snap = snapshot(
            vec![staged("a.txt", StatusChange::Deleted, Some(1), None)],
            vec![],
        );
        let file = file_of(&snap, b"a.txt").expect("a row");
        assert_eq!(file.status, ChangeStatus::Deleted);
        assert_eq!(file.request.new_mode, 0);
        assert_eq!(file.request.old_blob, Some(id(1)));
    }

    #[test]
    fn a_file_staged_for_deletion_and_back_on_disk_untracked_is_a_change() {
        let mut snap = snapshot(
            vec![staged("a.txt", StatusChange::Deleted, Some(1), None)],
            vec![],
        );
        snap.untracked.push(UntrackedItem {
            path: b"a.txt".as_slice().into(),
            is_folder: false,
        });
        let file = file_of(&snap, b"a.txt").expect("a row");
        assert_eq!(file.status, ChangeStatus::Modified);
        assert_eq!(file.request.new_mode, MODE_FILE);
    }

    #[test]
    fn a_file_added_to_the_index_is_all_added_against_head() {
        // `HEAD` has no such file (the history was opened for a name that is back in the index).
        let snap = snapshot(
            vec![staged("a.txt", StatusChange::Added, None, Some(2))],
            vec![],
        );
        let file = file_of(&snap, b"a.txt").expect("a row");
        assert_eq!(file.status, ChangeStatus::Added);
        assert_eq!(file.request.old_blob, None);
        assert_eq!(file.request.old_mode, 0);
    }

    #[test]
    fn an_untracked_file_and_a_clean_one_have_no_row() {
        let mut snap = snapshot(vec![], vec![]);
        snap.untracked.push(UntrackedItem {
            path: b"a.txt".as_slice().into(),
            is_folder: false,
        });
        assert_eq!(file_of(&snap, b"a.txt"), None, "untracked, nothing at HEAD");
        assert_eq!(file_of(&snap, b"b.txt"), None, "clean");
    }

    #[test]
    fn another_file_of_the_lists_is_not_this_one() {
        let snap = snapshot(
            vec![staged("b.txt", StatusChange::Modified, Some(1), Some(2))],
            vec![unstaged("c.txt", StatusChange::Modified, Some(1), true)],
        );
        assert_eq!(file_of(&snap, b"a.txt"), None);
    }

    fn renamed_snapshot() -> Snapshot {
        let mut renamed = staged("new.txt", StatusChange::Renamed, Some(1), Some(1));
        renamed.old_path = Some(b"old.txt".as_slice().into());
        snapshot(vec![renamed], vec![])
    }

    #[test]
    fn a_file_renamed_in_the_index_is_head_under_its_old_name_against_the_disk_under_the_new() {
        let snap = renamed_snapshot();
        let old = file_of(&snap, b"old.txt").expect("a row for the old name");
        assert_eq!(old.renamed_to.as_deref(), Some(b"new.txt".as_slice()));
        assert_eq!(old.status, ChangeStatus::Modified);
        assert_eq!(old.request.old_blob, Some(id(1)), "HEAD's file, old name");
        assert_eq!(
            &*old.request.path, b"new.txt",
            "the disk is read under the new name"
        );
        assert_eq!(old.request.new_mode, 0o100644);
        // Under the new name: `HEAD` has nothing, the disk has the file.
        let new = file_of(&snap, b"new.txt").expect("a row for the new name");
        assert_eq!(new.status, ChangeStatus::Added);
        assert_eq!(new.request.old_blob, None);
        assert_eq!(new.request.old_mode, 0);
        assert_eq!(new.renamed_to, None);
    }

    #[test]
    fn a_rename_then_an_edit_on_disk_reads_the_new_names_disk_mode() {
        let mut snap = renamed_snapshot();
        snap.unstaged
            .push(unstaged("new.txt", StatusChange::Modified, Some(1), true));
        let old = file_of(&snap, b"old.txt").expect("a row");
        assert_eq!(old.renamed_to.as_deref(), Some(b"new.txt".as_slice()));
        assert_eq!(old.request.new_mode, 0o100644);
    }

    #[test]
    fn a_rename_whose_new_name_is_gone_from_disk_is_a_deletion_and_not_a_rename() {
        let mut snap = renamed_snapshot();
        snap.unstaged
            .push(unstaged("new.txt", StatusChange::Deleted, Some(1), false));
        let old = file_of(&snap, b"old.txt").expect("a row");
        assert_eq!(old.status, ChangeStatus::Deleted);
        assert_eq!(old.renamed_to, None);
        assert_eq!(old.request.new_mode, 0);
    }

    #[test]
    fn a_rename_whose_old_name_is_back_on_disk_compares_the_old_name() {
        let mut snap = renamed_snapshot();
        snap.untracked.push(UntrackedItem {
            path: b"old.txt".as_slice().into(),
            is_folder: false,
        });
        let old = file_of(&snap, b"old.txt").expect("a row");
        assert_eq!(old.renamed_to, None);
        assert_eq!(&*old.request.path, b"old.txt");
        assert_eq!(old.request.new_mode, MODE_FILE);
    }

    #[test]
    fn a_file_staged_for_deletion_and_back_inside_an_untracked_folder_is_a_change() {
        // Nothing else of the folder is tracked, so the status lists `dir/` as one item.
        let mut snap = snapshot(
            vec![staged(
                "dir/sub/a.txt",
                StatusChange::Deleted,
                Some(1),
                None,
            )],
            vec![],
        );
        snap.untracked.push(UntrackedItem {
            path: b"dir".as_slice().into(),
            is_folder: true,
        });
        let file = file_of(&snap, b"dir/sub/a.txt").expect("a row");
        assert_eq!(file.status, ChangeStatus::Modified);
        assert_eq!(file.request.new_mode, MODE_FILE);
        // A folder that is not a parent of the path does not count.
        let mut other = snapshot(
            vec![staged(
                "dir/sub/a.txt",
                StatusChange::Deleted,
                Some(1),
                None,
            )],
            vec![],
        );
        other.untracked.push(UntrackedItem {
            path: b"dir/su".as_slice().into(),
            is_folder: true,
        });
        let file = file_of(&other, b"dir/sub/a.txt").expect("a row");
        assert_eq!(file.status, ChangeStatus::Deleted);
    }

    #[test]
    fn a_conflict_is_against_the_ours_side_which_is_head() {
        let mut conflicted = unstaged("a.txt", StatusChange::Conflicted, Some(1), true);
        conflicted.conflict = Some(Conflict::BothModified);
        let snap = snapshot(vec![], vec![conflicted]);
        let file = file_of(&snap, b"a.txt").expect("a row");
        assert_eq!(file.request.old_blob, Some(id(1)));
        assert_eq!(file.status, ChangeStatus::Modified);
    }

    #[test]
    fn an_intent_to_add_file_has_nothing_at_head() {
        let snap = snapshot(
            vec![],
            vec![unstaged("a.txt", StatusChange::Added, None, true)],
        );
        let file = file_of(&snap, b"a.txt").expect("a row");
        assert_eq!(file.status, ChangeStatus::Added);
        assert_eq!(file.request.old_blob, None);
    }

    #[test]
    fn the_request_never_asks_for_the_flags() {
        let snap = snapshot(
            vec![],
            vec![unstaged("a.txt", StatusChange::Modified, Some(1), true)],
        );
        let file = file_of(&snap, b"a.txt").unwrap();
        assert!(!file.request.ignore_whitespace);
        assert!(!file.request.force);
    }
}
