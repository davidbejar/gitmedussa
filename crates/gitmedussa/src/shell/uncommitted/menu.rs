//! The right-click menu on a file row of the uncommitted-changes panel: the handler of the row,
//! the look of the row the menu is about, and the request the window answers by opening the menu
//! (see [`crate::shell::file_menu`]). Folders have no menu.

use super::model::{List, Mark, Row};
use super::UncommittedPanel;
use crate::shell::file_menu::{target_row, FileMenuRequested, FileMenuTarget, RowMark};
use gpui::{
    Context, Div, InteractiveElement, MouseButton, MouseDownEvent, ParentElement, Pixels, Point,
    Stateful, Window,
};

impl UncommittedPanel {
    /// `row`, row `n` of the staged or unstaged `list` (its path is `path`), with the menu's
    /// handler and, when the open menu is about it, the target look. The handler keeps the place
    /// of the row, not a copy of its path: the entry is read when the press comes, so a row costs
    /// nothing more to draw. A right-click opens the menu and does nothing else: the
    /// file is not chosen and no diff opens.
    pub(super) fn with_tracked_file_menu(
        &self,
        row: Stateful<Div>,
        list: List,
        n: usize,
        path: &[u8],
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let row = row.on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                let Some(snapshot) = this.snapshot() else {
                    return;
                };
                let Some(Row::Entry(index)) = this.rows(list).get(n).copied() else {
                    return;
                };
                let entries = match list {
                    List::Staged => &snapshot.staged,
                    _ => &snapshot.unstaged,
                };
                let Some(entry) = entries.get(index as usize) else {
                    return;
                };
                let head = this.summary().and_then(|summary| summary.head);
                let target = FileMenuTarget::working_file(
                    head,
                    list,
                    entry.mark(),
                    entry.submodule,
                    entry.path(),
                );
                let at: Box<[u8]> = entry.path().into();
                this.request_file_menu(event.position, target, list, at, window, cx);
            }),
        );
        self.with_target_look(row, list, path)
    }

    /// `row`, the row of the file at `path` in `list` that is not an entry of the staged or
    /// unstaged lists (a file of the untracked list, or inside an opened untracked folder), with
    /// the menu's handler and the target look. The path is copied once per row.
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
                this.request_file_menu(event.position, target, list, at.clone(), window, cx);
            }),
        );
        self.with_target_look(row, list, path)
    }

    /// Tells the window to open the menu for `target`, the file at `at` in `list`.
    fn request_file_menu(
        &mut self,
        position: Point<Pixels>,
        target: FileMenuTarget,
        list: List,
        at: Box<[u8]>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The press is the menu's: the window must not take the keyboard because of it.
        window.prevent_default();
        cx.emit(FileMenuRequested {
            position,
            target,
            mark: RowMark::Working(list, at),
        });
    }

    /// `row` with the target look when the open menu is about the file at `path` in `list`.
    fn with_target_look(&self, row: Stateful<Div>, list: List, path: &[u8]) -> Stateful<Div> {
        match &self.menu_mark {
            Some((marked, marked_path)) if *marked == list && &**marked_path == path => {
                row.child(target_row("uncommitted-row-target"))
            }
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
