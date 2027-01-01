//! The overlay layer on GPUI's test platform: what it does with the mouse and the keyboard.

#[path = "common/visual.rs"]
mod visual;

use crate::visual::{AddVisualWindow as _, VisualTestContext};
use gitmedussa::{Layer, Restore, bind_overlay_keys, keep_focus};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AppContext as _, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement,
    Modifiers, ParentElement, Render, ScrollHandle, StatefulInteractiveElement, Styled,
    TestAppContext, Window, div, point, px,
};
use std::cell::Cell;
use std::rc::Rc;

/// A window with something clickable and scrollable behind, and a layer that can be opened.
struct Host {
    open: bool,
    dim: bool,
    centred: bool,
    clicks: Rc<Cell<u32>>,
    dismissed: Rc<Cell<u32>>,
    behind: FocusHandle,
    content: FocusHandle,
    scroll: ScrollHandle,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let clicks = Rc::clone(&self.clicks);
        let dismissed = Rc::clone(&self.dismissed);
        div()
            .size_full()
            .relative()
            .child(
                div()
                    .id("behind")
                    .track_focus(&self.behind)
                    .w(px(200.))
                    .h(px(200.))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                    .child(div().h(px(2000.))),
            )
            .when(self.open, |root| {
                let layer = Layer::new(
                    div()
                        .id("content")
                        .debug_selector(|| "content".into())
                        .track_focus(&self.content)
                        .w(px(300.))
                        .h(px(100.)),
                )
                .top(px(64.))
                .on_dismiss(move |_, _| dismissed.set(dismissed.get() + 1));
                let layer = if self.dim { layer.dim() } else { layer };
                root.child(if self.centred { layer.centred() } else { layer })
            })
            .on_action(cx.listener(|_, _: &gitmedussa::Dismiss, _, _| {
                panic!("the layer handles Escape itself")
            }))
    }
}

impl Focusable for Host {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.behind.clone()
    }
}

fn open(cx: &mut TestAppContext, open: bool) -> (Entity<Host>, &mut VisualTestContext) {
    cx.update(bind_overlay_keys);
    let (host, cx) = cx.add_visual_window(move |window, cx| {
        let host = Host {
            open,
            dim: true,
            centred: false,
            clicks: Rc::default(),
            dismissed: Rc::default(),
            behind: cx.focus_handle(),
            content: cx.focus_handle(),
            scroll: ScrollHandle::new(),
        };
        window.focus(&host.behind, cx);
        host
    });
    cx.run_until_parked();
    (host, cx)
}

fn behind_centre() -> gpui::Point<gpui::Pixels> {
    point(px(100.), px(100.))
}

fn counts(host: &Entity<Host>, cx: &mut VisualTestContext) -> (u32, u32, f32) {
    host.read_with(cx, |host, _| {
        (
            host.clicks.get(),
            host.dismissed.get(),
            f32::from(host.scroll.offset().y),
        )
    })
}

#[gpui::test]
fn without_a_layer_a_click_and_the_wheel_reach_what_is_behind(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, false);
    cx.simulate_click(behind_centre(), Modifiers::none());
    cx.simulate_event(gpui::ScrollEvent {
        position: behind_centre(),
        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-50.))),
        ..Default::default()
    });
    let (clicks, _, offset) = counts(&host, cx);
    assert_eq!(clicks, 1);
    assert!(offset < 0.);
}

#[gpui::test]
fn with_a_layer_nothing_behind_can_be_clicked_or_scrolled(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, true);
    host.update_in(cx, |host, window, cx| window.focus(&host.content, cx));
    cx.simulate_click(behind_centre(), Modifiers::none());
    cx.simulate_event(gpui::ScrollEvent {
        position: behind_centre(),
        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-50.))),
        ..Default::default()
    });
    let (clicks, _, offset) = counts(&host, cx);
    assert_eq!(clicks, 0);
    assert_eq!(offset, 0.);
}

#[gpui::test]
fn a_press_on_the_scrim_dismisses_and_a_press_in_the_content_does_not(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, true);
    let content = cx.debug_bounds("content").expect("the content is drawn");
    cx.simulate_click(content.center(), Modifiers::none());
    assert_eq!(counts(&host, cx).1, 0);
    cx.simulate_click(behind_centre(), Modifiers::none());
    assert_eq!(counts(&host, cx).1, 1);
}

#[gpui::test]
fn escape_dismisses_when_the_content_has_the_keyboard(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, true);
    host.update_in(cx, |host, window, cx| window.focus(&host.content, cx));
    cx.simulate_keystrokes("escape");
    assert_eq!(counts(&host, cx).1, 1);
}

