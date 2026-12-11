//! The right-click menu on a file row of the stash details: the request the window answers by
//! opening the menu (see [`crate::shell::file_menu`]). Only copying the path works for a stash's
//! file: it has no history of its own.

use super::{Files, StashPanel};
use crate::shell::file_menu::{FileMenuRequested, FileMenuTarget, RowMark};
use gpui::{Context, Pixels, Point, Window};

impl StashPanel {
    /// Asks the window for the menu of entry `entry`, at `position`.
    pub(super) fn request_file_menu(
        &mut self,
        entry: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(shown) = &self.shown else {
            return;
        };
        let Files::Listed { listing, .. } = &shown.files else {
            return;
        };
        let Some(item) = listing.entries().get(entry) else {
            return;
        };
        let target = FileMenuTarget::stash_file(&item.path);
        // The press is the menu's: the window must not take the keyboard because of it.
        window.prevent_default();
        cx.emit(FileMenuRequested {
            position,
            target,
            mark: RowMark::Stash(entry),
        });
    }

    /// Shows entry `mark` as the one the open menu is about, or none.
    pub(crate) fn set_menu_mark(&mut self, mark: Option<usize>, cx: &mut Context<Self>) {
        if self.menu_mark != mark {
            self.menu_mark = mark;
            cx.notify();
        }
    }

    /// The entry the open right-click menu is about.
    pub fn menu_mark(&self) -> Option<usize> {
        self.menu_mark
    }
}
