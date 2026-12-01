#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod bench;

use std::path::PathBuf;

use probe_core::diff::Diff;
use probe_core::snapshot::Snapshot;
use probe_slint::Probe;
use slint::winit_030::{winit, WinitWindowAccessor};
use slint::ComponentHandle;

struct Args {
    snapshot: PathBuf,
    diff: Option<PathBuf>,
    bench: Option<String>,
    out: Option<PathBuf>,
    seconds: Option<f64>,
    launch_epoch_ms: Option<u64>,
    trivial_rows: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut it = std::env::args().skip(1);
    let mut snapshot = None;
    let mut diff = None;
    let mut bench = None;
    let mut out = None;
    let mut seconds = None;
    let mut launch_epoch_ms = None;
    let mut trivial_rows = false;
    while let Some(a) = it.next() {
        let mut val = || it.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--snapshot" => snapshot = Some(PathBuf::from(val()?)),
            "--diff" => diff = Some(PathBuf::from(val()?)),
            "--bench" => bench = Some(val()?),
            "--out" => out = Some(PathBuf::from(val()?)),
            "--seconds" => seconds = Some(val()?.parse::<f64>().map_err(|e| e.to_string())?),
            "--launch-epoch-ms" => {
                launch_epoch_ms = Some(val()?.parse::<u64>().map_err(|e| e.to_string())?)
            }
            "--trivial-rows" => trivial_rows = true,
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(Args {
        snapshot: snapshot.ok_or("--snapshot <file> is required")?,
        diff,
        bench,
        out,
        seconds,
        launch_epoch_ms,
        trivial_rows,
    })
}

/// Selects the winit backend with a dark window theme (dark title bar on Windows and macOS).
/// `SLINT_BACKEND` (for example `winit-software`, `winit-skia`) still chooses the renderer:
/// a programmatic selection would otherwise override the variable.
fn select_backend() {
    let name = std::env::var("SLINT_BACKEND")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "winit".into());
    slint::BackendSelector::new()
        .backend_name(name)
        .with_winit_window_attributes_hook(|attrs| {
            attrs.with_theme(Some(winit::window::Theme::Dark))
        })
        .select()
        .expect("select Slint backend");
}

/// Development aid for checking interactions on screen without OS input tools: `PROBE_DEMO`
/// holds `;`-separated steps run 1 s after start, 150 ms apart: `move X Y`, `down X Y`,
/// `up X Y`, `rdown X Y`, `rup X Y`, `click X Y`, `scroll X Y DX DY`, `key Name` (Up, Down, PageDown, Escape, Return,
/// or one character), `wait MS`. Events go through `slint::Window::dispatch_event`, so they
/// exercise Slint's event handling, not the OS input path.
fn run_demo(app: &probe_slint::AppWindow, script: String) {
    use slint::platform::{Key, PointerEventButton, WindowEvent};
    use slint::{LogicalPosition, SharedString};
    let steps: Vec<String> = script.split(';').map(|s| s.trim().to_string()).collect();
    let weak = app.as_weak();
    let mut delay = 1000u64;
    for step in steps {
        let parts: Vec<&str> = step.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }
        if parts[0] == "wait" {
            delay += parts.get(1).and_then(|v| v.parse().ok()).unwrap_or(0);
            continue;
        }
        let weak = weak.clone();
        let step = step.clone();
        slint::Timer::single_shot(std::time::Duration::from_millis(delay), move || {
            let Some(app) = weak.upgrade() else { return };
            let w = app.window();
            let p: Vec<&str> = step.split_whitespace().collect();
            let pos = || {
                LogicalPosition::new(
                    p.get(1).and_then(|v| v.parse().ok()).unwrap_or(0.0),
                    p.get(2).and_then(|v| v.parse().ok()).unwrap_or(0.0),
                )
            };
            let l = PointerEventButton::Left;
            let r = PointerEventButton::Right;
            match p[0] {
                "move" => w.dispatch_event(WindowEvent::PointerMoved { position: pos() }),
                "down" => w.dispatch_event(WindowEvent::PointerPressed {
                    position: pos(),
                    button: l,
                }),
                "up" => w.dispatch_event(WindowEvent::PointerReleased {
                    position: pos(),
                    button: l,
                }),
                "rdown" => w.dispatch_event(WindowEvent::PointerPressed {
                    position: pos(),
                    button: r,
                }),
                "rup" => w.dispatch_event(WindowEvent::PointerReleased {
                    position: pos(),
                    button: r,
                }),
                "click" => {
                    w.dispatch_event(WindowEvent::PointerMoved { position: pos() });
                    w.dispatch_event(WindowEvent::PointerPressed {
                        position: pos(),
                        button: l,
                    });
                    w.dispatch_event(WindowEvent::PointerReleased {
                        position: pos(),
                        button: l,
                    });
                }
                "scroll" => {
                    let d = |i: usize| p.get(i).and_then(|v| v.parse().ok()).unwrap_or(0.0);
                    w.dispatch_event(WindowEvent::PointerScrolled {
                        position: pos(),
                        delta_x: d(3),
                        delta_y: d(4),
                    })
                }
                "key" => {
                    let text: SharedString = match p.get(1).copied().unwrap_or("") {
                        "Up" => Key::UpArrow.into(),
                        "Down" => Key::DownArrow.into(),
                        "PageDown" => Key::PageDown.into(),
                        "PageUp" => Key::PageUp.into(),
                        "End" => Key::End.into(),
                        "Home" => Key::Home.into(),
                        "Escape" => Key::Escape.into(),
                        "Return" => Key::Return.into(),
                        other => other.into(),
                    };
                    w.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
                    w.dispatch_event(WindowEvent::KeyReleased { text });
                }
                _ => {}
            }
        });
        delay += 150;
    }
}

