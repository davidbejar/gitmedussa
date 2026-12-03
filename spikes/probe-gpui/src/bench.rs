//! Bench mode: scenarios, frame statistics and the JSON result.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub const TOOLKIT_VERSION: &str =
    "gpui git zed-industries/zed@7ac54b354902618be46dccf90c06edffdf0b87dd";
pub const SCROLL_PX_PER_S: f64 = 6000.0;
pub const SELECT_WALK_FRAMES: u32 = 600;
pub const STREAM_BATCH: u32 = 1000;
pub const STREAM_INTERVAL: Duration = Duration::from_millis(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

    pub fn name(self) -> &'static str {
        match self {
            Scenario::Startup => "startup",
            Scenario::Idle => "idle",
            Scenario::Scroll => "scroll",
            Scenario::ScrollStream => "scroll-stream",
            Scenario::DiffScroll => "diff-scroll",
            Scenario::SelectWalk => "select-walk",
        }
    }

    pub fn default_seconds(self) -> f64 {
        match self {
            Scenario::Idle => 30.0,
            _ => 20.0,
        }
    }

    pub fn has_frames(self) -> bool {
        matches!(
            self,
            Scenario::Scroll | Scenario::ScrollStream | Scenario::DiffScroll | Scenario::SelectWalk
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    WaitingFirstRows,
    Settling,
    Measuring { start: Instant },
    Done,
}

pub struct Bench {
    pub scenario: Scenario,
    pub t0: Instant,
    pub seconds: f64,
    pub out: PathBuf,
    pub snapshot_load_ms: f64,
    pub snapshot_path: String,
    pub phase: Phase,
    pub first_rows_paint: Option<Instant>,
    pub first_rows_presented: Option<Instant>,
    /// Post-present timestamps of every frame while measuring.
    pub frames: Vec<Instant>,
    pub walk_steps: u32,
    pub diff_open_ms: Option<f64>,
    pub timed_out: bool,
    pub stream_go: Option<std::sync::mpsc::Sender<()>>,
    pub stream_complete_at: Option<Instant>,
    pub last_offset: f64,
    pub last_max_offset: f64,
    pub max_offset_seen: f64,
    pub prev_offset: f64,
    pub offset_travelled: f64,
    pub zero_range_frames: u32,
    pub measure_start: Option<Instant>,
    pub measure_end: Option<Instant>,
    /// Per measured frame: from the start of `render()` to after `present()` returned.
    pub cpu_ms: Vec<f64>,
    /// Per measured frame: the instant `render()` started (paced by the display link).
    pub frame_starts: Vec<Instant>,
    /// `--launch-epoch-ms`: wall clock (Unix epoch, ms) at which the launcher started the process.
    pub launch_epoch_ms: Option<u64>,
    /// `--trivial-rows`: every graph row is one short fixed text (the noise-floor control).
    pub trivial_rows: bool,
    /// Wall clock (Unix epoch, ms) taken together with `first_rows_presented`.
    pub first_rows_epoch_ms: Option<f64>,
    /// Measured frames in which the window was not the active (key) window.
    pub frames_inactive: u32,
    /// Measured frames in which `Window::is_visible()` was false.
    pub frames_not_visible: u32,
}

impl Bench {
    pub fn new(scenario: Scenario, t0: Instant, seconds: Option<f64>, out: PathBuf) -> Bench {
        Bench {
            scenario,
            t0,
            seconds: seconds.unwrap_or(scenario.default_seconds()),
            out,
            snapshot_load_ms: 0.0,
            snapshot_path: String::new(),
            phase: Phase::WaitingFirstRows,
            first_rows_paint: None,
            first_rows_presented: None,
            frames: Vec::new(),
            walk_steps: 0,
            diff_open_ms: None,
            timed_out: false,
            stream_go: None,
            stream_complete_at: None,
            last_offset: 0.0,
            last_max_offset: 0.0,
            max_offset_seen: 0.0,
            prev_offset: 0.0,
            offset_travelled: 0.0,
            zero_range_frames: 0,
            measure_start: None,
            measure_end: None,
            cpu_ms: Vec::new(),
            frame_starts: Vec::new(),
            launch_epoch_ms: None,
            trivial_rows: false,
            first_rows_epoch_ms: None,
            frames_inactive: 0,
            frames_not_visible: 0,
        }
    }

    pub fn ms_since_t0(&self, t: Instant) -> f64 {
        (t - self.t0).as_secs_f64() * 1000.0
    }
}

/// Values only the window knows, gathered when the bench ends.
pub struct WindowFacts {
    pub width: f32,
    pub height: f32,
    pub scale_factor: f32,
    pub active: bool,
    pub visible: bool,
    pub refresh_interval_ms: Option<f64>,
    pub snapshot_rows: u32,
    pub rows_in_list: u32,
}

/// Wall clock, milliseconds since the Unix epoch.
pub fn epoch_ms_now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64() * 1000.0)
        .unwrap_or(0.0)
}

