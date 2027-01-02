//! The peek reader against real `git` (and the scripted fake for hangs and deaths): one
//! commit's co-authors for a hover, lazily, with stale answers dropped, a bounded cache, a
//! restart when its process died, and a close that never waits.
mod load_support;
mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use gitmedussa_core::{
    CoAuthor, CoAuthors, Error, Generation, Git, ObjectId, PeekAnswer, PeekEvent, PeekReader,
    Repository,
};
use support::*;

/// A safety net for the waits on an event, below the 45 s a fake git lives: past that, a run that
/// was never stopped would end by itself.
const WAIT: Duration = Duration::from_secs(40);

// ---- fixtures ------------------------------------------------------------------------------

/// A repository: `plain` (no trailers), `paired` (two co-authors, one named twice), `huge` (a
/// message cut by the reader, with a co-author at its end).
struct Fixture {
    dir: TempDir,
    root: PathBuf,
    plain: ObjectId,
    paired: ObjectId,
    huge: ObjectId,
}

fn rev(root: &Path, revision: &str) -> ObjectId {
    ObjectId::from_hex(&git(root, ["rev-parse", revision])).unwrap()
}

fn commit(dir: &Path, root: &Path, message: &str) -> ObjectId {
    let file = dir.join("message.txt");
    std::fs::write(&file, message).unwrap();
    git(
        root,
        [
            "commit",
            "-q",
            "--allow-empty",
            "-F",
            file.to_str().unwrap(),
        ],
    );
    rev(root, "HEAD")
}

fn fixture(label: &str) -> Fixture {
    let dir = TempDir::new(label);
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    let plain = commit(dir.path(), &root, "Plain\n\nNo trailers here.\n");
    let paired = commit(
        dir.path(),
        &root,
        "Paired\n\nWork done together.\n\nCo-authored-by: Ada Lovelace <ada@example.org>\n\
         co-authored-by: Grace Hopper\nCo-authored-by: Ada Lovelace <ADA@example.org>\n",
    );
    let huge = commit(
        dir.path(),
        &root,
        &format!(
            "Huge\n\n{}\nCo-authored-by: Hidden <h@example.org>\n",
            "lorem ipsum dolor sit amet\n".repeat(20_000)
        ),
    );
    Fixture {
        dir,
        root,
        plain,
        paired,
        huge,
    }
}

fn repository(root: &Path) -> Repository {
    Git::start(None)
        .expect("tests need git on PATH")
        .open(root)
        .unwrap()
}

struct Harness {
    reader: PeekReader,
    rx: Receiver<PeekEvent>,
}

fn harness_with(open: impl FnMut() -> Result<Repository, Error> + Send + 'static) -> Harness {
    let (tx, rx) = mpsc::channel();
    let reader = PeekReader::new(open, move |event| tx.send(event).is_ok());
    Harness { reader, rx }
}

fn harness(root: &Path) -> Harness {
    let root = root.to_path_buf();
    harness_with(move || Ok(repository(&root)))
}

impl Harness {
    /// The answer to the request `generation`, other answers dropped.
    fn answer_of(&self, generation: Generation) -> PeekEvent {
        let deadline = Instant::now() + WAIT;
        loop {
            let left = deadline
                .checked_duration_since(Instant::now())
                .expect("the answer comes in time");
            let event = self.rx.recv_timeout(left).expect("an answer comes");
            if event.generation == generation {
                return event;
            }
            assert!(event.generation < generation, "{event:?}");
        }
    }

    fn ask(&self, commit: ObjectId) -> PeekAnswer {
        let generation = self.reader.request(commit);
        let event = self.answer_of(generation);
        assert_eq!(event.commit, commit);
        event.answer
    }

    fn quiet_for(&self, ms: u64) -> bool {
        matches!(
            self.rx.recv_timeout(Duration::from_millis(ms)),
            Err(RecvTimeoutError::Timeout)
        )
    }
}

fn person(name: &str, email: Option<&str>) -> CoAuthor {
    CoAuthor {
        name: name.into(),
        email: email.map(Into::into),
    }
}

/// The file of a loose object.
fn loose_object(root: &Path, id: ObjectId) -> PathBuf {
    let hex = id.to_hex().to_string();
    root.join(".git")
        .join("objects")
        .join(&hex[..2])
        .join(&hex[2..])
}

// ---- answers ---------------------------------------------------------------------------------

