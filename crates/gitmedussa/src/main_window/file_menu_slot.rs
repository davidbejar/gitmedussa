//! The window's side of the right-click menu on a file row: opening it from a panel's request,
//! keeping the keyboard in it while it is open, and doing what the user chose. The menu itself
//! is [`crate::overlay::menu_view::ContextMenu`]; what the three items offer for a file is in
//! [`crate::shell::file_menu`]. A menu belongs to the tab it was opened in.

use super::MainView;
use crate::overlay::menu_view::ContextMenu;
use gpui::Entity;

impl MainView {
    /// The open right-click menu of the tab shown, if any.
    pub fn file_menu(&self) -> Option<Entity<ContextMenu>> {
        None
    }
}
