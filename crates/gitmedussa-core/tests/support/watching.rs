//! Helpers for the real-file watcher tests (`watch_real.rs`, `watch_real_windows.rs`). Included
//! with `#[path]` by each of those files, after their `mod support;`.
//!
//! The rules of these tests: every wait polls with a generous timeout and no fixed sleep is an
//! assertion. A probe file proves a watch live and is rewritten until a signal arrives on its
//! own. A rescan stands for every class, so a test about one class never accepts it as proof.
#![allow(dead_code)] // each test file uses a different part of this module

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gitmedussa_core::{Changes, WatchRoots, WatchSignal, Watcher};

use crate::support::*;

pub const TIMEOUT: Duration = Duration::from_secs(30);
/// How long without a signal counts as quiet. Longer than the quiet window plus the FSEvents
/// latency.
pub const SETTLE: Duration = Duration::from_millis(800);

/// A watcher and the signals its sink received.
pub struct Watched {
    /// First, so it drops first: a blocked sink is released before the watcher waits for it.
    gate: Option<Gate>,
    pub watcher: Watcher,
    pub rx: Receiver<WatchSignal>,
}

impl Watched {
    pub fn start(roots: &WatchRoots) -> Watched {
        Watched::start_with(roots, || {})
    }

    /// Like [`Watched::start`]; `extra` runs in the sink after each signal was queued, on the
    /// watcher's thread (Windows) or queue (macOS).
    pub fn start_with(roots: &WatchRoots, extra: impl Fn() + Send + 'static) -> Watched {
        let (tx, rx) = mpsc::channel();
        let watcher = Watcher::start(roots, move |s| {
            let _ = tx.send(s);
            extra();
        })
        .expect("the watcher starts");
        Watched {
            gate: None,
            watcher,
            rx,
        }
    }

    /// Like [`Watched::start`], with a [`Gate`] in the sink (see [`Watched::gate`]).
    pub fn start_gated(roots: &WatchRoots) -> Watched {
        let (gate, extra) = Gate::new();
        let mut w = Watched::start_with(roots, extra);
        w.gate = Some(gate);
        w
    }

    /// The gate of a watcher made with [`Watched::start_gated`].
    pub fn gate(&self) -> &Gate {
        self.gate.as_ref().expect("a gated watcher")
    }

    /// The next signal's classes.
    pub fn next(&self) -> Changes {
        match self.rx.recv_timeout(TIMEOUT) {
            Ok(WatchSignal::Changed(c)) => c,
            Ok(WatchSignal::Lost(why)) => panic!("the watch was lost: {why}"),
            Err(e) => panic!("no signal: {e:?}"),
        }
    }

    /// The next signal of any kind, or `None` after `wait` without one.
    pub fn next_raw(&self, wait: Duration) -> Option<WatchSignal> {
        self.rx.recv_timeout(wait).ok()
    }

