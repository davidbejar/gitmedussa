//! The object reader against a scripted `cat-file`: lazy start, one process for many requests,
//! replies dropped half read, processes that die, hang or send garbage, cancel from another
//! thread, and shutdown. The fake (`tests/support/fake_log_git.rs`) makes up an object from the
//! id: first byte `b`, `0xee` missing, else a blob of `b * 16384` bytes, byte `i` being
//! `(i + b) % 251`. Everything else goes to the real `git`, so opening works.
mod load_support;
mod support;

use std::io::Read;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use gitmedussa_core::{
    DRAIN_LIMIT, Error, Git, ObjectId, ObjectKind, ObjectRead, ObjectReader, Repository,
};
use load_support::install_fake;
use support::*;

struct Setup {
    _dir: TempDir,
    bin: PathBuf,
    repo: Repository,
}

fn setup(label: &str, mode: &str) -> Setup {
    let dir = TempDir::new(label);
    let repo_dir = make_repo(&dir.path().join("repo"), 1);
    let bin = dir.path().join("bin");
    let program = install_fake(&bin, mode, b"");
    let repo = Git::at(program)
        .expect("the fake answers --version")
        .open(&repo_dir)
        .expect("rev-parse goes to the real git");
    Setup {
        _dir: dir,
        bin,
        repo,
    }
}

/// The id of the made-up object whose first byte is `b` (all 20 bytes are `b`).
fn oid(b: u8) -> ObjectId {
    ObjectId::from_bytes([b; 20])
}

fn made_up(b: u8) -> Vec<u8> {
    (0..usize::from(b) * 16384)
        .map(|i| ((i + usize::from(b)) % 251) as u8)
        .collect()
}

const MISSING: u8 = 0xee;

/// The `cat-file` lines the fake logged.
fn starts(s: &Setup) -> Vec<String> {
    std::fs::read_to_string(s.bin.join("runs.txt"))
        .unwrap_or_default()
        .lines()
        .filter(|l| l.starts_with("cat-file "))
        .map(str::to_string)
        .collect()
}

fn starts_of(s: &Setup, flag: &str) -> usize {
    starts(s)
        .iter()
        .filter(|l| l.ends_with(&format!(" cat-file {flag}")))
        .count()
}

fn read_all(reader: &mut ObjectReader, id: ObjectId) -> Vec<u8> {
    match reader.read(id, u64::MAX).unwrap() {
        ObjectRead::Found { data, .. } => data,
        other => panic!("expected the object, got {other:?}"),
    }
}

// ---- starting -------------------------------------------------------------------------------

#[test]
fn nothing_starts_until_the_first_request() {
    let s = setup("lazy", "cat-serve");
    let mut reader = ObjectReader::new(&s.repo);
    assert!(starts(&s).is_empty());
    let _ = reader.canceller();
    assert!(starts(&s).is_empty());
    reader.info(oid(1)).unwrap();
    assert_eq!(starts_of(&s, "--batch-check"), 1);
    assert_eq!(
        starts_of(&s, "--batch"),
        0,
        "info does not start the content process"
    );
    read_all(&mut reader, oid(1));
    assert_eq!(starts_of(&s, "--batch"), 1);
    assert_eq!(starts(&s).len(), 2);
}

#[test]
fn a_reader_that_was_never_used_starts_nothing_and_drops_cleanly() {
    let s = setup("unused", "cat-serve");
    drop(ObjectReader::new(&s.repo));
    assert!(starts(&s).is_empty());
}

#[test]
fn the_process_is_started_in_the_safe_way_and_never_with_filters() {
    let s = setup("args", "cat-serve");
    let mut reader = ObjectReader::new(&s.repo);
    reader.info(oid(1)).unwrap();
    read_all(&mut reader, oid(1));
    for line in starts(&s) {
        assert!(!line.contains("--textconv"), "{line}");
        assert!(!line.contains("--filters"), "{line}");
        assert!(!line.contains("--buffer"), "{line}");
        assert!(line.contains(" --no-pager "), "{line}");
        assert!(line.contains(" core.fsmonitor= "), "{line}");
        assert!(line.contains(" --git-dir="), "{line}");
    }
}

