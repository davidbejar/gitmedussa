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
//!
//! An item with children ([`MenuItem::submenu`]) shows a marker at its right and opens its
//! submenu beside it: when the pointer rests on it for [`ContextMenu::SUBMENU_DELAY`], when it is
//! clicked, or with Right or Enter. The submenu is drawn in the same layer after the panel, to the
//! right of the item, or to the left of the panel when the window has no room on the right, and
//! it is moved up or down to stay inside the window. A press on it is not a press outside the
//! menu. The keyboard stays with the one focus handle of the menu: the state says which level
//! the keys act on.

use super::menu::{MenuItem, MenuState};
use crate::shell::left_panel::icons::{icon, Icon};
use crate::theme;
use gpui::{
    actions, anchored, canvas, deferred, div, point, prelude::FluentBuilder as _, px, Anchor,
    AnyElement, App, Bounds, Context, Div, EventEmitter, FocusHandle, Focusable,
    InteractiveElement, IntoElement, KeyBinding, MouseButton, MouseDownEvent, ParentElement,
    Pixels, Point, Render, Stateful, StatefulInteractiveElement, Styled, Subscription, Task,
    Window,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

/// The mockup's menu: at least this wide.
const MIN_WIDTH: f32 = 200.;

/// The line between groups of items (the mockup's `.msep`): 1 px high, 4 px above and below, 6 px
/// in from the sides.
const SEPARATOR_HEIGHT: f32 = 1.;

/// The height of an item.
const ITEM_HEIGHT: f32 = 28.;

/// The panel's padding.
const PADDING: f32 = 5.;

/// From an item's edge to the panel's outer edge: the padding and the 1 px border, as layout
/// makes them at display scale `scale`. Layout rounds each of the two to whole device pixels
/// (ties toward zero, a border to at least one), so at 1.5 the 5 and 1 points of the panel are 7
/// and 1 device pixels, 5.33 points, not 6. A submenu is moved this far out from its item, so
/// that it starts at the panel's edge and its first item is level with the item that opened it,
/// at every scale. Proof: `gpui:src/util.rs#pub(crate) fn round_stroke_to_device_pixel`,
/// `gpui:src/taffy.rs#fn border_widths_to_taffy`.
fn inset(scale: f32) -> Pixels {
    // Ties toward zero, as layout rounds.
    let device = |points: f32| (points * scale - 0.5).ceil();
    px((device(PADDING) + device(1.).max(1.)) / scale)
}

actions!(
    context_menu,
    [
        /// Highlight the next item.
        SelectNextItem,
        /// Highlight the previous item.
        SelectPreviousItem,
        /// Choose the highlighted item, or open its submenu.
        ChooseItem,
        /// Close the submenu, or the menu when none is shown.
        CloseMenu,
        /// Open the highlighted item's submenu and take the keys into it.
        OpenSubmenu,
        /// Close the submenu and give the keys back to its item.
        CloseSubmenu
    ]
);

/// The key context of the menu.
pub const KEY_CONTEXT: &str = "ContextMenu";

/// Binds the menu's keys: up and down move, Enter chooses, Escape closes, right opens a submenu
/// and left closes it. Call once at start-up (and in tests).
pub fn bind_menu_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("down", SelectNextItem, Some(KEY_CONTEXT)),
        KeyBinding::new("up", SelectPreviousItem, Some(KEY_CONTEXT)),
        KeyBinding::new("enter", ChooseItem, Some(KEY_CONTEXT)),
        KeyBinding::new("escape", CloseMenu, Some(KEY_CONTEXT)),
        KeyBinding::new("right", OpenSubmenu, Some(KEY_CONTEXT)),
        KeyBinding::new("left", CloseSubmenu, Some(KEY_CONTEXT)),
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

/// The two levels a line can be on. Each has its own selectors, so a test tells them apart.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Level {
    Top,
    Sub,
}

impl Level {
    /// The prefix of the item's id and selectors.
    fn item(self) -> &'static str {
        match self {
            Level::Top => "context-menu-item",
            Level::Sub => "context-menu-subitem",
        }
    }

    /// The prefix of a note's selector.
    fn note(self) -> &'static str {
        match self {
            Level::Top => "context-menu-note",
            Level::Sub => "context-menu-subnote",
        }
    }

    /// The prefix of a separator's selector.
    fn separator(self) -> &'static str {
        match self {
            Level::Top => "context-menu-separator",
            Level::Sub => "context-menu-subseparator",
        }
    }
}

