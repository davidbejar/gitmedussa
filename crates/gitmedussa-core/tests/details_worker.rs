//! The details worker against real `git` (and the scripted fake for hangs): the replies of one
//! request in order, root and merge commits, errors, superseding, closing, and the cache.
mod load_support;
mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use gitmedussa_core::{
    ChangeStatus, DetailsEvent, DetailsReply, DetailsRequest, DetailsWorker, Error, FileListing,
    Generation, Git, LineCounts, MAX_MESSAGE_BYTES, MessageEncoding, ObjectId, Repository,
};
use support::*;

/// A safety net for the waits on an event, below the 45 s a fake git lives: past that, a run that
/// was never stopped would end by itself.
const WAIT: Duration = Duration::from_secs(40);

// ---- fixtures ------------------------------------------------------------------------------

struct Fixture {
    _dir: TempDir,
    root: PathBuf,
}

fn write(root: &Path, name: &str, text: &str) {
    let path = root.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn rev(root: &Path, revision: &str) -> ObjectId {
    ObjectId::from_hex(&git(root, ["rev-parse", revision])).unwrap()
}

/// `main`: c1 (root) -> c2; `side`: c1 -> c3; the merge of `side` into `main` is c4.
struct History {
    c1: ObjectId,
    c2: ObjectId,
    c4: ObjectId,
}

fn fixture(label: &str) -> (Fixture, History) {
    let dir = TempDir::new(label);
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    write(&root, "a.txt", "one\ntwo\nthree\n");
    write(&root, "dir/b.txt", "bee\n");
    git(&root, ["add", "-A"]);
    git(
        &root,
        [
            "commit",
            "-q",
            "-m",
            "First commit\nwrapped line\n\nBody of the first.",
        ],
    );
    let c1 = rev(&root, "HEAD");
    git(&root, ["branch", "side"]);
    write(&root, "a.txt", "one\nTWO\nthree\nfour\n");
    write(&root, "new.txt", "fresh\n");
    std::fs::remove_file(root.join("dir/b.txt")).unwrap();
    git(&root, ["add", "-A"]);
    git(&root, ["commit", "-q", "-m", "Second commit"]);
    let c2 = rev(&root, "HEAD");
    git(&root, ["checkout", "-q", "side"]);
    write(&root, "side.txt", "from the side\n");
    git(&root, ["add", "-A"]);
    git(&root, ["commit", "-q", "-m", "Side commit"]);
    git(&root, ["checkout", "-q", "main"]);
    git(
        &root,
        ["merge", "-q", "--no-ff", "side", "-m", "Merge side"],
    );
    let c4 = rev(&root, "HEAD");
    (Fixture { _dir: dir, root }, History { c1, c2, c4 })
}

fn repository(root: &Path) -> Repository {
    Git::start(None)
        .expect("tests need git on PATH")
        .open(root)
        .unwrap()
}

struct Harness {
    worker: DetailsWorker,
    rx: Receiver<DetailsEvent>,
}

fn harness_with(open: impl FnMut() -> Result<Repository, Error> + Send + 'static) -> Harness {
    let (tx, rx) = mpsc::channel();
    let worker = DetailsWorker::new(open, move |event| tx.send(event).is_ok());
    Harness { worker, rx }
}

fn harness(root: &Path) -> Harness {
    let root = root.to_path_buf();
    harness_with(move || Ok(repository(&root)))
}

impl Harness {
    fn next(&self) -> DetailsEvent {
        self.rx.recv_timeout(WAIT).expect("an event arrives")
    }

    /// The events up to and including the first that ends a request (a final list or a failure).
    fn until_done(&self) -> Vec<DetailsEvent> {
        let mut events = Vec::new();
        loop {
            let event = self.next();
            let done = matches!(
                event.reply,
                DetailsReply::FilesFinal(_)
                    | DetailsReply::FilesFailed(_)
                    | DetailsReply::CountsFailed(_)
            );
            events.push(event);
            if done {
                return events;
            }
        }
    }

    fn quiet_for(&self, ms: u64) -> bool {
        matches!(
            self.rx.recv_timeout(Duration::from_millis(ms)),
            Err(RecvTimeoutError::Timeout)
        )
    }
}

fn paths(listing: &FileListing) -> Vec<String> {
    listing
        .files()
        .iter()
        .map(|f| String::from_utf8_lossy(f.path()).into_owned())
        .collect()
}

fn kinds(events: &[DetailsEvent]) -> Vec<&'static str> {
    events
        .iter()
        .map(|e| match e.reply {
            DetailsReply::Commit(Ok(_)) => "commit",
            DetailsReply::Commit(Err(_)) => "commit-error",
            DetailsReply::Files(_) => "files",
            DetailsReply::FilesFinal(_) => "final",
            DetailsReply::FilesFailed(_) => "files-error",
            DetailsReply::CountsFailed(_) => "counts-error",
            DetailsReply::Ends(_) => "ends",
            DetailsReply::NoDifferences => "no-differences",
        })
        .collect()
}

