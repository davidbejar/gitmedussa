//! Throwaway probe for the watcher comparison. See README.md.
//!
//! Commands:
//!   watch-probe watch DIR [--seconds N] [--latency-ms N]   watch DIR recursively, print counts
//!   watch-probe linked DIR [--seconds N]                   same binary, but start no watcher
//!   watch-probe burst DIR N                                create and delete N files in DIR/burst
//!   watch-probe selfcheck                                  watch a temp folder, expect an event
//!
//! Which backend `watch` uses is decided when the binary is built (cargo features
//! `notify-backend` or `native-backend`). A binary built with neither is the baseline.

#[cfg(all(feature = "notify-backend", feature = "native-backend"))]
compile_error!("build one backend at a time, so that binary sizes and memory are not mixed");

#[cfg(all(feature = "native-backend", target_os = "macos"))]
mod native_mac;
#[cfg(all(feature = "native-backend", windows))]
mod native_win;
#[cfg(feature = "notify-backend")]
mod notify_mode;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// What the handlers count. Handlers do nothing else, so the probe measures the watcher only.
pub struct Counters {
    pub events: AtomicU64,
    pub rescans: AtomicU64,
    pub errors: AtomicU64,
}

pub static COUNTERS: Counters = Counters {
    events: AtomicU64::new(0),
    rescans: AtomicU64::new(0),
    errors: AtomicU64::new(0),
};

fn backend_name() -> &'static str {
    if cfg!(feature = "notify-backend") {
        "notify"
    } else if cfg!(feature = "native-backend") {
        "native"
    } else {
        "baseline"
    }
}

/// Keeps the backend alive. `notify` needs its watcher object to stay; native needs nothing.
#[allow(dead_code)]
enum Guard {
    None,
    #[cfg(feature = "notify-backend")]
    Notify(notify::RecommendedWatcher),
}

#[allow(unused_variables)]
fn start_backend(root: &Path, latency_ms: u64) -> Result<Guard, String> {
    #[cfg(feature = "notify-backend")]
    return notify_mode::start(root, latency_ms).map(Guard::Notify);
    #[cfg(all(feature = "native-backend", target_os = "macos"))]
    return native_mac::start(root, latency_ms).map(|_| Guard::None);
    #[cfg(all(feature = "native-backend", windows))]
    return native_win::start(root, latency_ms).map(|_| Guard::None);
    #[allow(unreachable_code)]
    Err("this binary has no watcher backend (baseline build)".into())
}

fn flag(args: &[String], name: &str, default: u64) -> u64 {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn report() {
    println!(
        "result backend={} events={} rescans={} errors={}",
        backend_name(),
        COUNTERS.events.load(Ordering::Relaxed),
        COUNTERS.rescans.load(Ordering::Relaxed),
        COUNTERS.errors.load(Ordering::Relaxed),
    );
}

fn idle(dir: &Path, watching: bool, args: &[String]) -> i32 {
    let seconds = flag(args, "--seconds", 60);
    let latency_ms = flag(args, "--latency-ms", 0);
    let _guard = if watching {
        match start_backend(dir, latency_ms) {
            Ok(g) => g,
            Err(e) => {
                println!("start-failed backend={} error={e}", backend_name());
                return 2;
            }
        }
    } else {
        Guard::None
    };
    // The measuring script reads this line to find the process.
    println!(
        "started pid={} backend={} watching={watching}",
        std::process::id(),
        backend_name()
    );
    let _ = std::io::stdout().flush();
    std::thread::sleep(Duration::from_secs(seconds));
    report();
    0
}

/// Makes `n` files in `dir/burst`, then deletes them. Runs in its own process in the tests.
fn burst(dir: &Path, n: u64) -> i32 {
    let folder = dir.join("burst");
    if std::fs::create_dir_all(&folder).is_err() {
        return 1;
    }
    let started = Instant::now();
    for i in 0..n {
        if std::fs::write(folder.join(format!("f{i}.txt")), b"x").is_err() {
            return 1;
        }
    }
    for i in 0..n {
        let _ = std::fs::remove_file(folder.join(format!("f{i}.txt")));
    }
    let _ = std::fs::remove_dir(&folder);
    println!("burst done files={n} ms={}", started.elapsed().as_millis());
    0
}

/// Watches a fresh temp folder, creates a file and waits up to 10 seconds for an event.
fn selfcheck() -> i32 {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("watch-probe-selfcheck-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    // The system temp folder can be a link (macOS), so watch the real path.
    let dir = std::fs::canonicalize(&dir).unwrap();
    let _guard = match start_backend(&dir, 0) {
        Ok(g) => g,
        Err(e) => {
            println!("selfcheck FAILED to start backend={}: {e}", backend_name());
            return 1;
        }
    };
    std::thread::sleep(Duration::from_millis(500));
    std::fs::write(dir.join("sub").join("a.txt"), b"hello").unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline && COUNTERS.events.load(Ordering::Relaxed) == 0 {
        std::thread::sleep(Duration::from_millis(50));
    }
    let events = COUNTERS.events.load(Ordering::Relaxed);
    let _ = std::fs::remove_dir_all(&dir);
    println!("selfcheck backend={} events={events}", backend_name());
    if events > 0 {
        0
    } else {
        1
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = args.get(1).map(PathBuf::from).unwrap_or_default();
    let code = match args.first().map(String::as_str) {
        Some("watch") => idle(&dir, true, &args),
        Some("linked") => idle(&dir, false, &args),
        Some("burst") => burst(
            &dir,
            args.get(2).and_then(|n| n.parse().ok()).unwrap_or(10_000),
        ),
        Some("selfcheck") => selfcheck(),
        _ => {
            eprintln!(
                "usage: watch-probe watch|linked DIR [--seconds N] [--latency-ms N]\n       \
                 watch-probe burst DIR N | selfcheck"
            );
            64
        }
    };
    std::process::exit(code);
}
