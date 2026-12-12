//! "Show blame" in the header of the screen. The two switches and the progress of a run do not
//! fit beside the Diff / File switch in the centre column, so they are in a strip above the lines
//! (see [`super::body`]).

use super::view::FileView;
use crate::diff::checkbox;
use gpui::{div, prelude::*, Context, Entity, Render, Subscription, Window};

/// The header's extra controls of the File view.
pub struct BlameControls {
    view: Entity<FileView>,
    _subscription: Subscription,
}

impl BlameControls {
    /// Controls for `view`; they draw again when it changes.
    pub fn new(view: Entity<FileView>, cx: &mut Context<Self>) -> BlameControls {
        let subscription = cx.observe(&view, |_, _, cx| cx.notify());
        BlameControls {
            view,
            _subscription: subscription,
        }
    }
}

impl Render for BlameControls {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // On the Diff side nothing is shown with blame, so the box is unchecked there, and a click
        // always means "show me the blame": the File side with blame on.
        let (side, on) = {
            let view = self.view.read(cx);
            (view.side_shown(), view.blame_on())
        };
        let shown_on = side && on;
        let view = self.view.clone();
        let toggle = move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut gpui::App| {
            view.update(cx, |v, cx| {
                if side {
                    v.set_blame(!on, cx)
                } else {
                    v.show_blame(cx)
                }
            })
        };
        div().flex().flex_none().items_center().child(checkbox(
            "file-blame-switch",
            "Show blame",
            shown_on,
            Some(toggle),
        ))
    }
}
