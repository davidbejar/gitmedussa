//! The stashes of a repository in the reftable format (Git 2.45 and newer), which has no reflog
//! file: the history run starts first and waits for its starts; then, only when the common dir
//! holds an entry named `reftable`, one `rev-parse --show-ref-format` run, and only when Git
//! answers `reftable`, one listing run (`git log -g refs/stash`), whose ids go to the history's
//! stdin. A files repository with a planted `reftable` entry costs the format run and is read
//! as the files format: its reflog file is never handed to Git.
//!
//! These tests need a Git that can make a reftable repository. Where it cannot, they fail,
//! unless `GITMEDUSSA_TEST_NO_REFTABLE=1` says that is expected on this machine: then they print
//! why they are skipped.
mod load_support;
mod support;

use std::path::{Path, PathBuf};

use gitmedussa_core::*;
use load_support::*;
use support::*;

/// A wait the tests never reach.
const PATIENT: std::time::Duration = std::time::Duration::from_secs(120);

fn patient() -> LoadOptions {
    LoadOptions {
        stash_wait: PATIENT,
        ..LoadOptions::default()
    }
}

/// Whether this Git can make a reftable repository; see the head of this file.
fn reftable_or_skip(what: &str) -> bool {
    let dir = TempDir::new("reftable-probe");
    if git_lenient(dir.path(), ["init", "-q", "--ref-format=reftable", "probe"]).0 {
        return true;
    }
    assert!(
        std::env::var_os("GITMEDUSSA_TEST_NO_REFTABLE").is_some_and(|v| v == "1"),
        "{what}: this Git cannot make a reftable repository; set GITMEDUSSA_TEST_NO_REFTABLE=1 \
         to skip the reftable tests on this machine"
    );
    eprintln!("skipped: {what}: this Git cannot make a reftable repository");
    false
}

fn rev(root: &Path, spec: &str) -> ObjectId {
    ObjectId::from_hex(&git(root, ["rev-parse", spec])).unwrap()
}

/// A repository in `format` with two commits on `main` and three stashes, oldest first: a plain
/// one, one with untracked files, one with a message.
fn with_stashes(dir: &TempDir, format: &str) -> PathBuf {
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q", &format!("--ref-format={format}")]);
    std::fs::write(root.join("a.txt"), "one\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "first"]);
    std::fs::write(root.join("a.txt"), "two\n").unwrap();
    git(&root, ["commit", "-q", "-am", "second"]);
    std::fs::write(root.join("a.txt"), "plain\n").unwrap();
    git(&root, ["stash", "push", "-q"]);
    std::fs::write(root.join("a.txt"), "untracked\n").unwrap();
    std::fs::write(root.join("new.txt"), "new\n").unwrap();
    git(&root, ["stash", "push", "-q", "-u"]);
    std::fs::write(root.join("a.txt"), "message\n").unwrap();
    git(&root, ["stash", "push", "-q", "-m", "with a message"]);
    root
}

fn listed(root: &Path) -> Vec<Stash> {
    list_stashes(&Git::start(None).unwrap().open(root).unwrap()).unwrap()
}

fn parents_of(l: &Load, id: ObjectId) -> Option<Vec<ObjectId>> {
    (0..l.store.row_count())
        .map(|row| l.store.commit(row).unwrap())
        .find(|c| c.id == id)
        .map(|c| c.parents.to_vec())
}

/// A fake `git` that runs the real one and records every run.
fn recording(dir: &TempDir) -> PathBuf {
    let program = install_fake_git(
        &dir.path().join("proxy"),
        &format!("proxy\n{}\nrecord\n", system_git().display()),
    );
    warm_up(&program);
    program
}

/// The arguments of each run the recording `git` saw, in the order they started.
fn runs(dir: &TempDir) -> Vec<Vec<String>> {
    let text = std::fs::read_to_string(dir.path().join("proxy").join("record.txt")).unwrap();
    text.split("--run--\n")
        .skip(1)
        .map(|run| {
            run.split("--env--\n")
                .next()
                .unwrap()
                .lines()
                .map(str::to_string)
                .collect()
        })
        .collect()
}

fn kind(run: &[String]) -> &'static str {
    let has = |word: &str| run.iter().any(|a| a == word);
    if has("--branches") {
        "history"
    } else if has("-g") {
        "listing"
    } else if has("--show-ref-format") {
        "format"
    } else if has("for-each-ref") {
        "refs"
    } else if has("rev-parse") {
        "open"
    } else if has("--version") {
        "version"
    } else {
        "other"
    }
}

fn kinds(dir: &TempDir) -> Vec<&'static str> {
    runs(dir).iter().map(|run| kind(run)).collect()
}

#[test]
fn a_reftable_repository_shows_the_stashes_git_lists() {
    if !reftable_or_skip("the stashes of a reftable repository") {
        return;
    }
    let dir = TempDir::new("reftable-stashes");
    let root = with_stashes(&dir, "reftable");
    let l = load(&root, patient());
    assert_eq!(l.stashes_unresolved(), Some(false));
    assert_eq!(l.stashes(), Some(&listed(&root)), "{:?}", l.shape());
    assert_eq!(l.total(), Some(5), "two commits and three stash rows");
    for n in 0..3 {
        let stash = rev(&root, &format!("stash@{{{n}}}"));
        assert_eq!(parents_of(&l, stash), Some(vec![rev(&root, "HEAD")]));
        assert_eq!(
            parents_of(&l, rev(&root, &format!("stash@{{{n}}}^2"))),
            None
        );
    }
    assert_eq!(parents_of(&l, rev(&root, "stash@{1}^3")), None);
}

