//! The hook a session runs when its load has opened the repository: where the window starts the
//! repository's watcher, before the first read of the history.

mod common;
#[path = "uncommitted_common/mod.rs"]
mod uncommitted_common;
#[path = "common/visual.rs"]
mod visual;

use common::*;
use gitmedussa::{LoadStatus, Session};
use gitmedussa_core::{CommitGraph, CommitRows, LoadEvent, LoadOptions, RepositoryInfo};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Seen = Arc<Mutex<Vec<RepositoryInfo>>>;

fn recorder() -> (Seen, gitmedussa::OpenedHook) {
    let seen: Seen = Arc::default();
    let into = Arc::clone(&seen);
    (
        seen,
        Box::new(move |info| into.lock().unwrap().push(info.clone())),
    )
}

#[test]
fn a_hook_set_before_the_repository_is_opened_runs_once_with_what_was_found() {
    let (tx, mut session) = Session::injected();
    let (seen, hook) = recorder();
    session.on_opened(hook);
    assert!(seen.lock().unwrap().is_empty());
    tx.unbounded_send(LoadEvent::Opened(info(true, CommitGraph::Single)))
        .unwrap();
    session.drain_now();
    assert_eq!(*seen.lock().unwrap(), vec![info(true, CommitGraph::Single)]);
}

#[test]
fn a_hook_set_after_the_repository_was_opened_runs_at_once() {
    let (tx, mut session) = Session::injected();
    tx.unbounded_send(LoadEvent::Opened(info(false, CommitGraph::Single)))
        .unwrap();
    session.drain_now();
    let (seen, hook) = recorder();
    session.on_opened(hook);
    assert_eq!(seen.lock().unwrap().len(), 1);
}

#[test]
fn the_hook_of_a_real_load_runs_before_the_history_is_read() {
    let repo = uncommitted_common::base("opened-hook");
    let root = repo.root.clone();
    let mut session = Session::start(&repo.root, LoadOptions::default());
    // The hook makes a commit: it is in the history only if the log started after the hook.
    session.on_opened(Box::new(move |_| {
        uncommitted_common::git(
            &root,
            &["commit", "-q", "--allow-empty", "-m", "made by the hook"],
        );
    }));
    let deadline = Instant::now() + Duration::from_secs(120);
    while session.is_open() && Instant::now() < deadline {
        session.drain_now();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(matches!(session.status(), LoadStatus::Finished { .. }));
    assert_eq!(session.store().row_count(), 2);
    assert_eq!(
        session.store().commit(0).map(|c| c.subject.to_string()),
        Some("made by the hook".to_string())
    );
}
