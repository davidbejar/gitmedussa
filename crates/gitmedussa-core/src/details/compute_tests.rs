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
            .args(["hash-object", "-w", "--no-filters", name])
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

// ---- a cancel between the generation check and the request ----------------------------------

/// The fake `git` of the integration tests (`examples/fake-log-git`), copied into `dir` as `git`
/// with `mode`; everything it does not script goes to the real `git`.
fn install_fake(dir: &std::path::Path, mode: &str) -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    let name = if cfg!(windows) {
        "fake-log-git.exe"
    } else {
        "fake-log-git"
    };
    let built = exe
        .ancestors()
        .map(|d| d.join("examples").join(name))
        .find(|p| p.is_file())
        .expect("run `cargo test -p gitmedussa-core`, which builds the examples");
    std::fs::create_dir_all(dir).unwrap();
    let target = dir.join(if cfg!(windows) { "git.exe" } else { "git" });
    std::fs::copy(built, &target).unwrap();
    std::fs::write(dir.join("mode.txt"), mode).unwrap();
    let real = crate::find_git(None).unwrap();
    std::fs::write(dir.join("real-git.txt"), real.to_string_lossy().as_bytes()).unwrap();
    target
}

#[test]
fn a_drop_between_the_check_and_the_read_stops_the_read() {
    let b = blobs("window");
    let bin = b.path.join("bin");
    let program = install_fake(&bin, "cat-hang-once");
    let path = b.path.clone();
    let (tx, rx) = mpsc::channel();
    let w = DetailsWorker::with_file_sink(
        move || Git::at(&program)?.open(&path),
        |_event| true,
        move |event| tx.send(event).is_ok(),
    );
    let shared = Arc::clone(&w.shared);
    shared.hooks.close_read_gate();
    w.request_file(request(&b, LineCounts::Pending));
    wait_until("the first read passed its check", || {
        shared.hooks.reads_begun() == 1
    });
    // The cancel of the drop finds nothing in flight: the request is not written yet.
    drop(w);
    shared.hooks.open_read_gate();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Err(RecvTimeoutError::Disconnected) => break,
            Ok(event) => panic!("nothing is sent after closing: {event:?}"),
            Err(RecvTimeoutError::Timeout) => {}
        }
        assert!(
            Instant::now() < deadline,
            "the file thread is stuck in a read the drop should have refused"
        );
    }
    assert!(
        !bin.join("heartbeat").exists(),
        "the hanging cat-file was never asked"
    );
}

#[test]
fn a_waiting_file_dropped_by_a_new_selection_is_freed_off_the_callers_thread() {
    let b = blobs("free");
    let (w, rx) = worker(&b);
    w.shared.hooks.close_gate();
    w.request_file(request(&b, LineCounts::Pending));
    wait_until("the first compute started", || {
        w.shared.hooks.computes() == 1
    });
    let waiting = w.request_file(request(&b, LineCounts::Pending));
    wait_until("the second waits", || {
        w.shared.lock().compute_pending.as_ref().map(|(g, _)| *g) == Some(waiting)
    });
    let freed_before = w.shared.hooks.freed_on().len();
    w.request(DetailsRequest {
        commit: ObjectId::from_bytes([1; 20]),
        first_parent: None,
    });
    assert!(
        w.shared.lock().compute_pending.is_none(),
        "the waiting file left the slot at once"
    );
    wait_until("the waiting file was freed", || {
        w.shared.hooks.freed_on().len() > freed_before
    });
    let freed = w.shared.hooks.freed_on();
    assert_eq!(
        freed[freed_before], "file-content",
        "freed on the file thread, not on the caller's"
    );
    w.shared.hooks.open_gate();
    assert!(matches!(
        rx.recv_timeout(Duration::from_millis(300)),
        Err(RecvTimeoutError::Timeout)
    ));
    assert_eq!(
        w.shared.hooks.computes(),
        1,
        "the dropped file never computed"
    );
}