#[test]
fn a_commit_is_answered_with_its_co_authors() {
    let f = fixture("peek-answer");
    let w = harness(&f.root);
    assert_eq!(
        w.ask(f.paired),
        PeekAnswer::CoAuthors(CoAuthors::Known(vec![
            person("Ada Lovelace", Some("ada@example.org")),
            person("Grace Hopper", None),
        ]))
    );
    assert_eq!(
        w.ask(f.plain),
        PeekAnswer::CoAuthors(CoAuthors::Known(Vec::new()))
    );
}

#[test]
fn a_message_too_long_to_read_whole_says_so() {
    let f = fixture("peek-huge");
    let w = harness(&f.root);
    assert_eq!(
        w.ask(f.huge),
        PeekAnswer::CoAuthors(CoAuthors::MessageTruncated)
    );
    // The reader was cut off mid-object and goes on.
    assert!(matches!(w.ask(f.paired), PeekAnswer::CoAuthors(_)));
}

#[test]
fn an_unknown_commit_or_another_object_is_absent_and_the_reader_goes_on() {
    let f = fixture("peek-unknown");
    let w = harness(&f.root);
    assert_eq!(
        w.ask(ObjectId::from_hex(&"d".repeat(40)).unwrap()),
        PeekAnswer::Absent
    );
    let tree = rev(&f.root, "HEAD^{tree}");
    assert_eq!(w.ask(tree), PeekAnswer::Absent);
    assert!(matches!(w.ask(f.paired), PeekAnswer::CoAuthors(_)));
}

