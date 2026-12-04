//! The compute step of file requests: off the reader's thread, at most one running and one
//! waiting, stale results dropped, shutdown without waiting. Uses the test hooks of [`Shared`].

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use super::*;
use crate::changes::{ChangeStatus, LineCounts};
use crate::Git;

/// A repository with two blobs, removed when dropped.
struct Blobs {
    path: PathBuf,
    old: ObjectId,
    new: ObjectId,
}

impl Drop for Blobs {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn blobs(label: &str) -> Blobs {
    let git = Git::start(None).expect("tests need git on PATH");
    let path =
        std::env::temp_dir().join(format!("gitmedussa-compute-{}-{label}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    git.command()
        .current_dir(&path)
        .args(["init", "-q"])
        .run()
        .unwrap();
    let hash = |name: &str, text: &str| {
        std::fs::write(path.join(name), text).unwrap();
        let out = git
            .command()
            .current_dir(&path)
            .args(["hash-object", "-w", name])
            .run()
            .unwrap();
        ObjectId::from_hex(String::from_utf8(out).unwrap().trim()).unwrap()
    };
    let old = hash("old.txt", "one\ntwo\nthree\n");
    let new = hash("new.txt", "one\nTWO\nthree\n");
    Blobs { path, old, new }
}

fn request(b: &Blobs, counts: LineCounts) -> FileRequest {
    FileRequest {
        commit: ObjectId::from_bytes([9; 20]),
        path: b"f".as_slice().into(),
        status: ChangeStatus::Modified,
        old_blob: Some(b.old),
        new_blob: Some(b.new),
        old_mode: 0o100644,
        new_mode: 0o100644,
        counts,
        ignore_whitespace: false,
        force: false,
    }
}

fn worker(b: &Blobs) -> (DetailsWorker, Receiver<FileEvent>) {
    let path = b.path.clone();
    let (tx, rx) = mpsc::channel();
    let worker = DetailsWorker::with_file_sink(
        move || Git::start(None)?.open(&path),
        |_event| true,
        move |event| tx.send(event).is_ok(),
    );
    (worker, rx)
}

const WAIT: Duration = Duration::from_secs(20);

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !done() {
        assert!(Instant::now() < deadline, "{what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_diff_is_computed_on_a_thread_that_owns_no_reader() {
    let b = blobs("thread");
    let (w, rx) = worker(&b);
    let generation = w.request_file(request(&b, LineCounts::Pending));
    let event = rx.recv_timeout(WAIT).unwrap();
    assert_eq!(event.generation, generation);
    assert!(matches!(event.reply, FileReply::Diff(DiffOutcome::Text(_))));
    let threads = w.shared.hooks.compute_threads();
    assert_eq!(threads, ["file-diff-compute"]);
}

#[test]
fn a_running_compute_does_not_hold_up_a_newer_file_reply() {
    let b = blobs("hold");
    let (w, rx) = worker(&b);
    w.shared.hooks.close_gate();
    w.request_file(request(&b, LineCounts::Pending));
    wait_until("the compute started", || w.shared.hooks.computes() == 1);
    let newer = w.request_file(request(&b, LineCounts::Binary));
    let event = rx
        .recv_timeout(Duration::from_secs(3))
        .expect("the newer request is answered while the older diff computes");
    assert_eq!(event.generation, newer);
    assert!(matches!(
        event.reply,
        FileReply::Diff(DiffOutcome::Binary { .. })
    ));
    w.shared.hooks.open_gate();
    assert!(
        matches!(
            rx.recv_timeout(Duration::from_millis(300)),
            Err(RecvTimeoutError::Timeout)
        ),
        "the stale diff is dropped on arrival"
    );
}

#[test]
fn quick_requests_leave_one_compute_running_and_one_waiting() {
    let b = blobs("slot");
    let (w, rx) = worker(&b);
    w.shared.hooks.close_gate();
    w.request_file(request(&b, LineCounts::Pending));
    wait_until("the first compute started", || {
        w.shared.hooks.computes() == 1
    });
    let waiting = |w: &DetailsWorker| w.shared.lock().compute_pending.as_ref().map(|(g, _)| *g);
    let mut last = 0;
    for _ in 0..6 {
        last = w.request_file(request(&b, LineCounts::Pending));
        // Loaded by the file thread, the newest waits in the one-place slot while the first
        // still computes; the one it replaced was freed unrun.
        wait_until("the newest loaded file waits", || waiting(&w) == Some(last));
        assert_eq!(w.shared.hooks.computes(), 1, "nothing else started");
    }
    w.shared.hooks.open_gate();
    let event = rx.recv_timeout(WAIT).unwrap();
    assert_eq!(event.generation, last, "only the last request is answered");
    assert!(matches!(
        rx.recv_timeout(Duration::from_millis(300)),
        Err(RecvTimeoutError::Timeout)
    ));
    assert_eq!(
        w.shared.hooks.computes(),
        2,
        "the first (running) and the last (waiting); the others were replaced unrun"
    );
}

#[test]
fn closing_does_not_wait_for_a_running_compute() {
    let b = blobs("close");
    let (w, rx) = worker(&b);
    let shared = Arc::clone(&w.shared);
    shared.hooks.close_gate();
    w.request_file(request(&b, LineCounts::Pending));
    wait_until("the compute started", || shared.hooks.computes() == 1);
    let start = Instant::now();
    drop(w);
    assert!(
        start.elapsed() < Duration::from_millis(50),
        "dropping took {:?}",
        start.elapsed()
    );
    shared.hooks.open_gate();
    // Every thread holding the file sink ends: the compute one when its compute returns.
    let deadline = Instant::now() + WAIT;
    loop {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Err(RecvTimeoutError::Disconnected) => break,
            Ok(event) => panic!("nothing is sent after closing: {event:?}"),
            Err(RecvTimeoutError::Timeout) => {}
        }
        assert!(Instant::now() < deadline, "the threads did not end");
    }
}
