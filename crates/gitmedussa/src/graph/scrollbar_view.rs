//! The scrollbar element: a track at the right of the list, a thumb that follows the list's scroll
//! position and can be dragged, and a click on the track that jumps there. The arithmetic is in
//! [`super::scrollbar`]; this reads GPUI's scroll state fresh in each frame's prepaint (after the
//! list has laid out) and registers the mouse listeners in paint.

use super::scrollbar::{offset_for_pointer, thumb, Thumb};
use crate::theme;
use gpui::{
    canvas, div, point, prelude::*, px, quad, size, BorderStyle, Bounds, Corners, DispatchPhase,
    HitboxBehavior, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    UniformListScrollHandle,
};
use std::cell::Cell;
use std::rc::Rc;

/// The width of the track.
pub const TRACK_W: f32 = 10.;
/// The distance of the track from the right edge and from the top and bottom of the list.
pub const TRACK_INSET: f32 = 4.;
/// The width of the thumb, centred in the track.
const THUMB_W: f32 = 6.;

/// What the scrollbar remembers between frames.
#[derive(Default)]
pub struct ScrollbarState {
    /// Where inside the thumb a drag holds it, while one is going on.
    grab: Cell<Option<f32>>,
    /// The thumb as the last frame drew it: distance from the top of the track and length.
    last_thumb: Cell<Option<(f32, f32)>>,
    /// Whether the last frame drew the track as under the pointer (the thumb lit).
    lit: Cell<bool>,
}

impl ScrollbarState {
    /// Whether the thumb is being dragged (or was just clicked): rows do not react meanwhile.
    pub fn dragging(&self) -> bool {
        self.grab.get().is_some()
    }

    /// The thumb as the last frame drew it.
    pub fn thumb(&self) -> Option<(f32, f32)> {
        self.last_thumb.get()
    }
}

/// The thumb for the list `handle` scrolls, on a track `track` long, from the scroll state of
/// the last layout.
fn current_thumb(handle: &UniformListScrollHandle, track: f32) -> Option<Thumb> {
    let base = handle.0.borrow().base_handle.clone();
    thumb(
        track,
        f32::from(base.bounds().size.height),
        f32::from(base.max_offset().y),
        f32::from(base.offset().y),
    )
}

/// Scrolls the list so that the thumb, held `grab` from its top, is under `pointer` (along the
/// track, from its top).
fn drag_to(handle: &UniformListScrollHandle, track: f32, grab: f32, pointer: f32) {
    let Some(t) = current_thumb(handle, track) else {
        return;
    };
    let base = handle.0.borrow().base_handle.clone();
    let offset = offset_for_pointer(pointer, grab, track, t.len, f32::from(base.max_offset().y));
    base.set_offset(point(base.offset().x, px(offset)));
}

/// The scrollbar, to be placed inside the (relative) container of the list.
pub fn scrollbar(handle: UniformListScrollHandle, state: Rc<ScrollbarState>) -> impl IntoElement {
    scrollbar_named("graph-scrollbar", handle, state)
}

/// [`scrollbar`] with the name tests find it by, for a list other than the graph's.
pub fn scrollbar_named(
    selector: &'static str,
    handle: UniformListScrollHandle,
    state: Rc<ScrollbarState>,
) -> impl IntoElement {
    let prepaint_handle = handle.clone();
    let prepaint_state = Rc::clone(&state);
    div()
        .debug_selector(move || selector.into())
        .absolute()
        .top(px(TRACK_INSET))
        .bottom(px(TRACK_INSET))
        .right(px(TRACK_INSET))
        .w(px(TRACK_W))
        .child(
            canvas(
                move |bounds, window, _cx| {
                    let hitbox =
                        window.insert_hitbox(bounds, HitboxBehavior::BlockMouseExceptScroll);
                    let thumb = current_thumb(&prepaint_handle, f32::from(bounds.size.height));
                    prepaint_state.last_thumb.set(thumb.map(|t| (t.top, t.len)));
                    (hitbox, thumb)
                },
                move |bounds, (hitbox, thumb), window, _cx| {
                    let view = window.current_view();
                    state.lit.set(hitbox.is_hovered(window));
                    if let Some(t) = thumb {
                        let active = state.grab.get().is_some() || state.lit.get();
                        let colour: Hsla = if active {
                            theme::input_border().into()
                        } else {
                            theme::border().into()
                        };
                        let rect = Bounds::new(
                            point(
                                bounds.left() + px((TRACK_W - THUMB_W) / 2.),
                                bounds.top() + px(t.top),
                            ),
                            size(px(THUMB_W), px(t.len)),
                        );
                        window.paint_quad(quad(
                            rect,
                            Corners::all(px(THUMB_W / 2.)),
                            colour,
                            0.,
                            gpui::transparent_black(),
                            BorderStyle::default(),
                        ));
                    }
                    paint_listeners(handle, state, hitbox, bounds, view, window);
                },
            )
            .size_full(),
        )
}

fn paint_listeners(
    handle: UniformListScrollHandle,
    state: Rc<ScrollbarState>,
    hitbox: gpui::Hitbox,
    bounds: Bounds<Pixels>,
    view: gpui::EntityId,
    window: &mut gpui::Window,
) {
    let track = f32::from(bounds.size.height);
    {
        let (handle, state, hitbox) = (handle.clone(), Rc::clone(&state), hitbox.clone());
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble
                || event.button != MouseButton::Left
                || !hitbox.is_hovered(window)
            {
                return;
            }
            let Some(t) = current_thumb(&handle, track) else {
                return;
            };
            let y = f32::from(event.position.y - bounds.top());
            let grab = if y >= t.top && y <= t.top + t.len {
                y - t.top
            } else {
                // A click beside the thumb: the thumb jumps to centre on the pointer.
                drag_to(&handle, track, t.len / 2., y);
                t.len / 2.
            };
            state.grab.set(Some(grab));
            cx.stop_propagation();
            cx.notify(view);
        });
    }
    {
        let (handle, state) = (handle.clone(), Rc::clone(&state));
        // A drag listens in the capture phase only and stops the event there, so that nothing
        // under the pointer reacts (rule L11). In the bubble phase, the pointer onto the track or
        // off it draws the thumb again: nothing else would when the view is drawn from GPUI's
        // cache (the left panel). One listener for both, so a frame registers no more of them.
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble {
                if hitbox.is_hovered(window) != state.lit.get() {
                    cx.notify(view);
                }
                return;
            }
            let Some(grab) = state.grab.get() else {
                return;
            };
            if event.pressed_button != Some(MouseButton::Left) {
                state.grab.set(None);
                return;
            }
            drag_to(
                &handle,
                track,
                grab,
                f32::from(event.position.y - bounds.top()),
            );
            cx.notify(view);
        });
    }
    window.on_mouse_event(move |_: &MouseUpEvent, phase, _window, cx| {
        if phase == DispatchPhase::Capture && state.grab.take().is_some() {
            cx.stop_propagation();
            cx.notify(view);
        }
    });
}