#[test]
fn at_most_four_md5_requests_wait_and_none_without_a_current_file() {
    let b = blobs("md5-queue");
    let (w, _rx) = worker(&b);
    assert_eq!(w.request_md5(b.new), None, "no file request yet");
    w.shared.hooks.close_read_gate();
    let file = w.request_file(request(&b, LineCounts::Pending));
    wait_until("the file thread is held", || {
        w.shared.hooks.reads_begun() == 1
    });
    for n in 0..MD5_QUEUE_MAX {
        assert_eq!(w.request_md5(b.new), Some(file), "request {n} is taken");
    }
    assert_eq!(w.request_md5(b.new), None, "the queue is full");
    w.supersede();
    assert_eq!(
        w.request_md5(b.new),
        None,
        "a commit selection closed the file"
    );
    w.shared.hooks.open_read_gate();
}

#[test]
fn the_file_sink_may_call_back_into_the_worker() {
    let b = blobs("reentrant");
    let path = b.path.clone();
    let slot: Arc<std::sync::OnceLock<Arc<Shared>>> = Arc::default();
    let seen = Arc::clone(&slot);
    let (tx, rx) = mpsc::channel();
    let w = DetailsWorker::with_file_sink(
        move || Git::start(None)?.open(&path),
        |_event| true,
        move |event| {
            // What a sink that asks the worker something does: takes the inbox lock.
            let latest = seen.get().map(|shared| shared.lock().file_latest);
            tx.send((event, latest)).is_ok()
        },
    );
    slot.set(Arc::clone(&w.shared)).ok().unwrap();
    let file = w.request_file(request(&b, LineCounts::Pending));
    let Ok((event, latest)) = rx.recv_timeout(Duration::from_secs(10)) else {
        // The file thread is stuck holding the inbox lock: dropping the worker would wait on it.
        std::mem::forget(w);
        panic!("the sink was called with the inbox lock held");
    };
    assert_eq!(event.generation, file);
    assert_eq!(latest, Some(file));
}

// ---- no compute thread ------------------------------------------------------------------------

fn failed_diff(event: &FileEvent) -> bool {
    matches!(event.reply, FileReply::Diff(DiffOutcome::Failed(_)))
}

#[test]
fn without_a_compute_thread_a_diff_fails_and_nothing_is_held() {
    let b = blobs("no-spawn");
    let (w, rx) = worker(&b);
    w.shared.hooks.fail_compute_spawn();
    for _ in 0..2 {
        let file = w.request_file(request(&b, LineCounts::Pending));
        let event = rx.recv_timeout(Duration::from_secs(10)).expect("an answer");
        assert_eq!(event.generation, file);
        assert!(failed_diff(&event), "{event:?}");
        assert!(w.shared.lock().compute_pending.is_none(), "nothing is held");
    }
}

#[test]
fn after_the_compute_thread_ended_a_diff_fails_and_nothing_is_held() {
    let b = blobs("compute-ended");
    let path = b.path.clone();
    let (tx, rx) = mpsc::channel();
    // The compute thread's sink refuses: it ends. The file thread's sink still takes events.
    let w = DetailsWorker::with_file_sink(
        move || Git::start(None)?.open(&path),
        |_event| true,
        move |event| {
            std::thread::current().name() != Some("file-diff-compute") && tx.send(event).is_ok()
        },
    );
    w.request_file(request(&b, LineCounts::Pending));
    let deadline = Instant::now() + WAIT;
    loop {
        assert!(Instant::now() < deadline, "no diff failed");
        let file = w.request_file(request(&b, LineCounts::Pending));
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(event) if event.generation == file && failed_diff(&event) => break,
            Ok(event) => panic!("{event:?}"),
            Err(_) => {}
        }
    }
    assert!(w.shared.lock().compute_pending.is_none(), "nothing is held");
}

