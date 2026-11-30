#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

use gpui::{
    div, prelude::*, px, rgb, size, App, Bounds, Context, Window, WindowBounds, WindowOptions,
};

struct Smoke;

impl Render for Smoke {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let backend = if cfg!(target_os = "macos") {
            "Metal"
        } else if cfg!(target_os = "windows") {
            "DirectX 11"
        } else {
            "wgpu"
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .size_full()
            .justify_center()
            .items_center()
            .bg(rgb(0x16181d))
            .text_color(rgb(0xe6e8ec))
            .child(div().text_2xl().child("gitMedussa smoke: GPUI"))
            .child(format!(
                "GPUI git rev 7ac54b35, renderer: {backend} (by platform; not queried at runtime)"
            ))
            .child(
                div()
                    .text_color(rgb(0x35d39a))
                    .child("If you can read this, the toolkit starts here."),
            )
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(900.), px(600.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("gitMedussa smoke: GPUI".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |_, cx| cx.new(|_| Smoke),
        )
        .unwrap();
        cx.activate(true);
    });
}