/// A pop-up menu at a point of the window.
pub struct ContextMenu {
    state: MenuState,
    position: Point<Pixels>,
    focus: FocusHandle,
    /// Where each item with a submenu was drawn in the last frame, by index (window
    /// coordinates); the submenu is placed beside it. Empty when no item has a submenu.
    triggers: Rc<RefCell<Vec<Option<Bounds<Pixels>>>>>,
    /// Where the shown submenu was drawn in the last frame: a press there is not outside.
    submenu_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// The change of submenu that waits for the pointer to rest: the item whose submenu it will
    /// show (`None`: it will close the shown one) and the timer.
    pending: Option<(Option<usize>, Task<()>)>,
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
        let triggers = if items.iter().any(MenuItem::has_submenu) {
            vec![None; items.len()]
        } else {
            Vec::new()
        };
        ContextMenu {
            state: MenuState::new(items),
            position,
            focus: cx.focus_handle(),
            triggers: Rc::new(RefCell::new(triggers)),
            submenu_bounds: Rc::new(Cell::new(None)),
            pending: None,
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

    /// Chooses item `child` of the shown submenu when it can be chosen.
    fn choose_child(&mut self, child: usize, cx: &mut Context<Self>) {
        if let Some((item, child)) = self.state.choose_child(child) {
            cx.emit(MenuEvent::ChosenInSubmenu { item, child });
        }
    }

    /// The pointer came onto top-level item `index`: it is highlighted, and once the pointer has
    /// rested there the submenu shown becomes this item's own, or none.
    fn hover_item(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.state.highlight(index) {
            cx.notify();
        }
        self.rest_on(index, cx);
    }

    /// Waits [`ContextMenu::SUBMENU_DELAY`], then shows the submenu of item `index` (none when it
    /// has none). Nothing waits when that is what is shown already.
    fn rest_on(&mut self, index: usize, cx: &mut Context<Self>) {
        let wanted = self
            .state
            .items()
            .get(index)
            .is_some_and(|item| item.enabled && item.has_submenu())
            .then_some(index);
        if wanted == self.state.submenu() {
            self.pending = None;
            return;
        }
        let wait = cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(ContextMenu::SUBMENU_DELAY)
                .await;
            this.update(cx, |this, cx| {
                if this.state.show_submenu(wanted) {
                    cx.notify();
                }
            })
            .ok();
        });
        self.pending = Some((wanted, wait));
    }

    /// The pointer left top-level item `index`: a wait to open its submenu ends. A wait to
    /// close the shown submenu goes on, since the pointer may be crossing to it.
    fn leave_item(&mut self, index: usize, cx: &mut Context<Self>) {
        if self
            .pending
            .as_ref()
            .is_some_and(|(wanted, _)| *wanted == Some(index))
        {
            self.pending = None;
        }
        if self.state.unhighlight(index) {
            cx.notify();
        }
    }

    /// One line of `level`: an item (its label, the highlight, and when enabled the pointer and
    /// the click) or a note.
    fn line(
        &self,
        level: Level,
        index: usize,
        item: &MenuItem,
        highlighted: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let line = if item.note {
            let note = level.note();
            div()
                .debug_selector(move || format!("{note}-{index}"))
                .flex()
                .items_center()
                .flex_none()
                .h(px(ITEM_HEIGHT))
                .px(px(10.))
                .whitespace_nowrap()
                .text_size(px(12.))
                .text_color(theme::muted())
                .child(item.label.clone())
                .into_any_element()
        } else {
            self.item(level, index, item, highlighted, cx)
        };
        if !item.separated {
            return line;
        }
        let separator = level.separator();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .child(
                div()
                    .debug_selector(move || format!("{separator}-{index}"))
                    .flex_none()
                    .h(px(SEPARATOR_HEIGHT))
                    .my(px(4.))
                    .mx(px(6.))
                    .bg(theme::input_border()),
            )
            .child(line)
            .into_any_element()
    }

    /// An item of `level`: its icon, its label and, when it has a submenu, the marker.
    fn item(
        &self,
        level: Level,
        index: usize,
        item: &MenuItem,
        highlighted: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name = level.item();
        let line = div()
            .id((name, index))
            .debug_selector(move || format!("{name}-{index}"))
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
                    .debug_selector(move || format!("{name}-icon-{index}"))
                    .flex_none()
                    .child(icon(which, 14., 1.8, theme::muted()))
            }))
            .child(
                div()
                    .debug_selector(move || format!("{name}-text-{index}"))
                    .child(item.label.clone()),
            )
            .when(item.has_submenu() && level == Level::Top, |line| {
                self.trigger(line, index)
            });
        if !item.enabled {
            // Dim, no click: the panel behind it still takes the press. Resting on it closes a
            // submenu that is shown.
            return line
                .text_color(theme::muted())
                .when(level == Level::Top, |line| {
                    line.on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        if *hovered {
                            this.rest_on(index, cx);
                        }
                    }))
                })
                .into_any_element();
        }
        match level {
            Level::Top => self.enabled_item(line, index, highlighted, cx),
            Level::Sub => self.enabled_child(line, index, highlighted, cx),
        }
    }

    /// `line` as an item with a submenu: the marker at its right, and its bounds recorded each
    /// frame, so that the submenu can be placed beside it.
    fn trigger(&self, line: Stateful<Div>, index: usize) -> Stateful<Div> {
        let triggers = Rc::clone(&self.triggers);
        line.relative()
            .child(div().flex_1())
            .child(
                div()
                    .debug_selector(move || format!("context-menu-item-marker-{index}"))
                    .flex_none()
                    .child(icon(Icon::ChevronRight, 12., 1.8, theme::muted())),
            )
            .child(
                canvas(
                    move |bounds, _, _| {
                        if let Some(slot) = triggers.borrow_mut().get_mut(index) {
                            *slot = Some(bounds);
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
    }

    /// `line` as a top-level item that can be chosen: the pointer, the highlight and the click.
    /// A click on an item with a submenu opens it at once.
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
                if *hovered {
                    this.hover_item(index, cx);
                } else {
                    this.leave_item(index, cx);
                }
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.state.items()[index].has_submenu() {
                    this.pending = None;
                    if this.state.show_submenu(Some(index)) {
                        cx.notify();
                    }
                } else {
                    this.choose(index, cx);
                }
            }))
            .into_any_element()
    }

    /// `line` as an item of the submenu that can be chosen.
    fn enabled_child(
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
                    this.state.highlight_child(index)
                } else {
                    this.state.unhighlight_child(index)
                };
                if changed {
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |this, _, _, cx| this.choose_child(index, cx)))
            .into_any_element()
    }

    /// The shown submenu, beside the item it belongs to, or nothing.
    fn submenu(&self, scale: f32, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let Some(item) = self.state.submenu() else {
            self.submenu_bounds.set(None);
            return None;
        };
        // The item was drawn before its submenu could be opened; the menu's corner is the
        // fallback all the same.
        let target = self
            .triggers
            .borrow()
            .get(item)
            .copied()
            .flatten()
            .unwrap_or(Bounds {
                origin: self.position,
                size: Default::default(),
            });
        let lines: Vec<_> = self
            .state
            .children()
            .iter()
            .enumerate()
            .map(|(index, child)| {
                let highlighted = self.state.child_highlighted() == Some(index);
                self.line(Level::Sub, index, child, highlighted, cx)
            })
            .collect();
        let bounds = Rc::clone(&self.submenu_bounds);
        let panel = panel(div().id("context-menu-submenu"))
            .debug_selector(|| "context-menu-submenu".into())
            .relative()
            // The pointer reached the submenu: what it crossed on its way changes nothing.
            .on_hover(cx.listener(|this, hovered: &bool, _, _| {
                if *hovered {
                    this.pending = None;
                }
            }))
            .child(
                canvas(move |drawn, _, _| bounds.set(Some(drawn)), |_, _, _, _| {})
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
            )
            .children(lines);
        // To the right of the item; to the left of the panel when that overflows less. Then
        // moved up or down into the window.
        Some(
            anchored()
                .attach(target, Anchor::TopRight)
                .anchor(Anchor::TopLeft)
                .offset(point(inset(scale), -inset(scale)))
                .child(panel),
        )
    }
}