#[test]
fn load_anyway_is_refused_past_the_forced_line_bound() {
    let b = blobs("forced-bound");
    let git = Git::start(None).unwrap();
    let half = file::MAX_FORCED_LINES as usize / 2 + 1;
    let hash = |name: &str, line: &str| {
        std::fs::write(b.path.join(name), line.repeat(half)).unwrap();
        let out = git
            .command()
            .current_dir(&b.path)
            .args(["hash-object", "-w", "--no-filters", name])
            .run()
            .unwrap();
        ObjectId::from_hex(String::from_utf8(out).unwrap().trim()).unwrap()
    };
    let (xs, ys) = (hash("xs.txt", "x\n"), hash("ys.txt", "y\n"));
    let (w, rx) = worker(&b);
    let forced = |old, new| {
        let file = w.request_file(FileRequest {
            old_blob: Some(old),
            new_blob: Some(new),
            force: true,
            ..request(&b, LineCounts::Pending)
        });
        let event = rx.recv_timeout(WAIT).expect("an answer");
        assert_eq!(event.generation, file);
        event.reply
    };
    // Half the bound and one line, and three lines: computed.
    let reply = forced(xs, b.new);
    assert!(
        matches!(reply, FileReply::Diff(DiffOutcome::Text(_))),
        "{reply:?}"
    );
    // Two lines past the bound: refused even when forced, and not offered again.
    let reply = forced(xs, ys);
    assert!(
        matches!(
            reply,
            FileReply::Diff(DiffOutcome::TooLarge {
                lines: Some(n),
                forcible: false,
                ..
            }) if n == file::MAX_FORCED_LINES + 2
        ),
        "{reply:?}"
    );
}

// ---- a panic on a file thread -----------------------------------------------------------------

fn diff_of(rx: &Receiver<FileEvent>, file: Generation) -> FileEvent {
    let event = rx.recv_timeout(WAIT).expect("an answer");
    assert_eq!(event.generation, file);
    event
}

#[test]
fn a_panicking_compute_answers_nothing_and_the_next_diff_is_computed() {
    let b = blobs("panic-compute");
    let (w, rx) = worker(&b);
    w.shared.hooks.panic_next_compute();
    w.request_file(request(&b, LineCounts::Pending));
    wait_until("the compute ran", || w.shared.hooks.computes() == 1);
    let file = w.request_file(request(&b, LineCounts::Pending));
    let event = diff_of(&rx, file);
    assert!(
        matches!(event.reply, FileReply::Diff(DiffOutcome::Text(_))),
        "{event:?}"
    );
}

#[test]
fn a_panicking_file_read_answers_nothing_and_the_next_file_is_read() {
    let b = blobs("panic-read");
    let (w, rx) = worker(&b);
    w.shared.hooks.panic_next_read();
    w.request_file(request(&b, LineCounts::Pending));
    wait_until("the read began", || w.shared.hooks.reads_begun() == 1);
    let file = w.request_file(request(&b, LineCounts::Pending));
    let event = diff_of(&rx, file);
    assert!(
        matches!(event.reply, FileReply::Diff(DiffOutcome::Text(_))),
        "{event:?}"
    );
}

// ---- the sink refuses -------------------------------------------------------------------------

#[test]
fn when_the_file_sink_refuses_the_file_thread_ends() {
    let b = blobs("file-sink-refuses");
    let path = b.path.clone();
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let w = DetailsWorker::with_file_sink(
        move || Git::start(None)?.open(&path),
        |_event| true,
        move |_event| {
            counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            false
        },
    );
    // The same blob on both sides: answered on the file thread, without git.
    let same = FileRequest {
        new_blob: Some(b.old),
        ..request(&b, LineCounts::Pending)
    };
    w.request_file(same.clone());
    wait_until("the sink was called", || {
        calls.load(std::sync::atomic::Ordering::SeqCst) == 1
    });
    w.request_file(same);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        calls.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "nothing is served after a refusal"
    );
}

#[test]
fn a_file_superseded_while_it_was_loaded_is_never_computed() {
    let b = blobs("stale-handoff");
    let (w, rx) = worker(&b);
    w.shared.hooks.close_handoff_gate();
    w.request_file(request(&b, LineCounts::Pending));
    wait_until("the file is loaded", || w.shared.hooks.handoffs() == 1);
    w.supersede();
    w.shared.hooks.open_handoff_gate();
    assert!(matches!(
        rx.recv_timeout(Duration::from_millis(300)),
        Err(RecvTimeoutError::Timeout)
    ));
    assert_eq!(w.shared.hooks.computes(), 0, "never computed");
    assert!(w.shared.lock().compute_pending.is_none(), "nothing is held");
}

