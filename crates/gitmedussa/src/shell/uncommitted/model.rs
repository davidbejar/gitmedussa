//! What the uncommitted-changes panel holds: a capped copy of the work tree's state, and the rows
//! of its three lists. Plain data and pure functions, no GPUI.
//!
//! The copy keeps the exact counts, but at most [`LIST_LIMIT`] entries of each list (and of each
//! opened untracked folder), so that 50,000 untracked files cost the view 1,000 entries. The
//! entries of the staged and unstaged lists carry the request their diff needs.

use crate::graph::UncommittedSummary;
use crate::shell::commit_details::FileLayout;
use gitmedussa_core::{
    folder_of, ChangeStatus, Conflict, ObjectId, Operation, StatusChange, StatusCounts, TreeIndex,
    TreeRow, UntrackedFolder, WorkTreeFileRequest, WorkTreeStatus,
};
use std::collections::HashMap;

/// The most entries a list shows, and the most files an opened untracked folder shows.
pub const LIST_LIMIT: usize = 1000;

/// One of the three lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum List {
    /// The index against `HEAD`.
    Staged,
    /// The files on disk against the index, conflicted ones included.
    Unstaged,
    /// The files Git does not track.
    Untracked,
}

impl List {
    /// The three lists, in the order of the panel.
    pub const ALL: [List; 3] = [List::Staged, List::Unstaged, List::Untracked];

    /// The heading of the list.
    pub fn title(self) -> &'static str {
        match self {
            List::Staged => "Staged",
            List::Unstaged => "Unstaged",
            List::Untracked => "Untracked",
        }
    }

    /// The note of an empty list.
    pub fn empty_note(self) -> &'static str {
        match self {
            List::Staged => "No staged changes",
            List::Unstaged => "No unstaged changes",
            List::Untracked => "No untracked files",
        }
    }

    /// A word for selectors.
    pub fn key(self) -> &'static str {
        match self {
            List::Staged => "staged",
            List::Unstaged => "unstaged",
            List::Untracked => "untracked",
        }
    }

    /// The position in arrays indexed by list.
    pub fn index(self) -> usize {
        match self {
            List::Staged => 0,
            List::Unstaged => 1,
            List::Untracked => 2,
        }
    }
}

/// An entry of the staged or the unstaged list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackedEntry {
    /// What the diff of the file is asked with (it holds the path).
    pub request: WorkTreeFileRequest,
    /// For a rename or copy, the path it came from.
    pub old_path: Option<Box<[u8]>>,
    /// How it changed.
    pub change: StatusChange,
    /// For a conflicted path, which sides touched it.
    pub conflict: Option<Conflict>,
    /// Whether it is a submodule.
    pub submodule: bool,
}

/// The one rule for which path a row of the uncommitted lists has at `HEAD`, if any: what its
/// history is asked for, and what a menu offers "File history" and "File blame" for.
///
/// `list` and `entry` are the row's; `snapshot` is the panel's state, which has the other list.
/// The answer is `None` for a file `HEAD` does not have:
/// - an untracked file, and a file new to the index (`Added`), also when it was edited on disk
///   after ("AM": its unstaged row is `Modified`, but its staged twin is `Added`);
/// - a conflicted path whose status kind says `HEAD` (ours) lacks it: deleted by us, added by
///   them, both added, both deleted.
///
/// Otherwise it is the name the file has at `HEAD`: the old path of a rename or copy, which the
/// staged entry has and the unstaged entry of the same file ("RM") has not, so that one takes it
/// from its staged twin; else the path itself (a deleted file included). A twin that is not in
/// the snapshot (a list cut at [`LIST_LIMIT`]) is not looked for further.
pub(crate) fn history_path(
    list: List,
    entry: &TrackedEntry,
    snapshot: &Snapshot,
) -> Option<Box<[u8]>> {
    if list == List::Untracked {
        return None;
    }
    let twin = (list == List::Unstaged)
        .then(|| snapshot.tracked_at(List::Staged, entry.path()))
        .flatten();
    let new_to_the_index =
        |entry: &TrackedEntry| entry.conflict.is_none() && entry.status() == ChangeStatus::Added;
    if new_to_the_index(entry) || twin.is_some_and(new_to_the_index) {
        return None;
    }
    if matches!(
        entry.conflict,
        Some(
            Conflict::DeletedByUs
                | Conflict::AddedByThem
                | Conflict::BothAdded
                | Conflict::BothDeleted
        )
    ) {
        return None;
    }
    let old_path = entry
        .old_path
        .as_deref()
        .or_else(|| twin.and_then(|twin| twin.old_path.as_deref()));
    Some(old_path.unwrap_or(entry.path()).into())
}

