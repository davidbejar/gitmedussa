//! The hook that lets a bench run adjust the window options, on GPUI's test platform.

mod common;
#[path = "common/visual.rs"]
mod visual;

use gitmedussa::{
    Session, StartState, open_main_window_with_loader, open_main_window_with_options,
};
use gpui::{Bounds, TestAppContext, WindowBounds, point, px, size};
use std::rc::Rc;

fn loader() -> gitmedussa::StartLoad {
    Rc::new(|_, _| Session::injected().1)
}

#[gpui::test]
fn the_adjust_function_changes_the_options_the_window_is_opened_with(cx: &mut TestAppContext) {
    cx.update(gitmedussa::bind_graph_keys);
    let window = common::open_now(cx, |cx| {
        open_main_window_with_options(
            StartState::Welcome,
            None,
            loader(),
            |options, _| {
                options.window_bounds = Some(WindowBounds::Windowed(Bounds::new(
                    point(px(10.), px(20.)),
                    size(px(900.), px(700.)),
                )));
            },
            |_, _| {},
            cx,
        )
    });
    let viewport = window
        .update(cx, |_, window, _| window.viewport_size())
        .unwrap();
    assert_eq!((viewport.width, viewport.height), (px(900.), px(700.)));
}

#[gpui::test]
fn the_adjust_function_sees_the_options_the_application_uses(cx: &mut TestAppContext) {
    cx.update(gitmedussa::bind_graph_keys);
    let seen = Rc::new(std::cell::RefCell::new(None));
    let recorder = seen.clone();
    common::open_now(cx, |cx| {
        open_main_window_with_options(
            StartState::Welcome,
            None,
            loader(),
            move |options, _| *recorder.borrow_mut() = Some(options.window_bounds),
            |_, _| {},
            cx,
        )
    });
    let normal = cx.update(|cx| gitmedussa::main_window_options(cx).window_bounds);
    assert_eq!(seen.borrow().clone(), Some(normal));
}

#[gpui::test]
fn without_an_adjust_function_the_window_is_the_default_one(cx: &mut TestAppContext) {
    cx.update(gitmedussa::bind_graph_keys);
    let window = common::open_now(cx, |cx| {
        open_main_window_with_loader(StartState::Welcome, None, loader(), cx)
    });
    let viewport = window
        .update(cx, |_, window, _| window.viewport_size())
        .unwrap();
    assert_eq!((viewport.width, viewport.height), (px(1280.), px(800.)));
}