#[test]
fn a_reftable_repository_without_stashes_loads_its_history() {
    if !reftable_or_skip("a reftable repository without stashes") {
        return;
    }
    let dir = TempDir::new("reftable-none");
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q", "--ref-format=reftable"]);
    std::fs::write(root.join("a.txt"), "one\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "first"]);
    let l = load(&root, patient());
    assert_eq!(l.total(), Some(1), "{:?}", l.shape());
    assert_eq!(l.stashes_unresolved(), Some(false));
    assert!(l.stashes().is_none());
}

/// The history starts first; the format run and the listing come after it, once each, the
/// format first.
#[test]
fn the_history_starts_before_the_format_and_the_listing() {
    if !reftable_or_skip("the runs of a reftable load") {
        return;
    }
    let dir = TempDir::new("reftable-runs");
    let root = with_stashes(&dir, "reftable");
    let options = LoadOptions {
        git: Some(recording(&dir)),
        ..patient()
    };
    let l = load(&root, options);
    assert_eq!(l.stashes().map(Vec::len), Some(3), "{:?}", l.shape());
    let all = kinds(&dir);
    assert!(!all.contains(&"other"), "{:?}", runs(&dir));
    let at = |what: &str| {
        let found: Vec<usize> = (0..all.len()).filter(|&i| all[i] == what).collect();
        assert_eq!(found.len(), 1, "one {what} run: {all:?}");
        found[0]
    };
    let (history, format, listing) = (at("history"), at("format"), at("listing"));
    assert!(history < format && format < listing, "{all:?}");
    for run in &all[..history] {
        assert!(matches!(*run, "version" | "open"), "{all:?}");
    }
    let history_run = &runs(&dir)[history];
    assert!(
        history_run.iter().any(|a| a == "--stdin"),
        "{history_run:?}"
    );
}

/// A files repository with an entry named `reftable` planted in its git dir: Git says it is the
/// files format, so its reflog file is read as always, and Git never lists the stashes.
#[test]
fn a_planted_reftable_folder_in_a_files_repository_is_read_as_files() {
    let dir = TempDir::new("reftable-planted");
    let root = with_stashes(&dir, "files");
    std::fs::create_dir(root.join(".git").join("reftable")).unwrap();
    let options = LoadOptions {
        git: Some(recording(&dir)),
        ..patient()
    };
    let l = load(&root, options);
    assert_eq!(l.stashes_unresolved(), Some(false));
    assert_eq!(l.stashes(), Some(&listed(&root)), "{:?}", l.shape());
    let all = kinds(&dir);
    assert_eq!(all.iter().filter(|k| **k == "format").count(), 1, "{all:?}");
    assert!(!all.contains(&"listing"), "{all:?}");
}

/// The same with a pipe where the reflog file should be: the load is not stuck on it, shows no
/// stash rows, and no run of Git reads the stashes (Git would block on the pipe).
#[cfg(unix)]
#[test]
fn a_planted_reftable_folder_and_a_pipe_never_reach_a_listing() {
    let dir = TempDir::new("reftable-planted-pipe");
    let root = with_stashes(&dir, "files");
    std::fs::create_dir(root.join(".git").join("reftable")).unwrap();
    let file = root.join(".git/logs/refs/stash");
    std::fs::remove_file(&file).unwrap();
    let made = std::process::Command::new("mkfifo")
        .arg(&file)
        .status()
        .unwrap();
    assert!(made.success());
    // A reader stuck on the pipe gets its end of file after the bound, so that a load that hangs
    // on it leaves nothing behind.
    let pipe = file.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(33));
        let _ = std::fs::OpenOptions::new().write(true).open(pipe);
    });
    let options = LoadOptions {
        git: Some(recording(&dir)),
        ..patient()
    };
    let root_in = root.clone();
    let l = within(
        30,
        "a load with a planted reftable folder and a pipe",
        move || load(&root_in, options),
    );
    assert_eq!(l.total(), Some(2), "{:?}", l.shape());
    assert!(l.stashes().is_none());
    assert!(!kinds(&dir).contains(&"listing"), "{:?}", runs(&dir));
}

/// The record a refresh compares, in a reftable repository: Git's own numbers.
#[test]
fn the_record_of_a_reftable_repository_is_what_git_lists() {
    if !reftable_or_skip("the record of a reftable repository") {
        return;
    }
    let dir = TempDir::new("reftable-record");
    let root = with_stashes(&dir, "reftable");
    let repo = Git::start(None).unwrap().open(&root).unwrap();
    let mut record = read_stash_record(&repo).unwrap();
    record.sort_by_key(|entry| entry.1);
    let expected: Vec<(ObjectId, usize)> = listed(&root).iter().map(|s| (s.id, s.index)).collect();
    assert_eq!(record, expected);
}
