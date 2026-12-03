//! The main window.

use crate::theme;
use gitmedussa_core::PRODUCT_NAME;
use gpui::{
    div, px, size, App, AppContext, Bounds, Context, InteractiveElement, IntoElement,
    ParentElement, Render, Styled, TitlebarOptions, Window, WindowBounds, WindowHandle,
    WindowOptions,
};

/// The window's root view: the product name on the design background.
pub struct MainView {
    /// Runs once, the first time the view renders. Used to see that a real screen drew a frame.
    on_first_render: Option<Box<dyn FnOnce()>>,
}

impl Render for MainView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(hook) = self.on_first_render.take() {
            hook();
        }
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme::background())
            .text_color(theme::text())
            .text_size(px(32.))
            .child(
                div()
                    .debug_selector(|| "product-name".into())
                    .child(PRODUCT_NAME),
            )
    }
}

/// How the main window is opened: titled with the product name, in the native title bar.
pub fn main_window_options(cx: &App) -> WindowOptions {
    let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(PRODUCT_NAME.into()),
            ..Default::default()
        }),
        ..Default::default()
    }
}

/// Opens the main window.
pub fn open_main_window(cx: &mut App) -> WindowHandle<MainView> {
    open_main_window_with(cx, None)
}

/// Opens the main window and runs `hook` once, when its root view first renders.
pub fn open_main_window_with_hook(
    cx: &mut App,
    hook: impl FnOnce() + 'static,
) -> WindowHandle<MainView> {
    open_main_window_with(cx, Some(Box::new(hook)))
}

fn open_main_window_with(
    cx: &mut App,
    on_first_render: Option<Box<dyn FnOnce()>>,
) -> WindowHandle<MainView> {
    cx.open_window(main_window_options(cx), |_window, cx| {
        cx.new(|_| MainView { on_first_render })
    })
    .expect("the main window can be opened")
}
