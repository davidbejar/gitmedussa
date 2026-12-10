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
/// format first. A run writes its record a moment after it was started, so the format run and
/// the listing wait for the history to have started and to be recorded (`history-first`), and
/// fail without it: a load that listed before it started the history fails here.
#[test]
fn the_history_starts_before_the_format_and_the_listing() {
    if !reftable_or_skip("the runs of a reftable load") {
        return;
    }
    let dir = TempDir::new("reftable-runs");
    let root = with_stashes(&dir, "reftable");
    let program = install_fake_git(
        &dir.path().join("proxy"),
        &format!("proxy\n{}\nrecord\nhistory-first\n", system_git().display()),
    );
    warm_up(&program);
    let options = LoadOptions {
        git: Some(program),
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
        assert!(matches!(*run, "version" | "open" | "refs"), "{all:?}");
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

/// Opens the pipe at its path for writing when dropped, without waiting for a reader, as long as
/// someone opens it to read: a run of Git stuck reading it gets its end of file and ends (Git
/// opens a reflog more than once), also when the test fails or times out.
#[cfg(unix)]
struct Unblock(PathBuf);

#[cfg(unix)]
impl Drop for Unblock {
    fn drop(&mut self) {
        use std::os::unix::fs::OpenOptionsExt;
        #[cfg(any(target_os = "macos", target_os = "ios", target_os = "freebsd"))]
        const O_NONBLOCK: i32 = 0x0004;
        #[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "freebsd")))]
        const O_NONBLOCK: i32 = 0o4000;
        // The open fails when nobody reads the pipe; nobody for 300 ms in a row: done.
        let (mut quiet, start) = (0, std::time::Instant::now());
        while quiet < 15 && start.elapsed() < std::time::Duration::from_secs(20) {
            let opened = std::fs::OpenOptions::new()
                .write(true)
                .custom_flags(O_NONBLOCK)
                .open(&self.0);
            quiet = if opened.is_ok() { 0 } else { quiet + 1 };
            drop(opened);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
}

/// A files repository with three stashes, a planted `reftable` folder, and a pipe where the
/// reflog file should be; and the guard that unblocks a reader of the pipe.
#[cfg(unix)]
fn planted_with_a_pipe(dir: &TempDir) -> (PathBuf, Unblock) {
    let root = with_stashes(dir, "files");
    std::fs::create_dir(root.join(".git").join("reftable")).unwrap();
    let file = root.join(".git/logs/refs/stash");
    std::fs::remove_file(&file).unwrap();
    let made = std::process::Command::new("mkfifo")
        .arg(&file)
        .status()
        .unwrap();
    assert!(made.success());
    (root, Unblock(file))
}

/// The same with a pipe where the reflog file should be: the load is not stuck on it, shows no
/// stash rows, and no run of Git reads the stashes (Git would block on the pipe).
#[cfg(unix)]
#[test]
fn a_planted_reftable_folder_and_a_pipe_never_reach_a_listing() {
    let dir = TempDir::new("reftable-planted-pipe");
    let (root, _unblock) = planted_with_a_pipe(&dir);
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

/// The same for the record a refresh reads, in both origins: one format run each, no listing,
/// no stashes, and nothing stuck on the pipe.
#[cfg(unix)]
#[test]
fn the_record_of_a_planted_reftable_folder_and_a_pipe_never_reaches_a_listing() {
    let dir = TempDir::new("reftable-planted-pipe-record");
    let (root, _unblock) = planted_with_a_pipe(&dir);
    let program = recording(&dir);
    for origin in [RunOrigin::Refresh, RunOrigin::User] {
        let (root, program) = (root.clone(), program.clone());
        let record = within(30, "the record with a pipe", move || {
            let repo = Git::start(Some(&program))
                .unwrap()
                .open(&root)
                .unwrap()
                .with_origin(origin);
            read_stash_record(&repo).map_err(|e| e.to_string())
        });
        assert_eq!(record, Ok(Vec::new()), "{origin:?}");
    }
    let all = kinds(&dir);
    assert!(!all.contains(&"listing"), "{:?}", runs(&dir));
    assert_eq!(all.iter().filter(|k| **k == "format").count(), 2, "{all:?}");
}

/// A format run that fails is the files format for the record too: a files repository with a
/// planted `reftable` folder keeps its stashes.
#[test]
fn the_record_of_a_failed_format_run_is_read_from_the_reflog_file() {
    let dir = TempDir::new("reftable-record-format-fails");
    let root = with_stashes(&dir, "files");
    std::fs::create_dir(root.join(".git").join("reftable")).unwrap();
    let program = proxy(&dir, "record\nfail-format");
    let repo = Git::start(Some(&program)).unwrap().open(&root).unwrap();
    let mut record = read_stash_record(&repo).map_err(|e| e.to_string()).unwrap();
    record.sort_by_key(|entry| entry.1);
    let expected: Vec<(ObjectId, usize)> = listed(&root).iter().map(|s| (s.id, s.index)).collect();
    assert_eq!(record, expected);
    let all = kinds(&dir);
    assert_eq!(all.iter().filter(|k| **k == "format").count(), 1, "{all:?}");
    assert!(!all.contains(&"listing"), "{all:?}");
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

// ---- the waiting history in repositories that are not healthy ---------------------------------

/// Removes the loose object of `id`, so that what names it names a missing object.
fn remove_object(root: &Path, id: ObjectId) {
    let hex = id.to_string();
    let path = root.join(".git/objects").join(&hex[..2]).join(&hex[2..]);
    let mut permissions = std::fs::metadata(&path).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    std::fs::set_permissions(&path, permissions).unwrap();
    std::fs::remove_file(path).unwrap();
}

/// A repository in `format` made by `make` (in its folder, after `git init`).
fn made(dir: &TempDir, name: &str, format: &str, make: fn(&Path)) -> PathBuf {
    let root = dir.path().join(name);
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q", &format!("--ref-format={format}")]);
    make(&root);
    root
}

fn one_commit(root: &Path) {
    std::fs::write(root.join("a.txt"), "one\n").unwrap();
    git(root, ["add", "."]);
    git(root, ["commit", "-q", "-m", "first"]);
}

/// What a load ends with, beyond the ids, which differ between twins.
fn outcome(l: &Load) -> (bool, Option<RowIndex>, Option<bool>, Option<usize>) {
    (
        l.failure().is_some(),
        l.total(),
        l.stashes_unresolved(),
        l.stashes().map(Vec::len),
    )
}

/// The same repository in the files format, in the files format with a planted `reftable`
/// folder, and in the reftable format: the history that waits for its starts (always with
/// `--stdin`, even with no stashes) ends as the plain history ends.
fn twins_end_alike(what: &str, make: fn(&Path)) {
    if !reftable_or_skip(what) {
        return;
    }
    let dir = TempDir::new("reftable-twins");
    let files = made(&dir, "files", "files", make);
    let planted = made(&dir, "planted", "files", make);
    std::fs::create_dir(planted.join(".git").join("reftable")).unwrap();
    let reftable = made(&dir, "reftable", "reftable", make);
    let plain = load(&files, patient());
    assert_eq!(
        outcome(&load(&planted, patient())),
        outcome(&plain),
        "{what}: planted, {:?}",
        plain.shape()
    );
    assert_eq!(
        outcome(&load(&reftable, patient())),
        outcome(&plain),
        "{what}: reftable, {:?}",
        plain.shape()
    );
}

#[test]
fn an_empty_repository_loads_alike_in_both_formats() {
    twins_end_alike("an empty repository", |_| {});
}

#[test]
fn an_unborn_head_beside_a_branch_loads_alike_in_both_formats() {
    twins_end_alike("an unborn head", |root| {
        one_commit(root);
        git(root, ["symbolic-ref", "HEAD", "refs/heads/nothing"]);
    });
}

#[test]
fn a_branch_at_a_missing_object_loads_alike_in_both_formats() {
    twins_end_alike("a branch at a missing object", |root| {
        one_commit(root);
        git(root, ["switch", "-q", "-c", "side"]);
        std::fs::write(root.join("a.txt"), "side\n").unwrap();
        git(root, ["commit", "-q", "-am", "side"]);
        let side = rev(root, "HEAD");
        git(root, ["switch", "-q", "-"]);
        remove_object(root, side);
    });
}

#[test]
fn a_detached_head_at_a_missing_object_loads_alike_in_both_formats() {
    twins_end_alike("a head at a missing object", |root| {
        one_commit(root);
        git(root, ["switch", "-q", "--detach"]);
        std::fs::write(root.join("a.txt"), "detached\n").unwrap();
        git(root, ["commit", "-q", "-am", "detached"]);
        let detached = rev(root, "HEAD");
        remove_object(root, detached);
    });
}

#[test]
fn a_stash_whose_base_is_gone_loads_alike_in_both_formats() {
    twins_end_alike("a stash whose base is gone", |root| {
        one_commit(root);
        git(root, ["switch", "-q", "-c", "side"]);
        std::fs::write(root.join("a.txt"), "side\n").unwrap();
        git(root, ["commit", "-q", "-am", "side"]);
        std::fs::write(root.join("a.txt"), "stashed\n").unwrap();
        git(root, ["stash", "push", "-q"]);
        let side = rev(root, "HEAD");
        git(root, ["switch", "-q", "-"]);
        git(root, ["branch", "-q", "-D", "side"]);
        remove_object(root, side);
    });
}

// ---- a comparison load ------------------------------------------------------------------------

/// A reftable repository with `count` commits on `main` (made with `git fast-import`) and one
/// stash with untracked files.
fn long_reftable(dir: &TempDir, count: usize) -> PathBuf {
    use std::io::Write;
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q", "--ref-format=reftable", "-b", "main"]);
    let mut input = String::new();
    for i in 1..=count {
        input.push_str(&format!(
            "commit refs/heads/main\nmark :{i}\ncommitter T <t@example.com> {} +0000\ndata 2\nc\n",
            1_700_000_000 + i
        ));
        if i > 1 {
            input.push_str(&format!("from :{}\n", i - 1));
        }
        input.push('\n');
    }
    let mut child = std::process::Command::new(system_git())
        .args(["fast-import", "--quiet"])
        .current_dir(&root)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    assert!(child.wait().unwrap().success());
    git(&root, ["reset", "-q", "--hard", "main"]);
    std::fs::write(root.join("new.txt"), "new\n").unwrap();
    git(&root, ["stash", "push", "-q", "-u"]);
    root
}

/// A comparison load (`LoadHandle::set_compare_batches`) of a reftable repository, set before
/// its history has read a row: the batches after the first are cut, and the rows and stashes
/// are those of an ordinary load.
#[test]
fn a_comparison_load_of_a_reftable_repository_gives_the_same_rows_in_small_batches() {
    if !reftable_or_skip("a comparison load") {
        return;
    }
    let dir = TempDir::new("reftable-compare");
    let root = long_reftable(&dir, 1500);
    let ordinary = load(&root, patient());
    assert_eq!(
        ordinary.stashes().map(Vec::len),
        Some(1),
        "{:?}",
        ordinary.shape()
    );
    let (handle, rx) = start(&root, patient());
    handle.set_compare_batches(true);
    let mut store = CommitTable::new();
    let (mut sizes, mut stashes) = (Vec::new(), None);
    loop {
        match rx.recv_timeout(std::time::Duration::from_secs(30)).unwrap() {
            LoadEvent::Commits(batch) => {
                sizes.push(batch.len());
                store.append(batch);
            }
            LoadEvent::StashesKnown(known) => stashes = Some(known),
            LoadEvent::Finished {
                stashes_unresolved, ..
            } => {
                assert!(!stashes_unresolved);
                break;
            }
            LoadEvent::Failed(e) => panic!("{e}"),
            _ => {}
        }
    }
    handle.join();
    assert!(sizes.len() > 2, "{sizes:?}");
    assert!(sizes[1..].iter().all(|&n| n <= COMPARE_BATCH), "{sizes:?}");
    let ids: Vec<ObjectId> = (0..store.row_count())
        .map(|row| store.commit(row).unwrap().id)
        .collect();
    assert_eq!(ids, ordinary.row_ids());
    assert_eq!(stashes.as_ref(), ordinary.stashes());
}

// ---- a listing that is slow, fails, hangs or has another shape --------------------------------

/// A fake `git` that runs the real one, after `directives` (see `tests/support/fake_git.rs`).
fn proxy(dir: &TempDir, directives: &str) -> PathBuf {
    let program = install_fake_git(
        &dir.path().join("proxy"),
        &format!("proxy\n{}\n{directives}\n", system_git().display()),
    );
    warm_up(&program);
    program
}

fn heartbeat(program: &Path) -> PathBuf {
    program.with_file_name("heartbeat")
}

/// A reftable repository with three stashes, loaded through a proxy with `directives` and the
/// product's own stash wait; and the proxy, for another load (installing it again would write
/// over a program that may still be starting).
fn through(dir: &TempDir, directives: &str) -> (PathBuf, PathBuf, Load) {
    let root = with_stashes(dir, "reftable");
    let program = proxy(dir, directives);
    let options = LoadOptions {
        git: Some(program.clone()),
        ..LoadOptions::default()
    };
    let root_in = root.clone();
    let l = within(40, directives, move || load(&root_in, options));
    (root, program, l)
}

/// The history rows a load without stashes gives: the two commits, no failure, not unresolved.
fn plain_history_only(l: &Load, what: &str) {
    assert!(l.failure().is_none(), "{what}: {:?}", l.failure());
    assert_eq!(l.total(), Some(2), "{what}: {:?}", l.shape());
    assert!(l.stashes().is_none(), "{what}");
    assert_eq!(l.stashes_unresolved(), Some(false), "{what}");
}

/// A listing slower than the stash wait: the history waits for it, so no row goes out before
/// the listing ends, and no row and no stash is lost.
#[test]
fn a_slow_listing_delays_the_first_row_and_loses_nothing() {
    if !reftable_or_skip("a slow listing") {
        return;
    }
    let dir = TempDir::new("reftable-slow");
    let wait = LoadOptions::default().stash_wait;
    let delay = wait * 4 + std::time::Duration::from_millis(500);
    let directive = format!("delay-stashes {}", delay.as_millis());
    let (root, program, l) = through(&dir, &directive);
    assert!(l.failure().is_none(), "{:?}", l.failure());
    assert_eq!(l.stashes_unresolved(), Some(false), "{:?}", l.shape());
    assert_eq!(l.stashes(), Some(&listed(&root)), "{:?}", l.shape());
    assert_eq!(l.total(), Some(5), "{:?}", l.shape());
    // Once more, timed: the first rows come after the listing.
    let options = LoadOptions {
        git: Some(program),
        ..LoadOptions::default()
    };
    let started = std::time::Instant::now();
    let (handle, rx) = start(&root, options);
    loop {
        match rx.recv_timeout(std::time::Duration::from_secs(30)).unwrap() {
            LoadEvent::Commits(_) => break,
            LoadEvent::Finished { .. } | LoadEvent::Failed(_) => panic!("no rows"),
            _ => {}
        }
    }
    assert!(started.elapsed() >= delay, "{:?}", started.elapsed());
    handle.join();
}

/// Refs later than the stash wait, but before the listing ends: no row is read before the
/// listing ends, so the wait counts from there, and the refs are used. (In the files format the
/// wait counts from the start of the load: `refs_past_the_deadline_hide_and_rewrite_nothing`.)
/// The listing waits until the refs run has ended, so the order does not depend on the clock.
#[test]
fn refs_later_than_the_wait_but_before_the_listing_ends_are_used() {
    if !reftable_or_skip("refs late during the listing") {
        return;
    }
    let dir = TempDir::new("reftable-late-refs");
    let wait = LoadOptions::default().stash_wait;
    let refs = wait * 2 + std::time::Duration::from_millis(100);
    let (root, _, l) = through(
        &dir,
        &format!(
            "delay-refs {}\nstashes-after-refs {}",
            refs.as_millis(),
            wait.as_millis()
        ),
    );
    assert!(l.failure().is_none(), "{:?}", l.failure());
    assert_eq!(l.stashes_unresolved(), Some(false), "{:?}", l.shape());
    assert_eq!(l.stashes(), Some(&listed(&root)), "{:?}", l.shape());
    assert_eq!(l.total(), Some(5), "{:?}", l.shape());
}

/// Refs later than the stash wait that starts when the listing ends: nothing is hidden (the
/// helpers are rows) and the load says its stashes are unresolved, in bounded time.
///
/// Ordered by events, not clocks: the refs run waits until the test releases it, and the test
/// does so when the first rows arrive. The first record is a stash, whose row needs the refs, so
/// no row is sent before the wait is over; refs released after that are late however slow the
/// machine is. (The refs run once waited forty times the stash wait after the listing, which a
/// stall of two seconds between the end of the listing and the start of the wait made too short.)
#[test]
fn refs_later_than_the_wait_after_the_listing_hide_nothing() {
    if !reftable_or_skip("refs late after the listing") {
        return;
    }
    let dir = TempDir::new("reftable-later-refs");
    let root = with_stashes(&dir, "reftable");
    let wait = std::time::Duration::from_millis(50);
    let program = proxy(&dir, "refs-until-released");
    let release = program.with_file_name("release-refs");
    let options = LoadOptions {
        git: Some(program),
        stash_wait: wait,
        ..LoadOptions::default()
    };
    let root_in = root.clone();
    let l = within(40, "refs after the listing", move || {
        load_seeing(&root_in, options, |event| {
            if matches!(event, LoadEvent::Commits(_)) {
                std::fs::write(&release, b"x").unwrap();
            }
        })
    });
    assert!(l.failure().is_none(), "{:?}", l.failure());
    assert_eq!(l.stashes_unresolved(), Some(true), "{:?}", l.shape());
    for helper in ["stash@{0}^2", "stash@{1}^2", "stash@{1}^3", "stash@{2}^2"] {
        assert!(
            parents_of(&l, rev(&root, helper)).is_some(),
            "{helper} is hidden"
        );
    }
}

#[test]
fn a_failed_listing_loads_the_history_without_stash_rows() {
    if !reftable_or_skip("a failed listing") {
        return;
    }
    let dir = TempDir::new("reftable-fail");
    let (_, _, l) = through(&dir, "fail-stashes");
    plain_history_only(&l, "fail-stashes");
}

#[test]
fn a_listing_of_another_shape_loads_the_history_without_stash_rows() {
    if !reftable_or_skip("an odd listing") {
        return;
    }
    let dir = TempDir::new("reftable-odd");
    let (_, _, l) = through(&dir, "odd-stashes");
    plain_history_only(&l, "odd-stashes");
}

/// A listing over the most that is read: none of it is used, and Git is not read to its end.
#[test]
fn a_listing_over_the_cap_loads_the_history_without_stash_rows() {
    if !reftable_or_skip("a listing over the cap") {
        return;
    }
    let dir = TempDir::new("reftable-flood");
    let (_, _, l) = through(&dir, "flood-stashes");
    plain_history_only(&l, "flood-stashes");
}

/// The history refuses its stdin (it fails at once, before the ids are written): it is run again
/// without the stashes, as when the reflog file named them, and the load says its stashes are
/// unresolved.
#[test]
fn a_history_that_cannot_take_the_ids_is_run_again_without_them() {
    if !reftable_or_skip("ids that cannot be sent") {
        return;
    }
    let dir = TempDir::new("reftable-refused");
    // The listing waits, so the history has refused and ended before the ids are written.
    let (_, _, l) = through(&dir, "refuse-stdin\ndelay-stashes 500");
    assert!(l.failure().is_none(), "{:?}", l.failure());
    assert_eq!(l.total(), Some(2), "{:?}", l.shape());
    assert!(l.stashes().is_none());
    assert_eq!(l.stashes_unresolved(), Some(true));
}

/// Cancelling while the history waits for a listing that hangs: the loader thread ends, the
/// listing is killed, and no event says the load ended.
#[test]
fn cancelling_while_the_history_waits_for_the_listing_leaves_nothing_running() {
    if !reftable_or_skip("a cancel during the wait") {
        return;
    }
    let dir = TempDir::new("reftable-cancel");
    let root = with_stashes(&dir, "reftable");
    let program = proxy(&dir, "hang-stashes");
    let options = LoadOptions {
        git: Some(program.clone()),
        ..LoadOptions::default()
    };
    let (handle, rx) = start(&root, options);
    wait_for_file(&heartbeat(&program));
    let before: Vec<_> = rx.try_iter().collect();
    assert!(
        !before.iter().any(|e| matches!(e, LoadEvent::Commits(_))),
        "no row before the listing ends: {before:?}"
    );
    handle.cancel();
    within(20, "the loader thread ends after cancel", move || {
        handle.join()
    });
    assert!(
        heartbeat_stops(&heartbeat(&program)),
        "the listing was killed"
    );
    loop {
        match rx.recv_timeout(std::time::Duration::from_secs(20)) {
            Ok(LoadEvent::Finished { .. } | LoadEvent::Failed(_)) => {
                panic!("a cancelled load sent its end")
            }
            Ok(_) => continue,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            Err(e) => panic!("the thread did not end: {e:?}"),
        }
    }
}

/// The record a refresh compares matches the load: a failed or odd listing is no stashes, not an
/// error that would make every refresh compare the history again.
#[test]
fn the_record_of_a_failed_or_odd_listing_is_no_stashes() {
    if !reftable_or_skip("the record of a failed listing") {
        return;
    }
    for directive in ["fail-stashes", "odd-stashes", "flood-stashes"] {
        let dir = TempDir::new("reftable-record-fail");
        let root = with_stashes(&dir, "reftable");
        let program = proxy(&dir, directive);
        let repo = Git::start(Some(&program)).unwrap().open(&root).unwrap();
        assert_eq!(
            read_stash_record(&repo).map_err(|e| e.to_string()),
            Ok(Vec::new()),
            "{directive}"
        );
    }
}