#[test]
fn many_requests_use_one_process() {
    let s = setup("one-process", "cat-serve");
    let mut reader = ObjectReader::new(&s.repo);
    for b in 0..60u8 {
        assert_eq!(read_all(&mut reader, oid(b)), made_up(b), "{b}");
        assert_eq!(
            reader.info(oid(b)).unwrap().unwrap().size,
            made_up(b).len() as u64
        );
    }
    assert_eq!(starts_of(&s, "--batch"), 1);
    assert_eq!(starts_of(&s, "--batch-check"), 1);
}

#[test]
fn a_missing_object_in_the_fake_is_a_result_too() {
    let s = setup("missing", "cat-serve");
    let mut reader = ObjectReader::new(&s.repo);
    assert!(reader.open(oid(MISSING)).unwrap().is_none());
    assert_eq!(reader.info(oid(MISSING)).unwrap(), None);
    assert_eq!(reader.read(oid(MISSING), 10).unwrap(), ObjectRead::Missing);
    assert_eq!(read_all(&mut reader, oid(2)), made_up(2));
    assert_eq!(starts_of(&s, "--batch"), 1);
}

// ---- abandoned reads ------------------------------------------------------------------------

#[test]
fn a_reply_dropped_with_little_left_is_drained_and_the_process_lives_on() {
    let s = setup("abandon-small", "cat-serve");
    let mut reader = ObjectReader::new(&s.repo);
    {
        let mut stream = reader.open(oid(2)).unwrap().unwrap();
        assert_eq!(stream.kind(), ObjectKind::Blob);
        let mut head = [0u8; 10];
        stream.read_exact(&mut head).unwrap();
        assert_eq!(&head[..], &made_up(2)[..10]);
    } // dropped with 32 KiB unread
    assert_eq!(read_all(&mut reader, oid(3)), made_up(3));
    assert_eq!(starts_of(&s, "--batch"), 1, "drained, not restarted");
}

#[test]
fn a_reply_dropped_before_any_byte_is_drained_too() {
    let s = setup("abandon-unread", "cat-serve");
    let mut reader = ObjectReader::new(&s.repo);
    drop(reader.open(oid(4)).unwrap().unwrap());
    assert_eq!(read_all(&mut reader, oid(5)), made_up(5));
    assert_eq!(starts_of(&s, "--batch"), 1);
}

#[test]
fn a_reply_dropped_with_much_left_kills_the_process_and_the_next_request_starts_a_fresh_one() {
    let s = setup("abandon-large", "cat-serve");
    let mut reader = ObjectReader::new(&s.repo);
    assert!(made_up(200).len() as u64 > DRAIN_LIMIT);
    {
        let mut stream = reader.open(oid(200)).unwrap().unwrap();
        let mut head = [0u8; 10];
        stream.read_exact(&mut head).unwrap();
    }
    assert_eq!(read_all(&mut reader, oid(7)), made_up(7));
    assert_eq!(starts_of(&s, "--batch"), 2, "killed, then started again");
    // And again, after the fresh process.
    assert_eq!(read_all(&mut reader, oid(8)), made_up(8));
    assert_eq!(starts_of(&s, "--batch"), 2);
}

#[test]
fn an_object_over_the_cap_that_is_large_is_abandoned_without_reading_it() {
    let s = setup("too-large", "cat-serve");
    let mut reader = ObjectReader::new(&s.repo);
    let started = Instant::now();
    let ObjectRead::TooLarge(info) = reader.read(oid(250), 1000).unwrap() else {
        panic!("expected TooLarge");
    };
    assert_eq!(info.size, made_up(250).len() as u64);
    assert!(started.elapsed() < Duration::from_secs(20));
    assert_eq!(read_all(&mut reader, oid(9)), made_up(9));
    assert_eq!(starts_of(&s, "--batch"), 2);
}

