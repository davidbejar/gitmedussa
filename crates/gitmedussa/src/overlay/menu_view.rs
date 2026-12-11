//! The pop-up menu on screen: [`ContextMenu`] draws a [`MenuState`] at a point of the window,
//! over everything, and tells its owner what the user did with [`MenuEvent`].
//!
//! The menu is drawn `deferred`, beside the shell like the finder's layer, with two parts. The
//! panel takes the mouse (`occlude`), so a press on it reaches nothing behind. Around it, a
//! window-sized element that does not block the mouse hears the wheel; a press outside the panel
//! is heard in the capture phase: the left one closes the menu and is not passed on (the same as
//! the finder's and the About dialog's layers do), the right one closes the menu and is passed
//! on, so a right-click on another row opens the menu there. The keyboard goes to the menu when
//! its owner focuses it (see [`super::Restore`] and [`super::keep_focus`]).

use super::menu::{MenuItem, MenuState};
use gpui::{
    actions, App, Context, EventEmitter, FocusHandle, Focusable, IntoElement, KeyBinding, Pixels,
    Point, Render, Subscription, Window,
};

actions!(
    context_menu,
    [
        /// Highlight the next item.
        SelectNextItem,
        /// Highlight the previous item.
        SelectPreviousItem,
        /// Choose the highlighted item.
        ChooseItem,
        /// Close the menu.
        CloseMenu
    ]
);

/// The key context of the menu.
pub const KEY_CONTEXT: &str = "ContextMenu";

/// Binds the menu's keys: up and down move, Enter chooses, Escape closes. Call once at start-up
/// (and in tests).
pub fn bind_menu_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("down", SelectNextItem, Some(KEY_CONTEXT)),
        KeyBinding::new("up", SelectPreviousItem, Some(KEY_CONTEXT)),
        KeyBinding::new("enter", ChooseItem, Some(KEY_CONTEXT)),
        KeyBinding::new("escape", CloseMenu, Some(KEY_CONTEXT)),
    ]);
}

/// What the menu tells its owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuEvent {
    /// The user chose item `n` (an enabled one).
    Chosen(usize),
    /// The user closed the menu without choosing: Escape, a press outside, the wheel, or the
    /// window lost the keyboard.
    Closed,
}

/// A pop-up menu at a point of the window.
pub struct ContextMenu {
    state: MenuState,
    position: Point<Pixels>,
    focus: FocusHandle,
    _activation: Subscription,
}

impl EventEmitter<MenuEvent> for ContextMenu {}

impl Focusable for ContextMenu {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ContextMenu {
    /// A menu with `items`, whose top left corner is at `position` (window coordinates) unless
    /// the window is too small there: it then opens to the other side of the point.
    pub fn new(
        items: Vec<MenuItem>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ContextMenu {
        let activation = cx.observe_window_activation(window, |_, _, _| {});
        ContextMenu {
            state: MenuState::new(items),
            position,
            focus: cx.focus_handle(),
            _activation: activation,
        }
    }

    /// The items and the highlighted one.
    pub fn state(&self) -> &MenuState {
        &self.state
    }

    /// Where the menu was opened.
    pub fn position(&self) -> Point<Pixels> {
        self.position
    }
}

impl Render for ContextMenu {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        gpui::div()
    }
}
