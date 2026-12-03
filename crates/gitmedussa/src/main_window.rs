//! The main window.

use gitmedussa_core::PRODUCT_NAME;
use gpui::{
    px, size, App, AppContext, Bounds, Context, IntoElement, Render, TitlebarOptions, Window, WindowBounds,
    WindowHandle, WindowOptions,
};

/// The window's root view. Empty for now.
pub struct MainView;

impl Render for MainView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        gpui::div()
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
    cx.open_window(main_window_options(cx), |_window, cx| cx.new(|_| MainView))
        .expect("the main window can be opened")
}