// ---- the replies of one request --------------------------------------------------------------

#[test]
fn a_request_is_answered_by_the_commit_then_the_list_then_the_counts() {
    let (f, h) = fixture("dw-order");
    let w = harness(&f.root);
    let generation = w.worker.request(DetailsRequest {
        commit: h.c2,
        first_parent: Some(h.c1),
    });
    let events = w.until_done();
    assert_eq!(kinds(&events), ["commit", "files", "final"]);
    assert!(events.iter().all(|e| e.generation == generation));

    let DetailsReply::Commit(Ok(commit)) = &events[0].reply else {
        unreachable!()
    };
    assert_eq!(commit.subject, "Second commit");
    assert_eq!(commit.parents, [h.c1]);
    assert_eq!(commit.committer.as_ref().unwrap().name, "Test");

    let (DetailsReply::Files(first), DetailsReply::FilesFinal(last)) =
        (&events[1].reply, &events[2].reply)
    else {
        unreachable!()
    };
    assert!(!first.files().counts_known());
    assert!(last.files().counts_known());
    assert!(first.shares_tree_with(last), "the tree index is built once");
    assert_eq!(paths(first), ["a.txt", "dir/b.txt", "new.txt"]);
    let a = last.files().iter().find(|f| f.path() == b"a.txt").unwrap();
    assert_eq!(a.status(), ChangeStatus::Modified);
    assert_eq!(
        a.line_counts(),
        LineCounts::Text {
            added: 2,
            removed: 1
        }
    );
    // The tree view: root files first, then `dir`.
    assert_eq!(last.tree().len(), 3 + 1);
}

#[test]
fn the_subject_is_the_one_git_log_prints_and_the_body_is_the_rest() {
    let (f, h) = fixture("dw-subject");
    let w = harness(&f.root);
    w.worker.request(DetailsRequest {
        commit: h.c1,
        first_parent: None,
    });
    let events = w.until_done();
    let DetailsReply::Commit(Ok(commit)) = &events[0].reply else {
        panic!("{events:?}")
    };
    assert_eq!(
        commit.subject,
        git(
            &f.root,
            ["log", "-1", "--format=%s", &h.c1.to_hex().to_string()]
        )
    );
    assert_eq!(commit.subject, "First commit wrapped line");
    assert_eq!(commit.body, "Body of the first.");
}

#[test]
fn a_root_commit_is_compared_with_the_empty_tree() {
    let (f, h) = fixture("dw-root");
    let w = harness(&f.root);
    w.worker.request(DetailsRequest {
        commit: h.c1,
        first_parent: None,
    });
    let events = w.until_done();
    let DetailsReply::FilesFinal(list) = &events.last().unwrap().reply else {
        panic!("{events:?}")
    };
    assert_eq!(paths(list), ["a.txt", "dir/b.txt"]);
    assert!(
        list.files()
            .iter()
            .all(|f| f.status() == ChangeStatus::Added)
    );
}

