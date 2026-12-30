//! Headless tests of the main window, on GPUI's test platform (no window, no GPU).

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use gitmedussa_core::PRODUCT_NAME;
use gpui::{rgb, Hsla, TestAppContext};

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
    common::open_now(cx, |cx| {
        gitmedussa::open_main_window(gitmedussa::StartState::Welcome, cx)
    });
    assert_eq!(cx.windows().len(), 1);
}

/// Opens the main window and lets it draw one frame.
fn open_and_draw(cx: &mut TestAppContext) -> &mut VisualTestContext {
    let window = common::open_now(cx, |cx| {
        gitmedussa::open_main_window(gitmedussa::StartState::Welcome, cx)
    });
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
    // The welcome screen sets the word-mark to 32 px, semibold. A different text would give a
    // different width. The mark is two runs ("git" and "Medussa"), so there is no kerning between
    // them; layout rounds to whole pixels, so allow less than two pixels of difference.
    let expected = cx.update(|window, _| {
        let mut run = window.text_style().to_run(PRODUCT_NAME.len());
        run.font.weight = gpui::FontWeight::SEMIBOLD;
        window
            .text_system()
            .shape_line(PRODUCT_NAME.into(), gpui::px(32.), &[run], None)
            .width
    });
    assert!((bounds.size.width - expected).abs() < gpui::px(2.));
}

/// Opens the main window, arms the frame callback after the open has run, and counts how
/// often it ran. Also records whether the window could be updated from inside the callback, which
/// is only possible when the draw that ran it has finished.
struct Armed {
    window: gpui::WindowHandle<gitmedussa::MainView>,
    runs: std::rc::Rc<std::cell::Cell<u32>>,
    window_free: std::rc::Rc<std::cell::Cell<bool>>,
}

fn open_and_arm(cx: &mut TestAppContext) -> Armed {
    let runs = std::rc::Rc::new(std::cell::Cell::new(0));
    let window_free = std::rc::Rc::new(std::cell::Cell::new(false));
    let window = common::open_now(cx, |cx| {
        gitmedussa::open_main_window(gitmedussa::StartState::Welcome, cx)
    });
    cx.update(|cx| {
        let (runs, window_free) = (runs.clone(), window_free.clone());
        gitmedussa::on_first_frame_presented(window, cx, move |cx| {
            runs.set(runs.get() + 1);
            window_free.set(window.update(cx, |_, _, _| ()).is_ok());
        });
    });
    assert_eq!(runs.get(), 0, "it waits for the frame");
    assert!(cx.run_frame(), "arming asks for a frame");
    Armed {
        window,
        runs,
        window_free,
    }
}

// These tests deliver the frames themselves (`run_frame`), and nothing reaches a screen: they prove
// the order (armed after the open, run once, after the draw has finished) and not the
// presentation. That the platform really presented the frame can only be seen on a real screen.

#[gpui::test]
fn arming_the_callback_makes_the_window_draw_again(cx: &mut TestAppContext) {
    // The open has already drawn the view once, and a clean window would not render again, so
    // the callback (which is registered by `render`) could never run. Arming must dirty the window.
    let armed = open_and_arm(cx);
    assert_eq!(armed.runs.get(), 1);
}

#[gpui::test]
fn the_frame_callback_runs_once_when_the_next_frame_is_drawn(cx: &mut TestAppContext) {
    let armed = open_and_arm(cx);
    let cx = VisualTestContext::from_window(armed.window.into(), cx).into_mut();
    cx.run_until_parked();
    assert_eq!(armed.runs.get(), 1);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert_eq!(armed.runs.get(), 1, "later frames do not run it again");
}

#[gpui::test]
fn the_frame_callback_runs_after_the_draw_has_finished(cx: &mut TestAppContext) {
    let armed = open_and_arm(cx);
    let cx = VisualTestContext::from_window(armed.window.into(), cx).into_mut();
    cx.run_until_parked();
    // During a draw the window is checked out of the app and cannot be updated.
    assert!(armed.window_free.get());
}

#[gpui::test]
fn two_frame_callbacks_both_run_once(cx: &mut TestAppContext) {
    let runs = std::rc::Rc::new(std::cell::Cell::new(0));
    let window = common::open_now(cx, |cx| {
        gitmedussa::open_main_window(gitmedussa::StartState::Welcome, cx)
    });
    cx.update(|cx| {
        for _ in 0..2 {
            let runs = runs.clone();
            gitmedussa::on_first_frame_presented(window, cx, move |_| runs.set(runs.get() + 1));
        }
    });
    assert!(cx.run_frame(), "arming asks for a frame");
    assert_eq!(runs.get(), 2);
}
