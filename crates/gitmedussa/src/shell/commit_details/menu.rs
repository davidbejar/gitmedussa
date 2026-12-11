//! The right-click menu on a file row of the commit details: the handler of the row, the look of
//! the row the menu is about, and the request the window answers by opening the menu (see
//! [`crate::shell::file_menu`]).

use super::CommitDetailsPanel;
use crate::shell::file_menu::{FileMenuRequested, FileMenuTarget, RowMark};
use crate::theme;
use gpui::{
    div, px, Context, Div, InteractiveElement, MouseButton, MouseDownEvent, ParentElement, Pixels,
    Point, Stateful, Styled, Window,
};

impl CommitDetailsPanel {
    /// `line`, the row of file `index`, with the menu's handler and, when the
    /// open menu is about it, the target look. A right-click opens the menu and does nothing
    /// else: the file is not selected and no diff opens.
    pub(super) fn with_file_menu(
        &self,
        line: Stateful<Div>,
        index: usize,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let line = line.on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                this.request_file_menu(index, event.position, window, cx)
            }),
        );
        if self.menu_mark == Some(index) {
            return line.child(
                div()
                    .debug_selector(|| "details-row-target".into())
                    .absolute()
                    .inset_0()
                    .bg(theme::chip()),
            );
        }
        line
    }

    /// Asks the window for the menu of file `index`, at `position`.
    fn request_file_menu(
        &mut self,
        index: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(shown) = &self.shown else {
            return;
        };
        let super::model::Files::Listed { listing, .. } = &shown.files else {
            return;
        };
        let Some(file) = listing.files().get(index) else {
            return;
        };
        let target = FileMenuTarget::commit_file(
            shown.summary.id,
            file.status(),
            file.path(),
            (file.old_mode(), file.new_mode()),
        );
        // The press is the menu's: the window must not take the keyboard for itself because of it.
        window.prevent_default();
        cx.emit(FileMenuRequested {
            position,
            target,
            mark: RowMark::Commit(index),
        });
    }

    /// Shows file `mark` as the one the open menu is about, or no file.
    pub(crate) fn set_menu_mark(&mut self, mark: Option<usize>, cx: &mut Context<Self>) {
        if self.menu_mark != mark {
            self.menu_mark = mark;
            cx.notify();
        }
    }

    /// The file row the open right-click menu is about, if any.
    pub fn menu_mark(&self) -> Option<usize> {
        self.menu_mark
    }
}
