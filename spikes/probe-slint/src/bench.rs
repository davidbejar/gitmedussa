//! Bench mode and the frame counter. One rendering notifier per window does both.
//!
//! Frame time: Slint's rendering notifier is called with `RenderingState::AfterRendering` once
//! the scene is drawn into the back buffer and before it is handed to the OS for presentation
//! (for femtovg/OpenGL: before swap buffers). The probe timestamps that moment. With vsync the
//! next frame's swap blocks until the display takes the previous one, so the interval between two
//! such timestamps is the closest observable to present-to-present.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use probe_core::rows::{RowOptions, Rows};
use probe_core::snapshot::Snapshot;
use probe_slint::{graph_row, AppState, AppWindow, GraphModel, GraphRow};
use slint::{ComponentHandle, GraphicsAPI, RenderingState, Timer, TimerMode};

pub const SCROLL_SPEED: f64 = 6000.0; // logical px per second
const SETTLE: Duration = Duration::from_millis(1000);
const STREAM_BATCH: u32 = 1000;
const STREAM_EVERY: Duration = Duration::from_millis(10);
const WALK_FRAMES: usize = 600;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scenario {
    Startup,
    Idle,
    Scroll,
    ScrollStream,
    DiffScroll,
    SelectWalk,
}

impl Scenario {
    pub fn parse(s: &str) -> Option<Scenario> {
        Some(match s {
            "startup" => Scenario::Startup,
            "idle" => Scenario::Idle,
            "scroll" => Scenario::Scroll,
            "scroll-stream" => Scenario::ScrollStream,
            "diff-scroll" => Scenario::DiffScroll,
            "select-walk" => Scenario::SelectWalk,
            _ => return None,
        })
    }
    fn name(self) -> &'static str {
        match self {
            Scenario::Startup => "startup",
            Scenario::Idle => "idle",
            Scenario::Scroll => "scroll",
            Scenario::ScrollStream => "scroll-stream",
            Scenario::DiffScroll => "diff-scroll",
            Scenario::SelectWalk => "select-walk",
        }
    }
    fn default_seconds(self) -> f64 {
        match self {
            Scenario::Idle => 30.0,
            _ => 20.0,
        }
    }
}

#[derive(PartialEq, Eq, Debug)]
enum Phase {
    WaitingFirstRows,
    Settling,
    Running,
    Done,
}

pub struct BenchConfig {
    pub scenario: Scenario,
    pub seconds: Option<f64>,
    pub out: PathBuf,
    pub start: Instant,
    pub snap: &'static Snapshot,
}

struct State {
    cfg: Option<BenchConfig>,
    phase: Phase,
    first_rows_ms: Option<f64>,
    graphics_api: &'static str,
    run_start: Option<Instant>,
    last_frame: Option<Instant>,
    frame_ms: Vec<f64>,
    walked: usize,
    // frame counter for the status line
    fps_window_start: Instant,
    fps_frames: u32,
    fps_shown_idle: bool,
    stream_go: Option<std::sync::mpsc::Sender<()>>,
    timed_out: bool,
    render_begin: Option<Instant>,
    render_ms: Vec<f64>,
}

thread_local! {
    static GRAPH: RefCell<Option<Rc<GraphModel>>> = const { RefCell::new(None) };
}