/// Percentile as both probes compute it: sort, index = ceil(p * n) - 1.
pub fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((p * sorted.len() as f64).ceil() as usize).max(1) - 1;
    sorted[idx.min(sorted.len() - 1)]
}

pub fn render_json(b: &Bench, w: &WindowFacts) -> String {
    let mut j = String::new();
    let mut field = |k: &str, v: String| {
        if !j.is_empty() {
            j.push_str(",\n  ");
        }
        let _ = write!(j, "\"{k}\": {v}");
    };
    let s = |v: &str| format!("\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\""));
    let f = |v: f64| {
        if v.is_finite() {
            format!("{v:.3}")
        } else {
            "null".into()
        }
    };
    let opt = |v: Option<f64>| v.map(f).unwrap_or_else(|| "null".into());

    field("toolkit", s("gpui"));
    field("toolkit_version", s(TOOLKIT_VERSION));
    field("renderer", s(renderer()));
    field("renderer_source", s("assumed by platform: GPUI has no query (Window::gpu_specs() is None on macOS and Windows)"));
    field("os", s(std::env::consts::OS));
    field("arch", s(std::env::consts::ARCH));
    field("scenario", s(b.scenario.name()));
    field("snapshot", s(&b.snapshot_path));
    field("snapshot_rows", w.snapshot_rows.to_string());
    field("rows_in_list_at_end", w.rows_in_list.to_string());
    field("window_width", f(w.width as f64));
    field("window_height", f(w.height as f64));
    field("scale_factor", f(w.scale_factor as f64));
    field("window_active_at_end", w.active.to_string());
    field("refresh_interval_ms", opt(w.refresh_interval_ms));
    field(
        "inactive_frame_limit",
        s("disabled in bench mode (WindowOptions::inactive_frame_interval = None)"),
    );
    field("harness_version", "2".into());
    field("trivial_rows", b.trivial_rows.to_string());
    field("snapshot_load_ms", f(b.snapshot_load_ms));
    field(
        "first_rows_ms",
        opt(b.first_rows_presented.map(|t| b.ms_since_t0(t))),
    );
    field(
        "first_rows_paint_ms",
        opt(b.first_rows_paint.map(|t| b.ms_since_t0(t))),
    );
    field(
        "first_rows_definition",
        s("first_rows_ms: main() start to the end of the frame in which graph rows were painted, taken in a cx.defer callback that GPUI runs after Window::present() returned (Metal command buffer committed / DXGI present called); first_rows_paint_ms: when the first row's lane canvas paint ran in that frame"),
    );
    field(
        "launch_epoch_ms",
        b.launch_epoch_ms
            .map(|v| v.to_string())
            .unwrap_or_else(|| "null".into()),
    );
    field("first_rows_epoch_ms", opt(b.first_rows_epoch_ms));
    field(
        "first_rows_since_launch_ms",
        opt(match (b.first_rows_epoch_ms, b.launch_epoch_ms) {
            (Some(t), Some(l)) => Some(t - l as f64),
            _ => None,
        }),
    );
    if let Some(ms) = b.diff_open_ms {
        field("diff_open_ms", f(ms));
    }
    let mem = memory_stats::memory_stats();
    field(
        "rss_bytes_at_end",
        mem.map(|m| m.physical_mem.to_string())
            .unwrap_or_else(|| "null".into()),
    );
    field(
        "peak_rss_bytes",
        peak_rss()
            .map(|v| v.to_string())
            .unwrap_or_else(|| "null".into()),
    );
    field("timed_out", b.timed_out.to_string());
    field(
        "refresh_hz",
        opt(w.refresh_interval_ms.filter(|v| *v > 0.0).map(|v| 1000.0 / v)),
    );
    field(
        "refresh_hz_source",
        s("Window::refresh_interval() (macOS: the display link's interval; None where GPUI does not know)"),
    );
    field("window_visible_at_end", w.visible.to_string());
    field("frames_window_inactive", b.frames_inactive.to_string());
    field("frames_window_not_visible", b.frames_not_visible.to_string());
    // Rendering stops entirely while GPUI's window is covered, minimised or the screen is
    // locked, so an unseen window shows up as a timeout, missing frames, or the counters above.
    field(
        "coverage_problem",
        (b.timed_out || b.frames_not_visible > 0 || !w.visible).to_string(),
    );

    if b.scenario.has_frames() {
        let intervals: Vec<f64> = b
            .frames
            .windows(2)
            .map(|p| (p[1] - p[0]).as_secs_f64() * 1000.0)
            .collect();
        let mut sorted = intervals.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        field(
            "frame_interval_definition",
            s("interval between consecutive post-present timestamps (cx.defer from render, run after Window::present() returned), frames driven by Window::request_animation_frame()"),
        );
        if b.scenario == Scenario::SelectWalk {
            field("walk_steps", b.walk_steps.to_string());
        } else {
            field("scroll_px_per_s", f(SCROLL_PX_PER_S));
            field("seconds", f(b.seconds));
            // Proof that the list really moved: offsets are in logical px from the top.
            field("last_offset_px", f(b.last_offset));
            field("last_max_offset_px", f(b.last_max_offset));
            field("max_offset_seen_px", f(b.max_offset_seen));
            field("offset_travelled_px", f(b.offset_travelled));
            field(
                "frames_with_no_scroll_range",
                b.zero_range_frames.to_string(),
            );
        }
        if let Some(done) = b.stream_complete_at {
            field("stream_complete_ms", f(b.ms_since_t0(done)));
        }
        // Gaps at the start or end of the measured period (frames GPUI did not draw, e.g. while the
        // window was covered) do not show up as intervals, so report the coverage explicitly.
        if let (Some(start), Some(end)) = (b.measure_start, b.measure_end) {
            field(
                "measured_period_ms",
                f((end - start).as_secs_f64() * 1000.0),
            );
            if let (Some(first), Some(last)) = (b.frames.first(), b.frames.last()) {
                field(
                    "first_frame_after_start_ms",
                    f((*first - start).as_secs_f64() * 1000.0),
                );
                field(
                    "last_frame_before_end_ms",
                    f((end - *last).as_secs_f64() * 1000.0),
                );
            }
        }
        field("frames", intervals.len().to_string());
        // seconds x refresh for the timed scenarios; select-walk is frame-driven (600 frames).
        let expected = if b.scenario == Scenario::SelectWalk {
            Some(SELECT_WALK_FRAMES as f64)
        } else {
            w.refresh_interval_ms
                .filter(|v| *v > 0.0)
                .map(|v| b.seconds * 1000.0 / v)
        };
        field("frames_expected", opt(expected.map(|v| v.round())));
        if let (Some(first), Some(last)) = (b.frames.first(), b.frames.last()) {
            field(
                "measured_seconds",
                f((*last - *first).as_secs_f64()),
            );
        }
        field("p50_ms", f(percentile(&sorted, 0.50)));
        field("p95_ms", f(percentile(&sorted, 0.95)));
        field("p99_ms", f(percentile(&sorted, 0.99)));
        field("max_ms", f(sorted.last().copied().unwrap_or(0.0)));
        field(
            "over_16_7_ms",
            intervals.iter().filter(|&&v| v > 16.7).count().to_string(),
        );
        field(
            "over_33_ms",
            intervals.iter().filter(|&&v| v > 33.0).count().to_string(),
        );
        // Second series: render-start to render-start. Free of the jitter that the variable
        // main-thread time adds to post-present timestamps, so it shows skipped refreshes directly.
        let starts: Vec<f64> = b
            .frame_starts
            .windows(2)
            .map(|p| (p[1] - p[0]).as_secs_f64() * 1000.0)
            .collect();
        let mut ss = starts.clone();
        ss.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let refresh = w.refresh_interval_ms.unwrap_or(1000.0 / 60.0);
        field(
            "render_start_definition",
            s("render_start_*: intervals between the starts of consecutive render() calls of measured frames; within_one_refresh counts intervals <= 1.5 x refresh_interval_ms"),
        );
        field("render_start_p50_ms", f(percentile(&ss, 0.50)));
        field("render_start_p95_ms", f(percentile(&ss, 0.95)));
        field("render_start_p99_ms", f(percentile(&ss, 0.99)));
        field("render_start_max_ms", f(ss.last().copied().unwrap_or(0.0)));
        field(
            "render_start_within_one_refresh",
            starts.iter().filter(|&&v| v <= 1.5 * refresh).count().to_string(),
        );
        field("render_start_over_33_ms", starts.iter().filter(|&&v| v > 33.0).count().to_string());
        let sarr: Vec<String> = starts.iter().map(|v| format!("{v:.3}")).collect();
        field("render_start_ms", format!("[{}]", sarr.join(",")));
        let mut cpu = b.cpu_ms.clone();
        cpu.sort_by(|a, b| a.partial_cmp(b).unwrap());
        field(
            "cpu_frame_definition",
            s("per frame, from the start of the root view's render() to after Window::present() returned, on the main thread: render, layout, prepaint, paint, scene submission, and any wait inside present() for a free Metal drawable / DXGI buffer, so it is an upper bound on CPU work"),
        );
        field("cpu_frame_p50_ms", f(percentile(&cpu, 0.50)));
        field("cpu_frame_p95_ms", f(percentile(&cpu, 0.95)));
        field("cpu_frame_max_ms", f(cpu.last().copied().unwrap_or(0.0)));
        let arr: Vec<String> = intervals.iter().map(|v| format!("{v:.3}")).collect();
        field("frame_ms", format!("[{}]", arr.join(",")));
    }
    format!("{{\n  {j}\n}}\n")
}

pub fn renderer() -> &'static str {
    if cfg!(target_os = "macos") {
        "Metal"
    } else if cfg!(target_os = "windows") {
        "DirectX 11"
    } else {
        "unknown"
    }
}

/// Peak resident memory of this process (same calls as probe-core's bench).
#[cfg(target_os = "macos")]
pub fn peak_rss() -> Option<u64> {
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
pub fn peak_rss() -> Option<u64> {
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
    // SAFETY: zeroed is a valid PROCESS_MEMORY_COUNTERS.
    let mut c: ProcessMemoryCounters = unsafe { std::mem::zeroed() };
    c.cb = std::mem::size_of::<ProcessMemoryCounters>() as u32;
    // SAFETY: c is a correctly sized PROCESS_MEMORY_COUNTERS and cb says so.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
    (ok != 0).then_some(c.peak_working_set_size as u64)
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn peak_rss() -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::percentile;

    #[test]
    fn percentile_uses_ceil_index() {
        let v: Vec<f64> = (1..=10).map(|x| x as f64).collect();
        assert_eq!(percentile(&v, 0.5), 5.0);
        assert_eq!(percentile(&v, 0.95), 10.0);
        assert_eq!(percentile(&v, 0.10), 1.0);
    }
}