#[test]
fn a_merge_is_compared_with_its_first_parent() {
    let (f, h) = fixture("dw-merge");
    let w = harness(&f.root);
    w.worker.request(DetailsRequest {
        commit: h.c4,
        first_parent: Some(h.c2),
    });
    let events = w.until_done();
    let DetailsReply::FilesFinal(list) = &events.last().unwrap().reply else {
        panic!("{events:?}")
    };
    assert_eq!(paths(list), ["side.txt"]);
}

#[test]
fn an_unknown_commit_fails_both_parts_with_an_error() {
    let (f, _) = fixture("dw-unknown");
    let w = harness(&f.root);
    w.worker.request(DetailsRequest {
        commit: ObjectId::from_hex(&"d".repeat(40)).unwrap(),
        first_parent: None,
    });
    let events = w.until_done();
    assert_eq!(kinds(&events), ["commit-error", "files-error"]);
}

#[test]
fn a_repository_that_cannot_be_opened_is_reported_for_both_parts() {
    let w = harness_with(|| {
        Err(Error::NotARepository {
            path: PathBuf::from("nowhere"),
        })
    });
    w.worker.request(DetailsRequest {
        commit: ObjectId::from_hex(&"a".repeat(40)).unwrap(),
        first_parent: None,
    });
    let events = w.until_done();
    assert_eq!(kinds(&events), ["commit-error", "files-error"]);
    let DetailsReply::Commit(Err(e)) = &events[0].reply else {
        unreachable!()
    };
    assert!(matches!(e, Error::NotARepository { .. }));
}

#[test]
fn a_huge_message_is_cut_and_the_worker_goes_on_working() {
    let (f, h) = fixture("dw-huge");
    let big = format!("Huge\n\n{}", "lorem ipsum dolor sit amet\n".repeat(120_000)); // 3 MB
    write(&f.root, "message.txt", &big);
    write(&f.root, "huge.txt", "x\n");
    git(&f.root, ["add", "huge.txt"]);
    git(&f.root, ["commit", "-q", "-F", "message.txt"]);
    let huge = rev(&f.root, "HEAD");
    let w = harness(&f.root);
    w.worker.request(DetailsRequest {
        commit: huge,
        first_parent: Some(h.c4),
    });
    let events = w.until_done();
    let DetailsReply::Commit(Ok(commit)) = &events[0].reply else {
        panic!("{events:?}")
    };
    assert!(commit.truncated);
    assert_eq!(commit.subject, "Huge");
    assert!(commit.body.len() <= MAX_MESSAGE_BYTES);
    // The reader was cut off mid-object and restarts for the next request.
    w.worker.request(DetailsRequest {
        commit: h.c2,
        first_parent: Some(h.c1),
    });
    let events = w.until_done();
    assert_eq!(kinds(&events), ["commit", "files", "final"]);
}

#[test]
fn a_latin_1_message_is_decoded() {
    let (f, h) = fixture("dw-latin1");
    std::fs::write(f.root.join("message.txt"), b"Caf\xe9 au lait\n").unwrap();
    write(&f.root, "l.txt", "l\n");
    git(&f.root, ["add", "l.txt"]);
    git(
        &f.root,
        [
            "-c",
            "i18n.commitEncoding=ISO-8859-1",
            "commit",
            "-q",
            "-F",
            "message.txt",
        ],
    );
    let latin = rev(&f.root, "HEAD");
    let w = harness(&f.root);
    w.worker.request(DetailsRequest {
        commit: latin,
        first_parent: Some(h.c4),
    });
    let events = w.until_done();
    let DetailsReply::Commit(Ok(commit)) = &events[0].reply else {
        panic!("{events:?}")
    };
    assert_eq!(commit.encoding, MessageEncoding::Latin1);
    assert_eq!(commit.subject, "Caf\u{e9} au lait");
}

// ---- lazy start, closing, the sink ---------------------------------------------------------