#[test]
fn a_small_object_over_the_cap_is_drained() {
    let s = setup("too-large-small", "cat-serve");
    let mut reader = ObjectReader::new(&s.repo);
    assert!(matches!(
        reader.read(oid(3), 100).unwrap(),
        ObjectRead::TooLarge(_)
    ));
    assert_eq!(read_all(&mut reader, oid(10)), made_up(10));
    assert_eq!(starts_of(&s, "--batch"), 1);
}

// ---- failure and restart --------------------------------------------------------------------

#[test]
fn a_process_that_dies_at_start_fails_the_request_with_its_message_and_the_next_one_tries_again() {
    let s = setup("die-start", "cat-die-start");
    let mut reader = ObjectReader::new(&s.repo);
    let err = within(30, "a request to a dead process", move || {
        let first = reader.info(oid(1)).unwrap_err();
        let second = reader.info(oid(1)).unwrap_err();
        (first, second)
    });
    for e in [&err.0, &err.1] {
        let Error::GitFailed {
            command,
            exit_code,
            stderr,
        } = e
        else {
            panic!("wrong error: {e:?}");
        };
        assert_eq!(command, "git cat-file --batch-check");
        assert_eq!(*exit_code, Some(128));
        assert!(stderr.contains("no repository"), "{stderr}");
    }
    assert_eq!(starts_of(&s, "--batch-check"), 2);
}

#[test]
fn a_process_that_dies_between_requests_fails_one_request_and_the_next_works() {
    let s = setup("die-after", "cat-die-after\n1");
    let mut reader = ObjectReader::new(&s.repo);
    assert_eq!(read_all(&mut reader, oid(1)), made_up(1));
    let err = reader.read(oid(2), u64::MAX).unwrap_err();
    assert!(
        matches!(&err, Error::GitFailed { exit_code: Some(128), stderr, .. } if stderr.contains("boom")),
        "{err:?}"
    );
    assert_eq!(read_all(&mut reader, oid(3)), made_up(3));
    assert_eq!(starts_of(&s, "--batch"), 2);
}

#[test]
fn a_reply_cut_short_fails_the_request_and_the_next_one_starts_fresh() {
    let s = setup("truncate", "cat-truncate");
    let mut reader = ObjectReader::new(&s.repo);
    let err = reader.read(oid(2), u64::MAX).unwrap_err();
    assert!(matches!(err, Error::GitIo { .. }), "{err:?}");
    // Through the stream, the same cut is an I/O error, not a hang or a short result.
    let mut stream = reader.open(oid(2)).unwrap().unwrap();
    let mut out = Vec::new();
    assert!(stream.read_to_end(&mut out).is_err());
    assert!(
        stream.read(&mut [0u8; 4]).is_err(),
        "a failed stream stays failed"
    );
    drop(stream);
    assert_eq!(reader.read(oid(MISSING), 1).unwrap(), ObjectRead::Missing);
    assert_eq!(starts_of(&s, "--batch"), 3);
}

#[test]
fn garbage_is_malformed_output_and_the_process_is_replaced() {
    for mode in ["cat-garbage", "cat-wrong-id", "cat-long-header"] {
        let s = setup(mode, mode);
        let mut reader = ObjectReader::new(&s.repo);
        for _ in 0..2 {
            let err = reader.read(oid(2), u64::MAX).unwrap_err();
            assert!(
                matches!(&err, Error::MalformedOutput { command, .. } if command == "git cat-file --batch"),
                "{mode}: {err:?}"
            );
        }
        let err = reader.info(oid(2)).unwrap_err();
        assert!(
            matches!(err, Error::MalformedOutput { .. }),
            "{mode}: {err:?}"
        );
        assert_eq!(
            starts_of(&s, "--batch"),
            2,
            "{mode}: one fresh process per request"
        );
    }
}

#[test]
fn a_content_not_followed_by_a_line_feed_is_malformed_output() {
    let s = setup("bad-trailer", "cat-bad-trailer");
    let mut reader = ObjectReader::new(&s.repo);
    let err = reader.read(oid(2), u64::MAX).unwrap_err();
    assert!(matches!(err, Error::MalformedOutput { .. }), "{err:?}");
    // The abandoned path checks the line feed too: a drained reply with a bad end is not trusted.
    drop(reader.open(oid(2)).unwrap().unwrap());
    assert_eq!(reader.read(oid(MISSING), 1).unwrap(), ObjectRead::Missing);
    assert_eq!(starts_of(&s, "--batch"), 3);
}

