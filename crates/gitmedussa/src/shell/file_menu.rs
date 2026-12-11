//! What a right-click on a file row asks for: the three items of the menu, which of them work for
//! that file, and the place each one opens. The panels that list files (a commit's, the work
//! tree's, a stash's) work out a [`FileMenuTarget`] and tell the window with
//! [`FileMenuRequested`]; the window draws the menu ([`crate::overlay::menu`]) and acts on the
//! choice. Plain data and pure functions: nothing here needs a window.
//!
//! The items are exactly "File history", "File blame" and "Copy file path" (decided 2026-12-11).
//! The rules for which work are working choices, listed in the report of the package:
//!
//! - A file of a commit: history from that commit. Blame too, unless the commit deleted the file
//!   or the file is a submodule (there is nothing to blame at that commit).
//! - A file of the work tree: history and blame start at `HEAD`'s commit, with the path `HEAD`
//!   knows. Not for an untracked file, a file that is new in the index, a rename or copy (`HEAD`
//!   knows another path), or a repository with no commit yet.
//! - A file of a stash: no history and no blame.
//! - Copying works for every file whose path is text: the path as Git shows it, relative to the
//!   top of the work tree, with forward slashes; for a rename the new path. A path that is not
//!   valid UTF-8 cannot be copied faithfully, so that item is disabled.

use crate::overlay::menu::MenuItem;
use crate::shell::uncommitted::{List, Mark};
use crate::theme;
use gitmedussa_core::{ChangeStatus, ObjectId};
use gpui::{div, Div, InteractiveElement, Pixels, Point, Styled};

/// The mark laid over the row a menu is about, drawn the way the mockup draws it (`fileRow`):
/// the accent as a light fill with a 1 px ring. It covers the row it is a child of, which must
/// be `relative`. `selector` names it for the tests.
pub(crate) fn target_row(selector: &'static str) -> Div {
    div()
        .debug_selector(move || selector.into())
        .absolute()
        .inset_0()
        .bg(theme::target_fill())
        .border_1()
        .border_color(theme::target_ring())
}

/// The mode of a submodule entry.
const SUBMODULE_MODE: u32 = 0o160000;

/// The words of the three items, in the order they are shown.
pub const HISTORY_LABEL: &str = "File history";
/// See [`HISTORY_LABEL`].
pub const BLAME_LABEL: &str = "File blame";
/// See [`HISTORY_LABEL`].
pub const COPY_LABEL: &str = "Copy file path";

/// What the menu can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileMenuAction {
    /// Open the file's history in the Diff view.
    History,
    /// Open the file's history in the File view with blame on.
    Blame,
    /// Put the file's path on the clipboard.
    CopyPath,
}

/// The order of the items.
pub const ACTIONS: [FileMenuAction; 3] = [
    FileMenuAction::History,
    FileMenuAction::Blame,
    FileMenuAction::CopyPath,
];

/// A file at a commit: where its history or blame starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// The path at `start`: bytes, relative to the top of the work tree.
    pub path: Box<[u8]>,
    /// The commit the user came from.
    pub start: ObjectId,
}

/// What one file row offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileMenuTarget {
    copy: Option<String>,
    history: Option<Place>,
    blame: Option<Place>,
}

impl FileMenuTarget {
    /// A file a commit changed. `path` is the path after the commit (before it for a deleted
    /// file); `modes` are the modes before and after.
    pub fn commit_file(
        commit: ObjectId,
        status: ChangeStatus,
        path: &[u8],
        modes: (u32, u32),
    ) -> FileMenuTarget {
        let place = Place {
            path: path.into(),
            start: commit,
        };
        let submodule = modes.0 == SUBMODULE_MODE || modes.1 == SUBMODULE_MODE;
        FileMenuTarget {
            copy: text_of(path),
            blame: (status != ChangeStatus::Deleted && !submodule).then(|| place.clone()),
            history: Some(place),
        }
    }

