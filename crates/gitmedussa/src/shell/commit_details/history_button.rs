//! The history icon of a changed-file row: it shows at the right end of the row under the pointer
//! and nowhere else, so a row costs no extra element until it is hovered. A click on it asks for
//! the history of the file at the commit shown ([`FileHistoryRequested`]) and does not also open
//! the file's diff.

use super::model::Files;
use super::{CommitDetailsPanel, FileHistoryRequested};
use crate::shell::history_icon::row_icon_button;
use gpui::{AnyElement, Context};

impl CommitDetailsPanel {
    /// The row under the pointer, if it is a file row: where the icon is drawn.
    pub fn hovered_row(&self) -> Option<usize> {
        self.hovered_row
    }

    /// The pointer entered or left the row `row`. Notifies only when the row under the pointer
    /// changed.
    pub(super) fn set_row_hover(&mut self, row: usize, hovered: bool, cx: &mut Context<Self>) {
        let next = if hovered {
            Some(row)
        } else if self.hovered_row == Some(row) {
            None
        } else {
            return;
        };
        if self.hovered_row != next {
            self.hovered_row = next;
            cx.notify();
        }
    }

    /// Asks the owner for the history of file `index` of the list at the commit shown. Nothing
    /// happens while the list is not there or has no such file.
    pub(super) fn request_file_history(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(shown) = &self.shown else {
            return;
        };
        let Files::Listed { listing, .. } = &shown.files else {
            return;
        };
        let Some(file) = listing.files().get(index) else {
            return;
        };
        cx.emit(FileHistoryRequested {
            commit: shown.summary.id,
            path: file.path().to_vec(),
        });
    }

    /// The icon of file `index`, drawn in row `row`.
    pub(super) fn history_icon_button(
        &self,
        row: usize,
        index: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        row_icon_button(
            ("details-history", row),
            format!("details-history-{row}"),
            cx.listener(move |this, _, _, cx| this.request_file_history(index, cx)),
        )
    }
}
