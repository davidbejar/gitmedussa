//! File requests of the details worker: "diff this file" and "MD5 of this blob", against real
//! `git` and the scripted fake (made-up blobs, hangs).
mod load_support;
mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

use gitmedussa_core::diff::{FileStatus, md5_of_reader};
use gitmedussa_core::{
    ChangeStatus, DetailsEvent, DetailsWorker, DiffOutcome, Error, FileEvent, FileReply,
    FileRequest, Generation, Git, LineCounts, ObjectId, Repository, UnchangedReason,
};
use support::*;

/// A safety net for the waits on an event, well below the 45 s a fake git lives: past that, a run that
/// was never stopped would end by itself.
const WAIT: Duration = Duration::from_secs(30);

// ---- fixtures ------------------------------------------------------------------------------

fn write(root: &Path, name: &str, data: &[u8]) {
    let path = root.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, data).unwrap();
}

fn rev(root: &Path, revision: &str) -> ObjectId {
    ObjectId::from_hex(&git(root, ["rev-parse", revision])).unwrap()
}

fn lines(n: u32, tag: &str) -> Vec<u8> {
    (0..n)
        .map(|i| {
            if i % 100 == 50 {
                format!("{tag} {i}\n")
            } else {
                format!("line {i}\n")
            }
        })
        .collect::<String>()
        .into_bytes()
}

struct Repo {
    _dir: TempDir,
    root: PathBuf,
    c1: ObjectId,
    c2: ObjectId,
}

impl Repo {
    fn blob(&self, commit: ObjectId, path: &str) -> ObjectId {
        rev(&self.root, &format!("{}:{path}", commit.to_hex()))
    }

    fn content(&self, commit: ObjectId, path: &str) -> Vec<u8> {
        let out = std::process::Command::new(system_git())
            .current_dir(&self.root)
            .args(["cat-file", "blob", &format!("{}:{path}", commit.to_hex())])
            .output()
            .unwrap();
        assert!(out.status.success());
        out.stdout
    }
}

/// c1 -> c2. c2 changes `a.txt`, adds `new.txt`, deletes `gone.txt`, changes only whitespace in
/// `ws.txt`, changes `big.txt` (15,000 lines a side) and makes `run.sh` executable.
fn repo(label: &str) -> Repo {
    let dir = TempDir::new(label);
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    write(&root, "a.txt", b"one\ntwo\nthree\n");
    write(&root, "gone.txt", b"bye\n");
    write(&root, "ws.txt", b"a b\nc\n");
    write(&root, "big.txt", &lines(15_000, "old"));
    write(&root, "run.sh", b"echo hi\n");
    git(&root, ["add", "-A"]);
    git(&root, ["commit", "-q", "-m", "one"]);
    let c1 = rev(&root, "HEAD");
    write(&root, "a.txt", b"one\nTWO\nthree\nfour\n");
    write(&root, "new.txt", b"fresh\n");
    std::fs::remove_file(root.join("gone.txt")).unwrap();
    write(&root, "ws.txt", b"a   b\nc\n");
    write(&root, "big.txt", &lines(15_000, "new"));
    git(&root, ["add", "-A"]);
    git(&root, ["update-index", "--chmod=+x", "run.sh"]);
    git(&root, ["commit", "-q", "-m", "two"]);
    let c2 = rev(&root, "HEAD");
    Repo {
        _dir: dir,
        root,
        c1,
        c2,
    }
}

fn repository(root: &Path) -> Repository {
    Git::start(None)
        .expect("tests need git on PATH")
        .open(root)
        .unwrap()
}

struct Harness {
    worker: DetailsWorker,
    files: Receiver<FileEvent>,
    _details: Receiver<DetailsEvent>,
}

fn harness_with(open: impl FnMut() -> Result<Repository, Error> + Send + 'static) -> Harness {
    let (tx, details) = mpsc::channel();
    let (ftx, files) = mpsc::channel();
    let worker = DetailsWorker::with_file_sink(
        open,
        move |event| tx.send(event).is_ok(),
        move |event| ftx.send(event).is_ok(),
    );
    Harness {
        worker,
        files,
        _details: details,
    }
}

fn harness(root: &Path) -> Harness {
    let root = root.to_path_buf();
    harness_with(move || Ok(repository(&root)))
}

