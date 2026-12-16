//! The element that grabs a divider.

use super::{Side, Sizes, Spec};
use crate::theme;
use gitmedussa_core::settings::LayoutKey;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    div, px, App, AppContext as _, DragMoveEvent, EmptyView, Entity, InteractiveElement,
    IntoElement, MouseButton, ParentElement, RenderOnce, Rgba, StatefulInteractiveElement, Styled,
    Window,
};

/// How wide the area is that grabs a divider: wider than the one-pixel line it sits on. It is
/// the width the left panel's edge has always had. The area is invisible at rest (the borders
/// that panels have stay as they are); the line of [`LINE_WIDTH`] shows inside it under the
/// pointer and while the divider is dragged.
pub const HANDLE_WIDTH: f32 = 6.;

/// How wide the line is that shows under the pointer and while the divider is dragged.
pub const LINE_WIDTH: f32 = 2.;

/// How wide the line is that a divider shows at rest where the pane has no border of its own.
pub const REST_WIDTH: f32 = 1.;

/// The colour of that line at rest: the border colour, at full strength.
pub fn rest_line() -> Rgba {
    theme::border()
}

/// The colour of the line while the pointer rests on a divider: the accent at 60 %.
pub fn hover_line() -> Rgba {
    theme::with_alpha(theme::accent(), 0.6)
}

/// The colour of the line while the divider is dragged: the accent, solid.
pub fn held_line() -> Rgba {
    theme::accent()
}

/// The payload of a drag of a divider: which one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DividerDrag(LayoutKey);

/// A divider: a thin strip along the inner edge of a pane that can be dragged. See the module
/// documentation of [`crate::divider`] for how to use it.
#[derive(IntoElement)]
pub struct Divider {
    id: &'static str,
    sizes: Entity<Sizes>,
    spec: Spec,
    side: Side,
    shown: f32,
    room: f32,
    offset: f32,
    rest: bool,
}

impl Divider {
    /// A divider for the pane `spec` on `side` of it, which is drawn `shown` wide in this frame.
    /// `id` names the element (and the test selector).
    pub fn new(
        id: &'static str,
        sizes: &Entity<Sizes>,
        spec: Spec,
        side: Side,
        shown: f32,
    ) -> Divider {
        debug_assert!(
            spec.limits.is_valid(),
            "the limits of divider `{id}` must be finite with min <= default <= max: {:?}",
            spec.limits
        );
        Divider {
            id,
            sizes: sizes.clone(),
            spec,
            side,
            shown,
            room: f32::INFINITY,
            offset: 0.,
            rest: false,
        }
    }

    /// The most the pane may take in this frame (see [`super::model::room`]); without it a drag
    /// is only held by the limits.
    pub fn room(mut self, room: f32) -> Divider {
        self.room = room;
        self
    }

    /// Draws a [`REST_WIDTH`] line in the border colour at rest, on the first pixel past the strip
    /// (inside the pane's neighbour), for a pane that has no border of its own on this edge. It
    /// takes no layout width and gives way to the hover and held lines.
    pub fn resting_line(mut self) -> Divider {
        self.rest = true;
        self
    }

    /// How far the pane starts from its edge of the parent (zero when it is flush with it).
    pub fn offset(mut self, offset: f32) -> Divider {
        self.offset = offset;
        self
    }
}

impl RenderOnce for Divider {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Divider {
            id,
            sizes,
            spec,
            side,
            shown,
            room,
            offset,
            rest,
        } = self;
        let key = spec.key;
        let held = sizes.read(cx).dragging() == Some(key);
        let edge = px((offset + shown - HANDLE_WIDTH).max(0.));
        let strip = div()
            .id(id)
            .debug_selector(move || id.into())
            .absolute()
            .top_0()
            .bottom_0()
            .w(px(HANDLE_WIDTH))
            .cursor_col_resize()
            // The strip is not see-through: a press on it does not reach the row under it. The
            // wheel does, so a scroll over the strip still scrolls.
            .block_mouse_except_scroll()
            .group(id);
        let strip = match side {
            Side::Left => strip.left(edge),
            Side::Right => strip.right(edge),
        };
        let started = sizes.clone();
        let moved = sizes.clone();
        let released = sizes.clone();
        let released_outside = sizes.clone();
        let clicked = sizes;
        // The line: centred in the strip, nothing at rest, the hover colour while the pointer is on
        // the strip, the full accent while the divider is held (a drag hides the hover state, so
        // the held colour is set from the drag itself).
        let line = div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(px((HANDLE_WIDTH - LINE_WIDTH) / 2.))
            .w(px(LINE_WIDTH))
            .group_hover(id, |style| style.bg(hover_line()))
            .when(held, |line| line.bg(held_line()));
        // The resting line lies just past the strip's inner edge, over the whole height, and is
        // not drawn while the hover or held line shows.
        let rest = rest.then(|| {
            let mark = div()
                .absolute()
                .top_0()
                .bottom_0()
                .w(px(REST_WIDTH))
                .debug_selector(move || format!("{id}-rest-line"))
                .bg(rest_line())
                .group_hover(id, |style| style.bg(gpui::transparent_black()))
                .when(held, |mark| mark.bg(gpui::transparent_black()));
            match side {
                Side::Left => mark.left(px(HANDLE_WIDTH)),
                Side::Right => mark.right(px(HANDLE_WIDTH)),
            }
        });
        strip
            .child(line)
            .children(rest)
            .on_drag(DividerDrag(key), move |_, _, _, cx| {
                started.update(cx, |sizes, cx| sizes.begin_drag(key, cx));
                cx.new(|_| EmptyView)
            })
            // Called for every move of the drag, wherever the pointer is: the drag goes on outside
            // the strip and outside the window.
            .on_drag_move::<DividerDrag>(move |event: &DragMoveEvent<DividerDrag>, _, cx| {
                if event.drag(cx).0 != key {
                    return;
                }
                let asked = side.size_at(event.bounds, shown, event.event.position.x);
                moved.update(cx, |sizes, cx| sizes.drag_to(&spec, asked, room, cx));
            })
            // A release over the strip or anywhere else ends the drag.
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                released.update(cx, |sizes, cx| sizes.settle(cx));
            })
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                released_outside.update(cx, |sizes, cx| sizes.settle(cx));
            })
            .on_click(move |event, _, cx| {
                if event.click_count() == 2 {
                    clicked.update(cx, |sizes, cx| sizes.reset(&spec, cx));
                }
            })
    }
}
