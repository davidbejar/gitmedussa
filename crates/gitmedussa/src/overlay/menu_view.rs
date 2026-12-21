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
use crate::shell::left_panel::icons::icon;
use crate::theme;
use gpui::{
    actions, anchored, deferred, div, prelude::FluentBuilder as _, px, AnyElement, App, Context,
    Div, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement, KeyBinding,
    MouseButton, MouseDownEvent, ParentElement, Pixels, Point, Render, Stateful,
    StatefulInteractiveElement, Styled, Subscription, Window,
};
use std::time::Duration;

/// The mockup's menu: at least this wide.
const MIN_WIDTH: f32 = 200.;

/// The line between groups of items (the mockup's `.msep`): 1 px high, 4 px above and below, 6 px
/// in from the sides.
const SEPARATOR_HEIGHT: f32 = 1.;

/// The height of an item.
const ITEM_HEIGHT: f32 = 28.;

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
    /// The user chose item `child` of the submenu of item `item` (an enabled one).
    ChosenInSubmenu {
        /// The item whose submenu it is.
        item: usize,
        /// The item chosen in that submenu.
        child: usize,
    },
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
    /// How long the pointer rests on an item before its submenu opens, or before the shown
    /// submenu closes when the pointer rests on another item.
    pub const SUBMENU_DELAY: Duration = Duration::from_millis(200);

    /// A menu with `items`, whose top left corner is at `position` (window coordinates) unless
    /// the window is too small there: it then opens to the other side of the point.
    pub fn new(
        items: Vec<MenuItem>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ContextMenu {
        // The window lost the keyboard (the user went to another application): the menu goes.
        let activation = cx.observe_window_activation(window, |_, window, cx| {
            if !window.is_window_active() {
                cx.emit(MenuEvent::Closed);
            }
        });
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

impl ContextMenu {
    /// Chooses item `index` when it can be chosen.
    fn choose(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(index) = self.state.choose(index) {
            cx.emit(MenuEvent::Chosen(index));
        }
    }

    /// One item: its label, the highlight, and (when enabled) the pointer and the click.
    fn item(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let item = &self.state.items()[index];
        let highlighted = self.state.highlighted() == Some(index);
        let line = div()
            .id(("context-menu-item", index))
            .debug_selector(move || format!("context-menu-item-{index}"))
            .flex()
            .items_center()
            .flex_none()
            .h(px(ITEM_HEIGHT))
            .px(px(10.))
            .gap(px(8.))
            .rounded(px(5.))
            .whitespace_nowrap()
            .text_size(px(13.))
            .children(item.icon.map(|which| {
                div()
                    .debug_selector(move || format!("context-menu-item-icon-{index}"))
                    .flex_none()
                    .child(icon(which, 14., 1.8, theme::muted()))
            }))
            .child(
                div()
                    .debug_selector(move || format!("context-menu-item-text-{index}"))
                    .child(item.label.clone()),
            );
        let separated = item.separated;
        let line = if !item.enabled {
            // Dim, no pointer, no click: the panel behind it still takes the press.
            line.text_color(theme::muted()).into_any_element()
        } else {
            self.enabled_item(line, index, highlighted, cx)
        };
        if !separated {
            return line;
        }
        div()
            .flex()
            .flex_col()
            .flex_none()
            .child(
                div()
                    .debug_selector(move || format!("context-menu-separator-{index}"))
                    .flex_none()
                    .h(px(SEPARATOR_HEIGHT))
                    .my(px(4.))
                    .mx(px(6.))
                    .bg(theme::input_border()),
            )
            .child(line)
            .into_any_element()
    }

    /// `line` as an item that can be chosen: the pointer, the highlight and the click.
    fn enabled_item(
        &self,
        line: Stateful<Div>,
        index: usize,
        highlighted: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        line.text_color(theme::text())
            .cursor_pointer()
            .when(highlighted, |line| {
                line.bg(theme::with_alpha(theme::accent(), 0.18))
            })
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                let changed = if *hovered {
                    this.state.highlight(index)
                } else {
                    this.state.unhighlight(index)
                };
                if changed {
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |this, _, _, cx| this.choose(index, cx)))
            .into_any_element()
    }
}

impl Render for ContextMenu {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items: Vec<_> = (0..self.state.items().len())
            .map(|index| self.item(index, cx))
            .collect();
        let panel = div()
            .id("context-menu")
            .debug_selector(|| "context-menu".into())
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            // The menu takes the mouse: nothing behind it is pressed, hovered or scrolled.
            .occlude()
            .flex()
            .flex_col()
            .min_w(px(MIN_WIDTH))
            .p(px(5.))
            .bg(theme::chip())
            .border_1()
            .border_color(theme::input_border())
            .rounded(px(8.))
            .shadow_lg()
            .on_action(cx.listener(|this, _: &SelectNextItem, _, cx| {
                this.state.next();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &SelectPreviousItem, _, cx| {
                this.state.previous();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ChooseItem, _, cx| {
                if let Some(index) = this.state.chosen() {
                    this.choose(index, cx);
                }
            }))
            .on_action(cx.listener(|_, _: &CloseMenu, _, cx| cx.emit(MenuEvent::Closed)))
            // A press outside, heard before anything else (capture phase).
            .on_mouse_down_out(cx.listener(|_, event: &MouseDownEvent, _, cx| {
                if event.button != MouseButton::Right {
                    // The press that closes the menu is not a press on what is under it.
                    cx.stop_propagation();
                }
                cx.emit(MenuEvent::Closed);
            }))
            .children(items);
        // Around the panel, the wheel closes the menu and goes on to what is behind.
        let around = div()
            .id("context-menu-layer")
            .absolute()
            .inset_0()
            .on_scroll(cx.listener(|_, _, _, cx| cx.emit(MenuEvent::Closed)))
            .child(anchored().position(self.position).child(panel));
        deferred(around).with_priority(2)
    }
}
