//! Stopping the later run while it still waits for its ancestor check: `start_later_with` registers
//! the `git merge-base` it starts with a cancel the caller made, so a cancel from another thread
//! ends the wait and kills that process. The fake `git` makes `merge-base` hang and beat a file.
mod load_support;
mod support;

use std::time::{Duration, Instant};

use gitmedussa_core::{Error, FileLogCancel, FileLogRun, Git, LaterCommitsRequest, ObjectId};
use load_support::*;
use support::*;

struct Setup {
    _dir: TempDir,
    fake: std::path::PathBuf,
    repo: gitmedussa_core::Repository,
    request: LaterCommitsRequest,
}

fn setup(label: &str, mode: &str) -> Setup {
    let dir = TempDir::new(label);
    let folder = make_repo(&dir.path().join("repo"), 2);
    let head = ObjectId::from_hex(&git(&folder, ["rev-parse", "HEAD"])).unwrap();
    let start = ObjectId::from_hex(&git(&folder, ["rev-parse", "HEAD~1"])).unwrap();
    let fake = install_fake(&dir.path().join("bin"), mode, b"");
    let repo = Git::start(Some(&fake)).unwrap().open(&folder).unwrap();
    Setup {
        _dir: dir,
        fake,
        repo,
        request: LaterCommitsRequest {
            start,
            head,
            path: b"f.txt".to_vec(),
        },
    }
}

fn heartbeat(fake: &std::path::Path) -> std::path::PathBuf {
    fake.parent().unwrap().join("heartbeat")
}

#[test]
fn a_cancel_during_the_ancestor_check_ends_the_wait_and_kills_the_process() {
    let s = setup("later-cancel-check", "merge-base-hang");
    let cancel = FileLogCancel::new();
    let (repo, request, from_thread) = (s.repo.clone(), s.request.clone(), cancel.clone());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(FileLogRun::start_later_with(&repo, &request, &from_thread).map(|_| ()));
    });
    wait_for_file(&heartbeat(&s.fake));
    let at = Instant::now();
    cancel.cancel();
    let result = rx
        // A safety net under the fake's life (45 s); how prompt the cancel is, is asserted below.
        .recv_timeout(Duration::from_secs(30))
        .expect("the wait ended");
    assert!(matches!(result, Err(Error::Cancelled { .. })), "{result:?}");
    assert!(at.elapsed() < Duration::from_secs(5), "{:?}", at.elapsed());
    assert!(
        heartbeat_stops(&heartbeat(&s.fake)),
        "the merge-base was killed"
    );
}

#[test]
fn a_cancel_made_before_the_start_starts_nothing() {
    let s = setup("later-cancel-before", "merge-base-hang");
    // A process that was started and killed at once would leave no mark (it may be killed before
    // its first beat). So the program is taken away after the repository was opened: a start
    // would fail to spawn, and the result would be an I/O error, not `Cancelled`.
    std::fs::remove_file(&s.fake).unwrap();
    let cancel = FileLogCancel::new();
    cancel.cancel();
    let result = FileLogRun::start_later_with(&s.repo, &s.request, &cancel);
    assert!(matches!(result, Err(Error::Cancelled { .. })), "{result:?}");
    assert!(!heartbeat(&s.fake).exists(), "no process was started");
}

#[test]
fn the_callers_cancel_stops_the_later_log_once_it_runs() {
    // The check passes (the real answer), then the log hangs: the caller's cancel must be the one
    // that stops it, not a cancel the run made for itself.
    let s = setup("later-cancel-log", "log-hang");
    let cancel = FileLogCancel::new();
    let run = FileLogRun::start_later_with(&s.repo, &s.request, &cancel)
        .unwrap()
        .expect("an ancestor");
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(run.collect_with(|_| true));
    });
    wait_for_file(&heartbeat(&s.fake));
    let at = Instant::now();
    cancel.cancel();
    let result = rx
        .recv_timeout(Duration::from_secs(30))
        .expect("the run ended");
    assert!(matches!(result, Err(Error::Cancelled { .. })), "{result:?}");
    assert!(at.elapsed() < Duration::from_secs(5), "{:?}", at.elapsed());
    assert!(heartbeat_stops(&heartbeat(&s.fake)), "the log was killed");
}

#[test]
fn a_failing_ancestor_check_is_an_error_not_an_answer() {
    // An unknown start id makes `git merge-base --is-ancestor` exit 128: neither "no" (which would
    // hide the later line for good) nor "yes".
    let mut s = setup("later-check-fails", "pass");
    s.request.start = ObjectId::from_bytes([0xab; 20]);
    let result = FileLogRun::start_later_with(&s.repo, &s.request, &FileLogCancel::new());
    assert!(matches!(result, Err(Error::GitFailed { .. })), "{result:?}");
}

#[test]
fn without_a_cancel_the_later_run_starts_as_before() {
    // The real Git answers the ancestor check: HEAD~1 is an ancestor of HEAD.
    let s = setup("later-cancel-none", "pass");
    let run = FileLogRun::start_later_with(&s.repo, &s.request, &FileLogCancel::new())
        .unwrap()
        .expect("an ancestor");
    assert_eq!(
        run.collect_with(|_| true).unwrap(),
        0,
        "f.txt is not in the repository"
    );
    let again = FileLogRun::start_later(&s.repo, &s.request).unwrap();
    assert!(again.is_some());
}