impl Harness {
    /// The next file event of `generation`; events of other generations fail the test.
    fn reply(&self, generation: Generation) -> FileReply {
        let event = self.files.recv_timeout(WAIT).expect("a file reply arrives");
        assert_eq!(event.generation, generation, "{event:?}");
        event.reply
    }

    fn outcome(&self, generation: Generation) -> DiffOutcome {
        match self.reply(generation) {
            FileReply::Diff(outcome) => outcome,
            other => panic!("not a diff: {other:?}"),
        }
    }

    fn diff(&self, request: FileRequest) -> DiffOutcome {
        let generation = self.worker.request_file(request);
        let outcome = self.outcome(generation);
        assert!(self.quiet_for(200), "exactly one reply per request");
        outcome
    }

    fn quiet_for(&self, ms: u64) -> bool {
        matches!(
            self.files.recv_timeout(Duration::from_millis(ms)),
            Err(RecvTimeoutError::Timeout)
        )
    }
}

fn text_counts() -> LineCounts {
    LineCounts::Text {
        added: 1,
        removed: 1,
    }
}

fn modified(old: ObjectId, new: ObjectId, counts: LineCounts) -> FileRequest {
    FileRequest {
        commit: ObjectId::from_bytes([9; 20]),
        path: b"file".as_slice().into(),
        status: ChangeStatus::Modified,
        old_blob: Some(old),
        new_blob: Some(new),
        old_mode: 0o100644,
        new_mode: 0o100644,
        counts,
        ignore_whitespace: false,
        force: false,
    }
}

// ---- real git --------------------------------------------------------------------------------

#[test]
fn a_changed_text_file_is_diffed_and_comes_with_both_contents() {
    let r = repo("fd-text");
    let w = harness(&r.root);
    let request = modified(
        r.blob(r.c1, "a.txt"),
        r.blob(r.c2, "a.txt"),
        LineCounts::Pending,
    );
    let DiffOutcome::Text(text) = w.diff(request) else {
        panic!("not text")
    };
    assert_eq!(text.old, r.content(r.c1, "a.txt"));
    assert_eq!(text.new, r.content(r.c2, "a.txt"));
    assert_eq!(text.diff.status(), FileStatus::Modified);
    assert_eq!(text.diff.stats().added, 2);
    assert_eq!(text.diff.stats().removed, 1);
}

#[test]
fn an_added_file_has_an_empty_old_side_and_the_zero_id_is_never_asked_for() {
    let r = repo("fd-added");
    let w = harness(&r.root);
    let request = FileRequest {
        status: ChangeStatus::Added,
        old_blob: Some(ObjectId::from_bytes([0; 20])),
        old_mode: 0,
        ..modified(
            ObjectId::from_bytes([0; 20]),
            r.blob(r.c2, "new.txt"),
            text_counts(),
        )
    };
    // Asking `cat-file` for the all-zero id would answer "missing".
    let DiffOutcome::Text(text) = w.diff(request) else {
        panic!("not text")
    };
    assert_eq!(text.diff.status(), FileStatus::Added);
    assert!(text.old.is_empty());
    assert_eq!(text.new, b"fresh\n");
}

#[test]
fn a_deleted_file_has_an_empty_new_side() {
    let r = repo("fd-deleted");
    let w = harness(&r.root);
    let request = FileRequest {
        status: ChangeStatus::Deleted,
        new_blob: None,
        new_mode: 0,
        ..modified(
            r.blob(r.c1, "gone.txt"),
            ObjectId::from_bytes([0; 20]),
            text_counts(),
        )
    };
    let DiffOutcome::Text(text) = w.diff(request) else {
        panic!("not text")
    };
    assert_eq!(text.diff.status(), FileStatus::Deleted);
    assert_eq!(text.old, b"bye\n");
    assert!(text.new.is_empty());
}

/// An opener that counts its calls and fails: a request answered without it never opened the
/// repository, so never ran `git`.
fn counting_opener() -> (
    Arc<AtomicUsize>,
    impl FnMut() -> Result<Repository, Error> + Send,
) {
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    (calls, move || {
        counter.fetch_add(1, Ordering::SeqCst);
        Err(Error::GitNotFound)
    })
}