#[test]
fn nothing_starts_before_the_first_request() {
    let opened = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&opened);
    let w = harness_with(move || {
        flag.store(true, Ordering::SeqCst);
        Err(Error::GitNotFound)
    });
    assert!(!w.worker.is_started());
    assert!(w.quiet_for(100));
    assert!(!opened.load(Ordering::SeqCst));
    w.worker.request(DetailsRequest {
        commit: ObjectId::from_hex(&"a".repeat(40)).unwrap(),
        first_parent: None,
    });
    assert!(w.worker.is_started());
    w.until_done();
    assert!(opened.load(Ordering::SeqCst));
}

#[test]
fn generations_grow_with_every_request_and_supersede() {
    let w = harness_with(|| Err(Error::GitNotFound));
    let request = DetailsRequest {
        commit: ObjectId::from_hex(&"a".repeat(40)).unwrap(),
        first_parent: None,
    };
    let a: Generation = w.worker.request(request);
    let b = w.worker.request(request);
    let c = w.worker.supersede();
    assert!(a < b && b < c);
    assert_eq!(w.worker.generation(), c);
}

#[test]
fn superseding_with_no_new_request_delivers_nothing_of_the_old_one() {
    let (f, h) = fixture("dw-supersede-none");
    let w = harness(&f.root);
    let old = w.worker.request(DetailsRequest {
        commit: h.c2,
        first_parent: Some(h.c1),
    });
    let newest = w.worker.supersede();
    assert!(newest > old);
    // Whatever slipped out before the supersede is the old generation's object read at most.
    while let Ok(event) = w.rx.recv_timeout(Duration::from_millis(500)) {
        assert!(matches!(event.reply, DetailsReply::Commit(_)), "{event:?}");
        assert_eq!(event.generation, old);
    }
}

#[test]
fn a_sink_that_refuses_ends_the_worker() {
    let (f, h) = fixture("dw-sink");
    let dropped = Arc::new(AtomicBool::new(false));
    struct Probe(Arc<AtomicBool>);
    impl Drop for Probe {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }
    let probe = Probe(Arc::clone(&dropped));
    let root = f.root.clone();
    let worker = DetailsWorker::new(
        move || Ok(repository(&root)),
        move |_event| {
            let _keep = &probe;
            false
        },
    );
    worker.request(DetailsRequest {
        commit: h.c2,
        first_parent: Some(h.c1),
    });
    let start = Instant::now();
    while !dropped.load(Ordering::SeqCst) {
        assert!(start.elapsed() < WAIT, "the worker thread did not end");
        std::thread::sleep(Duration::from_millis(10));
    }
}

// ---- scripted runs: hanging, superseding, closing ---------------------------------------------

struct Scripted {
    _dir: TempDir,
    bin: PathBuf,
    repo_dir: PathBuf,
    program: PathBuf,
}

fn scripted(mode: &str, raw: &[u8]) -> (Scripted, History) {
    let (f, h) = fixture("dw-fake");
    let bin = f._dir.path().join("bin");
    let program = load_support::install_fake(&bin, mode, raw);
    let s = Scripted {
        bin,
        repo_dir: f.root.clone(),
        program,
        _dir: f._dir,
    };
    (s, h)
}

impl Scripted {
    fn harness(&self) -> Harness {
        let (program, repo_dir) = (self.program.clone(), self.repo_dir.clone());
        harness_with(move || Git::at(&program).unwrap().open(&repo_dir))
    }

    fn set_mode(&self, mode: &str) {
        std::fs::write(self.bin.join("mode.txt"), mode).unwrap();
    }

    fn diff_tree_runs(&self) -> usize {
        std::fs::read_to_string(self.bin.join("runs.txt"))
            .unwrap_or_default()
            .lines()
            .filter(|l| l.contains("diff-tree") && l.contains("--raw"))
            .count()
    }
}

fn raw_record(path: &str) -> Vec<u8> {
    format!(
        ":100644 100644 {} {} M\0{path}\0",
        "a".repeat(40),
        "b".repeat(40)
    )
    .into_bytes()
}

