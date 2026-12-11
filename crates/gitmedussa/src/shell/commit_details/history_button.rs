//! The history icon of a changed-file row: it shows at the right end of the row under the pointer
//! and nowhere else, so a row costs no extra element until it is hovered. A click on it asks for
//! the history of the file at the commit shown ([`FileHistoryRequested`]) and does not also open
//! the file's diff.

use super::model::Files;
use super::{CommitDetailsPanel, FileHistoryRequested};
use crate::shell::history_icon::history_icon;
use crate::theme;
use gpui::{
    div, px, AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled,
};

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
        div()
            .id(("details-history", row))
            .debug_selector(move || format!("details-history-{row}"))
            .absolute()
            .right(px(8.))
            .top(px(3.))
            .flex()
            .items_center()
            .justify_center()
            .size(px(22.))
            .rounded(px(5.))
            .bg(theme::left_panel())
            .border_1()
            .border_color(theme::border())
            .cursor_pointer()
            .hover(|style| style.bg(theme::chip()))
            .active(|style| style.bg(theme::border()))
            .on_click(cx.listener(move |this, _, _, cx| {
                // The row under it must not take the click as its own.
                cx.stop_propagation();
                this.request_file_history(index, cx);
            }))
            .child(history_icon(theme::muted()))
            .into_any_element()
    }
}