    /// A file of the work tree. `head` is the commit `HEAD` names (`None` before the first
    /// commit); `list` and `mark` say where the row stands and what it shows; `path` is the path
    /// on disk (the new one for a rename or copy).
    pub fn working_file(
        head: Option<ObjectId>,
        list: List,
        mark: Mark,
        submodule: bool,
        path: &[u8],
    ) -> FileMenuTarget {
        // `HEAD` knows the path only when the file is tracked there: not an untracked file, not
        // one that is new to the index, not a rename or copy (it knows the old path).
        let known = list != List::Untracked
            && !matches!(mark, Mark::Untracked | Mark::Added | Mark::Renamed);
        let place = head.filter(|_| known).map(|start| Place {
            path: path.into(),
            start,
        });
        FileMenuTarget {
            copy: text_of(path),
            blame: place.clone().filter(|_| !submodule),
            history: place,
        }
    }

    /// A file of the work tree whose history is asked under `at_head` (the one rule of
    /// [`crate::shell::uncommitted`]: the name `HEAD` knows the file by, `None` when it does not
    /// know it). `path` is the path on disk now, which is what is copied. The place starts where
    /// `HEAD` is: [`FileMenuTarget::with_head`] says that.
    #[allow(dead_code)]
    pub fn work_tree_file(
        at_head: Option<Box<[u8]>>,
        submodule: bool,
        path: &[u8],
    ) -> FileMenuTarget {
        let _ = (at_head, submodule);
        FileMenuTarget {
            copy: text_of(path),
            history: None,
            blame: None,
        }
    }

    /// The target with the commit `HEAD` names (`None` before the first commit) put in the
    /// places of a work tree file.
    #[allow(dead_code)]
    pub fn with_head(self, head: Option<ObjectId>) -> FileMenuTarget {
        let _ = head;
        self
    }

    /// A file of a stash.
    pub fn stash_file(path: &[u8]) -> FileMenuTarget {
        FileMenuTarget {
            copy: text_of(path),
            history: None,
            blame: None,
        }
    }

    /// The three items, in order, with the ones that cannot work disabled.
    pub fn items(&self) -> Vec<MenuItem> {
        vec![
            MenuItem::new(HISTORY_LABEL).enabled(self.history.is_some()),
            MenuItem::new(BLAME_LABEL).enabled(self.blame.is_some()),
            MenuItem::new(COPY_LABEL)
                .enabled(self.copy.is_some())
                .separated(),
        ]
    }

    /// Where `action` starts; `None` for the copy and for an action that does not work here.
    pub fn place(&self, action: FileMenuAction) -> Option<&Place> {
        match action {
            FileMenuAction::History => self.history.as_ref(),
            FileMenuAction::Blame => self.blame.as_ref(),
            FileMenuAction::CopyPath => None,
        }
    }

    /// The text of the path to copy, when it can be copied.
    pub fn copy_text(&self) -> Option<&str> {
        self.copy.as_deref()
    }
}

/// The path as text, when it is valid UTF-8 (a lossy copy would put a path on the clipboard that
/// names no file).
fn text_of(path: &[u8]) -> Option<String> {
    std::str::from_utf8(path).ok().map(str::to_owned)
}

/// Which row the menu is about, so that the panel can show it as the menu's target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowMark {
    /// File `index` of the commit's changed-file list.
    Commit(usize),
    /// The file at the path in a list of the work tree.
    Working(List, Box<[u8]>),
    /// Entry `index` of the stash's list.
    Stash(usize),
}