/// Installs the rendering notifier (frame counter, and the bench driver when `cfg` is set).
/// Returns an error string when the renderer does not support a rendering notifier.
pub fn install(
    app: &AppWindow,
    graph: Rc<GraphModel>,
    cfg: Option<BenchConfig>,
) -> Result<(), String> {
    GRAPH.with(|g| *g.borrow_mut() = Some(graph.clone()));
    let stream = cfg
        .as_ref()
        .map(|c| c.scenario == Scenario::ScrollStream)
        .unwrap_or(false);
    let state = Rc::new(RefCell::new(State {
        cfg,
        phase: Phase::WaitingFirstRows,
        first_rows_ms: None,
        graphics_api: "unknown",
        run_start: None,
        last_frame: None,
        frame_ms: Vec::with_capacity(4096),
        walked: 0,
        fps_window_start: Instant::now(),
        fps_frames: 0,
        fps_shown_idle: false,
        stream_go: None,
        timed_out: false,
        render_begin: None,
        render_ms: Vec::with_capacity(4096),
    }));

    if stream {
        start_stream(app, &graph, &state);
    }

    let weak = app.as_weak();
    let st = state.clone();
    app.window()
        .set_rendering_notifier(move |rs, api| {
            if std::env::var_os("PROBE_TRACE").is_some() {
                if let Some(c) = st.borrow().cfg.as_ref() {
                    if st.borrow().first_rows_ms.is_none() {
                        eprintln!(
                            "trace {:8.2} ms  notifier {rs:?}",
                            c.start.elapsed().as_secs_f64() * 1000.0
                        );
                    }
                }
            }
            if let RenderingState::RenderingSetup = rs {
                st.borrow_mut().graphics_api = match api {
                    GraphicsAPI::NativeOpenGL { .. } => "NativeOpenGL",
                    GraphicsAPI::WebGL { .. } => "WebGL",
                    _ => "other (not OpenGL)",
                };
            }
            if let RenderingState::BeforeRendering = rs {
                st.borrow_mut().render_begin = Some(Instant::now());
            }
            if let RenderingState::AfterRendering = rs {
                {
                    let mut s = st.borrow_mut();
                    if s.phase == Phase::Running {
                        if let Some(b) = s.render_begin {
                            let ms = b.elapsed().as_secs_f64() * 1000.0;
                            s.render_ms.push(ms);
                        }
                    }
                }
                on_frame(&weak, &st);
            }
        })
        .map_err(|e| format!("{e:?}"))?;

    // Deadline: a renderer that never presents a frame must not hang a bench run. The result is
    // written with "timed_out": true and the process exits as usual.
    if let Some(cfg) = state.borrow().cfg.as_ref() {
        let limit = cfg.seconds.unwrap_or(cfg.scenario.default_seconds()) + 60.0;
        let weak = app.as_weak();
        let st = state.clone();
        Timer::single_shot(Duration::from_secs_f64(limit), move || {
            st.borrow_mut().timed_out = true;
            finish(&weak, &st);
        });
    }

    // Watchdog: if a frame chain stalls (no redraw requested), poke the window.
    if state.borrow().cfg.is_some() {
        let weak = app.as_weak();
        let st = state.clone();
        let t = Timer::default();
        t.start(TimerMode::Repeated, Duration::from_millis(100), move || {
            if st.borrow().phase == Phase::Running {
                if let Some(app) = weak.upgrade() {
                    app.window().request_redraw();
                }
            }
        });
        std::mem::forget(t);
    }
    Ok(())
}

fn on_frame(weak: &slint::Weak<AppWindow>, st: &Rc<RefCell<State>>) {
    let now = Instant::now();
    let Some(app) = weak.upgrade() else { return };

    // Frame counter for the status line (updated at most once per second).
    {
        let mut s = st.borrow_mut();
        s.fps_frames += 1;
        let el = now.duration_since(s.fps_window_start);
        if el >= Duration::from_secs(1) {
            let fps = s.fps_frames as f64 / el.as_secs_f64();
            s.fps_frames = 0;
            s.fps_window_start = now;
            s.fps_shown_idle = false;
            drop(s);
            let weak = weak.clone();
            Timer::single_shot(Duration::ZERO, move || {
                if let Some(app) = weak.upgrade() {
                    app.global::<AppState>()
                        .set_fps(format!("{fps:.0} fps").into());
                }
            });
        }
    }

    let mut s = st.borrow_mut();
    let Some(scenario) = s.cfg.as_ref().map(|c| c.scenario) else {
        return;
    };
    match s.phase {
        Phase::WaitingFirstRows => {
            let have_rows = GRAPH.with(|g| {
                g.borrow()
                    .as_ref()
                    .map(|m| m.first_row_requested.get())
                    .unwrap_or(false)
            });
            if !have_rows {
                return;
            }
            let start = s.cfg.as_ref().unwrap().start;
            s.first_rows_ms = Some(now.duration_since(start).as_secs_f64() * 1000.0);
            s.phase = Phase::Settling;
            drop(s);
            on_first_rows(&app, st, scenario);
        }
        Phase::Running => {
            if let Some(last) = s.last_frame {
                s.frame_ms
                    .push(now.duration_since(last).as_secs_f64() * 1000.0);
            }
            s.last_frame = Some(now);
            let elapsed = now.duration_since(s.run_start.unwrap()).as_secs_f64();
            let seconds = s
                .cfg
                .as_ref()
                .unwrap()
                .seconds
                .unwrap_or(scenario.default_seconds());
            match scenario {
                Scenario::SelectWalk => {
                    s.walked += 1;
                    if s.walked > WALK_FRAMES {
                        s.phase = Phase::Done;
                        drop(s);
                        finish_later(weak, st);
                        return;
                    }
                    drop(s);
                    let weak = weak.clone();
                    Timer::single_shot(Duration::ZERO, move || {
                        if let Some(app) = weak.upgrade() {
                            app.invoke_move_selection(1);
                        }
                    });
                }
                _ => {
                    if elapsed >= seconds {
                        s.phase = Phase::Done;
                        drop(s);
                        finish_later(weak, st);
                        return;
                    }
                    drop(s);
                    let weak = weak.clone();
                    Timer::single_shot(Duration::ZERO, move || {
                        if let Some(app) = weak.upgrade() {
                            scroll_to(&app, scenario, run_elapsed());
                        }
                    });
                }
            }
        }
        _ => {}
    }
}