/// The look of a menu panel: the mockup's dark chip, border, corners and shadow. It takes the
/// mouse (`occlude`): nothing behind it is pressed, hovered or scrolled.
fn panel(panel: Stateful<Div>) -> Stateful<Div> {
    panel
        .occlude()
        .flex()
        .flex_col()
        .min_w(px(MIN_WIDTH))
        .p(px(PADDING))
        .bg(theme::chip())
        .border_1()
        .border_color(theme::input_border())
        .rounded(px(8.))
        .shadow_lg()
}

impl Render for ContextMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items: Vec<_> = self
            .state
            .items()
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let highlighted = self.state.highlighted() == Some(index);
                self.line(Level::Top, index, item, highlighted, cx)
            })
            .collect();
        let submenu = self.submenu(window.scale_factor(), cx);
        let panel = panel(div().id("context-menu"))
            .debug_selector(|| "context-menu".into())
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &SelectNextItem, _, cx| {
                this.pending = None;
                this.state.next();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &SelectPreviousItem, _, cx| {
                this.pending = None;
                this.state.previous();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &ChooseItem, _, cx| {
                this.pending = None;
                if let Some((item, child)) = this.state.chosen_child() {
                    cx.emit(MenuEvent::ChosenInSubmenu { item, child });
                } else if this.state.enter_submenu() {
                    cx.notify();
                } else if let Some(index) = this.state.chosen() {
                    this.choose(index, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &OpenSubmenu, _, cx| {
                this.pending = None;
                if this.state.enter_submenu() {
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &CloseSubmenu, _, cx| {
                this.pending = None;
                if this.state.leave_submenu() {
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &CloseMenu, _, cx| {
                this.pending = None;
                if this.state.leave_submenu() {
                    cx.notify();
                } else {
                    cx.emit(MenuEvent::Closed);
                }
            }))
            // A press outside, heard before anything else (capture phase). The submenu is
            // outside the panel, but a press on it is a press on the menu.
            .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, _, cx| {
                if this
                    .submenu_bounds
                    .get()
                    .is_some_and(|drawn| drawn.contains(&event.position))
                {
                    return;
                }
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
            .child(anchored().position(self.position).child(panel))
            .children(submenu);
        deferred(around).with_priority(2)
    }
}