    /// Every signal that comes until none came for `quiet` or `limit` has passed, `Lost`
    /// included; a lost watch ends the wait at once.
    pub fn collect_raw(&self, quiet: Duration, limit: Duration) -> Vec<WatchSignal> {
        let end = Instant::now() + limit;
        let mut seen = Vec::new();
        while Instant::now() < end {
            match self.rx.recv_timeout(quiet) {
                Ok(s) => {
                    let lost = matches!(s, WatchSignal::Lost(_));
                    seen.push(s);
                    if lost {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        seen
    }

    /// Collects signals until a `Lost` arrives, waiting up to [`TIMEOUT`] for it. Panics if none
    /// does. `Lost` is the last signal a watcher sends, so it ends the list.
    pub fn until_lost(&self) -> Vec<WatchSignal> {
        let end = Instant::now() + TIMEOUT;
        let mut seen = Vec::new();
        loop {
            let left = end.saturating_duration_since(Instant::now());
            match self.rx.recv_timeout(left) {
                Ok(s) => {
                    let lost = matches!(s, WatchSignal::Lost(_));
                    seen.push(s);
                    if lost {
                        return seen;
                    }
                }
                Err(_) => panic!("no Lost came; saw {seen:?}"),
            }
        }
    }

    /// Waits until no signal came for [`SETTLE`]; returns what came meanwhile.
    pub fn settle(&self) -> Changes {
        let end = Instant::now() + TIMEOUT;
        let mut seen = Changes::NONE;
        loop {
            match self.rx.recv_timeout(SETTLE) {
                Ok(WatchSignal::Changed(c)) => seen |= c,
                Ok(WatchSignal::Lost(why)) => panic!("the watch was lost: {why}"),
                Err(RecvTimeoutError::Timeout) => return seen,
                Err(RecvTimeoutError::Disconnected) => panic!("the watcher is gone"),
            }
            assert!(Instant::now() < end, "never quiet");
        }
    }

    /// Collects signals until their classes together contain `want`, or a rescan (which stands
    /// for every class); returns them all, with the number of signals.
    pub fn until(&self, want: Changes) -> (Changes, usize) {
        let end = Instant::now() + TIMEOUT;
        let mut seen = Changes::NONE;
        let mut count = 0;
        while !seen.contains(want) && !seen.contains(Changes::RESCAN) {
            let left = end.saturating_duration_since(Instant::now());
            match self.rx.recv_timeout(left) {
                Ok(WatchSignal::Changed(c)) => {
                    seen |= c;
                    count += 1;
                }
                Ok(WatchSignal::Lost(why)) => panic!("the watch was lost: {why}"),
                Err(_) => panic!("timed out waiting for {want:?}; saw {seen:?}"),
            }
        }
        (seen, count)
    }

    /// Like [`Watched::until`], then waits for quiet and adds what came after.
    pub fn until_quiet(&self, want: Changes) -> (Changes, usize) {
        let (seen, count) = self.until(want);
        (seen | self.settle(), count)
    }

    /// Collects signals until the classes in `want` are present in them. A rescan is never
    /// accepted in their place: the wait goes on until the class bits themselves are there (a
    /// signal can carry them along with a rescan, and then they were really read). `each` runs
    /// between signals (to write again, or to stop a writer). Returns everything seen.
    pub fn until_class(&self, want: Changes, mut each: impl FnMut()) -> Changes {
        let end = Instant::now() + TIMEOUT;
        let mut seen = Changes::NONE;
        let mut got = Changes::NONE;
        while !got.contains(want) {
            each();
            let left = end.saturating_duration_since(Instant::now());
            let slice = left.min(Duration::from_millis(250));
            match self.rx.recv_timeout(slice) {
                Ok(WatchSignal::Changed(c)) => {
                    seen |= c;
                    got |= c;
                }
                Ok(WatchSignal::Lost(why)) => panic!("the watch was lost: {why}"),
                Err(RecvTimeoutError::Timeout) => {
                    assert!(
                        Instant::now() < end,
                        "timed out waiting for {want:?} in a signal's own classes, a rescan not counting; saw {seen:?}"
                    );
                }
                Err(RecvTimeoutError::Disconnected) => panic!("the watcher is gone"),
            }
        }
        seen
    }
}

/// A repository with one commit holding `a.txt`.
pub fn repo(dir: &TempDir) -> PathBuf {
    repo_at(&dir.path().join("repo"))
}

/// A repository with one commit holding `a.txt`, at `root`.
pub fn repo_at(root: &Path) -> PathBuf {
    std::fs::create_dir_all(root).unwrap();
    git(root, ["init", "-q"]);
    std::fs::write(root.join("a.txt"), "a\n").unwrap();
    git(root, ["add", "a.txt"]);
    git(root, ["commit", "-q", "-m", "one"]);
    root.to_path_buf()
}

pub fn roots_of(root: &Path) -> WatchRoots {
    let out = git(
        root,
        [
            "rev-parse",
            "--path-format=absolute",
            "--git-dir",
            "--git-common-dir",
        ],
    );
    let mut lines = out.lines();
    WatchRoots {
        work_tree: Some(root.to_path_buf()),
        git_dir: PathBuf::from(lines.next().unwrap()),
        common_dir: PathBuf::from(lines.next().unwrap()),
    }
}

/// Starts watching `root` and waits until the watch is live: a probe file is written and its
/// change must arrive, then the watcher must go quiet. Set-up events can come in the same batch
/// as the probe; a rescan among them stands for every class and hides the probe's work files.
/// Then the probe is written again: the set-up events are out by then, so it arrives on its own.
pub fn watch(root: &Path) -> Watched {
    watch_roots(&roots_of(root), root, || {})
}

/// Like [`watch`], with an `extra` run in the sink after each signal.
pub fn watch_with(root: &Path, extra: impl Fn() + Send + 'static) -> Watched {
    watch_roots(&roots_of(root), root, extra)
}

/// Starts a watcher on `roots` and proves it live with a probe file in `probe_dir`.
pub fn watch_roots(
    roots: &WatchRoots,
    probe_dir: &Path,
    extra: impl Fn() + Send + 'static,
) -> Watched {
    let w = Watched::start_with(roots, extra);
    prove_live(&w, probe_dir);
    w
}

/// Like [`watch`], with a [`Gate`] in the sink.
pub fn watch_gated(root: &Path) -> Watched {
    let w = Watched::start_gated(&roots_of(root));
    prove_live(&w, root);
    w
}

/// Writes a probe file in `dir` until its change arrives on its own, then waits for quiet.
pub fn prove_live(w: &Watched, dir: &Path) {
    let end = Instant::now() + TIMEOUT;
    let mut probe = 0;
    loop {
        probe += 1;
        std::fs::write(dir.join(".watch-probe"), format!("{probe}\n")).unwrap();
        if (w.next() | w.settle()).contains(Changes::WORK_FILES) {
            return;
        }
        assert!(Instant::now() < end, "no probe arrived on its own");
    }
}

/// A sink that blocks on demand. After [`Gate::arm`], the next sink call (after it queued its
/// signal) tells [`Gate::wait_entered`] and then waits until [`Gate::release`]. A blocked sink
/// holds the watcher's thread (Windows) or queue (macOS), so the system's buffer for the folder
/// fills while nothing reads it.
///
/// A [`Watched`] owns its gate and drops it first, which releases a blocked sink before the
/// watcher is dropped (dropping waits for a running sink).
pub struct Gate {
    armed: Arc<AtomicBool>,
    finished: Arc<AtomicBool>,
    entered: Receiver<()>,
    release: Sender<()>,
}

impl Gate {
    /// The gate, and the function to pass as the sink's `extra`.
    pub fn new() -> (Gate, impl Fn() + Send + 'static) {
        let armed = Arc::new(AtomicBool::new(false));
        let (entered_tx, entered) = mpsc::channel();
        let (release, release_rx) = mpsc::channel::<()>();
        let finished = Arc::new(AtomicBool::new(false));
        let sink_armed = Arc::clone(&armed);
        let sink_finished = Arc::clone(&finished);
        let entered_tx = Mutex::new(entered_tx);
        let release_rx = Mutex::new(release_rx);
        let extra = move || {
            if sink_armed.swap(false, Ordering::SeqCst) {
                let _ = entered_tx.lock().unwrap().send(());
                let _ = release_rx.lock().unwrap().recv();
                sink_finished.store(true, Ordering::SeqCst);
            }
        };
        (
            Gate {
                armed,
                finished,
                entered,
                release,
            },
            extra,
        )
    }

    pub fn arm(&self) {
        self.armed.store(true, Ordering::SeqCst);
    }

    /// Waits until a sink call is blocked in the gate.
    pub fn wait_entered(&self) {
        self.entered
            .recv_timeout(TIMEOUT)
            .expect("the sink was never called");
    }

    /// Set by the sink, once released, just before it returns.
    pub fn finished_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.finished)
    }

    pub fn release(&self) {
        let _ = self.release.send(());
    }
}

impl Drop for Gate {
    fn drop(&mut self) {
        self.armed.store(false, Ordering::SeqCst);
        let _ = self.release.send(());
    }
}
