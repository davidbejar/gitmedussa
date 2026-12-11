//! The window's side of the About dialog.

use super::MainView;
use crate::about::AboutCard;
use gpui::{App, Context, FocusHandle, Image, Window};
use std::sync::Arc;

/// What the window keeps for the About dialog: nothing while it is closed.
#[derive(Default)]
pub(super) struct AboutSlot {}

impl MainView {
    /// The text of the card, while the dialog is open.
    pub fn about_card(&self) -> Option<AboutCard> {
        None
    }

    /// The card's keyboard handle, while the dialog is open.
    pub fn about_focus(&self) -> Option<FocusHandle> {
        None
    }

    /// The logo the dialog holds, while it is open.
    pub fn about_logo(&self) -> Option<Arc<Image>> {
        None
    }

    /// Opens the dialog.
    pub(crate) fn open_about(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {}

    #[allow(dead_code)]
    fn unused(_: &App) {}
}