#[test]
fn a_repository_that_does_not_open_is_absent_and_the_next_request_tries_again() {
    let f = fixture("peek-open");
    let calls = Arc::new(AtomicUsize::new(0));
    let (counted, root) = (Arc::clone(&calls), f.root.clone());
    let w = harness_with(move || {
        if counted.fetch_add(1, Ordering::SeqCst) == 0 {
            Err(Error::NotARepository {
                path: PathBuf::from("nowhere"),
            })
        } else {
            Ok(repository(&root))
        }
    });
    assert_eq!(w.ask(f.paired), PeekAnswer::Absent);
    assert!(matches!(w.ask(f.paired), PeekAnswer::CoAuthors(_)));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    // Opened now: not opened again.
    w.ask(f.plain);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[test]
fn an_answer_already_given_is_given_again_without_reading_the_commit() {
    let f = fixture("peek-cache");
    let w = harness(&f.root);
    let first = w.ask(f.paired);
    assert!(matches!(first, PeekAnswer::CoAuthors(_)));
    // The commits can no longer be read: one answered before still is, one never asked is not.
    std::fs::remove_file(loose_object(&f.root, f.paired)).unwrap();
    std::fs::remove_file(loose_object(&f.root, f.plain)).unwrap();
    assert_eq!(w.ask(f.paired), first);
    assert_eq!(w.ask(f.plain), PeekAnswer::Absent);
}

// ---- laziness, generations, closing ------------------------------------------------------------

#[test]
fn nothing_starts_before_the_first_request() {
    let f = fixture("peek-lazy");
    let opened = Arc::new(AtomicUsize::new(0));
    let (counted, root) = (Arc::clone(&opened), f.root.clone());
    let w = harness_with(move || {
        counted.fetch_add(1, Ordering::SeqCst);
        Ok(repository(&root))
    });
    assert!(!w.reader.is_started());
    assert!(w.quiet_for(100));
    assert_eq!(opened.load(Ordering::SeqCst), 0);
    assert_eq!(w.reader.generation(), 0);
    w.ask(f.plain);
    assert!(w.reader.is_started());
    assert_eq!(opened.load(Ordering::SeqCst), 1);
}

#[test]
fn generations_grow_and_a_burst_ends_with_the_answer_to_its_last_request() {
    let f = fixture("peek-burst");
    let w = harness(&f.root);
    let mut last = 0;
    for i in 0..50 {
        let commit = if i % 2 == 0 { f.plain } else { f.paired };
        let generation = w.reader.request(commit);
        assert!(generation > last);
        last = generation;
    }
    assert_eq!(w.reader.generation(), last);
    let mut answered = 0;
    let event = loop {
        let event = w.rx.recv_timeout(WAIT).expect("an answer");
        answered += 1;
        if event.generation == last {
            break event;
        }
        assert!(event.generation < last);
    };
    assert_eq!(event.commit, f.paired);
    assert!(
        answered < 50,
        "superseded requests were dropped, not all answered"
    );
    assert!(w.quiet_for(200), "nothing comes after the last answer");

    let superseded = w.reader.supersede();
    assert!(superseded > last);
    assert_eq!(w.reader.generation(), superseded);
    assert!(w.quiet_for(200), "a supersede is answered by nothing");
}

#[test]
fn a_sink_that_refuses_ends_the_reader() {
    let f = fixture("peek-sink");
    let ended = Arc::new(AtomicUsize::new(0));
    struct Probe(Arc<AtomicUsize>);
    impl Drop for Probe {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    let probe = Probe(Arc::clone(&ended));
    let root = f.root.clone();
    let reader = PeekReader::new(
        move || Ok(repository(&root)),
        move |_event| {
            let _keep = &probe;
            false
        },
    );
    reader.request(f.plain);
    let start = Instant::now();
    while ended.load(Ordering::SeqCst) == 0 {
        assert!(start.elapsed() < WAIT, "the reader's thread did not end");
        std::thread::sleep(Duration::from_millis(10));
    }
}

// ---- scripted: a hung read, a dead process ------------------------------------------------------

struct Scripted {
    f: Fixture,
    bin: PathBuf,
    program: PathBuf,
}

fn scripted(label: &str, mode: &str) -> Scripted {
    let f = fixture(label);
    let bin = f.dir.path().join("bin");
    let program = load_support::install_fake(&bin, mode, b"");
    Scripted { f, bin, program }
}

impl Scripted {
    fn harness(&self) -> Harness {
        let (program, root) = (self.program.clone(), self.f.root.clone());
        harness_with(move || Git::at(&program).unwrap().open(&root))
    }

    fn set_mode(&self, mode: &str) {
        std::fs::write(self.bin.join("mode.txt"), mode).unwrap();
    }

    fn cat_file_starts(&self) -> usize {
        std::fs::read_to_string(self.bin.join("runs.txt"))
            .unwrap_or_default()
            .lines()
            .filter(|l| l.starts_with("cat-file"))
            .count()
    }
}

fn stalled() {
    std::thread::sleep(gitmedussa_core::details::STALLED_READ_AFTER + Duration::from_millis(50));
}

#[test]
fn a_newer_request_gets_past_a_hung_read() {
    let s = scripted("peek-hang", "cat-hang-once");
    let w = s.harness();
    let old = w.reader.request(s.f.plain);
    wait_for_file(&s.bin.join("heartbeat"));
    stalled();
    s.set_mode("pass");
    let new = w.reader.request(s.f.paired);
    let event = w.answer_of(new);
    assert!(old < new);
    assert!(
        matches!(event.answer, PeekAnswer::CoAuthors(_)),
        "{event:?}"
    );
    assert!(
        heartbeat_stops(&s.bin.join("heartbeat")),
        "the hung cat-file was killed"
    );
}

#[test]
fn a_request_that_finds_its_process_dead_restarts_it_once() {
    let s = scripted("peek-die-once", "die-once");
    let w = s.harness();
    assert!(
        matches!(w.ask(s.f.paired), PeekAnswer::CoAuthors(_)),
        "answered by the restarted process"
    );
    assert_eq!(s.cat_file_starts(), 2);
}

#[test]
fn a_process_that_keeps_dying_is_absent_and_the_next_request_starts_afresh() {
    let s = scripted("peek-die", "cat-die-start");
    let w = s.harness();
    assert_eq!(w.ask(s.f.paired), PeekAnswer::Absent);
    assert_eq!(s.cat_file_starts(), 2, "one start and one restart, no more");
    s.set_mode("pass");
    assert!(matches!(w.ask(s.f.paired), PeekAnswer::CoAuthors(_)));
}

#[test]
fn closing_never_waits_and_the_thread_and_its_git_are_gone_afterwards() {
    let s = scripted("peek-close", "cat-hang-once");
    let (tx, rx) = mpsc::channel::<PeekEvent>();
    let (program, root) = (s.program.clone(), s.f.root.clone());
    let reader = PeekReader::new(
        move || Git::at(&program).unwrap().open(&root),
        move |event| tx.send(event).is_ok(),
    );
    reader.request(s.f.plain);
    wait_for_file(&s.bin.join("heartbeat"));
    // A drop that waited for the hung run would take as long as the fake lives (45 s). The
    // bound is far below that and far above what a busy machine adds to a drop that does not
    // wait (50 ms, once, was not).
    let start = Instant::now();
    drop(reader);
    assert!(
        start.elapsed() < Duration::from_secs(10),
        "dropping the reader took {:?}",
        start.elapsed()
    );
    // The sink goes last, with the thread: the channel closing proves the thread has ended.
    let deadline = Instant::now() + WAIT;
    loop {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
            Ok(event) => panic!("nothing is answered after closing: {event:?}"),
        }
        assert!(Instant::now() < deadline, "the reader's thread did not end");
    }
    assert!(
        heartbeat_stops(&s.bin.join("heartbeat")),
        "no git process is left"
    );
}
