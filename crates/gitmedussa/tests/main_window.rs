//! Headless tests of the main window, on GPUI's test platform (no window, no GPU).

use gpui::TestAppContext;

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
