//! Bench modes shared, byte for byte, with `baseline/` (the empty window):
//! `--bench startup` prints the time to the first drawn frame and exits;
//! `--bench idle --seconds N` stays open for N seconds after the first frame, then exits.
//!
//! Timestamp definition (as in `spikes/probe-gpui/src/bench.rs`): `t0` is the first statement of
//! `main`. A paint callback of the first drawn content records the paint time and, through
//! `App::defer` (which runs after the frame was handed to the display), the "presented" time.
//! `first_frame_ms` = presented - t0. If the launcher passes `--launch-epoch-ms` (Unix ms taken just
//! before the exec, see the Python one-liner in NOTES.md), `first_frame_since_launch_ms` = wall clock
//! at presented - that epoch, which also includes the operating system loading the program.

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::gpui::{App, Window};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Startup,
    Idle,
}

pub struct Bench {
    pub mode: Mode,
    pub t0: Instant,
    pub seconds: f64,
    pub launch_epoch_ms: Option<u64>,
    pub out: Option<PathBuf>,
}

fn epoch_ms_now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64() * 1000.0).unwrap_or(0.0)
}

impl Bench {
    /// Reads `--bench startup|idle`, `--seconds N`, `--launch-epoch-ms N`, `--out FILE`.
    pub fn from_args(t0: Instant) -> Option<Bench> {
        let mut b = Bench { mode: Mode::Startup, t0, seconds: 30.0, launch_epoch_ms: None, out: None };
        let mut found = false;
        let mut it = std::env::args().skip(1);
        while let Some(arg) = it.next() {
            match arg.as_str() {
                "--bench" => {
                    found = true;
                    b.mode = match it.next().as_deref() {
                        Some("startup") => Mode::Startup,
                        Some("idle") => Mode::Idle,
                        other => panic!("unknown bench mode {other:?}"),
                    };
                }
                "--seconds" => b.seconds = it.next().and_then(|v| v.parse().ok()).expect("--seconds N"),
                "--launch-epoch-ms" => b.launch_epoch_ms = it.next().and_then(|v| v.parse().ok()),
                "--out" => b.out = it.next().map(PathBuf::from),
                _ => {}
            }
        }
        found.then_some(b)
    }

    /// The callback to run from the paint of the first drawn content.
    pub fn first_frame_hook(self) -> Box<dyn FnOnce(&mut Window, &mut App)> {
        Box::new(move |_window, cx| {
            cx.defer(move |cx| {
                let wall = epoch_ms_now();
                let first_frame_ms = self.t0.elapsed().as_secs_f64() * 1000.0;
                let since_launch = self.launch_epoch_ms.map(|l| wall - l as f64);
                let line = format!(
                    "{{\"first_frame_ms\": {first_frame_ms:.1}, \"first_frame_since_launch_ms\": {}}}\n",
                    since_launch.map_or("null".to_string(), |v| format!("{v:.1}"))
                );
                print!("{line}");
                if let Some(out) = &self.out {
                    let _ = std::fs::write(out, &line);
                }
                match self.mode {
                    Mode::Startup => cx.quit(),
                    Mode::Idle => {
                        let secs = self.seconds;
                        cx.spawn(async move |cx| {
                            cx.background_executor().timer(Duration::from_secs_f64(secs)).await;
                            cx.update(|cx| cx.quit());
                        })
                        .detach();
                    }
                }
            });
        })
    }
}