#[test]
fn megabytes_on_stderr_do_not_block_the_process() {
    let s = setup("flood", "cat-flood");
    let mut reader = ObjectReader::new(&s.repo);
    within(60, "requests while the process floods stderr", move || {
        for b in 1..30u8 {
            assert_eq!(read_all(&mut reader, oid(b)), made_up(b));
        }
    });
    assert_eq!(starts_of(&s, "--batch"), 1);
}

// ---- cancel ---------------------------------------------------------------------------------

/// Runs `f` on a thread that owns the reader and gives it back with the result.
fn on_a_thread<T: Send + 'static>(
    mut reader: ObjectReader,
    f: impl FnOnce(&mut ObjectReader) -> T + Send + 'static,
) -> std::sync::mpsc::Receiver<(ObjectReader, T)> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let result = f(&mut reader);
        let _ = tx.send((reader, result));
    });
    rx
}

#[test]
fn cancel_from_another_thread_ends_a_blocked_request_and_the_next_request_works() {
    let s = setup("cancel", "cat-hang-once");
    let reader = ObjectReader::new(&s.repo);
    let cancel = reader.canceller();
    let rx = on_a_thread(reader, |r| r.read(oid(2), u64::MAX));
    let heartbeat = s.bin.join("heartbeat");
    wait_for_file(&heartbeat);
    cancel.clone().cancel();
    let (mut reader, result) = rx
        .recv_timeout(Duration::from_secs(30))
        .expect("the cancelled request returns promptly");
    let err = result.unwrap_err();
    assert!(
        matches!(&err, Error::Cancelled { command } if command == "git cat-file --batch"),
        "{err:?}"
    );
    assert!(heartbeat_stops(&heartbeat), "the hung process was killed");
    // The same reader, a fresh process.
    assert_eq!(read_all(&mut reader, oid(3)), made_up(3));
    assert_eq!(starts_of(&s, "--batch"), 2);
}

#[test]
fn cancel_ends_a_read_that_is_blocked_in_the_middle_of_a_body() {
    let s = setup("cancel-body", "cat-hang-mid-body");
    let reader = ObjectReader::new(&s.repo);
    let cancel = reader.canceller();
    let rx = on_a_thread(reader, |r| {
        let mut stream = r.open(oid(4)).unwrap().unwrap();
        let mut out = Vec::new();
        stream.read_to_end(&mut out)
    });
    wait_for_file(&s.bin.join("heartbeat"));
    cancel.cancel();
    let (mut reader, result) = rx
        .recv_timeout(Duration::from_secs(30))
        .expect("the cancelled read returns promptly");
    let io_error = result.unwrap_err();
    let inner = io_error
        .get_ref()
        .and_then(|e| e.downcast_ref::<Error>())
        .expect("the stream's error carries the engine's error");
    assert!(matches!(inner, Error::Cancelled { .. }), "{inner:?}");
    assert_eq!(read_all(&mut reader, oid(5)), made_up(5));
}

#[test]
fn a_stream_that_was_forgotten_cannot_make_the_next_reply_unreadable() {
    // `mem::forget` runs no `Drop`: the unread bytes of the reply stay in the pipe. The reader
    // notices the open request at the next one and starts afresh instead of reading those bytes
    // (repository content) as a header.
    let s = setup("forget", "cat-serve");
    let mut reader = ObjectReader::new(&s.repo);
    std::mem::forget(reader.open(oid(2)).unwrap().unwrap());
    assert_eq!(read_all(&mut reader, oid(3)), made_up(3));
    assert_eq!(
        starts_of(&s, "--batch"),
        2,
        "the process with the stray bytes was replaced"
    );
    std::mem::forget(reader.open(oid(4)).unwrap().unwrap());
    assert_eq!(
        reader.info(oid(4)).unwrap().unwrap().size,
        made_up(4).len() as u64
    );
    assert_eq!(read_all(&mut reader, oid(5)), made_up(5));
}