/// What a row's glyph looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// A file new to the index or to Git.
    Added,
    /// A file that changed.
    Modified,
    /// A file that was removed.
    Deleted,
    /// A file that was renamed or copied.
    Renamed,
    /// A file Git does not track.
    Untracked,
    /// A file with a conflict.
    Conflict,
}

impl TrackedEntry {
    /// The glyph of its row.
    pub fn mark(&self) -> Mark {
        if self.conflict.is_some() {
            return Mark::Conflict;
        }
        match self.change {
            StatusChange::Added => Mark::Added,
            StatusChange::Deleted => Mark::Deleted,
            StatusChange::Renamed | StatusChange::Copied => Mark::Renamed,
            StatusChange::Modified | StatusChange::TypeChanged | StatusChange::Conflicted => {
                Mark::Modified
            }
        }
    }

    /// The small label at the end of its row, for a conflict or a submodule.
    pub fn note(&self) -> Option<&'static str> {
        if self.conflict.is_some() {
            Some("conflict")
        } else if self.submodule {
            Some("submodule")
        } else {
            None
        }
    }

    /// The path, bytes as Git has them.
    pub fn path(&self) -> &[u8] {
        &self.request.path
    }

    /// The status the diff view's header shows.
    pub fn status(&self) -> ChangeStatus {
        status_of(self.change)
    }
}

fn tracked(entry: &gitmedussa_core::StatusEntry<'_>, request: WorkTreeFileRequest) -> TrackedEntry {
    TrackedEntry {
        request,
        old_path: entry.old_path().map(Box::from),
        change: entry.change(),
        conflict: entry.conflict(),
        submodule: entry.is_submodule(),
    }
}

/// The status of the diff header for a status entry's change.
pub fn status_of(change: StatusChange) -> ChangeStatus {
    match change {
        StatusChange::Added => ChangeStatus::Added,
        StatusChange::Modified | StatusChange::Conflicted => ChangeStatus::Modified,
        StatusChange::Deleted => ChangeStatus::Deleted,
        StatusChange::Renamed | StatusChange::Copied => ChangeStatus::Renamed,
        StatusChange::TypeChanged => ChangeStatus::TypeChanged,
    }
}

/// An entry of the untracked list: a file, or a folder whose files are all untracked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UntrackedItem {
    /// The path, without a trailing `/`.
    pub path: Box<[u8]>,
    /// A folder: one entry for all its files, listed when it is opened.
    pub is_folder: bool,
}

/// The work tree's state as the panel keeps it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    /// The exact counts, whatever the lists are cut to.
    pub counts: StatusCounts,
    /// At most [`LIST_LIMIT`] staged entries.
    pub staged: Vec<TrackedEntry>,
    /// At most [`LIST_LIMIT`] unstaged entries.
    pub unstaged: Vec<TrackedEntry>,
    /// At most [`LIST_LIMIT`] untracked entries.
    pub untracked: Vec<UntrackedItem>,
    /// The operation in progress.
    pub operation: Option<Operation>,
    /// The commit `HEAD` pointed at.
    pub head: Option<ObjectId>,
    /// Files left out because only their filter could say whether they changed.
    pub filtered_unknown: usize,
}

impl Snapshot {
    /// Copies the first [`LIST_LIMIT`] entries of each list of `status`.
    pub fn from_status(status: &WorkTreeStatus) -> Snapshot {
        Snapshot {
            counts: status.counts(),
            staged: status
                .staged()
                .take(LIST_LIMIT)
                .map(|e| tracked(&e, WorkTreeFileRequest::staged(&e)))
                .collect(),
            unstaged: status
                .unstaged()
                .take(LIST_LIMIT)
                .map(|e| tracked(&e, WorkTreeFileRequest::unstaged(&e)))
                .collect(),
            untracked: status
                .untracked()
                .take(LIST_LIMIT)
                .map(|u| UntrackedItem {
                    path: Box::from(u.path),
                    is_folder: u.is_folder,
                })
                .collect(),
            operation: status.operation(),
            head: status.head(),
            filtered_unknown: status.filtered_unknown(),
        }
    }

    /// What the graph's row is drawn from.
    pub fn summary(&self) -> UncommittedSummary {
        UncommittedSummary {
            counts: self.counts,
            operation: self.operation,
            head: self.head,
        }
    }

