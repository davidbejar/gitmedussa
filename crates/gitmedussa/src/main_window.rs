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
    /// Armed by [`on_first_frame_presented`]; runs at the end of the next frame.
    on_frame: Option<Box<dyn FnOnce(&mut App)>>,
}

impl Render for MainView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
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
    cx.open_window(main_window_options(cx), |_window, cx| {
        cx.new(|_| MainView { on_frame: None })
    })
    .expect("the main window can be opened")
}

/// Runs `callback` once, when the platform has drawn and presented the next frame of `window`.
pub fn on_first_frame_presented(
    window: WindowHandle<MainView>,
    cx: &mut App,
    callback: impl FnOnce(&mut App) + 'static,
) {
    let _ = (window, cx, callback);
    todo!("frame callback")
}