#[gpui::test]
fn the_content_sits_below_the_top_edge_and_in_the_middle(cx: &mut TestAppContext) {
    let (_, cx) = open(cx, true);
    let content = cx.debug_bounds("content").expect("the content is drawn");
    let window = cx.update(|window, _| window.viewport_size());
    assert_eq!(content.top(), px(64.));
    assert!((content.center().x - window.width / 2.).abs() < px(1.));
}

#[gpui::test]
fn a_centred_layer_puts_the_content_in_the_middle_of_the_window(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, true);
    host.update(cx, |host, cx| {
        host.centred = true;
        cx.notify();
    });
    cx.run_until_parked();
    let content = cx.debug_bounds("content").expect("the content is drawn");
    let window = cx.update(|window, _| window.viewport_size());
    assert!((content.center().x - window.width / 2.).abs() < px(1.));
    assert!((content.center().y - window.height / 2.).abs() < px(1.));
}

#[gpui::test]
fn the_layer_dims_the_whole_window(cx: &mut TestAppContext) {
    let (_, cx) = open(cx, true);
    let scrim = gpui::Hsla::from(gpui::rgba(0x080a0e9e));
    let (quads, window) = cx.update(|window, _| {
        let scaled = window
            .viewport_size()
            .map(|side| side.scale(window.scale_factor()));
        (window.painted_quads(), scaled)
    });
    let found = quads
        .iter()
        .find(|quad| quad.background.as_solid() == Some(scrim))
        .expect("a quad in the scrim colour");
    assert_eq!(found.bounds.size, window);
}

#[gpui::test]
fn a_layer_that_is_not_dimmed_paints_no_scrim(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, true);
    host.update(cx, |host, cx| {
        host.dim = false;
        cx.notify();
    });
    cx.run_until_parked();
    let scrim = gpui::Hsla::from(gpui::rgba(0x080a0e9e));
    let quads = cx.update(|window, _| window.painted_quads());
    assert!(
        quads
            .iter()
            .all(|quad| quad.background.as_solid() != Some(scrim))
    );
    // It still blocks the mouse.
    cx.simulate_click(behind_centre(), Modifiers::none());
    assert_eq!(counts(&host, cx).0, 0);
}

#[gpui::test]
fn the_keyboard_goes_back_to_what_had_it(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, true);
    let (behind, content) = host.read_with(cx, |h, _| (h.behind.clone(), h.content.clone()));
    let restore = cx.update(|window, cx| Restore::capture(window, cx, &content));
    host.update_in(cx, |host, window, cx| window.focus(&host.content, cx));
    cx.update(|window, cx| {
        assert!(content.is_focused(window));
        restore.give_back(window, cx);
        assert!(behind.is_focused(window));
    });
}

#[gpui::test]
fn the_keyboard_goes_to_the_fallback_when_what_had_it_is_gone(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, true);
    let (behind, content) = host.read_with(cx, |h, _| (h.behind.clone(), h.content.clone()));
    let gone = cx.update(|_, cx| cx.new(|cx| Gone(cx.focus_handle())));
    let handle = gone.read_with(cx, |g, _| g.0.clone());
    cx.update(|window, cx| window.focus(&handle, cx));
    let restore = cx.update(|window, cx| Restore::capture(window, cx, &behind));
    drop(handle);
    drop(gone);
    cx.run_until_parked();
    host.update_in(cx, |_, window, cx| window.focus(&content, cx));
    cx.update(|window, cx| {
        restore.give_back(window, cx);
        assert!(behind.is_focused(window));
    });
}

struct Gone(FocusHandle);

#[gpui::test]
fn keep_focus_takes_the_keyboard_back_only_when_it_left_and_says_who_had_it(
    cx: &mut TestAppContext,
) {
    let (host, cx) = open(cx, true);
    let (behind, content) = host.read_with(cx, |h, _| (h.behind.clone(), h.content.clone()));
    cx.update(|window, cx| {
        window.focus(&content, cx);
        assert!(keep_focus(&content, window, cx).is_none());
        assert!(content.is_focused(window));
        window.focus(&behind, cx);
        let displaced = keep_focus(&content, window, cx);
        assert_eq!(displaced.as_ref(), Some(&behind));
        assert!(content.is_focused(window));
    });
}

#[gpui::test]
fn the_keyboard_can_be_handed_to_another_holder_before_it_goes_back(cx: &mut TestAppContext) {
    let (host, cx) = open(cx, true);
    let (behind, content) = host.read_with(cx, |h, _| (h.behind.clone(), h.content.clone()));
    let other = host.update(cx, |_, cx| cx.focus_handle());
    let mut restore = cx.update(|window, cx| Restore::capture(window, cx, &content));
    restore.hand_over(&other);
    cx.update(|window, cx| {
        window.focus(&behind, cx);
        restore.give_back(window, cx);
        assert!(other.is_focused(window));
    });
}
