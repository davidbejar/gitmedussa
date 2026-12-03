#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

//! The empty-window baseline: the code of `spikes/smoke-gpui` (same Zed rev, same lock file) plus
//! the shared bench hook, so that it can be timed exactly like the trial. Throwaway spike code.

use std::time::Instant;

// The shared bench module is the trial's file, not a copy; it reaches GPUI as `crate::gpui`.
#[allow(unused_imports)]
use gpui;
#[path = "../../src/bench.rs"]
mod bench;

use gpui::{
    canvas, div, prelude::*, px, rgb, size, App, Bounds, Context, Window, WindowBounds,
    WindowOptions,
};

struct Smoke {
    hook: Option<Box<dyn FnOnce(&mut Window, &mut App)>>,
}

impl Render for Smoke {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let hook = self.hook.take();
        div()
            .relative()
            .flex()
            .flex_col()
            .gap_3()
            .size_full()
            .justify_center()
            .items_center()
            .bg(rgb(0x16181d))
            .text_color(rgb(0xe6e8ec))
            .child(div().text_2xl().child("gitMedussa baseline: empty GPUI window"))
            .when_some(hook, |this, f| {
                this.child(canvas(|_, _, _| (), move |_, _, w, cx| f(w, cx)).absolute().size_full())
            })
    }
}

fn main() {
    let t0 = Instant::now();
    let bench = bench::Bench::from_args(t0);
    gpui_platform::application().run(move |cx: &mut App| {
        let hook = bench.map(|b| b.first_frame_hook());
        let bounds = Bounds::centered(None, size(px(900.), px(600.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("gitMedussa baseline: GPUI".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |_, cx| cx.new(|_| Smoke { hook }),
        )
        .unwrap();
        cx.activate(true);
    });
}
