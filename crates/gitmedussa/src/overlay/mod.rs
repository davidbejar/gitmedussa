//! The overlay layer: something drawn over the whole window that takes the keyboard while it is
//! open and gives it back when it closes. The finder and the About dialog use it. The pop-up
//! menu ([`menu_view`]) does not use [`Layer`], which blocks the whole window's mouse: a right
//! press outside the menu must reach the row under it. It shares [`Restore`] and [`keep_focus`].
//!
//! # The pattern
//!
//! - The owner keeps what it shows in a field (an entity, or a plain value) and draws a [`Layer`]
//!   around it as the **last child of the window's root**, outside the element that carries the
//!   window's own `on_action` handlers: an action is looked up from the focused element upward,
//!   so what is behind the layer must not be an ancestor of what is in it.
//! - [`Layer`] draws `deferred` (above everything, whatever its place in the tree), fills the
//!   window with an element that `occlude`s the mouse (nothing behind can be clicked, hovered or
//!   scrolled), dims what is behind it if asked, and places its content. A press on the layer
//!   outside the content, and Escape when no more specific Escape binding applies, call the
//!   owner's `on_dismiss`.
//! - The owner takes a [`Restore`] just before it opens, moves the keyboard into the content, and
//!   calls [`Restore::give_back`] when it closes. While open it calls [`keep_focus`] every frame,
//!   because something behind may take the keyboard (a load that finishes puts it on the graph);
//!   what took it becomes the holder the keyboard goes back to ([`Restore::hand_over`]).
//!
//! Painting the layer is not observable on the test platform beyond its quads; what it does with
//! the mouse and the keyboard is.

pub mod menu;
pub mod menu_view;

use crate::theme;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    actions, deferred, div, AnyElement, App, FocusHandle, InteractiveElement, IntoElement,
    KeyBinding, MouseButton, ParentElement, Pixels, RenderOnce, Styled, WeakFocusHandle, Window,
};
use std::rc::Rc;

actions!(
    overlay,
    [
        /// Escape over an overlay: close it.
        Dismiss
    ]
);

/// The key context of the layer.
pub const KEY_CONTEXT: &str = "Overlay";

/// Binds Escape to [`Dismiss`] inside the layer. Call once at start-up (and in tests). A more
/// specific binding of the content (the text input's own Escape) wins over it.
pub fn bind_overlay_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", Dismiss, Some(KEY_CONTEXT))]);
}

type Dismissed = Rc<dyn Fn(&mut Window, &mut App)>;

/// A layer over the window around some content. See the module documentation.
#[derive(IntoElement)]
pub struct Layer {
    content: AnyElement,
    dim: bool,
    top: Option<Pixels>,
    centred: bool,
    dismiss: Option<Dismissed>,
}

impl Layer {
    /// A layer around `content`, centred at the top of the window.
    pub fn new(content: impl IntoElement) -> Self {
        Layer {
            content: content.into_any_element(),
            dim: false,
            top: None,
            centred: false,
            dismiss: None,
        }
    }

    /// Dims what is behind the layer (the mockup's scrim).
    pub fn dim(mut self) -> Self {
        self.dim = true;
        self
    }

    /// Puts the content `top` below the window's top edge.
    pub fn top(mut self, top: Pixels) -> Self {
        self.top = Some(top);
        self
    }

    /// Puts the content in the middle of the window, both ways. It replaces [`Layer::top`].
    pub fn centred(mut self) -> Self {
        self.centred = true;
        self
    }

    /// What to do when the user presses the layer outside its content or presses Escape.
    pub fn on_dismiss(mut self, dismiss: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.dismiss = Some(Rc::new(dismiss));
        self
    }
}

impl RenderOnce for Layer {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let on_press = self.dismiss.clone();
        let on_escape = self.dismiss;
        // The whole window, in front of everything (`deferred`). `occlude` makes every hitbox
        // behind it ignored for hover, clicks and the wheel. The content sits in a wrapper that
        // `occlude`s too, so that a press on the content does not count as a press on the layer:
        // a press on the layer itself, outside the content, is the dismissal.
        let scrim = div()
            .id("overlay-layer")
            .key_context(KEY_CONTEXT)
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .flex_col()
            .items_center()
            .when(self.dim, |layer| layer.bg(theme::scrim()))
            .when(self.centred, |layer| layer.justify_center())
            .when_some(self.top.filter(|_| !self.centred), |layer, top| {
                layer.pt(top)
            })
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                if let Some(dismiss) = &on_press {
                    dismiss(window, cx);
                }
            })
            .on_action(move |_: &Dismiss, window, cx| {
                if let Some(dismiss) = &on_escape {
                    dismiss(window, cx);
                }
            })
            // The content stops presses and wheel events from reaching the layer behind it.
            .child(div().occlude().child(self.content));
        deferred(scrim).with_priority(1)
    }
}

/// Where the keyboard was before an overlay took it.
pub struct Restore {
    previous: Option<WeakFocusHandle>,
    fallback: FocusHandle,
}

impl Restore {
    /// Remembers what has the keyboard now. `fallback` takes it back if that is gone by then.
    pub fn capture(window: &Window, cx: &App, fallback: &FocusHandle) -> Restore {
        Restore {
            previous: window.focused(cx).map(|handle| handle.downgrade()),
            fallback: fallback.clone(),
        }
    }

    /// Makes `holder` the one the keyboard goes back to: something behind the overlay took the
    /// keyboard while it was open (a load that ended, a page that changed), and what it took it
    /// for is where the keyboard belongs now, not where it was when the overlay opened.
    pub fn hand_over(&mut self, holder: &FocusHandle) {
        self.previous = Some(holder.downgrade());
    }

    /// Gives the keyboard back to what had it, or to the fallback if that no longer exists.
    pub fn give_back(self, window: &mut Window, cx: &mut App) {
        let target = self
            .previous
            .and_then(|handle| handle.upgrade())
            .unwrap_or(self.fallback);
        window.focus(&target, cx);
    }
}

/// Takes the keyboard back into `inside` if something else has it now, and says what had it:
/// that is where the keyboard belongs when the overlay closes (see [`Restore::hand_over`]).
pub fn keep_focus(inside: &FocusHandle, window: &mut Window, cx: &mut App) -> Option<FocusHandle> {
    if inside.contains_focused(window, cx) {
        return None;
    }
    let displaced = window.focused(cx);
    window.focus(inside, cx);
    displaced
}