#[test]
fn a_cancel_that_lands_on_a_complete_reply_still_delivers_it_and_the_next_request_works() {
    // The whole reply is in the pipe (the fake writes it in one go and then a marker file) when
    // the cancel kills the process: reading it must still succeed, and because the process is
    // dead the reader must start a fresh one for the next request instead of failing it.
    let s = setup("late-cancel", "cat-reply-marker");
    let mut reader = ObjectReader::new(&s.repo);
    let cancel = reader.canceller();
    let mut stream = reader.open(oid(5)).unwrap().unwrap();
    wait_for_file(&s.bin.join("replied"));
    cancel.cancel();
    let mut data = Vec::new();
    stream.read_to_end(&mut data).unwrap();
    assert_eq!(
        data,
        (0..5usize)
            .map(|i| ((i + 5) % 251) as u8)
            .collect::<Vec<u8>>()
    );
    drop(stream);
    let ObjectRead::Found { data, .. } = reader.read(oid(6), u64::MAX).unwrap() else {
        panic!("expected the object");
    };
    assert_eq!(data.len(), 6);
    assert_eq!(
        starts_of(&s, "--batch"),
        2,
        "the killed process was replaced"
    );
}

#[test]
fn cancel_while_nothing_is_in_flight_does_nothing() {
    let s = setup("cancel-idle", "cat-serve");
    let mut reader = ObjectReader::new(&s.repo);
    let cancel = reader.canceller();
    cancel.cancel(); // before any request
    assert_eq!(read_all(&mut reader, oid(2)), made_up(2));
    cancel.cancel(); // between requests
    cancel.cancel();
    assert_eq!(read_all(&mut reader, oid(3)), made_up(3));
    assert_eq!(
        reader.info(oid(3)).unwrap().unwrap().size,
        made_up(3).len() as u64
    );
    cancel.cancel();
    assert_eq!(
        reader.info(oid(4)).unwrap().unwrap().size,
        made_up(4).len() as u64
    );
    assert_eq!(
        starts_of(&s, "--batch"),
        1,
        "an idle cancel does not cost a restart"
    );
    assert_eq!(starts_of(&s, "--batch-check"), 1);
}

// ---- shutdown -------------------------------------------------------------------------------

#[test]
fn dropping_the_reader_ends_its_processes() {
    let s = setup("drop", "cat-serve\nbeat");
    let mut reader = ObjectReader::new(&s.repo);
    read_all(&mut reader, oid(2));
    reader.info(oid(2)).unwrap();
    let heartbeat = s.bin.join("heartbeat");
    wait_for_file(&heartbeat);
    let started = Instant::now();
    drop(reader);
    assert!(
        // Closing is prompt: the reader gives its process 200 ms to leave. That the process left
        // by itself is what the `clean-exit` file below shows.
        started.elapsed() < Duration::from_secs(5),
        "a healthy process leaves as soon as its stdin closes"
    );
    assert!(heartbeat_stops(&heartbeat), "no process is left");
    assert!(
        s.bin.join("clean-exit").exists(),
        "the process was let go by closing its stdin, not killed"
    );
}

#[test]
fn a_process_that_ignores_the_end_of_its_stdin_is_killed_on_drop() {
    let s = setup("drop-kill", "cat-ignore-eof\nbeat");
    let mut reader = ObjectReader::new(&s.repo);
    read_all(&mut reader, oid(2));
    reader.info(oid(2)).unwrap();
    let heartbeat = s.bin.join("heartbeat");
    wait_for_file(&heartbeat);
    let started = Instant::now();
    drop(reader);
    assert!(
        // The bound guards how long a closing reader waits before it kills (200 ms), not only
        // that it kills.
        started.elapsed() < Duration::from_secs(5),
        "drop waits briefly, then kills"
    );
    assert!(
        heartbeat_stops(&heartbeat),
        "the stubborn process was killed"
    );
}