/// Seconds since the measured run started, taken when the scroll step runs (just after the
/// frame), so the position follows wall time, not the frame count.
fn run_elapsed() -> f64 {
    RUN_START.with(|r| r.get().map(|t| t.elapsed().as_secs_f64()).unwrap_or(0.0))
}

thread_local! {
    static RUN_START: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
}

fn scroll_to(app: &AppWindow, scenario: Scenario, elapsed: f64) {
    let (max, set): (f32, fn(&AppWindow, f32)) = if scenario == Scenario::DiffScroll {
        (app.get_diff_max_scroll(), |a, y| a.set_diff_scroll(y))
    } else {
        (app.get_graph_max_scroll(), |a, y| a.set_graph_scroll(y))
    };
    let travel = elapsed * SCROLL_SPEED;
    let pos = if max > 0.0 {
        (travel % max as f64) as f32
    } else {
        0.0
    };
    set(app, -pos);
    app.window().request_redraw();
}

fn on_first_rows(app: &AppWindow, st: &Rc<RefCell<State>>, scenario: Scenario) {
    let weak = app.as_weak();
    let st2 = st.clone();
    let begin = move || {
        let now = Instant::now();
        let mut s = st2.borrow_mut();
        s.phase = Phase::Running;
        s.run_start = Some(now);
        s.last_frame = None;
        RUN_START.with(|r| r.set(Some(now)));
        if let Some(go) = s.stream_go.take() {
            let _ = go.send(());
        }
        drop(s);
        if let Some(app) = weak.upgrade() {
            app.window().request_redraw();
            if scenario == Scenario::SelectWalk {
                app.invoke_move_selection(1);
            }
        }
    };
    match scenario {
        Scenario::Startup => {
            st.borrow_mut().phase = Phase::Done;
            let weak = app.as_weak();
            let st = st.clone();
            Timer::single_shot(Duration::from_millis(500), move || finish(&weak, &st));
        }
        Scenario::Idle => {
            st.borrow_mut().phase = Phase::Done;
            let secs = st.borrow().cfg.as_ref().unwrap().seconds.unwrap_or(30.0);
            let weak = app.as_weak();
            let st = st.clone();
            Timer::single_shot(Duration::from_secs_f64(secs), move || finish(&weak, &st));
        }
        Scenario::SelectWalk => {
            Timer::single_shot(Duration::ZERO, begin);
        }
        Scenario::DiffScroll => {
            let weak = app.as_weak();
            Timer::single_shot(Duration::ZERO, move || {
                if let Some(app) = weak.upgrade() {
                    app.invoke_open_diff();
                }
            });
            Timer::single_shot(SETTLE, begin);
        }
        Scenario::Scroll | Scenario::ScrollStream => {
            Timer::single_shot(SETTLE, begin);
        }
    }
}

