//! A window that hosts one divider, built only from what the module's documentation shows: the
//! proof that a view that is not the main window can use the shared piece.
#![allow(dead_code)]

#[path = "../common/keep.rs"]
mod keep;

use gitmedussa::divider::{model, Divider, Limits, Pane, Settled, Side, Sizes, Spec};
use gitmedussa_core::settings::{LayoutKey, LayoutSettings};
use gpui::{
    div, point, px, AppContext as _, Bounds, Context, Entity, InteractiveElement, IntoElement,
    Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, ParentElement, Pixels, Render,
    ScrollHandle, StatefulInteractiveElement, Styled, TestAppContext, VisualTestContext, Window,
};
use keep::KeepWindow as _;
use std::cell::Cell;
use std::rc::Rc;

/// The flexible part keeps at least this much.
pub const FLEXIBLE_MIN: f32 = 300.;

/// The pane next to the divider: default 200, between 100 and 400.
pub const SPEC: Spec = Spec {
    key: LayoutKey::HistoryList,
    limits: Limits {
        default: 200.,
        min: 100.,
        max: 400.,
    },
};

/// A row: the pane and the flexible part, in the order `side` says, and the divider.
pub struct Host {
    pub sizes: Entity<Sizes>,
    pub side: Side,
    /// How far the pane starts from its edge of the row.
    pub inset: f32,
    /// What lies under the divider's strip, when the test asks for it.
    pub under: Option<Under>,
}

/// A scroller with one tall, clickable row in the pane, so that a test can see whether a press
/// or the wheel over the divider's strip reaches what lies under it.
#[derive(Clone)]
pub struct Under {
    /// How many clicks the row got.
    pub clicks: Rc<Cell<usize>>,
    /// The scroller's handle: its offset moves when the wheel reaches it.
    pub scroll: ScrollHandle,
}

impl Host {
    pub fn new(sizes: Entity<Sizes>, side: Side, inset: f32, cx: &mut Context<Self>) -> Host {
        // The owner redraws when a size changes (a reset, a collapse); a drag redraws anyway.
        cx.observe(&sizes, |_, _, cx| cx.notify()).detach();
        Host {
            sizes,
            side,
            inset,
            under: None,
        }
    }

    /// What the pane is drawn at in a row `total` wide.
    pub fn shown_in(&self, total: f32, cx: &gpui::App) -> f32 {
        let pane = Pane {
            limits: SPEC.limits,
            wanted: self.sizes.read(cx).wanted(&SPEC),
        };
        model::shown(&[pane], total, FLEXIBLE_MIN)[0]
    }
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let total = f32::from(window.viewport_size().width);
        let shown = self.shown_in(total, cx);
        let room = model::room(total, FLEXIBLE_MIN, 0.);
        let pane = div()
            .debug_selector(|| "pane".into())
            .flex_none()
            .w(px(shown))
            .h_full();
        let pane =
            match &self.under {
                Some(under) => {
                    let clicks = under.clicks.clone();
                    pane.child(
                        div()
                            .id("scroller")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&under.scroll)
                            .child(div().id("row").w_full().h(px(3000.)).on_click(
                                move |_, _, _| {
                                    clicks.set(clicks.get() + 1);
                                },
                            )),
                    )
                }
                None => pane,
            };
        let rest = div()
            .debug_selector(|| "rest".into())
            .flex_1()
            .min_w_0()
            .h_full();
        let row = div().relative().flex().size_full();
        let row = match self.side {
            Side::Left => row.child(pane.ml(px(self.inset))).child(rest),
            Side::Right => row.child(rest).child(pane.mr(px(self.inset))),
        };
        row.child(
            Divider::new("divider", &self.sizes, SPEC, self.side, shown)
                .room(room)
                .offset(self.inset),
        )
    }
}

/// Counts the [`Settled`] events of `sizes`.
pub fn count_settled(cx: &mut VisualTestContext, sizes: &Entity<Sizes>) -> Rc<Cell<usize>> {
    let count = Rc::new(Cell::new(0));
    let seen = count.clone();
    cx.update(|_, cx| {
        cx.subscribe(sizes, move |_, _: &Settled, _| seen.set(seen.get() + 1))
            .detach()
    });
    count
}

pub fn host(
    cx: &mut TestAppContext,
    side: Side,
    saved: LayoutSettings,
) -> (Entity<Host>, Entity<Sizes>, &mut VisualTestContext) {
    host_inset(cx, side, saved, 0.)
}

/// [`host`] with the pane starting `inset` away from its edge of the row.
pub fn host_inset(
    cx: &mut TestAppContext,
    side: Side,
    saved: LayoutSettings,
    inset: f32,
) -> (Entity<Host>, Entity<Sizes>, &mut VisualTestContext) {
    let sizes = cx.new(|_| Sizes::new(saved));
    let for_host = sizes.clone();
    let (host, cx) = cx.keep_window_view(move |_, cx| Host::new(for_host, side, inset, cx));
    (host, sizes, cx)
}

pub fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("`{selector}` is not drawn"))
}

pub fn window_width(cx: &mut VisualTestContext) -> f32 {
    cx.update(|window, _| f32::from(window.viewport_size().width))
}

/// A press, a small move that starts the drag, then each of `moves`; no release.
pub fn press_and_move(
    cx: &mut VisualTestContext,
    from: gpui::Point<Pixels>,
    moves: &[gpui::Point<Pixels>],
) {
    let none = Modifiers::none();
    cx.simulate_mouse_down(from, MouseButton::Left, none);
    cx.simulate_mouse_move(from + point(px(5.), px(0.)), MouseButton::Left, none);
    for to in moves {
        cx.simulate_mouse_move(*to, MouseButton::Left, none);
    }
    cx.run_until_parked();
}

pub fn release(cx: &mut VisualTestContext, at: gpui::Point<Pixels>) {
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

/// The two events of a double click on `at`: the second press and release count two.
pub fn double_click(cx: &mut VisualTestContext, at: gpui::Point<Pixels>) {
    cx.simulate_click(at, Modifiers::none());
    cx.simulate_event(MouseDownEvent {
        position: at,
        modifiers: Modifiers::none(),
        button: MouseButton::Left,
        click_count: 2,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        position: at,
        modifiers: Modifiers::none(),
        button: MouseButton::Left,
        click_count: 2,
    });
    cx.run_until_parked();
}

/// [`host`] with a clickable, scrolling row under the divider's strip.
pub fn host_over_a_row(
    cx: &mut TestAppContext,
    side: Side,
    saved: LayoutSettings,
) -> (Entity<Sizes>, Under, &mut VisualTestContext) {
    let sizes = cx.new(|_| Sizes::new(saved));
    let for_host = sizes.clone();
    let under = Under {
        clicks: Rc::new(Cell::new(0)),
        scroll: ScrollHandle::new(),
    };
    let given = under.clone();
    let (_, cx) = cx.keep_window_view(move |_, cx| {
        let mut host = Host::new(for_host, side, 0., cx);
        host.under = Some(given);
        host
    });
    (sizes, under, cx)
}

/// A turn of the wheel over `at`, `by` pixels down.
pub fn wheel(cx: &mut VisualTestContext, at: gpui::Point<Pixels>, by: f32) {
    cx.simulate_event(gpui::ScrollEvent {
        position: at,
        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-by))),
        ..Default::default()
    });
    cx.run_until_parked();
}

/// One plain click: press and release with a click count of one.
pub fn single_click(cx: &mut VisualTestContext, at: gpui::Point<Pixels>) {
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}
