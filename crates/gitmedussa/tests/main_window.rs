//! Headless tests of the main window, on GPUI's test platform (no window, no GPU).

use gitmedussa_core::PRODUCT_NAME;
use gpui::{rgb, Hsla, TestAppContext, VisualTestContext};

#[gpui::test]
fn the_main_window_title_is_the_product_name(cx: &mut TestAppContext) {
    // The test platform keeps a window title only when `Window::set_window_title` is called, and
    // ignores the one in the window options, so the options are what can be checked here.
    let options = cx.update(|cx| gitmedussa::main_window_options(cx));
    let title = options.titlebar.and_then(|titlebar| titlebar.title);
    assert_eq!(title.as_deref(), Some("gitMedussa"));
}

#[gpui::test]
fn opening_the_main_window_opens_exactly_one_window(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gitmedussa::open_main_window(cx);
    });
    assert_eq!(cx.windows().len(), 1);
}

/// Opens the main window and lets it draw one frame.
fn open_and_draw(cx: &mut TestAppContext) -> &mut VisualTestContext {
    let window = cx.update(gitmedussa::open_main_window);
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    cx
}

#[gpui::test]
fn the_root_view_fills_the_window_with_the_design_background(cx: &mut TestAppContext) {
    let cx = open_and_draw(cx);
    // #16181d: the page background of docs/design/mockup/Main.dc.html.
    let expected = Hsla::from(rgb(0x16181d));
    let (quads, window_size) = cx.update(|window, _| {
        let scaled = window
            .viewport_size()
            .map(|side| side.scale(window.scale_factor()));
        (window.painted_quads(), scaled)
    });
    let background = quads
        .iter()
        .find(|quad| quad.background.as_solid() == Some(expected))
        .expect("a quad painted in the design background colour");
    assert_eq!(background.bounds.size, window_size);
}

#[gpui::test]
fn the_root_view_shows_the_product_name_as_text(cx: &mut TestAppContext) {
    let cx = open_and_draw(cx);
    let bounds = cx
        .debug_bounds("product-name")
        .expect("the product name element is drawn");
    assert!(bounds.size.width > gpui::px(0.) && bounds.size.height > gpui::px(0.));
}

#[gpui::test]
fn the_product_name_element_is_as_wide_as_the_product_name_in_the_view_font(
    cx: &mut TestAppContext,
) {
    let cx = open_and_draw(cx);
    let bounds = cx
        .debug_bounds("product-name")
        .expect("the product name element is drawn");
    // The view sets the text size to 32 px. A different text would give a different width. Layout
    // rounds to whole pixels, so allow less than one pixel of difference.
    let expected = cx.update(|window, _| {
        let run = window.text_style().to_run(PRODUCT_NAME.len());
        window
            .text_system()
            .shape_line(PRODUCT_NAME.into(), gpui::px(32.), &[run], None)
            .width
    });
    assert!((bounds.size.width - expected).abs() < gpui::px(1.));
}

#[gpui::test]
fn the_first_frame_hook_runs_once_when_the_view_is_first_drawn(cx: &mut TestAppContext) {
    // GPUI's test platform draws windows itself and never delivers the platform's frame
    // requests, so the hook is tied to the root view's first render, which happens inside a draw.
    let drawn = std::rc::Rc::new(std::cell::Cell::new(0));
    let window = cx.update(|cx| {
        let drawn = drawn.clone();
        gitmedussa::open_main_window_with_hook(cx, move || drawn.set(drawn.get() + 1))
    });
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.run_until_parked();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert_eq!(drawn.get(), 1);
}