#[test]
fn a_newer_request_cancels_the_run_in_progress_and_its_results_never_arrive() {
    let (s, h) = scripted("replay-hang", b"");
    let w = s.harness();
    let old = w.worker.request(DetailsRequest {
        commit: h.c2,
        first_parent: Some(h.c1),
    });
    wait_for_file(&s.bin.join("heartbeat"));
    s.set_mode("pass");
    let new = w.worker.request(DetailsRequest {
        commit: h.c4,
        first_parent: Some(h.c2),
    });
    assert!(new > old);
    let mut events = Vec::new();
    loop {
        let event = w.next();
        let done = matches!(event.reply, DetailsReply::FilesFinal(_));
        events.push(event);
        if done {
            break;
        }
    }
    // The first request's object may have been sent before the second came; nothing else of it.
    let (old_events, new_events): (Vec<_>, Vec<_>) =
        events.into_iter().partition(|e| e.generation == old);
    assert!(
        old_events
            .iter()
            .all(|e| matches!(e.reply, DetailsReply::Commit(_)))
    );
    assert_eq!(kinds(&new_events), ["commit", "files", "final"]);
    assert!(w.quiet_for(300), "nothing is left to arrive");
    assert!(
        heartbeat_stops(&s.bin.join("heartbeat")),
        "the hung run was killed"
    );
}

#[test]
fn a_cancel_after_the_list_was_delivered_stops_the_counts_too() {
    let (s, h) = scripted("counts-hang", &raw_record("a.txt"));
    let w = s.harness();
    let old = w.worker.request(DetailsRequest {
        commit: h.c2,
        first_parent: Some(h.c1),
    });
    let mut seen = Vec::new();
    while !seen.contains(&"files") {
        let event = w.next();
        assert_eq!(event.generation, old);
        seen.push(kinds(std::slice::from_ref(&event))[0]);
    }
    wait_for_file(&s.bin.join("heartbeat"));
    w.worker.supersede();
    assert!(
        heartbeat_stops(&s.bin.join("heartbeat")),
        "the counts run was killed"
    );
    assert!(
        w.quiet_for(300),
        "no final list, no error: a cancel is not shown"
    );
}

#[test]
fn fifty_quick_requests_leave_only_the_last_ones_work_and_nothing_stale() {
    let (s, h) = scripted("replay-hang", b"");
    let w = s.harness();
    let pair = [(h.c2, h.c1), (h.c4, h.c2), (h.c1, h.c1)];
    let mut last = 0;
    for i in 0..50 {
        let (commit, parent) = pair[i % 3];
        last = w.worker.request(DetailsRequest {
            commit,
            first_parent: (i % 3 != 2).then_some(parent),
        });
    }
    // Let the last one start its (hanging) runs.
    wait_for_file(&s.bin.join("heartbeat"));
    // The heartbeat may be an earlier request's run: wait for the last one's object, however
    // long it takes, and only then for quiet, so that a second copy of it is seen.
    let mut commits_of_last = 0;
    loop {
        let quiet = if commits_of_last == 0 {
            WAIT
        } else {
            Duration::from_millis(400)
        };
        let Ok(event) = w.rx.recv_timeout(quiet) else {
            break;
        };
        match event.reply {
            DetailsReply::Commit(_) => commits_of_last += usize::from(event.generation == last),
            other => panic!("only object reads can have been sent: {other:?}"),
        }
    }
    assert_eq!(commits_of_last, 1, "the last request's object arrived");
    assert!(
        s.diff_tree_runs() < 50,
        "superseded requests did not all start runs"
    );
    drop(w);
    assert!(
        heartbeat_stops(&s.bin.join("heartbeat")),
        "closing killed the last run"
    );
}