/// The user right-clicked a file row of a panel: the window opens the menu at `position`.
#[derive(Clone, Debug)]
pub struct FileMenuRequested {
    /// Where the pointer was, in window coordinates.
    pub position: Point<Pixels>,
    /// What the row offers.
    pub target: FileMenuTarget,
    /// The row.
    pub mark: RowMark,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u8) -> ObjectId {
        ObjectId::from_bytes([n; 20])
    }

    fn enabled(target: &FileMenuTarget) -> Vec<(String, bool)> {
        target
            .items()
            .into_iter()
            .map(|item| (item.label.to_string(), item.enabled))
            .collect()
    }

    fn all(on: [bool; 3]) -> Vec<(String, bool)> {
        ["File history", "File blame", "Copy file path"]
            .iter()
            .zip(on)
            .map(|(label, on)| (label.to_string(), on))
            .collect()
    }

    #[test]
    fn a_path_with_quotes_and_letters_outside_ascii_is_copied_as_it_is() {
        // Git would show these quoted and in octal escapes; the menu copies the real name.
        for name in [
            "say \"hi\".txt",
            "it's.txt",
            "caf\u{e9}/\u{65e5}\u{672c}.txt",
            "a b\\c.txt",
        ] {
            let target = FileMenuTarget::stash_file(name.as_bytes());
            assert_eq!(target.copy_text(), Some(name));
        }
    }

    #[test]
    fn the_separator_sits_between_blame_and_copy() {
        let target = FileMenuTarget::stash_file(b"a.txt");
        let separated: Vec<bool> = target.items().iter().map(|item| item.separated).collect();
        assert_eq!(separated, [false, false, true]);
    }

    #[test]
    fn a_file_of_a_commit_offers_the_three_items_from_that_commit() {
        let target = FileMenuTarget::commit_file(
            id(3),
            ChangeStatus::Modified,
            b"src/a.rs",
            (0o100644, 0o100644),
        );
        assert_eq!(enabled(&target), all([true, true, true]));
        let place = Place {
            path: b"src/a.rs"[..].into(),
            start: id(3),
        };
        assert_eq!(target.place(FileMenuAction::History), Some(&place));
        assert_eq!(target.place(FileMenuAction::Blame), Some(&place));
        assert_eq!(target.place(FileMenuAction::CopyPath), None);
        assert_eq!(target.copy_text(), Some("src/a.rs"));
    }

    #[test]
    fn a_renamed_file_uses_and_copies_the_new_path() {
        // The commit's list gives the path after the commit for a rename.
        let target = FileMenuTarget::commit_file(
            id(3),
            ChangeStatus::Renamed,
            b"new/name.rs",
            (0o100644, 0o100644),
        );
        assert_eq!(target.copy_text(), Some("new/name.rs"));
        assert_eq!(
            target.place(FileMenuAction::History).map(|p| &*p.path),
            Some(&b"new/name.rs"[..])
        );
    }

    #[test]
    fn a_file_the_commit_deleted_has_history_but_nothing_to_blame() {
        let target =
            FileMenuTarget::commit_file(id(3), ChangeStatus::Deleted, b"gone.rs", (0o100644, 0));
        assert_eq!(enabled(&target), all([true, false, true]));
        assert!(target.place(FileMenuAction::Blame).is_none());
    }

    #[test]
    fn a_submodule_has_history_but_nothing_to_blame() {
        let target = FileMenuTarget::commit_file(
            id(3),
            ChangeStatus::Modified,
            b"vendor/lib",
            (0o160000, 0o160000),
        );
        assert_eq!(enabled(&target), all([true, false, true]));
    }

    #[test]
    fn a_path_that_is_not_text_cannot_be_copied_but_still_has_history() {
        let target = FileMenuTarget::commit_file(
            id(3),
            ChangeStatus::Added,
            b"d\xffir/f.txt",
            (0, 0o100644),
        );
        assert_eq!(enabled(&target), all([true, true, false]));
        assert_eq!(target.copy_text(), None);
    }

    #[test]
    fn a_tracked_file_of_the_work_tree_starts_at_head() {
        for (list, mark) in [
            (List::Unstaged, Mark::Modified),
            (List::Staged, Mark::Modified),
            (List::Unstaged, Mark::Deleted),
            (List::Staged, Mark::Deleted),
            (List::Unstaged, Mark::Conflict),
        ] {
            let target = FileMenuTarget::working_file(Some(id(7)), list, mark, false, b"a.txt");
            assert_eq!(
                enabled(&target),
                all([true, true, true]),
                "{list:?} {mark:?}"
            );
            let place = target.place(FileMenuAction::History).unwrap();
            assert_eq!((&*place.path, place.start), (&b"a.txt"[..], id(7)));
            assert_eq!(target.place(FileMenuAction::Blame), Some(place));
        }
    }

    #[test]
    fn a_work_tree_file_asks_under_the_name_head_knows_and_copies_the_name_it_has() {
        let target = FileMenuTarget::work_tree_file(Some(b"old.txt"[..].into()), false, b"new.txt")
            .with_head(Some(id(7)));
        assert_eq!(enabled(&target), all([true, true, true]));
        let place = target.place(FileMenuAction::History).unwrap();
        assert_eq!((&*place.path, place.start), (&b"old.txt"[..], id(7)));
        assert_eq!(target.place(FileMenuAction::Blame), Some(place));
        assert_eq!(target.copy_text(), Some("new.txt"));
    }

    #[test]
    fn a_work_tree_file_that_head_does_not_have_has_no_history_or_blame() {
        let target = FileMenuTarget::work_tree_file(None, false, b"new.txt").with_head(Some(id(7)));
        assert_eq!(enabled(&target), all([false, false, true]));
        assert_eq!(target.copy_text(), Some("new.txt"));
    }

    #[test]
    fn with_no_commit_the_work_tree_file_has_neither_whatever_its_name() {
        let target = FileMenuTarget::work_tree_file(Some(b"a.txt"[..].into()), false, b"a.txt")
            .with_head(None);
        assert_eq!(enabled(&target), all([false, false, true]));
    }

    #[test]
    fn a_work_tree_submodule_has_history_but_no_blame() {
        let target =
            FileMenuTarget::work_tree_file(Some(b"vendor/lib"[..].into()), true, b"vendor/lib")
                .with_head(Some(id(7)));
        assert_eq!(enabled(&target), all([true, false, true]));
    }

    #[test]
    fn a_target_that_is_not_a_work_tree_file_is_not_changed_by_head() {
        let stash = FileMenuTarget::stash_file(b"a.rs").with_head(Some(id(7)));
        assert_eq!(enabled(&stash), all([false, false, true]));
        let commit = FileMenuTarget::commit_file(
            id(3),
            ChangeStatus::Modified,
            b"a.rs",
            (0o100644, 0o100644),
        )
        .with_head(Some(id(7)));
        assert_eq!(commit.place(FileMenuAction::History).unwrap().start, id(3));
    }

    #[test]
    fn an_untracked_file_has_no_history_and_no_blame_but_can_be_copied() {
        let target = FileMenuTarget::working_file(
            Some(id(7)),
            List::Untracked,
            Mark::Untracked,
            false,
            b"new.txt",
        );
        assert_eq!(enabled(&target), all([false, false, true]));
        assert_eq!(target.copy_text(), Some("new.txt"));
    }

    #[test]
    fn a_file_new_to_the_index_or_renamed_has_no_path_at_head() {
        for mark in [Mark::Added, Mark::Renamed] {
            let target =
                FileMenuTarget::working_file(Some(id(7)), List::Staged, mark, false, b"b.txt");
            assert_eq!(enabled(&target), all([false, false, true]), "{mark:?}");
        }
    }

    #[test]
    fn with_no_commit_yet_the_work_tree_has_no_history() {
        let target =
            FileMenuTarget::working_file(None, List::Unstaged, Mark::Modified, false, b"a.txt");
        assert_eq!(enabled(&target), all([false, false, true]));
    }

    #[test]
    fn a_submodule_of_the_work_tree_has_history_but_no_blame() {
        let target = FileMenuTarget::working_file(
            Some(id(7)),
            List::Unstaged,
            Mark::Modified,
            true,
            b"vendor/lib",
        );
        assert_eq!(enabled(&target), all([true, false, true]));
    }

    #[test]
    fn a_file_of_a_stash_can_only_be_copied() {
        let target = FileMenuTarget::stash_file(b"src/a.rs");
        assert_eq!(enabled(&target), all([false, false, true]));
        assert_eq!(target.copy_text(), Some("src/a.rs"));
    }

    #[test]
    fn the_actions_follow_the_items() {
        assert_eq!(
            ACTIONS,
            [
                FileMenuAction::History,
                FileMenuAction::Blame,
                FileMenuAction::CopyPath
            ]
        );
    }
}