/// `scroll-stream`: the list starts empty. A background thread lays out rows and converts them
/// to the Slint row struct, delivering batches of 1,000 through `slint::invoke_from_event_loop`.
/// The first batch is sent at once (so there are first rows to wait for); the rest follow every
/// 10 ms once scrolling has started, so they arrive while the list scrolls.
fn start_stream(app: &AppWindow, graph: &Rc<GraphModel>, st: &Rc<RefCell<State>>) {
    graph.start_stream();
    app.global::<AppState>().set_row_count(0);
    let snap = st.borrow().cfg.as_ref().unwrap().snap;
    let (go_tx, go_rx) = std::sync::mpsc::channel::<()>();
    st.borrow_mut().stream_go = Some(go_tx);
    let weak = app.as_weak();
    let cull_x = graph.cull_x();
    std::thread::spawn(move || {
        let mut rows = Rows::new(snap);
        let mut paths: [String; 8] = Default::default();
        let total = snap.row_count();
        let mut next = 0u32;
        while next < total {
            if next == STREAM_BATCH {
                // Wait for the scroll phase before delivering the rest.
                if go_rx.recv().is_err() {
                    return;
                }
            } else if next > 0 {
                std::thread::sleep(STREAM_EVERY);
            }
            let end = (next + STREAM_BATCH).min(total);
            rows.fill(next..end, &RowOptions::default());
            let batch: Vec<GraphRow> = rows
                .iter()
                .map(|r| graph_row(&r, &mut paths, cull_x))
                .collect();
            next = end;
            let weak = weak.clone();
            let delivered = end;
            if slint::invoke_from_event_loop(move || {
                GRAPH.with(|g| {
                    if let Some(m) = g.borrow().as_ref() {
                        m.append(batch);
                    }
                });
                if let Some(app) = weak.upgrade() {
                    app.global::<AppState>().set_row_count(delivered as i32);
                }
            })
            .is_err()
            {
                return;
            }
        }
    });
}

fn finish_later(weak: &slint::Weak<AppWindow>, st: &Rc<RefCell<State>>) {
    let weak = weak.clone();
    let st = st.clone();
    Timer::single_shot(Duration::ZERO, move || finish(&weak, &st));
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((p * sorted.len() as f64).ceil() as usize).max(1) - 1;
    sorted[idx.min(sorted.len() - 1)]
}

fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// Writes a minimal result with an `error` field. Used when a bench cannot run (no rendering
/// notifier, a panic), so that a run on a machine without a console still leaves a result.
pub fn write_error(out: &std::path::Path, scenario: &str, error: &str) {
    let j = format!(
        "{{\"toolkit\": \"slint\",\n \"toolkit_version\": \"1.19.1\",\n \"renderer\": {},\n \"os\": {},\n \"arch\": {},\n \"scenario\": {},\n \"error\": {}\n}}\n",
        json_str(&renderer_description("not observed")),
        json_str(std::env::consts::OS),
        json_str(std::env::consts::ARCH),
        json_str(scenario),
        json_str(error)
    );
    let _ = std::fs::write(out, j);
}

fn opt_u64(v: Option<u64>) -> String {
    v.map(|v| v.to_string()).unwrap_or_else(|| "null".into())
}