    /// The exact number of entries of `list`.
    pub fn total(&self, list: List) -> usize {
        match list {
            List::Staged => self.counts.staged,
            List::Unstaged => self.counts.unstaged,
            List::Untracked => self.counts.untracked,
        }
    }

    /// How many entries of `list` are kept.
    pub fn kept(&self, list: List) -> usize {
        match list {
            List::Staged => self.staged.len(),
            List::Unstaged => self.unstaged.len(),
            List::Untracked => self.untracked.len(),
        }
    }

    /// The entries of `list` that are not kept: the "and N more" of the list.
    pub fn more(&self, list: List) -> usize {
        self.total(list).saturating_sub(self.kept(list))
    }

    /// The entry of a tracked list at `path`.
    pub fn tracked_at(&self, list: List, path: &[u8]) -> Option<&TrackedEntry> {
        let entries = match list {
            List::Staged => &self.staged,
            List::Unstaged => &self.unstaged,
            List::Untracked => return None,
        };
        entries.iter().find(|entry| entry.path() == path)
    }
}

/// The state of an opened untracked folder.
#[derive(Clone, Debug)]
pub enum FolderState {
    /// Its files are being listed.
    Loading,
    /// Its files, at most [`LIST_LIMIT`].
    Listed(UntrackedFolder),
    /// They could not be listed.
    Failed,
}

/// The opened untracked folders by path.
pub type Folders = HashMap<Box<[u8]>, FolderState>;

/// A row of one list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// A directory row of the Tree layout: the directory of the entry `first`.
    Folder {
        /// The entry whose directory it is.
        first: u32,
    },
    /// An entry of the list.
    Entry(u32),
    /// A file inside an opened untracked folder: the folder's entry and the file's index.
    Child {
        /// The entry of the folder.
        folder: u32,
        /// The file in the folder's listing.
        file: u32,
    },
    /// An opened folder whose files are being listed.
    ChildLoading {
        /// The entry of the folder.
        folder: u32,
    },
    /// An opened folder whose files could not be listed.
    ChildFailed {
        /// The entry of the folder.
        folder: u32,
    },
    /// "and N more": past the limit of the list, or of the opened folder.
    More {
        /// The entry of the folder, or `None` for the list.
        folder: Option<u32>,
    },
}

/// The rows of `list`, in `layout`, with the opened `folders` expanded in place. At most
/// [`LIST_LIMIT`] entries, one row for each opened file (at most [`LIST_LIMIT`] per folder), the
/// directory rows of the Tree layout, and the "more" rows.
pub fn build_rows(
    snapshot: &Snapshot,
    list: List,
    layout: FileLayout,
    folders: &Folders,
) -> Vec<Row> {
    let paths: Vec<&[u8]> = match list {
        List::Staged => snapshot.staged.iter().map(|e| e.path()).collect(),
        List::Unstaged => snapshot.unstaged.iter().map(|e| e.path()).collect(),
        List::Untracked => snapshot.untracked.iter().map(|u| &*u.path).collect(),
    };
    let mut rows = Vec::with_capacity(paths.len() + paths.len() / 4 + 1);
    let entry = |rows: &mut Vec<Row>, i: usize| {
        rows.push(Row::Entry(i as u32));
        let item = match list {
            List::Untracked => snapshot.untracked.get(i).filter(|item| item.is_folder),
            _ => None,
        };
        let Some(item) = item else { return };
        let folder = i as u32;
        match folders.get(&item.path) {
            None => {}
            Some(FolderState::Loading) => rows.push(Row::ChildLoading { folder }),
            Some(FolderState::Failed) => rows.push(Row::ChildFailed { folder }),
            Some(FolderState::Listed(listing)) => {
                for file in 0..listing.files().len() {
                    rows.push(Row::Child {
                        folder,
                        file: file as u32,
                    });
                }
                if listing.more() > 0 {
                    rows.push(Row::More {
                        folder: Some(folder),
                    });
                }
            }
        }
    };
    match layout {
        FileLayout::Path => {
            for i in 0..paths.len() {
                entry(&mut rows, i);
            }
        }
        FileLayout::Tree => {
            let tree = TreeIndex::from_paths(paths.iter().copied());
            for row in 0..tree.len() {
                match tree.get(row) {
                    Some(TreeRow::Folder { first_file }) => rows.push(Row::Folder {
                        first: first_file as u32,
                    }),
                    Some(TreeRow::File(i)) => entry(&mut rows, i),
                    None => {}
                }
            }
        }
    }
    if snapshot.more(list) > 0 {
        rows.push(Row::More { folder: None });
    }
    rows
}

