#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

use std::time::Instant;

use gpui::{px, size, App, AppContext, Bounds, Focusable, TitlebarOptions, WindowBounds, WindowOptions};
use probe_core::snapshot::Snapshot;
use probe_gpui::app::ProbeView;

struct Args {
    snapshot: String,
    diff: Option<String>,
}

fn parse_args() -> Result<Args, String> {
    let mut snapshot = None;
    let mut diff = None;
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--snapshot" => snapshot = it.next(),
            "--diff" => diff = it.next(),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(Args { snapshot: snapshot.ok_or("--snapshot <file> is required")?, diff })
}

fn main() {
    let t0 = Instant::now();
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("probe-gpui: {e}");
            std::process::exit(2);
        }
    };
    let snap: &'static Snapshot = match Snapshot::load(&args.snapshot) {
        Ok(s) => s.into_static(),
        Err(e) => {
            eprintln!("probe-gpui: cannot load {}: {e:?}", args.snapshot);
            std::process::exit(2);
        }
    };
    let _ = (t0, args.diff);

    gpui_platform::application().with_assets(probe_gpui::fonts::Icons).run(move |cx: &mut App| {
        probe_gpui::fonts::load_fonts(cx).expect("embedded fonts");
        if std::env::var_os("PROBE_LIST_FONTS").is_some() {
            let names = cx.text_system().all_font_names();
            eprintln!("Inter: {}, JetBrains Mono: {}", names.iter().any(|n| n == "Inter"), names.iter().any(|n| n == "JetBrains Mono"));
        }
        probe_gpui::text_input::bind_keys(cx);
        probe_gpui::app::bind_keys(cx);
        let bounds = Bounds::centered(None, size(px(1440.), px(900.)), cx);
        let window = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions { title: Some("gitMedussa probe: GPUI".into()), ..Default::default() }),
                    is_resizable: true,
                    ..Default::default()
                },
                |window, cx| {
                    let view = cx.new(|cx| ProbeView::new(snap, window, cx));
                    window.focus(&view.focus_handle(cx), cx);
                    view
                },
            )
            .expect("open window");
        let _ = window;
        cx.activate(true);
    });
}
