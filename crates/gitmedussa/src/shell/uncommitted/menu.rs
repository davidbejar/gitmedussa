//! The right-click menu on a file row of the uncommitted-changes panel: the handler of the row,
//! the look of the row the menu is about, and the request the window answers by opening the menu
//! (see [`crate::shell::file_menu`]). Folders have no menu.

use super::model::{List, Mark};
use super::UncommittedPanel;
use crate::shell::file_menu::{FileMenuRequested, FileMenuTarget, RowMark};
use crate::theme;
use gpui::{
    div, Context, Div, InteractiveElement, MouseButton, MouseDownEvent, ParentElement, Stateful,
    Styled,
};

impl UncommittedPanel {
    /// `row`, the row of the file at `path` in `list` (`mark` is how it changed, `submodule`
    /// whether it is one), with the menu's handler and, when the open menu is about it, the
    /// target look. A right-click opens the menu and does nothing else: the file is not chosen
    /// and no diff opens.
    pub(super) fn with_file_menu(
        &self,
        row: Stateful<Div>,
        list: List,
        path: &[u8],
        mark: Mark,
        submodule: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let at: Box<[u8]> = path.into();
        let row = row.on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                let head = this.summary().and_then(|summary| summary.head);
                let target = FileMenuTarget::working_file(head, list, mark, submodule, &at);
                // The press is the menu's: the window must not take the keyboard because of it.
                window.prevent_default();
                cx.emit(FileMenuRequested {
                    position: event.position,
                    target,
                    mark: RowMark::Working(list, at.clone()),
                });
            }),
        );
        match &self.menu_mark {
            Some((marked, marked_path)) if *marked == list && &**marked_path == path => row.child(
                div()
                    .debug_selector(|| "uncommitted-row-target".into())
                    .absolute()
                    .inset_0()
                    .bg(theme::chip()),
            ),
            _ => row,
        }
    }

    /// Shows the file at `mark` as the one the open menu is about, or no file.
    pub(crate) fn set_menu_mark(
        &mut self,
        mark: Option<(List, Box<[u8]>)>,
        cx: &mut Context<Self>,
    ) {
        if self.menu_mark != mark {
            self.menu_mark = mark;
            cx.notify();
        }
    }

    /// The file row the open right-click menu is about: its list and path.
    pub fn menu_mark(&self) -> Option<(List, &[u8])> {
        self.menu_mark.as_ref().map(|(list, path)| (*list, &**path))
    }
}