/// The directory a Tree row names: the directory of the path of entry `first` of `list`.
pub fn directory_of(snapshot: &Snapshot, list: List, first: usize) -> &[u8] {
    match list {
        List::Staged => snapshot.staged.get(first).map(|e| folder_of(e.path())),
        List::Unstaged => snapshot.unstaged.get(first).map(|e| folder_of(e.path())),
        List::Untracked => snapshot.untracked.get(first).map(|u| folder_of(&u.path)),
    }
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tracked(path: &str) -> TrackedEntry {
        TrackedEntry {
            request: WorkTreeFileRequest::untracked(path.as_bytes()),
            old_path: None,
            change: StatusChange::Modified,
            conflict: None,
            submodule: false,
        }
    }

    fn item(path: &str, is_folder: bool) -> UntrackedItem {
        UntrackedItem {
            path: path.as_bytes().into(),
            is_folder,
        }
    }

    fn snapshot() -> Snapshot {
        Snapshot {
            counts: StatusCounts {
                staged: 4,
                unstaged: 0,
                untracked: 3,
                conflicted: 0,
            },
            staged: vec![
                tracked("README.md"),
                tracked("src/a.rs"),
                tracked("src/sub/x.rs"),
            ],
            untracked: vec![item("docs", true), item("notes.txt", false)],
            ..Default::default()
        }
    }

    #[test]
    fn the_path_layout_has_a_row_per_entry_and_a_more_row_for_what_is_cut() {
        let s = snapshot();
        let rows = build_rows(&s, List::Staged, FileLayout::Path, &Folders::new());
        assert_eq!(
            rows,
            [
                Row::Entry(0),
                Row::Entry(1),
                Row::Entry(2),
                Row::More { folder: None }
            ]
        );
        assert_eq!(s.more(List::Staged), 1);
        assert_eq!(s.more(List::Unstaged), 0);
        assert_eq!(s.more(List::Untracked), 1);
    }

    #[test]
    fn the_tree_layout_gathers_the_files_of_a_directory_under_its_row() {
        let s = snapshot();
        let rows = build_rows(&s, List::Staged, FileLayout::Tree, &Folders::new());
        assert_eq!(
            rows[..6],
            [
                Row::Entry(0),
                Row::Folder { first: 1 },
                Row::Entry(1),
                Row::Folder { first: 2 },
                Row::Entry(2),
                Row::More { folder: None },
            ]
        );
        assert_eq!(directory_of(&s, List::Staged, 2), b"src/sub");
    }

    #[test]
    fn an_opened_folder_has_its_files_right_after_it_and_a_more_row_when_cut() {
        let s = snapshot();
        let mut folders = Folders::new();
        folders.insert(b"docs"[..].into(), FolderState::Loading);
        let rows = build_rows(&s, List::Untracked, FileLayout::Path, &folders);
        assert_eq!(
            rows,
            [
                Row::Entry(0),
                Row::ChildLoading { folder: 0 },
                Row::Entry(1),
                Row::More { folder: None }
            ]
        );
        folders.insert(b"docs"[..].into(), FolderState::Failed);
        let rows = build_rows(&s, List::Untracked, FileLayout::Path, &folders);
        assert_eq!(rows[1], Row::ChildFailed { folder: 0 });
        // A closed folder, and a folder that is not in the list, add nothing.
        folders.clear();
        folders.insert(b"elsewhere"[..].into(), FolderState::Loading);
        assert_eq!(
            build_rows(&s, List::Untracked, FileLayout::Path, &folders).len(),
            3
        );
    }

    #[test]
    fn a_diff_header_status_is_taken_from_the_change() {
        assert_eq!(status_of(StatusChange::Conflicted), ChangeStatus::Modified);
        assert_eq!(status_of(StatusChange::Copied), ChangeStatus::Renamed);
        assert_eq!(status_of(StatusChange::Added), ChangeStatus::Added);
    }

    fn with(path: &str, change: StatusChange, old_path: Option<&str>) -> TrackedEntry {
        TrackedEntry {
            change,
            old_path: old_path.map(|old| old.as_bytes().into()),
            ..tracked(path)
        }
    }

    fn conflicted(path: &str, kind: Conflict) -> TrackedEntry {
        TrackedEntry {
            change: StatusChange::Conflicted,
            conflict: Some(kind),
            ..tracked(path)
        }
    }

    fn asked(list: List, entry: &TrackedEntry, snapshot: &Snapshot) -> Option<Vec<u8>> {
        history_path(list, entry, snapshot).map(|path| path.to_vec())
    }

    #[test]
    fn a_plain_row_asks_for_its_own_path() {
        let modified = with("a.rs", StatusChange::Modified, None);
        let deleted = with("b.rs", StatusChange::Deleted, None);
        let s = Snapshot {
            staged: vec![modified.clone()],
            unstaged: vec![deleted.clone()],
            ..Default::default()
        };
        assert_eq!(asked(List::Staged, &modified, &s), Some(b"a.rs".to_vec()));
        assert_eq!(asked(List::Unstaged, &deleted, &s), Some(b"b.rs".to_vec()));
    }

    #[test]
    fn a_staged_rename_or_copy_asks_for_the_old_path() {
        let renamed = with("new.rs", StatusChange::Renamed, Some("old.rs"));
        let copied = with("copy.rs", StatusChange::Copied, Some("orig.rs"));
        let s = Snapshot {
            staged: vec![renamed.clone(), copied.clone()],
            ..Default::default()
        };
        assert_eq!(asked(List::Staged, &renamed, &s), Some(b"old.rs".to_vec()));
        assert_eq!(asked(List::Staged, &copied, &s), Some(b"orig.rs".to_vec()));
    }

    #[test]
    fn added_and_untracked_have_no_history() {
        let added = with("new.rs", StatusChange::Added, None);
        let s = Snapshot {
            staged: vec![added.clone()],
            unstaged: vec![added.clone()],
            ..Default::default()
        };
        assert_eq!(asked(List::Staged, &added, &s), None);
        assert_eq!(asked(List::Unstaged, &added, &s), None, "git add -N");
        assert_eq!(asked(List::Untracked, &added, &s), None);
    }

    #[test]
    fn the_unstaged_row_of_a_staged_rename_takes_the_old_path_of_its_twin() {
        let staged = with("kept.rs", StatusChange::Renamed, Some("keep.rs"));
        let unstaged = with("kept.rs", StatusChange::Modified, None);
        let s = Snapshot {
            staged: vec![staged.clone()],
            unstaged: vec![unstaged.clone()],
            ..Default::default()
        };
        assert_eq!(asked(List::Staged, &staged, &s), Some(b"keep.rs".to_vec()));
        assert_eq!(
            asked(List::Unstaged, &unstaged, &s),
            Some(b"keep.rs".to_vec())
        );
    }

    #[test]
    fn the_unstaged_row_of_a_file_added_to_the_index_has_no_history() {
        // "AM": added to the index, then edited on disk.
        let staged = with("new.rs", StatusChange::Added, None);
        let unstaged = with("new.rs", StatusChange::Modified, None);
        let s = Snapshot {
            staged: vec![staged.clone()],
            unstaged: vec![unstaged.clone()],
            ..Default::default()
        };
        assert_eq!(asked(List::Staged, &staged, &s), None);
        assert_eq!(asked(List::Unstaged, &unstaged, &s), None);
    }

    #[test]
    fn a_twin_of_another_path_does_not_count() {
        let staged = with("other.rs", StatusChange::Added, None);
        let unstaged = with("a.rs", StatusChange::Modified, None);
        let s = Snapshot {
            staged: vec![staged],
            unstaged: vec![unstaged.clone()],
            ..Default::default()
        };
        assert_eq!(asked(List::Unstaged, &unstaged, &s), Some(b"a.rs".to_vec()));
    }

    #[test]
    fn a_conflicted_row_has_a_history_unless_head_lacks_the_path() {
        let s = Snapshot::default();
        let ask = |kind| asked(List::Unstaged, &conflicted("c.rs", kind), &s);
        // The status kind says HEAD (ours) lacks the path.
        assert_eq!(ask(Conflict::DeletedByUs), None);
        assert_eq!(ask(Conflict::AddedByThem), None);
        assert_eq!(ask(Conflict::BothDeleted), None);
        // Otherwise HEAD has it: in "both added" our side added it too.
        assert_eq!(ask(Conflict::BothAdded), Some(b"c.rs".to_vec()));
        assert_eq!(ask(Conflict::BothModified), Some(b"c.rs".to_vec()));
        assert_eq!(ask(Conflict::DeletedByThem), Some(b"c.rs".to_vec()));
        assert_eq!(ask(Conflict::AddedByUs), Some(b"c.rs".to_vec()));
    }
}