fn main() {
    let start = std::time::Instant::now();
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("probe-slint: {e}\nusage: probe-slint --snapshot <file> --diff <file> [--bench <scenario>] [--out <json>] [--seconds N] [--launch-epoch-ms N] [--trivial-rows]");
            std::process::exit(2);
        }
    };
    let scenario = args.bench.as_deref().map(|name| {
        bench::Scenario::parse(name).unwrap_or_else(|| {
            eprintln!("probe-slint: unknown bench scenario {name}");
            std::process::exit(2);
        })
    });
    let out_path = args.out.clone().unwrap_or_else(|| {
        PathBuf::from(format!(
            "probe-slint-{}.json",
            args.bench.as_deref().unwrap_or("")
        ))
    });
    if let Some(name) = args.bench.clone() {
        // In bench mode every failure still leaves a result (there is no console on Windows).
        let out = out_path.clone();
        std::panic::set_hook(Box::new(move |info| {
            bench::write_error(&out, &name, &format!("panic: {info}"));
            std::process::exit(0);
        }));
    }
    let trace = std::env::var_os("PROBE_TRACE").is_some();
    let mark = |what: &str| {
        if trace {
            eprintln!(
                "trace {:8.2} ms  {what}",
                start.elapsed().as_secs_f64() * 1000.0
            );
        }
    };
    mark("args parsed");
    let snap = Snapshot::load(&args.snapshot)
        .unwrap_or_else(|e| panic!("load {}: {e}", args.snapshot.display()))
        .into_static();
    mark("snapshot loaded");
    select_backend();
    mark("backend selected");
    let probe = Probe::new(snap).expect("create window");
    mark("window component created");
    if let Some(path) = &args.diff {
        let text = std::fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let diff: &'static Diff = Box::leak(Box::new(
            Diff::parse(text).unwrap_or_else(|e| panic!("parse {}: {e}", path.display())),
        ));
        probe.set_diff(diff);
        mark("diff parsed and attached");
    }
    {
        // Bring the window to the front once it exists (a binary started from a terminal is not
        // activated by macOS). Used for the screenshots.
        let weak = probe.app.as_weak();
        slint::Timer::single_shot(std::time::Duration::from_millis(50), move || {
            if let Some(app) = weak.upgrade() {
                app.window().with_winit_window(|w| w.focus_window());
            }
        });
    }
    // Files dropped from the OS: Slint has no API for this; the winit event filter sees
    // `DroppedFile` (one event per file) and `HoveredFile`.
    {
        let weak = probe.app.as_weak();
        probe.app.window().on_winit_window_event(move |_, event| {
            use slint::winit_030::EventResult;
            use winit::event::WindowEvent;
            match event {
                WindowEvent::Occluded(o) => bench::note_occluded(*o),
                WindowEvent::Focused(f) => bench::note_focused(*f),
                _ => {}
            }
            let msg = match event {
                WindowEvent::DroppedFile(path) => format!("Dropped file: {}", path.display()),
                WindowEvent::HoveredFile(path) => format!("Drop to open: {}", path.display()),
                WindowEvent::HoveredFileCancelled => "Drop cancelled".to_string(),
                _ => return EventResult::Propagate,
            };
            if let Some(app) = weak.upgrade() {
                app.global::<probe_slint::AppState>().set_status(msg.into());
            }
            EventResult::Propagate
        });
    }
    let cfg = scenario.map(|scenario| bench::BenchConfig {
        scenario,
        seconds: args.seconds,
        out: out_path.clone(),
        start,
        snap,
        launch_epoch_ms: args.launch_epoch_ms,
        trivial_rows: args.trivial_rows,
    });
    if args.trivial_rows {
        probe.set_trivial_rows(true);
    }
    if let Err(e) = bench::install(&probe.app, probe.graph.clone(), cfg) {
        // The software renderer may not support a rendering notifier; the app still runs.
        eprintln!("probe-slint: no rendering notifier: {e}");
        if let Some(name) = args.bench.as_deref() {
            bench::write_error(
                &out_path,
                name,
                &format!(
                    "the renderer offers no rendering notifier ({e}); no frame timing possible"
                ),
            );
            std::process::exit(0);
        }
    }
    if let Ok(script) = std::env::var("PROBE_DEMO") {
        run_demo(&probe.app, script);
    }
    mark("entering event loop");
    probe.app.run().expect("run event loop");
    if scenario.is_some() {
        std::process::exit(0);
    }
}
