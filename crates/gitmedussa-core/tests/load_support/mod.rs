//! Helpers for the commit loader's integration tests.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use gitmedussa_core::*;

/// How long a test waits for the next event before it fails.
pub const WAIT: Duration = Duration::from_secs(30);

/// What one event was, with a batch reduced to its size.
#[derive(Clone, Debug, PartialEq)]
pub enum Ev {
    Opened(RepositoryInfo),
    Batch(usize),
    Refs(Vec<GitRef>),
    Stashes(Vec<Stash>),
    Finished(RowIndex, bool),
    Failed(Error),
}

/// Everything one load sent, in order, and the store a model would have built from it.
pub struct Load {
    pub events: Vec<Ev>,
    pub store: CommitTable,
}

impl Load {
    pub fn failure(&self) -> Option<&Error> {
        match self.events.last() {
            Some(Ev::Failed(e)) => Some(e),
            _ => None,
        }
    }

    pub fn total(&self) -> Option<RowIndex> {
        match self.events.last() {
            Some(Ev::Finished(n, _)) => Some(*n),
            _ => None,
        }
    }

    /// What the end event said about the stashes: `Some(true)` when the load left them
    /// unresolved, `None` when the load did not finish.
    pub fn stashes_unresolved(&self) -> Option<bool> {
        match self.events.last() {
            Some(Ev::Finished(_, unresolved)) => Some(*unresolved),
            _ => None,
        }
    }

    pub fn batch_sizes(&self) -> Vec<usize> {
        self.events
            .iter()
            .filter_map(|e| match e {
                Ev::Batch(n) => Some(*n),
                _ => None,
            })
            .collect()
    }

    pub fn opened(&self) -> Option<&RepositoryInfo> {
        self.events.iter().find_map(|e| match e {
            Ev::Opened(i) => Some(i),
            _ => None,
        })
    }

    /// The stashes as announced last (the load may announce a growing list more than once).
    pub fn stashes(&self) -> Option<&Vec<Stash>> {
        self.events.iter().rev().find_map(|e| match e {
            Ev::Stashes(s) => Some(s),
            _ => None,
        })
    }

    /// The ids of the rows, top to bottom.
    pub fn row_ids(&self) -> Vec<ObjectId> {
        (0..self.store.row_count())
            .map(|row| self.store.commit(row).unwrap().id)
            .collect()
    }

    pub fn refs(&self) -> Vec<&Vec<GitRef>> {
        self.events
            .iter()
            .filter_map(|e| match e {
                Ev::Refs(r) => Some(r),
                _ => None,
            })
            .collect()
    }

    /// One word per event: "opened", "commits", "refs", "finished", "failed".
    pub fn shape(&self) -> Vec<&'static str> {
        self.events
            .iter()
            .map(|e| match e {
                Ev::Opened(_) => "opened",
                Ev::Batch(_) => "commits",
                Ev::Refs(_) => "refs",
                Ev::Stashes(_) => "stashes",
                Ev::Finished(..) => "finished",
                Ev::Failed(_) => "failed",
            })
            .collect()
    }
}

/// Starts a load whose sink sends into a channel.
pub fn start(
    folder: &Path,
    options: LoadOptions,
) -> (LoadHandle, Receiver<LoadEvent<CommitBatch>>) {
    let (tx, rx) = mpsc::channel();
    let handle = start_load(folder, options, move |ev| tx.send(ev).is_ok()).expect("start thread");
    (handle, rx)
}

/// Runs a load to its last event, handling the events as the graph view's model does.
pub fn load(folder: &Path, options: LoadOptions) -> Load {
    load_seeing(folder, options, |_| {})
}

/// Like [`load`]; `seen` is called with each event as it arrives, before it is handled. For a
/// test that has to do something once a given event has come (and not on a clock).
pub fn load_seeing(
    folder: &Path,
    options: LoadOptions,
    mut seen: impl FnMut(&LoadEvent<CommitBatch>),
) -> Load {
    let (handle, rx) = start(folder, options);
    let mut events = Vec::new();
    let mut store = CommitTable::new();
    loop {
        let ev = rx.recv_timeout(WAIT).unwrap_or_else(|e| {
            panic!("no event from the load for {WAIT:?} ({e}): a run of Git is waiting for input, or the load hangs")
        });
        seen(&ev);
        match ev {
            LoadEvent::Opened(i) => events.push(Ev::Opened(i)),
            LoadEvent::Commits(b) => {
                let n = b.len();
                assert_eq!(store.append(b).len(), n);
                events.push(Ev::Batch(n));
            }
            LoadEvent::RefsKnown(r) => {
                store.set_refs(r.clone());
                events.push(Ev::Refs(r));
            }
            LoadEvent::StashesKnown(s) => events.push(Ev::Stashes(s)),
            LoadEvent::Finished {
                total,
                stashes_unresolved,
            } => {
                assert_eq!(store.row_count(), total);
                events.push(Ev::Finished(total, stashes_unresolved));
                break;
            }
            LoadEvent::Failed(e) => {
                events.push(Ev::Failed(e));
                break;
            }
        }
    }
    handle.join();
    assert!(rx.try_recv().is_err(), "nothing follows the last event");
    Load { events, store }
}

/// The fake loader `git` (an example target, built by `cargo test -p gitmedussa-core`).
pub fn fake_log_git_build() -> PathBuf {
    let exe = std::env::current_exe().expect("current_exe");
    let name = if cfg!(windows) {
        "fake-log-git.exe"
    } else {
        "fake-log-git"
    };
    exe.ancestors()
        .map(|dir| dir.join("examples").join(name))
        .find(|path| path.is_file())
        .unwrap_or_else(|| panic!("no examples/{name}: run `cargo test -p gitmedussa-core`"))
}

/// Installs the fake `git` into `dir` with a mode (first line mode, second its parameter) and the
/// bytes `log` replays; returns its path.
pub fn install_fake(dir: &Path, mode: &str, log: &[u8]) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let name = if cfg!(windows) { "git.exe" } else { "git" };
    let target = dir.join(name);
    // A new file every time: see `install_fake_git` in `tests/support/mod.rs`.
    #[cfg(unix)]
    let _ = std::fs::remove_file(&target);
    std::fs::copy(fake_log_git_build(), &target).expect("copy the fake git");
    std::fs::write(dir.join("mode.txt"), mode).unwrap();
    std::fs::write(dir.join("log.bin"), log).unwrap();
    let real = gitmedussa_core::find_git(None).expect("tests need git on PATH");
    std::fs::write(dir.join("real-git.txt"), real.to_string_lossy().as_bytes()).unwrap();
    target
}

/// One `git log` record as the loader reads it.
pub fn record(
    id: &str,
    parents: &str,
    date: &str,
    name: &[u8],
    email: &[u8],
    subject: &[u8],
) -> Vec<u8> {
    let mut out = Vec::new();
    for part in [
        id.as_bytes(),
        parents.as_bytes(),
        date.as_bytes(),
        name,
        email,
        subject,
    ] {
        out.extend_from_slice(part);
        out.push(0);
    }
    out
}

/// A 40-digit id made of one digit.
pub fn id(digit: char) -> String {
    digit.to_string().repeat(40)
}

pub fn options_with(git: &Path) -> LoadOptions {
    LoadOptions {
        git: Some(git.to_path_buf()),
        ..LoadOptions::default()
    }
}