#[test]
fn the_same_blob_on_both_sides_is_unchanged_without_running_git() {
    let (calls, open) = counting_opener();
    let w = harness_with(open);
    let blob = ObjectId::from_bytes([7; 20]);
    let request = FileRequest {
        new_mode: 0o100755,
        ..modified(
            blob,
            blob,
            LineCounts::Text {
                added: 0,
                removed: 0,
            },
        )
    };
    assert!(matches!(
        w.diff(request),
        DiffOutcome::Unchanged(UnchangedReason::SameBlob)
    ));
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[test]
fn a_submodule_is_answered_without_running_git() {
    let (calls, open) = counting_opener();
    let w = harness_with(open);
    let (old, new) = (ObjectId::from_bytes([1; 20]), ObjectId::from_bytes([2; 20]));
    let request = FileRequest {
        old_mode: 0o160000,
        new_mode: 0o160000,
        ..modified(old, new, LineCounts::Submodule)
    };
    let outcome = w.diff(request);
    assert!(
        matches!(outcome, DiffOutcome::Submodule { old: Some(o), new: Some(n) } if o == old && n == new),
        "{outcome:?}"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[test]
fn over_the_line_limit_is_too_large_and_load_anyway_computes_it() {
    let r = repo("fd-lines");
    let w = harness(&r.root);
    let request = modified(
        r.blob(r.c1, "big.txt"),
        r.blob(r.c2, "big.txt"),
        LineCounts::Pending,
    );
    let outcome = w.diff(request.clone());
    assert!(
        matches!(
            outcome,
            DiffOutcome::TooLarge {
                lines: Some(30_000),
                forcible: true,
                ..
            }
        ),
        "{outcome:?}"
    );
    let forced = FileRequest {
        force: true,
        ..request
    };
    let DiffOutcome::Text(text) = w.diff(forced) else {
        panic!("not text")
    };
    assert_eq!(text.diff.old_line_count(), 15_000);
    assert_eq!(text.diff.stats().added, 150);
}

#[test]
fn a_whitespace_only_change_is_unchanged_when_whitespace_is_ignored() {
    let r = repo("fd-ws");
    let w = harness(&r.root);
    let request = modified(
        r.blob(r.c1, "ws.txt"),
        r.blob(r.c2, "ws.txt"),
        text_counts(),
    );
    assert!(matches!(w.diff(request.clone()), DiffOutcome::Text(_)));
    let ignoring = FileRequest {
        ignore_whitespace: true,
        ..request
    };
    let outcome = w.diff(ignoring);
    assert!(
        matches!(outcome, DiffOutcome::Unchanged(UnchangedReason::Whitespace)),
        "{outcome:?}"
    );
}

#[test]
fn the_md5_of_a_blob_is_its_digest_and_a_missing_blob_has_none() {
    let r = repo("fd-md5");
    let w = harness(&r.root);
    let blob = r.blob(r.c2, "big.txt");
    let generation =
        w.worker
            .request_file(modified(r.blob(r.c1, "big.txt"), blob, LineCounts::Binary));
    assert!(matches!(w.outcome(generation), DiffOutcome::Binary { .. }));
    assert_eq!(w.worker.request_md5(blob), Some(generation));
    let FileReply::Md5 { blob: got, digest } = w.reply(generation) else {
        panic!("not an md5")
    };
    assert_eq!(got, blob);
    let expected = md5_of_reader(&r.content(r.c2, "big.txt")[..]).unwrap();
    assert_eq!(digest.unwrap(), Some(expected));

    let nowhere = ObjectId::from_bytes([0xee; 20]);
    w.worker.request_md5(nowhere);
    let FileReply::Md5 { digest, .. } = w.reply(generation) else {
        panic!("not an md5")
    };
    assert_eq!(digest.unwrap(), None);

    w.worker.request_md5(r.c2);
    let FileReply::Md5 { digest, .. } = w.reply(generation) else {
        panic!("not an md5")
    };
    let Err(Error::MalformedOutput { detail, .. }) = digest else {
        panic!("a commit is not a blob: {digest:?}")
    };
    assert!(detail.contains("not a blob"), "{detail}");
}

// ---- the scripted fake: made-up blobs --------------------------------------------------------

/// A repository whose `cat-file` is the fake: a requested id whose first byte is `b` is a blob of
/// `b * 16384` bytes (with NUL bytes in it), `0xee` is missing.
struct Fake {
    r: Repo,
    bin: PathBuf,
    program: PathBuf,
}

fn fake(label: &str, mode: &str) -> Fake {
    let r = repo(label);
    let bin = r._dir.path().join("bin");
    let program = load_support::install_fake(&bin, mode, b"");
    Fake { r, bin, program }
}

impl Fake {
    fn harness(&self) -> Harness {
        let (program, root) = (self.program.clone(), self.r.root.clone());
        harness_with(move || Git::at(&program).unwrap().open(&root))
    }

    /// The arguments of every `cat-file` process started so far.
    fn cat_file_runs(&self) -> Vec<String> {
        std::fs::read_to_string(self.bin.join("runs.txt"))
            .unwrap_or_default()
            .lines()
            .filter(|l| l.starts_with("cat-file "))
            .map(str::to_string)
            .collect()
    }

    /// True if a content process (`cat-file --batch`, not `--batch-check`) was started.
    fn content_read(&self) -> bool {
        self.cat_file_runs()
            .iter()
            .any(|l| l.split_whitespace().any(|a| a == "--batch"))
    }
}

fn made_up(first: u8) -> ObjectId {
    let mut bytes = [0x11; 20];
    bytes[0] = first;
    ObjectId::from_bytes(bytes)
}

fn size(first: u8) -> u64 {
    u64::from(first) * 16384
}

#[test]
fn over_the_byte_limit_is_too_large_from_the_sizes_without_reading_the_content() {
    let f = fake("fd-bytes", "cat-serve");
    let w = f.harness();
    let outcome = w.diff(modified(made_up(0xff), made_up(0xfe), text_counts()));
    assert!(
        matches!(
            outcome,
            DiffOutcome::TooLarge {
                old_size: Some(o),
                new_size: Some(n),
                lines: None,
                forcible: true,
            } if o == size(0xff) && n == size(0xfe)
        ),
        "{outcome:?}"
    );
    assert!(!f.cat_file_runs().is_empty(), "the sizes were asked for");
    assert!(!f.content_read(), "no content was read");
}

#[test]
fn a_final_binary_count_answers_binary_from_the_sizes_without_reading_even_when_forced() {
    let f = fake("fd-binary-hint", "cat-serve");
    let w = f.harness();
    let request = FileRequest {
        force: true,
        ..modified(made_up(0xff), made_up(0x02), LineCounts::Binary)
    };
    let outcome = w.diff(request);
    assert!(
        matches!(
            outcome,
            DiffOutcome::Binary { old_size: Some(o), new_size: Some(n) }
                if o == size(0xff) && n == size(0x02)
        ),
        "{outcome:?}"
    );
    assert!(!f.content_read(), "no content was read");
}

#[test]
fn pending_counts_look_at_the_content_to_tell_binary() {
    let f = fake("fd-binary-sniff", "cat-serve");
    let w = f.harness();
    let outcome = w.diff(modified(made_up(0x01), made_up(0x02), LineCounts::Pending));
    assert!(
        matches!(
            outcome,
            DiffOutcome::Binary { old_size: Some(o), new_size: Some(n) }
                if o == size(1) && n == size(2)
        ),
        "{outcome:?}"
    );
}

#[test]
fn load_anyway_reads_past_the_byte_limit() {
    let f = fake("fd-forced", "cat-serve");
    let w = f.harness();
    let request = FileRequest {
        force: true,
        ..modified(made_up(0xff), made_up(0xfe), text_counts())
    };
    let DiffOutcome::Text(text) = w.diff(request) else {
        panic!("not text")
    };
    assert_eq!(text.old.len() as u64, size(0xff));
    assert_eq!(text.new.len() as u64, size(0xfe));
}

#[test]
fn a_content_size_other_than_the_checked_size_fails() {
    let f = fake("fd-size-mismatch", "cat-size-mismatch");
    let w = f.harness();
    let outcome = w.diff(modified(made_up(0x01), made_up(0x02), text_counts()));
    let DiffOutcome::Failed(Error::MalformedOutput { detail, .. }) = &outcome else {
        panic!("{outcome:?}")
    };
    assert!(
        detail.contains("16384") && detail.contains("16389"),
        "{detail}"
    );
}

#[test]
fn a_blob_missing_from_the_repository_is_missing() {
    let f = fake("fd-missing", "cat-serve");
    let w = f.harness();
    let outcome = w.diff(modified(made_up(0x01), made_up(0xee), text_counts()));
    assert!(matches!(outcome, DiffOutcome::Missing), "{outcome:?}");
}

// ---- own slot: file work never holds up or cancels commit details ------------------------------

impl Fake {
    fn set_mode(&self, mode: &str) {
        std::fs::write(self.bin.join("mode.txt"), mode).unwrap();
    }

    fn heartbeat(&self) -> PathBuf {
        self.bin.join("heartbeat")
    }
}

impl Harness {
    /// The next details event of `generation` within `limit`, dropping others.
    fn details_of(
        &self,
        generation: Generation,
        limit: Duration,
    ) -> Option<gitmedussa_core::DetailsReply> {
        let deadline = std::time::Instant::now() + limit;
        loop {
            let left = deadline.checked_duration_since(std::time::Instant::now())?;
            match self._details.recv_timeout(left) {
                Ok(event) if event.generation == generation => return Some(event.reply),
                Ok(_) => {}
                Err(_) => return None,
            }
        }
    }

    /// The next file event within `limit`.
    fn file_within(&self, limit: Duration) -> Option<FileEvent> {
        self.files.recv_timeout(limit).ok()
    }
}

/// Whether a heartbeat file is still being written: waits for its content to change. A process
/// that was stopped never changes it, so only that takes the whole wait; a busy machine that is
/// slow to let a live one beat does not fail the test.
fn still_beating(file: &Path) -> bool {
    let read = || {
        std::fs::read_to_string(file)
            .ok()
            .filter(|beat| !beat.is_empty())
    };
    let start = std::time::Instant::now();
    let mut first = read();
    while start.elapsed() < WAIT {
        std::thread::sleep(Duration::from_millis(20));
        match (&first, read()) {
            (None, now) => first = now,
            (Some(before), Some(now)) if *before != now => return true,
            _ => {}
        }
    }
    false
}

/// For an answer that has to come while another run hangs: waiting for that run would take the
/// fake's whole life (45 s), so this fails on it, and a busy machine does not (3 s was not sure to
/// be enough).
const PROMPT: Duration = WAIT;

fn binary_request(r: &Repo) -> FileRequest {
    modified(
        r.blob(r.c1, "a.txt"),
        r.blob(r.c2, "a.txt"),
        LineCounts::Binary,
    )
}

#[test]
fn a_file_request_is_answered_while_the_counts_run_and_does_not_stop_them() {
    let f = fake("fd-counts", "counts-hang");
    std::fs::write(
        f.bin.join("log.bin"),
        format!(
            ":100644 100644 {} {} M\0a.txt\0",
            "a".repeat(40),
            "b".repeat(40)
        ),
    )
    .unwrap();
    let w = f.harness();
    let details = w.worker.request(gitmedussa_core::DetailsRequest {
        commit: f.r.c2,
        first_parent: Some(f.r.c1),
    });
    // The list arrives; the counts run hangs.
    loop {
        let reply = w
            .details_of(details, WAIT)
            .expect("the list arrives before the counts");
        if matches!(reply, gitmedussa_core::DetailsReply::Files(_)) {
            break;
        }
    }
    wait_for_file(&f.heartbeat());
    let request = modified(
        f.r.blob(f.r.c1, "a.txt"),
        f.r.blob(f.r.c2, "a.txt"),
        LineCounts::Pending,
    );
    let generation = w.worker.request_file(request);
    let event = w
        .file_within(PROMPT)
        .expect("the file is answered while the counts are pending");
    assert_eq!(event.generation, generation);
    assert!(matches!(event.reply, FileReply::Diff(DiffOutcome::Text(_))));
    assert!(
        still_beating(&f.heartbeat()),
        "the counts run was not cancelled"
    );
    assert_eq!(
        w.worker.generation(),
        details,
        "the details were not superseded"
    );
}

#[test]
fn a_newer_file_request_gets_past_an_older_one_that_hangs() {
    let f = fake("fd-file-hang", "cat-hang-once");
    let w = f.harness();
    let older = w.worker.request_file(binary_request(&f.r));
    wait_for_file(&f.heartbeat());
    stalled();
    f.set_mode("pass");
    let newer = w.worker.request_file(binary_request(&f.r));
    let event = w
        .file_within(PROMPT)
        .expect("the newer file request is answered");
    assert_eq!(
        event.generation, newer,
        "nothing of the older one: {event:?}"
    );
    assert!(older < newer);
    assert!(w.quiet_for(300));
    assert!(heartbeat_stops(&f.heartbeat()), "the hung read was stopped");
}

#[test]
fn a_new_commit_selection_gets_its_details_past_a_hung_file_read_and_supersedes_it() {
    let f = fake("fd-select-hang", "cat-hang-once");
    let w = f.harness();
    let file = w.worker.request_file(binary_request(&f.r));
    wait_for_file(&f.heartbeat());
    stalled();
    f.set_mode("pass");
    let start = std::time::Instant::now();
    let details = w.worker.request(gitmedussa_core::DetailsRequest {
        commit: f.r.c2,
        first_parent: Some(f.r.c1),
    });
    let reply = w
        .details_of(details, PROMPT)
        .expect("the details arrive while the file read hangs");
    assert!(
        matches!(reply, gitmedussa_core::DetailsReply::Commit(Ok(_))),
        "{reply:?}"
    );
    eprintln!("details after {:?} with a hung file read", start.elapsed());
    assert!(w.worker.file_generation() > file, "the file slot moved on");
    assert!(w.quiet_for(300), "no reply of the superseded file request");
    assert!(heartbeat_stops(&f.heartbeat()), "the hung read was stopped");
}

#[test]
fn an_md5_stream_in_flight_does_not_hold_up_commit_details_and_is_dropped_with_its_file() {
    let f = fake("fd-md5-hang", "pass");
    let w = f.harness();
    let file = w.worker.request_file(binary_request(&f.r));
    assert!(matches!(w.outcome(file), DiffOutcome::Binary { .. }));
    // The content process starts now, for the MD5, and hangs half way through the blob.
    f.set_mode("cat-hang-mid-body");
    w.worker.request_md5(f.r.blob(f.r.c2, "big.txt"));
    wait_for_file(&f.heartbeat());
    stalled();
    f.set_mode("pass");
    let details = w.worker.request(gitmedussa_core::DetailsRequest {
        commit: f.r.c2,
        first_parent: Some(f.r.c1),
    });
    let reply = w
        .details_of(details, PROMPT)
        .expect("the details arrive while the MD5 stream hangs");
    assert!(
        matches!(reply, gitmedussa_core::DetailsReply::Commit(Ok(_))),
        "{reply:?}"
    );
    assert!(
        w.quiet_for(300),
        "the MD5 of the superseded file never arrives"
    );
    assert!(
        heartbeat_stops(&f.heartbeat()),
        "the hung stream was stopped"
    );
}

#[test]
fn an_md5_belongs_to_its_file_request_and_a_newer_file_drops_it() {
    let f = fake("fd-md5-newer", "pass");
    let w = f.harness();
    let file = w.worker.request_file(binary_request(&f.r));
    assert!(matches!(w.outcome(file), DiffOutcome::Binary { .. }));
    f.set_mode("cat-hang-mid-body");
    assert_eq!(
        w.worker.request_md5(f.r.blob(f.r.c2, "big.txt")),
        Some(file)
    );
    wait_for_file(&f.heartbeat());
    stalled();
    f.set_mode("pass");
    let newer = w.worker.request_file(binary_request(&f.r));
    let event = w.file_within(PROMPT).expect("the newer file is answered");
    assert_eq!(event.generation, newer, "{event:?}");
    assert!(w.quiet_for(300), "the older file's MD5 never arrives");
    assert!(
        heartbeat_stops(&f.heartbeat()),
        "the hung stream was stopped"
    );
}

// ---- release: the diff is closed ---------------------------------------------------------------

#[test]
fn release_closes_the_file_reader_drops_the_slot_and_a_later_request_works_again() {
    let f = fake("fd-release", "cat-serve");
    let w = f.harness();
    let file = w
        .worker
        .request_file(modified(made_up(0x01), made_up(0x02), text_counts()));
    assert!(matches!(w.outcome(file), DiffOutcome::Text(_)));
    w.worker.request_md5(made_up(0x03));
    assert!(matches!(w.reply(file), FileReply::Md5 { .. }));
    assert!(!f.bin.join("clean-exit").exists());

    let released = w.worker.release_file();
    assert!(released > file);
    assert_eq!(w.worker.file_generation(), released);
    wait_for_file(&f.bin.join("clean-exit"));
    // Nothing of the file is current: an MD5 request is not taken.
    assert_eq!(w.worker.request_md5(made_up(0x03)), None);
    assert!(w.quiet_for(300));

    let again = w.diff(modified(made_up(0x01), made_up(0x02), text_counts()));
    assert!(matches!(again, DiffOutcome::Text(_)));
}

#[test]
fn release_cancels_a_large_read_in_flight() {
    let f = fake("fd-release-hang", "cat-hang-mid-body");
    let w = f.harness();
    // A same-blob request opens no reader; the MD5 then starts the content process, the first
    // `cat-file`, which hangs half way through the 4 MiB blob.
    let md5_file = w
        .worker
        .request_file(modified(made_up(0x01), made_up(0x01), text_counts()));
    assert!(matches!(
        w.outcome(md5_file),
        DiffOutcome::Unchanged(UnchangedReason::SameBlob)
    ));
    w.worker.request_md5(made_up(0xff));
    wait_for_file(&f.heartbeat());
    w.worker.release_file();
    assert!(
        heartbeat_stops(&f.heartbeat()),
        "the read in flight was stopped"
    );
    assert!(w.quiet_for(300), "nothing of it is delivered");
}

/// Waits until a read that hangs counts as stalled: only then does a newer request cancel it
/// (a younger read is healthy and left to finish).
fn stalled() {
    std::thread::sleep(gitmedussa_core::details::STALLED_READ_AFTER + Duration::from_millis(50));
}

#[test]
fn a_burst_of_file_requests_over_small_healthy_reads_starts_no_new_cat_file() {
    let f = fake("fd-file-burst", "pass");
    let w = f.harness();
    let request = modified(
        f.r.blob(f.r.c1, "a.txt"),
        f.r.blob(f.r.c2, "a.txt"),
        LineCounts::Pending,
    );
    let first = w.worker.request_file(request.clone());
    assert!(matches!(w.outcome(first), DiffOutcome::Text(_)));
    assert_eq!(f.cat_file_runs().len(), 2, "a sizes and a content process");
    let mut last = 0;
    for round in 0..4 {
        for _ in 0..50 {
            last = w.worker.request_file(request.clone());
            let start = std::time::Instant::now();
            while start.elapsed() < Duration::from_micros(50 * (round + 1)) {
                std::hint::spin_loop();
            }
        }
    }
    loop {
        let event = w
            .files
            .recv_timeout(WAIT)
            .expect("the last request is answered");
        if event.generation == last {
            break;
        }
    }
    assert_eq!(
        f.cat_file_runs().len(),
        2,
        "no healthy read was killed and restarted"
    );
}

#[test]
fn closing_stops_a_hung_file_read_and_every_thread_ends() {
    let f = fake("fd-drop-hang", "cat-hang-once");
    let (tx, _details) = mpsc::channel();
    let (ftx, files) = mpsc::channel::<FileEvent>();
    let (program, root) = (f.program.clone(), f.r.root.clone());
    let worker = DetailsWorker::with_file_sink(
        move || Git::at(&program).unwrap().open(&root),
        move |event| tx.send(event).is_ok(),
        move |event| ftx.send(event).is_ok(),
    );
    worker.request_file(binary_request(&f.r));
    wait_for_file(&f.heartbeat());
    // Closing does not wait, for the run or for a process to leave. The bound is under the
    // 200 ms an object reader gives its process to leave, and leaves room for a busy machine.
    let start = std::time::Instant::now();
    drop(worker);
    assert!(start.elapsed() < Duration::from_millis(150));
    let deadline = std::time::Instant::now() + WAIT;
    loop {
        match files.recv_timeout(Duration::from_millis(50)) {
            Err(RecvTimeoutError::Disconnected) => break,
            Ok(event) => panic!("nothing is sent after closing: {event:?}"),
            Err(RecvTimeoutError::Timeout) => {}
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the file thread did not end"
        );
    }
    assert!(heartbeat_stops(&f.heartbeat()), "no git is left");
}