#[test]
fn closing_does_not_block_and_the_thread_and_its_git_are_gone_afterwards() {
    let (s, h) = scripted("replay-hang", b"");
    let (tx, rx) = mpsc::channel::<DetailsEvent>();
    let (program, repo_dir) = (s.program.clone(), s.repo_dir.clone());
    let worker = DetailsWorker::new(
        move || Git::at(&program).unwrap().open(&repo_dir),
        move |event| tx.send(event).is_ok(),
    );
    worker.request(DetailsRequest {
        commit: h.c2,
        first_parent: Some(h.c1),
    });
    wait_for_file(&s.bin.join("heartbeat"));
    // A drop that waited for the hung run would take as long as the fake lives (45 s). The
    // bound is far below that and far above what a busy machine adds to a drop that does not
    // wait (50 ms, once, was not).
    let start = Instant::now();
    drop(worker);
    assert!(
        start.elapsed() < Duration::from_secs(10),
        "dropping the handle took {:?}",
        start.elapsed()
    );
    // The sink is dropped last, by the thread: the channel closing proves the thread has ended.
    let deadline = Instant::now() + WAIT;
    loop {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) | Ok(_) => {}
        }
        assert!(Instant::now() < deadline, "the worker thread did not end");
    }
    assert!(
        heartbeat_stops(&s.bin.join("heartbeat")),
        "no git process is left"
    );
}

// ---- the cache ------------------------------------------------------------------------------

#[test]
fn asking_again_for_a_recent_commit_runs_no_git_and_answers_at_once() {
    let (s, h) = scripted("pass", b"");
    let w = s.harness();
    let request = DetailsRequest {
        commit: h.c2,
        first_parent: Some(h.c1),
    };
    w.worker.request(request);
    let first = w.until_done();
    assert_eq!(kinds(&first), ["commit", "files", "final"]);
    let runs = s.diff_tree_runs();
    assert_eq!(runs, 1);

    let again = w.worker.request(request);
    let second = w.until_done();
    assert_eq!(
        kinds(&second),
        ["commit", "final"],
        "a cached answer is complete at once"
    );
    assert!(second.iter().all(|e| e.generation == again));
    assert_eq!(s.diff_tree_runs(), runs, "no new run");
    let (DetailsReply::FilesFinal(a), DetailsReply::FilesFinal(b)) =
        (&first[2].reply, &second[1].reply)
    else {
        unreachable!()
    };
    assert_eq!(paths(a), paths(b));
}

// ---- review findings: a hung commit read, a drop during open, a panic --------------------------

/// Waits for the next event of `generation`, dropping others, for at most `limit`.
fn next_of(w: &Harness, generation: Generation, limit: Duration) -> Option<DetailsEvent> {
    let deadline = Instant::now() + limit;
    loop {
        let left = deadline.checked_duration_since(Instant::now())?;
        match w.rx.recv_timeout(left) {
            Ok(event) if event.generation == generation => return Some(event),
            Ok(_) => {}
            Err(_) => return None,
        }
    }
}

#[test]
fn a_newer_request_gets_past_a_hung_commit_read() {
    let (s, h) = scripted("cat-hang-once", b"");
    let w = s.harness();
    w.worker.request(DetailsRequest {
        commit: h.c2,
        first_parent: Some(h.c1),
    });
    // The first `cat-file` has read the request and will never answer.
    wait_for_file(&s.bin.join("heartbeat"));
    stalled();
    s.set_mode("pass");
    let start = Instant::now();
    let new = w.worker.request(DetailsRequest {
        commit: h.c4,
        first_parent: Some(h.c2),
    });
    let event = next_of(&w, new, WAIT)
        .expect("the newer request is answered although the older read hangs");
    assert!(
        matches!(event.reply, DetailsReply::Commit(Ok(_))),
        "{event:?}"
    );
    eprintln!("answered {:?} after the newer request", start.elapsed());
    assert!(
        heartbeat_stops(&s.bin.join("heartbeat")),
        "the hung cat-file was killed"
    );
}

