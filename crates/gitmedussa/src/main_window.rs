//! The main window.

use crate::theme;
use gitmedussa_core::PRODUCT_NAME;
use gpui::{
    div, px, size, App, AppContext, Bounds, Context, InteractiveElement, IntoElement,
    ParentElement, Render, Styled, TitlebarOptions, Window, WindowBounds, WindowHandle,
    WindowOptions,
};

/// What runs at the end of a frame, once.
type FrameCallback = Box<dyn FnOnce(&mut App)>;

/// The window's root view: the product name on the design background.
pub struct MainView {
    /// Armed by [`on_first_frame_presented`]; each runs once, at the end of the next frame.
    on_frame: Vec<FrameCallback>,
}

impl Render for MainView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        for callback in self.on_frame.drain(..) {
            cx.defer(callback);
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
    cx.open_window(main_window_options(cx), |_window, cx| {
        cx.new(|_| MainView {
            on_frame: Vec::new(),
        })
    })
    .expect("the main window can be opened")
}

/// Runs `callback` once, when the platform has drawn and presented the next frame of `window`.
///
/// Call it after `open_window` returned: the draw inside `open_window` has no `present()`. It makes
/// the window draw once more, so the next frame renders the view and `render` can ask GPUI to run
/// the callback at the end of that frame. GPUI's frame callback draws and presents inside one
/// update, and effects deferred during it run when that update ends, after `present()` returned
/// (on macOS: the Metal command buffer is committed, the frame is not yet on the glass).
pub fn on_first_frame_presented(
    window: WindowHandle<MainView>,
    cx: &mut App,
    callback: impl FnOnce(&mut App) + 'static,
) {
    window
        .update(cx, |view, _window, cx| {
            view.on_frame.push(Box::new(callback));
            // `open_window` has already drawn once, without presenting. Without this, the platform's
            // next frame would only present that old draw, and `render` would run in a later frame
            // (about 40 ms later on the maintainer's Mac). With it, the first presented frame is
            // the one that runs the callback.
            cx.notify();
        })
        .expect("the window is open");
}
