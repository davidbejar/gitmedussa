//! The blame switches in the header of the screen: "Show blame", "Detect moved lines", "Detect
//! copied lines", and, while a run goes, its progress and a way to stop it.

use super::view::FileView;
use gpui::{div, prelude::*, Context, Entity, Render, Subscription, Window};

/// The header's extra controls of the File view.
pub struct BlameControls {
    _view: Entity<FileView>,
    _subscription: Subscription,
}

impl BlameControls {
    /// Controls for `view`; they draw again when it changes.
    pub fn new(view: Entity<FileView>, cx: &mut Context<Self>) -> BlameControls {
        let subscription = cx.observe(&view, |_, _, cx| cx.notify());
        BlameControls {
            _view: view,
            _subscription: subscription,
        }
    }
}

impl Render for BlameControls {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}