fn finish(weak: &slint::Weak<AppWindow>, st: &Rc<RefCell<State>>) {
    let Some(app) = weak.upgrade() else { return };
    let s = st.borrow();
    let cfg = s.cfg.as_ref().unwrap();
    let w = app.window();
    let scale = w.scale_factor();
    let size = w.size();
    let rows = GRAPH.with(|g| {
        g.borrow()
            .as_ref()
            .map(|m| slint::Model::row_count(&**m))
            .unwrap_or(0)
    });
    let rss = memory_stats::memory_stats().map(|m| m.physical_mem as u64);
    let peak = peak_rss();

    let mut j = String::from("{");
    let mut field = |k: &str, v: String| {
        if j.len() > 1 {
            j.push_str(",\n ");
        }
        j.push_str(&json_str(k));
        j.push_str(": ");
        j.push_str(&v);
    };
    field("toolkit", json_str("slint"));
    field("toolkit_version", json_str("1.19.1"));
    field("renderer", json_str(&renderer_description(s.graphics_api)));
    field("os", json_str(std::env::consts::OS));
    field("arch", json_str(std::env::consts::ARCH));
    field("scenario", json_str(cfg.scenario.name()));
    field(
        "lane_culling",
        (if probe_slint::cull_enabled() {
            "true"
        } else {
            "false"
        })
        .into(),
    );
    field("snapshot_rows", cfg.snap.row_count().to_string());
    field("rows_in_model_at_end", rows.to_string());
    field("window_width", format!("{}", size.width as f32 / scale));
    field("window_height", format!("{}", size.height as f32 / scale));
    field("scale_factor", format!("{scale}"));
    field(
        "first_rows_ms",
        s.first_rows_ms
            .map(|v| format!("{v:.2}"))
            .unwrap_or_else(|| "null".into()),
    );
    field("rss_bytes_at_end", opt_u64(rss));
    if s.timed_out {
        field("timed_out", "true".into());
    }
    field("peak_rss_bytes", opt_u64(peak));
    if matches!(
        cfg.scenario,
        Scenario::Scroll | Scenario::ScrollStream | Scenario::DiffScroll | Scenario::SelectWalk
    ) {
        let mut sorted = s.frame_ms.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let n = sorted.len();
        field("frames", n.to_string());
        if let Some(rs) = s.run_start {
            field("run_seconds", format!("{:.3}", rs.elapsed().as_secs_f64()));
        }
        field("p50_ms", format!("{:.3}", percentile(&sorted, 0.50)));
        field("p95_ms", format!("{:.3}", percentile(&sorted, 0.95)));
        field("p99_ms", format!("{:.3}", percentile(&sorted, 0.99)));
        field(
            "max_ms",
            format!("{:.3}", sorted.last().copied().unwrap_or(0.0)),
        );
        field(
            "over_16_7_ms",
            sorted.iter().filter(|&&v| v > 16.7).count().to_string(),
        );
        field(
            "over_33_ms",
            sorted.iter().filter(|&&v| v > 33.0).count().to_string(),
        );
        // Diagnostic, not a common field: Slint's own scene rendering time per frame
        // (BeforeRendering to AfterRendering, excluding layout and model work done before).
        let mut r = s.render_ms.clone();
        r.sort_by(|a, b| a.partial_cmp(b).unwrap());
        field("render_p50_ms", format!("{:.3}", percentile(&r, 0.50)));
        field("render_p95_ms", format!("{:.3}", percentile(&r, 0.95)));
        field(
            "render_max_ms",
            format!("{:.3}", r.last().copied().unwrap_or(0.0)),
        );
        let arr: Vec<String> = s.frame_ms.iter().map(|v| format!("{v:.3}")).collect();
        field("frame_ms", format!("[{}]", arr.join(",")));
    }
    j.push_str("\n}\n");
    if let Err(e) = std::fs::write(&cfg.out, j) {
        eprintln!("probe-slint: write {}: {e}", cfg.out.display());
    }
    drop(s);
    let _ = slint::quit_event_loop();
}

/// What the probe knows about the renderer: the configured one (Slint has no API that names the
/// renderer it chose) and the graphics API the rendering notifier reported.
fn renderer_description(observed_api: &str) -> String {
    let env = std::env::var("SLINT_BACKEND")
        .ok()
        .filter(|v| !v.is_empty());
    let configured = match env.as_deref() {
        Some(v) => format!("SLINT_BACKEND={v}"),
        None if cfg!(feature = "skia") => {
            "winit default order: skia, femtovg, software (assumed skia)".into()
        }
        None => "winit default order: femtovg (OpenGL), software (assumed femtovg)".into(),
    };
    format!("{configured}; rendering notifier GraphicsAPI: {observed_api}")
}

#[cfg(target_os = "macos")]
fn peak_rss() -> Option<u64> {
    extern "C" {
        fn getrusage(who: i32, usage: *mut i64) -> i32;
    }
    // struct rusage: two struct timeval (16 bytes each), then ru_maxrss (bytes on macOS).
    let mut buf = [0i64; 18];
    // SAFETY: buf is larger than struct rusage (144 bytes) and suitably aligned.
    let rc = unsafe { getrusage(0, buf.as_mut_ptr()) };
    (rc == 0).then_some(buf[4] as u64)
}

#[cfg(windows)]
fn peak_rss() -> Option<u64> {
    #[repr(C)]
    struct ProcessMemoryCounters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn K32GetProcessMemoryInfo(
            process: isize,
            counters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
    }
    // SAFETY: an all-zero PROCESS_MEMORY_COUNTERS is valid; cb is set before the call.
    let mut c: ProcessMemoryCounters = unsafe { std::mem::zeroed() };
    c.cb = std::mem::size_of::<ProcessMemoryCounters>() as u32;
    // SAFETY: c is a correctly sized PROCESS_MEMORY_COUNTERS and cb says so.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
    (ok != 0).then_some(c.peak_working_set_size as u64)
}

#[cfg(not(any(target_os = "macos", windows)))]
fn peak_rss() -> Option<u64> {
    None
}