// ---- the window between the check and the request, on the other reads -------------------------

/// Waits until `rx` disconnects (its thread ended), failing if it sends anything or takes long.
fn ends<T: std::fmt::Debug>(rx: &Receiver<T>, what: &str) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Err(RecvTimeoutError::Disconnected) => return,
            Ok(event) => panic!("nothing is sent after closing: {event:?}"),
            Err(RecvTimeoutError::Timeout) => {}
        }
        assert!(
            Instant::now() < deadline,
            "{what} is stuck in a read the drop should have refused"
        );
    }
}

#[test]
fn a_drop_between_the_check_and_a_commit_read_stops_the_read() {
    let b = blobs("window-commit");
    let bin = b.path.join("bin");
    let program = install_fake(&bin, "cat-hang-once");
    let path = b.path.clone();
    let (tx, rx) = mpsc::channel();
    let w = DetailsWorker::with_file_sink(
        move || Git::at(&program)?.open(&path),
        move |event| tx.send(event).is_ok(),
        |_event| true,
    );
    let shared = Arc::clone(&w.shared);
    shared.hooks.close_object_gate();
    w.request(DetailsRequest {
        commit: ObjectId::from_bytes([1; 20]),
        first_parent: None,
    });
    wait_until("the commit read passed its check", || {
        shared.hooks.object_reads_begun() == 1
    });
    drop(w);
    shared.hooks.open_object_gate();
    ends(&rx, "the details thread");
    assert!(
        !bin.join("heartbeat").exists(),
        "the hanging cat-file was never asked"
    );
}

#[test]
fn a_drop_between_the_check_and_an_md5_read_stops_the_read() {
    let b = blobs("window-md5");
    let bin = b.path.join("bin");
    let program = install_fake(&bin, "cat-hang-once");
    let path = b.path.clone();
    let (tx, rx) = mpsc::channel();
    let w = DetailsWorker::with_file_sink(
        move || Git::at(&program)?.open(&path),
        |_event| true,
        move |event| tx.send(event).is_ok(),
    );
    let shared = Arc::clone(&w.shared);
    // The same blob on both sides: answered without git, and the file stays open for MD5s.
    let file = w.request_file(FileRequest {
        new_blob: Some(b.old),
        ..request(&b, LineCounts::Binary)
    });
    assert_eq!(rx.recv_timeout(WAIT).expect("an answer").generation, file);
    shared.hooks.close_read_gate();
    assert_eq!(w.request_md5(b.old), Some(file));
    wait_until("the md5 passed its check", || {
        shared.hooks.reads_begun() == 1
    });
    drop(w);
    shared.hooks.open_read_gate();
    ends(&rx, "the file thread");
    assert!(
        !bin.join("heartbeat").exists(),
        "the hanging cat-file was never asked"
    );
}

#[test]
fn a_file_waiting_at_close_is_freed_on_the_file_thread() {
    let b = blobs("free-at-drop");
    let (w, _rx) = worker(&b);
    let shared = Arc::clone(&w.shared);
    shared.hooks.close_gate();
    w.request_file(request(&b, LineCounts::Pending));
    wait_until("the first compute started", || shared.hooks.computes() == 1);
    let waiting = w.request_file(request(&b, LineCounts::Pending));
    wait_until("the second waits", || {
        shared.lock().compute_pending.as_ref().map(|(g, _)| *g) == Some(waiting)
    });
    let freed_before = shared.hooks.freed_on().len();
    drop(w);
    wait_until("the waiting file was freed", || {
        shared.hooks.freed_on().len() > freed_before
    });
    assert_eq!(shared.hooks.freed_on()[freed_before], "file-content");
    shared.hooks.open_gate();
}