#[test]
fn a_drop_while_the_repository_opens_still_stops_the_read_that_follows() {
    let (s, h) = scripted("cat-hang-once", b"");
    let (entered_tx, entered_rx) = mpsc::channel::<()>();
    let (go_tx, go_rx) = mpsc::channel::<()>();
    let (program, repo_dir) = (s.program.clone(), s.repo_dir.clone());
    let go_rx = std::sync::Mutex::new(go_rx);
    let (tx, rx) = mpsc::channel::<DetailsEvent>();
    let worker = DetailsWorker::new(
        move || {
            let _ = entered_tx.send(());
            let _ = go_rx.lock().unwrap().recv();
            Git::at(&program).unwrap().open(&repo_dir)
        },
        move |event| tx.send(event).is_ok(),
    );
    worker.request(DetailsRequest {
        commit: h.c2,
        first_parent: Some(h.c1),
    });
    entered_rx.recv_timeout(WAIT).expect("open was called");
    drop(worker);
    go_tx.send(()).unwrap();
    // The thread must end: the sink is dropped last, so the channel disconnects.
    let deadline = Instant::now() + WAIT;
    loop {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) | Ok(_) => {}
        }
        assert!(
            Instant::now() < deadline,
            "the worker thread did not end after a drop during open"
        );
    }
    if s.bin.join("heartbeat").exists() {
        assert!(heartbeat_stops(&s.bin.join("heartbeat")), "no git is left");
    }
}

#[test]
fn a_panic_in_the_worker_does_not_leave_later_requests_waiting_forever() {
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let w = harness_with(move || {
        if counter.fetch_add(1, Ordering::SeqCst) == 0 {
            panic!("a bug in the worker (test)");
        }
        Err(Error::GitNotFound)
    });
    let request = DetailsRequest {
        commit: ObjectId::from_hex(&"a".repeat(40)).unwrap(),
        first_parent: None,
    };
    w.worker.request(request);
    assert!(
        w.quiet_for(300),
        "the request that panicked answers nothing"
    );
    let later = w.worker.request(request);
    let event = next_of(&w, later, WAIT).expect("a request after the panic is answered");
    assert!(
        matches!(event.reply, DetailsReply::Commit(Err(Error::GitNotFound))),
        "{event:?}"
    );
}

/// Waits until a read that hangs counts as stalled: only then does a newer request cancel it
/// (a younger read is healthy and left to finish).
fn stalled() {
    std::thread::sleep(gitmedussa_core::details::STALLED_READ_AFTER + Duration::from_millis(50));
}

#[test]
fn a_burst_of_requests_over_healthy_reads_starts_no_new_cat_file() {
    let (s, h) = scripted("pass", b"");
    // Thirty commits more, so the cache (eight answers) cannot answer the burst.
    let mut commits = vec![h.c4];
    for i in 0..30 {
        git(
            &s.repo_dir,
            ["commit", "-q", "--allow-empty", "-m", &format!("e{i}")],
        );
        commits.push(rev(&s.repo_dir, "HEAD"));
    }
    let w = s.harness();
    let first = w.worker.request(DetailsRequest {
        commit: h.c2,
        first_parent: Some(h.c1),
    });
    loop {
        let event = w.next();
        if event.generation == first && matches!(event.reply, DetailsReply::FilesFinal(_)) {
            break;
        }
    }
    let starts = || {
        std::fs::read_to_string(s.bin.join("runs.txt"))
            .unwrap_or_default()
            .lines()
            .filter(|l| l.starts_with("cat-file "))
            .count()
    };
    assert_eq!(starts(), 1, "one content process for the first request");
    let mut last = 0;
    for round in 0..4 {
        for pair in commits.windows(2) {
            last = w.worker.request(DetailsRequest {
                commit: pair[1],
                first_parent: Some(pair[0]),
            });
            // A little work between two selections, as a held key leaves.
            let start = Instant::now();
            while start.elapsed() < Duration::from_micros(50 * (round + 1)) {
                std::hint::spin_loop();
            }
        }
    }
    loop {
        let event = w.next();
        if event.generation == last && matches!(event.reply, DetailsReply::FilesFinal(_)) {
            break;
        }
    }
    assert_eq!(starts(), 1, "no healthy read was killed and restarted");
}
