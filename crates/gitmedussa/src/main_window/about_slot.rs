//! The window's side of the About dialog: the keyboard it took from what had it, the logo it
//! asked GPUI to decode, and the layer the card is drawn on. Nothing here exists while the dialog
//! is closed: the slot is empty, and the logo is not decoded until the first frame that draws it.

use super::MainView;
use crate::about::{self, AboutCard};
use crate::overlay::{keep_focus, Layer, Restore};
use gpui::{Context, FocusHandle, Image, SharedString, Window};
use std::sync::Arc;

/// What the window keeps for the About dialog.
#[derive(Default)]
pub(super) struct AboutSlot {
    open: Option<Open>,
}

/// The dialog while it is open.
struct Open {
    /// What the card tracks: it holds the keyboard while the dialog is open.
    focus: FocusHandle,
    restore: Restore,
    logo: Arc<Image>,
    version: SharedString,
}

impl MainView {
    /// Whether the dialog is open.
    pub(super) fn about_is_open(&self) -> bool {
        self.about.open.is_some()
    }

    /// What the card says, while the dialog is open.
    pub fn about_card(&self) -> Option<AboutCard> {
        self.about.open.as_ref().map(|_| AboutCard::current())
    }

    /// The handle the card holds the keyboard with, while the dialog is open.
    pub fn about_focus(&self) -> Option<FocusHandle> {
        self.about.open.as_ref().map(|open| open.focus.clone())
    }

    /// The logo the dialog holds (decoded by GPUI once drawn), while it is open.
    pub fn about_logo(&self) -> Option<Arc<Image>> {
        self.about.open.as_ref().map(|open| open.logo.clone())
    }

    /// Opens the dialog: closes the finder if it is open, takes the keyboard and remembers who
    /// had it. A second request while it is open changes nothing.
    pub(crate) fn open_about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.about.open.is_some() {
            return;
        }
        // The finder gives the keyboard back first, so that it is the real holder that is
        // remembered and not the finder's box.
        self.close_finder(window, cx);
        let restore = Restore::capture(window, cx, &self.focus);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        self.about.open = Some(Open {
            focus,
            restore,
            logo: about::logo_image(),
            version: crate::version::version_text().into(),
        });
        cx.notify();
    }

    /// Closes the dialog, drops its decoded logo and gives the keyboard back to what had it.
    pub(super) fn close_about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.about.open.take() {
            open.restore.give_back(window, cx);
            open.logo.remove_asset(cx);
            cx.notify();
        }
    }

    /// The layer to draw over the window, if the dialog is open.
    pub(super) fn about_layer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Layer> {
        // Closed: nothing is built, not even the closure below, in any frame.
        let open = self.about.open.as_mut()?;
        let close = cx.listener(|this, _: &(), window, cx| this.close_about(window, cx));
        // Something behind may have taken the keyboard since the last frame: the dialog keeps it
        // while it is open, and what took it is where it goes back to (as the finder does).
        if let Some(displaced) = keep_focus(&open.focus, window, cx) {
            open.restore.hand_over(&displaced);
        }
        let card = about::card(&open.focus, open.logo.clone(), open.version.clone());
        Some(
            Layer::new(card)
                .dim()
                .centred()
                .on_dismiss(move |window, cx| close(&(), window, cx)),
        )
    }
}
