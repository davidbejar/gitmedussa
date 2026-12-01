#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

use std::path::PathBuf;
use std::time::Instant;

use gpui::{
    px, size, App, AppContext, Bounds, Focusable, TitlebarOptions, WindowBounds, WindowOptions,
};
use probe_core::snapshot::Snapshot;
use probe_gpui::app::ProbeView;
use probe_gpui::bench::{Bench, Scenario};

struct Args {
    snapshot: String,
    diff: Option<String>,
    bench: Option<Scenario>,
    out: Option<PathBuf>,
    seconds: Option<f64>,
    launch_epoch_ms: Option<u64>,
    trivial_rows: bool,
}

const USAGE: &str =
    "probe-gpui --snapshot <file> --diff <file> [--bench <scenario>] [--out <json>] [--seconds N] [--launch-epoch-ms N] [--trivial-rows]";

fn parse_args() -> Result<Args, String> {
    let mut a = Args {
        snapshot: String::new(),
        diff: None,
        bench: None,
        out: None,
        seconds: None,
        launch_epoch_ms: None,
        trivial_rows: false,
    };
    let mut snapshot = None;
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut value = || it.next().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--snapshot" => snapshot = Some(value()?),
            "--diff" => a.diff = Some(value()?),
            "--bench" => {
                let v = value()?;
                a.bench = Some(Scenario::parse(&v).ok_or(format!("unknown scenario {v}"))?);
            }
            "--out" => a.out = Some(PathBuf::from(value()?)),
            "--seconds" => {
                let v = value()?;
                a.seconds = Some(v.parse().map_err(|_| format!("bad --seconds {v}"))?);
            }
            "--launch-epoch-ms" => {
                let v = value()?;
                a.launch_epoch_ms = Some(v.parse().map_err(|_| format!("bad --launch-epoch-ms {v}"))?);
            }
            "--trivial-rows" => a.trivial_rows = true,
            other => return Err(format!("unknown argument {other}\n{USAGE}")),
        }
    }
    a.snapshot = snapshot.ok_or(format!("--snapshot <file> is required\n{USAGE}"))?;
    Ok(a)
}

/// Writes a minimal failure result in bench mode (stdout does not exist on Windows).
fn fail(args_out: Option<&PathBuf>, msg: &str) -> ! {
    if let Some(out) = args_out {
        let _ = std::fs::write(
            out,
            format!("{{\"toolkit\": \"gpui\", \"error\": {msg:?}}}\n"),
        );
    }
    eprintln!("probe-gpui: {msg}");
    std::process::exit(2);
}

fn main() {
    let t0 = Instant::now();
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => fail(None, &e),
    };
    let load_start = Instant::now();
    let snap: &'static Snapshot = match Snapshot::load(&args.snapshot) {
        Ok(s) => s.into_static(),
        Err(e) => fail(
            args.out.as_ref(),
            &format!("cannot load {}: {e:?}", args.snapshot),
        ),
    };
    let snapshot_load_ms = load_start.elapsed().as_secs_f64() * 1000.0;

    let bench = args.bench.map(|scenario| {
        let out = args
            .out
            .clone()
            .unwrap_or_else(|| PathBuf::from(format!("probe-gpui-{}.json", scenario.name())));
        let mut b = Bench::new(scenario, t0, args.seconds, out);
        b.snapshot_load_ms = snapshot_load_ms;
        b.snapshot_path = args.snapshot.clone();
        b.launch_epoch_ms = args.launch_epoch_ms;
        b
    });
    let diff_path = args.diff.clone();
    let trivial_rows = args.trivial_rows;

    gpui_platform::application()
        .with_assets(probe_gpui::fonts::Icons)
        .run(move |cx: &mut App| {
            let dbg = std::env::var_os("PROBE_DEBUG").is_some();
            if dbg {
                eprintln!("app launched at {:?}", t0.elapsed());
            }
            probe_gpui::fonts::load_fonts(cx).expect("embedded fonts");
            if dbg {
                eprintln!("fonts loaded at {:?}", t0.elapsed());
            }
            if std::env::var_os("PROBE_LIST_FONTS").is_some() {
                let names = cx.text_system().all_font_names();
                eprintln!(
                    "Inter: {}, JetBrains Mono: {}",
                    names.iter().any(|n| n == "Inter"),
                    names.iter().any(|n| n == "JetBrains Mono")
                );
            }
            probe_gpui::text_input::bind_keys(cx);
            probe_gpui::app::bind_keys(cx);
            let bench_mode = bench.is_some();
            let bounds = Bounds::centered(None, size(px(1440.), px(900.)), cx);
            let mut options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("gitMedussa probe: GPUI".into()),
                    ..Default::default()
                }),
                is_resizable: true,
                ..Default::default()
            };
            if bench_mode {
                // GPUI caps an inactive window at about 30 fps by default; a bench window launched from
                // a shell may not be the active one, so the cap is lifted (recorded in the JSON).
                options.inactive_frame_interval = None;
            }
            let window = cx
                .open_window(options, |window, cx| {
                    let view = cx.new(|cx| {
                        let mut v = ProbeView::new(snap, window, cx);
                        v.set_diff_path(diff_path.clone());
                        v.set_trivial_rows(trivial_rows);
                        v
                    });
                    window.focus(&view.focus_handle(cx), cx);
                    view
                })
                .expect("open window");
            if dbg {
                eprintln!("window opened at {:?}", t0.elapsed());
            }
            probe_gpui::platform::dark_title_bar(&window, cx);
            if let Ok(state) = std::env::var("PROBE_START") {
                window
                    .update(cx, |view, window, cx| {
                        view.apply_start_state(&state, window, cx)
                    })
                    .ok();
            }
            if let Some(b) = bench {
                window
                    .update(cx, |view, window, cx| view.start_bench(b, window, cx))
                    .ok();
            }
            cx.activate(true);
        });
}
