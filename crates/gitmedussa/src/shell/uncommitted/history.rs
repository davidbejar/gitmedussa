//! The history icon of the rows of the staged and unstaged lists: it shows at the right end of
//! the row under the pointer, while `HEAD` is known, for a file that has a history there (not an
//! untracked file, not a file new to the index). A click on it asks for the history
//! ([`WorkFileHistoryRequested`]) and does not also open the file's diff.

use super::model::history_path;
use super::model::TrackedEntry;
use super::{List, UncommittedPanel, WorkFileHistoryRequested};
use crate::shell::history_icon::row_icon_button;
use gitmedussa_core::ChangeStatus;
use gpui::{AnyElement, Context, SharedString};

impl UncommittedPanel {
    /// Says whether the rows show the history icon: the owner turns it on while `HEAD` is known
    /// (a file's history starts there) and off while it is not.
    pub fn set_history_enabled(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.history != on {
            self.history = on;
            self.hovered = None;
            cx.notify();
        }
    }

    /// The row under the pointer, if it is a row of the staged or unstaged list.
    pub fn hovered_row(&self) -> Option<(List, usize)> {
        self.hovered
    }

    /// The pointer entered or left row `row` of `list`. Notifies only when the row under the
    /// pointer changed.
    pub(super) fn set_row_hover(
        &mut self,
        list: List,
        row: usize,
        hovered: bool,
        cx: &mut Context<Self>,
    ) {
        let next = if hovered {
            Some((list, row))
        } else if self.hovered == Some((list, row)) {
            None
        } else {
            return;
        };
        if self.hovered != next {
            self.hovered = next;
            cx.notify();
        }
    }

    /// What to ask the history of the file at `path` of `list` for; `None` when it has none.
    ///
    /// A file renamed in the index and then edited on disk is in both lists, but only the staged
    /// entry has the source path, and a file new to the index has no history however it is edited
    /// after. So the unstaged entry takes both from the staged entry of the same path: the two
    /// rows of one file agree.
    pub(crate) fn history_path_of(&self, list: List, path: &[u8]) -> Option<Box<[u8]>> {
        let snapshot = self.snapshot.as_ref()?;
        let entry = snapshot.tracked_at(list, path)?;
        let staged = (list == List::Unstaged)
            .then(|| snapshot.tracked_at(List::Staged, path))
            .flatten();
        let status = match staged {
            Some(staged) if staged.status() == ChangeStatus::Added => ChangeStatus::Added,
            _ => entry.status(),
        };
        let old_path = entry
            .old_path
            .as_deref()
            .or_else(|| staged.and_then(|staged| staged.old_path.as_deref()));
        history_path(list, status, entry.path(), old_path)
    }

    /// Asks the owner for the history of the file at `path` of `list`.
    pub(super) fn request_history(&mut self, list: List, path: &[u8], cx: &mut Context<Self>) {
        if let Some(path) = self.history_path_of(list, path) {
            cx.emit(WorkFileHistoryRequested {
                path: path.into_vec(),
            });
        }
    }

    /// The icon of the tracked row `n` of `list`, when it is the row under the pointer and has a
    /// history to show. Nothing is built for any other row.
    pub(super) fn history_icon_for(
        &self,
        list: List,
        n: usize,
        entry: &TrackedEntry,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.history || self.hovered != Some((list, n)) {
            return None;
        }
        self.history_path_of(list, entry.path())?;
        let path: Box<[u8]> = entry.path().into();
        let key = list.key();
        Some(row_icon_button(
            SharedString::from(format!("uncommitted-{key}-history-{n}")),
            format!("uncommitted-{key}-history-{n}"),
            cx.listener(move |this, _, _, cx| this.request_history(list, &path, cx)),
        ))
    }
}
