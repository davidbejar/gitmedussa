//! Repositories with stashes for the loader's tests, and the one check every one of them must
//! pass, [`assert_invariant`]. **The invariant**, for a repository and its record of stashes:
//!
//! 1. *What is shown.* Every row of the load without the record is a row of the load with it,
//!    with the same parents. Nothing a ref, `HEAD` or a row needs is hidden, and no row of the
//!    load without the record has its parents rewritten.
//! 2. *Nothing breaks.* A load with the record never fails where the load without it succeeds.
//!    It has no row with a parent that is not a row, **except** rows reached only through the
//!    record: a planted or damaged line whose ancestry is missing, and a stash kept after a
//!    restart whose base or helper the second run does not reach. Those open lines are drawn by
//!    the layout as a line to the last row. A row of the load without the record is never one
//!    of them: it has the same open parent there or none.
//! 3. *The filter never reorders.* The rows of the load with the record are in exactly the order
//!    of a filter-free history run (`git log --date-order` with the same starts, `HEAD` and refs),
//!    with some rows left out and none moved. The order is Git's; it is **not** the order of the
//!    load without the record: a stash dated before its base (a clock that was ahead) makes Git
//!    itself put unrelated commits in another order, because the base must wait for its new
//!    child. Equal dates are no excuse: the run is compared as it is, with no tolerance.
//!
//! Needs `mod support;` and `mod load_support;` in the test file that uses it.
#![allow(dead_code)]

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use gitmedussa_core::*;

use crate::load_support::{Load, load};
use crate::support::*;

/// The commit dates of the fixtures: every `git` run of this module has its own, 100 seconds
/// after the one before, so that the dates of the commits are all different and Git's order of
/// them is the order of their dates, not of an accident of the walk. The date of a fixture's
/// commit is a few hundred seconds after the ones made before it.
static CLOCK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1_700_000_000);

/// `git` as the tests' [`crate::support::git`], with a date of its own for the author and the
/// committer (see [`CLOCK`]).
fn git<I, S>(cwd: &Path, args: I) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    let date = CLOCK.fetch_add(100, std::sync::atomic::Ordering::Relaxed);
    git_on(cwd, date, args)
}

/// The same with the date given: `GIT_AUTHOR_DATE` and `GIT_COMMITTER_DATE` are `date` seconds.
pub fn git_on<I, S>(cwd: &Path, date: u64, args: I) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    let mut cmd = Command::new(system_git());
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().to_ascii_uppercase().starts_with("GIT_") {
            cmd.env_remove(k);
        }
    }
    let stamp = format!("{date} +0000");
    cmd.current_dir(cwd)
        .env("GIT_AUTHOR_DATE", &stamp)
        .env("GIT_COMMITTER_DATE", &stamp)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "maintenance.auto=false",
            "-c",
            "gc.auto=0",
            "-c",
            "init.defaultBranch=main",
            "-c",
            "core.autocrlf=false",
        ])
        .args(args);
    let out = cmd.output().expect("run git");
    assert!(
        out.status.success(),
        "git failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

/// A wait the tests never reach, even on a machine that is very busy.
pub const LONG_WAIT: Duration = Duration::from_secs(120);

/// How long a load of one of these small repositories may take before the test fails.
pub const BOUND: u64 = 30;

pub fn rev(root: &Path, spec: &str) -> ObjectId {
    ObjectId::from_hex(&git(root, ["rev-parse", spec])).unwrap()
}

pub fn hex(id: ObjectId) -> String {
    id.to_hex().to_string()
}

/// A repository with `main` holding two commits and a tracked file.
pub fn base_repo(dir: &TempDir) -> PathBuf {
    let root = one_commit_repo(dir);
    std::fs::write(root.join("b.txt"), "two\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "second"]);
    root
}

pub fn one_commit_repo(dir: &TempDir) -> PathBuf {
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q", "-b", "main"]);
    std::fs::write(root.join("a.txt"), "one\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "first"]);
    root
}

/// A load that fails the test, with a message, when it takes longer than [`BOUND`] seconds.
pub fn load_bounded(root: &Path, options: LoadOptions, what: &str) -> Load {
    let root = root.to_path_buf();
    within(BOUND, &format!("the load of {what}"), move || {
        load(&root, options)
    })
}

pub fn patient() -> LoadOptions {
    LoadOptions {
        stash_wait: LONG_WAIT,
        ..LoadOptions::default()
    }
}

/// The rows of a load, top to bottom, with their parents.
pub fn rows(l: &Load) -> Vec<(ObjectId, Vec<ObjectId>)> {
    (0..l.store.row_count())
        .map(|row| {
            let commit = l.store.commit(row).unwrap();
            (commit.id, commit.parents.to_vec())
        })
        .collect()
}

/// Every row's parents are rows, and no commit is a row twice.
pub fn assert_closed(l: &Load) {
    let all = rows(l);
    let ids: std::collections::HashSet<ObjectId> = all.iter().map(|(id, _)| *id).collect();
    assert_eq!(ids.len(), all.len(), "a commit is a row twice");
    for (id, parents) in &all {
        for parent in parents {
            assert!(
                ids.contains(parent),
                "the row {} has the parent {} that is no row",
                hex(*id),
                hex(*parent)
            );
        }
    }
}

/// Whether Git reads the repository at `root` in the reftable format.
pub fn is_reftable(root: &Path) -> bool {
    git_lenient(root, ["rev-parse", "--show-ref-format"])
        .1
        .trim()
        == "reftable"
}

/// Moves the refs and reflogs of the repository at `root` to the reftable format, with Git's own
/// migration (Git 2.46 and newer): a reftable twin of a fixture made in the files format, with
/// the same commits. False when this Git cannot; see `reftable_or_skip` in
/// `load_stash_invariant.rs`.
pub fn migrate_to_reftable(root: &Path) -> bool {
    let (done, out) = git_lenient(root, ["refs", "migrate", "--ref-format=reftable"]);
    done && is_reftable(root) && {
        assert!(!root.join(".git/logs/refs/stash").exists(), "{out}");
        true
    }
}

/// A copy of the repository at `root` without the stash record: `logs/refs/stash`, `refs/stash`
/// and its line in `packed-refs` are gone; in the reftable format, Git deletes `refs/stash` and
/// its reflog in the copy. Only plain files and folders are copied (a pipe or a link is left
/// out).
pub fn copy_without_the_stash(root: &Path, to: &Path) {
    fn copy(from: &Path, to: &Path, skip: &[PathBuf]) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap().flatten() {
            let path = entry.path();
            if skip.contains(&path) {
                continue;
            }
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                copy(&path, &to.join(entry.file_name()), skip);
            } else if kind.is_file() {
                std::fs::copy(&path, to.join(entry.file_name())).unwrap();
            }
        }
    }
    let git_dir = root.join(".git");
    let skip = [
        git_dir.join("logs").join("refs").join("stash"),
        git_dir.join("refs").join("stash"),
    ];
    copy(root, to, &skip);
    let packed = to.join(".git").join("packed-refs");
    if let Ok(text) = std::fs::read_to_string(&packed) {
        let kept: String = text
            .lines()
            .filter(|l| !l.ends_with(" refs/stash"))
            .map(|l| format!("{l}\n"))
            .collect();
        std::fs::write(&packed, kept).unwrap();
    }
    if is_reftable(to) {
        // Fails where there is no stash: nothing to delete.
        git_lenient(to, ["update-ref", "-d", "refs/stash"]);
        assert!(
            !git_lenient(to, ["rev-parse", "-q", "--verify", "refs/stash"]).0,
            "the copy still has its stashes"
        );
    }
}

/// The ids the loader starts the log from, as the reflog file names them: what the loader reads
/// (a regular file in real folders, no link, no malformed line, at most 16 MiB), in the order of
/// first appearance. A planted `reftable` folder does not change it: Git says the format. In the
/// reftable format, the ids of Git's own stash list, oldest first.
pub fn starts_of(root: &Path) -> Vec<ObjectId> {
    if is_reftable(root) {
        let (listed, out) = git_lenient(root, ["log", "-g", "--format=%H", "refs/stash", "--"]);
        let mut ids: Vec<ObjectId> = Vec::new();
        if listed {
            for line in out.lines().rev() {
                let id = ObjectId::from_hex(line.trim()).unwrap();
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
        return ids;
    }
    let git_dir = root.join(".git");
    let real = |path: &Path, dir: bool| {
        std::fs::symlink_metadata(path)
            .map(|m| {
                if dir {
                    m.is_dir()
                } else {
                    m.is_file() && m.len() <= 16 * 1024 * 1024
                }
            })
            .unwrap_or(false)
    };
    let logs = git_dir.join("logs");
    let refs = logs.join("refs");
    let file = refs.join("stash");
    if !(real(&logs, true) && real(&refs, true) && real(&file, false)) {
        return Vec::new();
    }
    let Ok(text) = std::fs::read(&file) else {
        return Vec::new();
    };
    let mut ids = Vec::new();
    for line in text.split(|&b| b == b'\n').filter(|l| !l.is_empty()) {
        let new = line
            .get(41..81)
            .and_then(|h| ObjectId::from_hex_bytes(h).ok());
        let Some(new) = new else {
            return Vec::new();
        };
        if !ids.contains(&new) {
            ids.push(new);
        }
    }
    ids
}

/// The commits of a filter-free `git log --date-order` of the repository, in Git's order: the
/// branches, remotes, tags and `HEAD`, and the stash starts of the reflog. What the loader's
/// history run is without the filter.
pub fn filter_free_order(root: &Path) -> Vec<ObjectId> {
    let starts = starts_of(root);
    let run = |with_head: bool, with_starts: bool| {
        let starts: &[ObjectId] = if with_starts { &starts } else { &[] };
        let mut cmd = Command::new(system_git());
        for (k, _) in std::env::vars_os() {
            if k.to_string_lossy().to_ascii_uppercase().starts_with("GIT_") {
                cmd.env_remove(k);
            }
        }
        cmd.current_dir(root)
            .args([
                "log",
                "--date-order",
                "--format=%H",
                "--branches",
                "--remotes",
                "--tags",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if !starts.is_empty() {
            cmd.args(["--ignore-missing", "--stdin"]);
        }
        if with_head {
            cmd.arg("HEAD");
        }
        cmd.arg("--");
        let mut child = cmd.spawn().expect("git log starts");
        let mut stdin = child.stdin.take().unwrap();
        let input: String = starts.iter().map(|id| format!("{}\n", hex(*id))).collect();
        let writer = std::thread::spawn(move || {
            let _ = stdin.write_all(input.as_bytes());
        });
        let out = child.wait_with_output().unwrap();
        writer.join().unwrap();
        out
    };
    // As the loader runs it: `HEAD` and the starts first; if Git refuses (an unborn `HEAD`, a
    // start whose ancestry is broken) the same without `HEAD`, then without the starts.
    let mut out = run(true, true);
    if !out.status.success() {
        out = run(false, true);
    }
    if !out.status.success() {
        out = run(true, false);
    }
    if !out.status.success() {
        out = run(false, false);
    }
    assert!(
        out.status.success(),
        "the filter-free run: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| ObjectId::from_hex(l).unwrap())
        .collect()
}

/// The rows of `l` whose parent is not a row, as (row, parent).
pub fn rows_without_a_parent(l: &Load) -> Vec<(ObjectId, ObjectId)> {
    let all = rows(l);
    let ids: std::collections::HashSet<ObjectId> = all.iter().map(|(id, _)| *id).collect();
    all.iter()
        .flat_map(|(id, parents)| parents.iter().map(move |p| (*id, *p)))
        .filter(|(_, p)| !ids.contains(p))
        .collect()
}

/// The invariant (see the head of this file). Loads the repository at `root` with `options`, and
/// a copy of it without the stash record with the default options and the real `git`. Returns
/// both loads.
pub fn assert_invariant(what: &str, root: &Path, options: LoadOptions) -> (Load, Load) {
    assert_invariant_with(what, root, options, true)
}

/// [`assert_invariant`], with the order clause optional: a load whose walk from the stashes died
/// and went on without them is the rows of the walk that died, then the rows of the one that did
/// not, and no single run gives that order.
pub fn assert_invariant_with(
    what: &str,
    root: &Path,
    options: LoadOptions,
    order: bool,
) -> (Load, Load) {
    let with = load_bounded(root, options, what);
    let scratch = TempDir::new("invariant-copy");
    let copy = scratch.path().join("copy");
    copy_without_the_stash(root, &copy);
    let without = load_bounded(&copy, LoadOptions::default(), what);
    assert!(
        without.failure().is_none(),
        "{what}: the copy: {:?}",
        without.failure()
    );
    // 2. Nothing breaks.
    assert!(
        with.failure().is_none(),
        "{what}: the load with the record fails where the load without it succeeds: {:?}",
        with.failure()
    );
    let (with_rows, without_rows) = (rows(&with), rows(&without));
    // An open parent is allowed only on a row that the load without the record does not have: a
    // row reached only through the record (a planted or damaged line whose ancestry is missing, a
    // stash kept after a restart whose base the second run does not reach). A row of the load
    // without the record keeps its parents or the load without it has the same open parent.
    let known = rows_without_a_parent(&without);
    let without_ids: std::collections::HashSet<ObjectId> =
        without_rows.iter().map(|(id, _)| *id).collect();
    for pair in rows_without_a_parent(&with) {
        assert!(
            known.contains(&pair) || !without_ids.contains(&pair.0),
            "{what}: the row {}, a row of the load without the record, has the parent {} that is \
             no row",
            hex(pair.0),
            hex(pair.1)
        );
    }
    // 1. What is shown.
    let with_at: HashMap<ObjectId, usize> = with_rows
        .iter()
        .enumerate()
        .map(|(at, (id, _))| (*id, at))
        .collect();
    for (id, parents) in &without_rows {
        let Some(&at) = with_at.get(id) else {
            panic!(
                "{what}: the row {} of the load without the stashes is not in the load with them: \
                 with {} rows, without {}",
                hex(*id),
                with_rows.len(),
                without_rows.len()
            );
        };
        assert_eq!(
            &with_rows[at].1,
            parents,
            "{what}: the row {} has other parents in the load with the stashes",
            hex(*id)
        );
    }
    // Children come before their parents in the emitted rows, also when the loader restarted the
    // history run (the clause below cannot say it then: no single run gives that order).
    for (at, (id, parents)) in with_rows.iter().enumerate() {
        for parent in parents {
            if let Some(&parent_at) = with_at.get(parent) {
                assert!(
                    parent_at > at,
                    "{what}: the row {} (at {at}) comes after its parent {} (at {parent_at})",
                    hex(*id),
                    hex(*parent)
                );
            }
        }
    }
    // 3. The filter never reorders: the rows are a subsequence of the filter-free run.
    if !order {
        return (with, without);
    }
    let reference = filter_free_order(root);
    let mut at = 0;
    for (id, _) in &with_rows {
        let found = reference[at..].iter().position(|other| other == id);
        let Some(found) = found else {
            panic!(
                "{what}: the row {} is not in the filter-free run after the rows before it (or \
                 not in it at all): {} rows, the run has {}",
                hex(*id),
                with_rows.len(),
                reference.len()
            );
        };
        at += found + 1;
    }
    (with, without)
}

/// `git fast-import` of `input` into the repository at `root`; the object id of each mark.
pub fn fast_import(root: &Path, input: &[u8]) -> HashMap<usize, ObjectId> {
    let marks = root.join(".git").join("marks.txt");
    let mut child = Command::new(system_git())
        .current_dir(root)
        .arg("fast-import")
        .arg("--quiet")
        .arg(format!("--export-marks={}", marks.display()))
        .stdin(Stdio::piped())
        .spawn()
        .expect("git fast-import starts");
    child.stdin.take().unwrap().write_all(input).unwrap();
    assert!(child.wait().unwrap().success());
    let text = std::fs::read_to_string(&marks).unwrap();
    std::fs::remove_file(&marks).unwrap();
    text.lines()
        .map(|line| {
            let (mark, id) = line.split_once(' ').unwrap();
            (
                mark.trim_start_matches(':').parse().unwrap(),
                ObjectId::from_hex(id).unwrap(),
            )
        })
        .collect()
}

/// The line of a stash reflog.
pub fn reflog_line(old: &str, new: &str, time: usize, message: &str) -> String {
    format!("{old} {new} x <x@example.com> {time} +0000\t{message}\n")
}

pub const ZERO: &str = "0000000000000000000000000000000000000000";

pub fn write_reflog(root: &Path, text: &str) {
    std::fs::create_dir_all(root.join(".git/logs/refs")).unwrap();
    std::fs::write(root.join(".git/logs/refs/stash"), text).unwrap();
}

/// Makes `refs/stash` point at `id` with a reflog of one entry that `message` names, by hand.
pub fn plant_stash(root: &Path, id: ObjectId, message: &str) {
    git(root, ["update-ref", "refs/stash", &hex(id)]);
    write_reflog(root, &reflog_line(ZERO, &hex(id), 1, message));
}

/// Writes `count` real-shaped stashes (a stash commit with the base and an index commit as
/// parents) straight into the object store, and their reflog by hand: `git stash` would take
/// minutes. Returns the stash commit ids, newest first.
pub fn many_stashes(root: &Path, count: usize) -> Vec<ObjectId> {
    let base = rev(root, "HEAD");
    let mut input = Vec::new();
    for i in 1..=count {
        let (index, stash) = (2 * i, 2 * i + 1);
        let time = 1_000 + i;
        let message = format!("index on main: {i}");
        write!(
            input,
            "commit refs/tmp/i\nmark :{index}\ncommitter x <x@example.com> {time} +0000\n\
             data {}\n{message}\nfrom {}\nM 100644 inline a.txt\ndata 2\na\n\n",
            message.len(),
            base.to_hex()
        )
        .unwrap();
        let message = format!("WIP on main: {i}");
        write!(
            input,
            "commit refs/tmp/s\nmark :{stash}\ncommitter x <x@example.com> {time} +0000\n\
             data {}\n{message}\nfrom {}\nmerge :{index}\nM 100644 inline a.txt\ndata 2\nb\n\n",
            message.len(),
            base.to_hex()
        )
        .unwrap();
    }
    let by_mark = fast_import(root, &input);
    git(root, ["update-ref", "-d", "refs/tmp/i"]);
    git(root, ["update-ref", "-d", "refs/tmp/s"]);
    let ids: Vec<ObjectId> = (1..=count).map(|i| by_mark[&(2 * i + 1)]).collect();
    let mut log = String::new();
    let mut previous = ZERO.to_string();
    for (i, id) in ids.iter().enumerate() {
        let id = hex(*id);
        log.push_str(&reflog_line(
            &previous,
            &id,
            1_001 + i,
            &format!("WIP on main: {}", i + 1),
        ));
        previous = id;
    }
    git(
        root,
        ["update-ref", "refs/stash", &hex(*ids.last().unwrap())],
    );
    // After the ref, so that its own reflog entry is replaced by the whole list.
    write_reflog(root, &log);
    ids.into_iter().rev().collect()
}

/// A stash with a change to `a.txt` that no other stash of the process has (two stashes of the
/// same change in the same second would be the same commit).
pub fn stash(root: &Path, args: &[&str]) {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::fs::write(root.join("a.txt"), format!("changed {n}\n")).unwrap();
    let mut all = vec!["stash", "push", "-q"];
    all.extend_from_slice(args);
    git(root, all);
}

// ---- the fixtures -----------------------------------------------------------------------------

/// One stash, as `git stash` makes it.
pub fn one_stash(dir: &TempDir) -> PathBuf {
    let root = base_repo(dir);
    stash(&root, &[]);
    root
}

/// A stash with untracked files, and one with a kept index.
pub fn stashes_with_helpers(dir: &TempDir) -> PathBuf {
    let root = base_repo(dir);
    std::fs::write(root.join("loose.txt"), "loose\n").unwrap();
    stash(&root, &["-u"]);
    std::fs::write(root.join("loose2.txt"), "loose\n").unwrap();
    git(&root, ["add", "loose2.txt"]);
    stash(&root, &["--keep-index"]);
    root
}

/// A hundred stashes with untracked files.
pub fn hundred_with_untracked(dir: &TempDir) -> PathBuf {
    let root = base_repo(dir);
    for n in 0..100 {
        std::fs::write(root.join(format!("u{n}.txt")), "u\n").unwrap();
        stash(&root, &["-u", "-m", &format!("stash {n}")]);
    }
    root
}

/// A stash made on a commit no branch reaches.
pub fn stash_on_a_lost_commit(dir: &TempDir) -> PathBuf {
    let root = base_repo(dir);
    git(&root, ["checkout", "-q", "--detach"]);
    std::fs::write(root.join("c.txt"), "lost\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "detached work"]);
    std::fs::write(root.join("c.txt"), "lost and changed\n").unwrap();
    git(&root, ["stash", "push", "-q"]);
    git(&root, ["checkout", "-q", "main"]);
    root
}

/// A stash, with a branch on its index commit and an annotated tag on its untracked commit.
pub fn refs_on_helpers(dir: &TempDir) -> PathBuf {
    let root = base_repo(dir);
    std::fs::write(root.join("loose.txt"), "loose\n").unwrap();
    stash(&root, &["-u"]);
    git(
        &root,
        ["branch", "on-index", &hex(rev(&root, "stash@{0}^2"))],
    );
    git(
        &root,
        [
            "tag",
            "-a",
            "-m",
            "on the untracked commit",
            "on-untracked",
            &hex(rev(&root, "stash@{0}^3")),
        ],
    );
    root
}

/// A stash, and a commit made on top of its index commit.
pub fn commit_on_a_helper(dir: &TempDir) -> PathBuf {
    let root = base_repo(dir);
    stash(&root, &[]);
    git(&root, ["checkout", "-q", "-b", "on-helper", "stash@{0}^2"]);
    std::fs::write(root.join("c.txt"), "three\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "on the helper"]);
    git(&root, ["checkout", "-q", "main"]);
    root
}

/// A stash made while the index commit of another stash was checked out.
pub fn stash_on_a_helper(dir: &TempDir) -> PathBuf {
    let root = base_repo(dir);
    stash(&root, &[]);
    git(&root, ["checkout", "-q", "--detach", "stash@{0}^2"]);
    stash(&root, &[]);
    root
}

/// A detached HEAD on the index commit of a stash.
pub fn detached_head_on_a_helper(dir: &TempDir) -> PathBuf {
    let root = base_repo(dir);
    stash(&root, &[]);
    git(&root, ["checkout", "-q", "--detach", "stash@{0}^2"]);
    root
}

/// A branch on the stash commit itself.
pub fn branch_on_the_stash_commit(dir: &TempDir) -> PathBuf {
    let root = base_repo(dir);
    stash(&root, &[]);
    git(&root, ["branch", "on-stash", &hex(rev(&root, "stash@{0}"))]);
    root
}

/// A tag of a tag (the inner tag deleted) on the index commit of a stash.
pub fn tag_of_a_tag_on_a_helper(dir: &TempDir) -> PathBuf {
    let root = base_repo(dir);
    stash(&root, &[]);
    git(
        &root,
        [
            "tag",
            "-a",
            "-m",
            "inner",
            "inner",
            &hex(rev(&root, "stash@{0}^2")),
        ],
    );
    git(
        &root,
        [
            "-c",
            "advice.nestedTag=false",
            "tag",
            "-a",
            "-m",
            "outer",
            "outer",
            "inner",
        ],
    );
    git(&root, ["tag", "-d", "inner"]);
    root
}

/// The reviewer's `many`: a few hundred real-shaped stashes on one commit.
pub fn many(dir: &TempDir) -> PathBuf {
    let root = one_commit_repo(dir);
    many_stashes(&root, 300);
    root
}

/// `odd`: a stash reflog with a blob id, a missing id and a tree id, and one real stash last.
pub fn odd(dir: &TempDir) -> PathBuf {
    let root = base_repo(dir);
    stash(&root, &[]);
    let real = rev(&root, "stash@{0}");
    let blob = git(&root, ["rev-parse", "HEAD:a.txt"]);
    let tree = git(&root, ["rev-parse", "HEAD^{tree}"]);
    let missing = "1234567890123456789012345678901234567890";
    let mut text = String::new();
    for id in [blob.as_str(), missing, tree.as_str()] {
        text.push_str(&reflog_line(ZERO, id, 1, "WIP on main: odd"));
    }
    text.push_str(&reflog_line(ZERO, &hex(real), 2, "WIP on main: real"));
    write_reflog(&root, &text);
    root
}

/// Healthy stashes with one line naming a missing object in the middle of the reflog.
pub fn one_missing_among_healthy(dir: &TempDir) -> PathBuf {
    let root = one_commit_repo(dir);
    let ids = many_stashes(&root, 6);
    let mut text = String::new();
    for (i, id) in ids.iter().rev().enumerate() {
        if i == 3 {
            text.push_str(&reflog_line(ZERO, &"2".repeat(40), 5, "WIP on main: gone"));
        }
        text.push_str(&reflog_line(ZERO, &hex(*id), 10 + i, "WIP on main: ok"));
    }
    write_reflog(&root, &text);
    root
}

/// `hide`: an ordinary merge on main (its second parent still has a branch) named by the stash
/// reflog.
pub fn hide(dir: &TempDir) -> PathBuf {
    let root = one_commit_repo(dir);
    git(&root, ["checkout", "-q", "-b", "side"]);
    std::fs::write(root.join("s.txt"), "s\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "side commit"]);
    git(&root, ["checkout", "-q", "main"]);
    std::fs::write(root.join("m.txt"), "m\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "main commit"]);
    git(&root, ["merge", "-q", "--no-edit", "side"]);
    plant_stash(&root, rev(&root, "HEAD"), "WIP on main: fake");
    root
}

/// `hide2`: a `--no-ff` merge of a one-commit branch (since deleted) on main, with a commit
/// after it, named by the stash reflog. The merged commit's only parent is the merge's first
/// parent.
pub fn hide2(dir: &TempDir) -> PathBuf {
    let root = one_commit_repo(dir);
    git(&root, ["checkout", "-q", "-b", "f"]);
    std::fs::write(root.join("f.txt"), "f\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "feature commit"]);
    git(&root, ["checkout", "-q", "main"]);
    git(&root, ["merge", "-q", "--no-ff", "--no-edit", "f"]);
    let merge = rev(&root, "HEAD");
    git(&root, ["branch", "-q", "-D", "f"]);
    std::fs::write(root.join("c.txt"), "c\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "after merge"]);
    plant_stash(&root, merge, "WIP on main: fake");
    root
}

/// `dangling`: a stash reflog entry naming the tip of an unreachable history, and a real stash.
pub fn dangling(dir: &TempDir) -> PathBuf {
    let root = base_repo(dir);
    let mut input = Vec::new();
    for i in 1..=120 {
        let message = format!("other {i}");
        write!(
            input,
            "commit refs/tmp/other\nmark :{i}\ncommitter x <x@example.com> {} +0000\ndata {}\n{message}\n",
            1_000 + i,
            message.len()
        )
        .unwrap();
        if i > 1 {
            writeln!(input, "from :{}", i - 1).unwrap();
        }
        input.extend_from_slice(b"\n");
    }
    let marks = fast_import(&root, &input);
    git(&root, ["update-ref", "-d", "refs/tmp/other"]);
    let tip = marks[&120];
    stash(&root, &[]);
    let real = rev(&root, "stash@{0}");
    let mut text = reflog_line(ZERO, &hex(tip), 1, "WIP on main: planted");
    text.push_str(&reflog_line(ZERO, &hex(real), 2, "WIP on main: real"));
    write_reflog(&root, &text);
    root
}

/// `tagged`: a real stash whose index commit an annotated tag names, and a second whose index
/// commit only a tag of a tag names.
pub fn tagged(dir: &TempDir) -> PathBuf {
    let root = base_repo(dir);
    stash(&root, &[]);
    git(
        &root,
        [
            "tag",
            "-a",
            "-m",
            "t1",
            "t1",
            &hex(rev(&root, "stash@{0}^2")),
        ],
    );
    // The two stashes are made in the same second, and their commits are not one above the other:
    // Git's order of them depends on the starts of the walk, which the invariant allows.
    // A staged file, so that this stash's index commit is not the first one's.
    std::fs::write(root.join("staged.txt"), "staged\n").unwrap();
    git(&root, ["add", "staged.txt"]);
    stash(&root, &[]);
    git(
        &root,
        [
            "tag",
            "-a",
            "-m",
            "inner",
            "inner",
            &hex(rev(&root, "stash@{0}^2")),
        ],
    );
    git(
        &root,
        [
            "-c",
            "advice.nestedTag=false",
            "tag",
            "-a",
            "-m",
            "outer",
            "outer",
            "inner",
        ],
    );
    git(&root, ["tag", "-d", "inner"]);
    root
}

/// `fifo`: a real stash with a pipe where the reflog file should be.
#[cfg(unix)]
pub fn fifo(dir: &TempDir) -> PathBuf {
    let root = one_stash(dir);
    let file = root.join(".git/logs/refs/stash");
    std::fs::remove_file(&file).unwrap();
    assert!(
        Command::new("mkfifo")
            .arg(&file)
            .status()
            .unwrap()
            .success()
    );
    root
}

/// `linkdir`: a real stash with `.git/logs` a link to a folder outside the git dir.
#[cfg(unix)]
pub fn linkdir(dir: &TempDir) -> PathBuf {
    let root = one_stash(dir);
    let outside = dir.path().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::rename(root.join(".git/logs"), outside.join("logs")).unwrap();
    std::os::unix::fs::symlink(outside.join("logs"), root.join(".git/logs")).unwrap();
    root
}

/// `.git/logs/refs` a link (the folder on the way, not the first one).
#[cfg(unix)]
pub fn linked_refs_folder(dir: &TempDir) -> PathBuf {
    let root = one_stash(dir);
    let outside = dir.path().join("outside-refs");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::rename(root.join(".git/logs/refs"), outside.join("refs")).unwrap();
    std::os::unix::fs::symlink(outside.join("refs"), root.join(".git/logs/refs")).unwrap();
    root
}

/// The hold-limit case: 1,100 commits between a stash and its index commit in the log.
pub fn long_way_to_the_helpers(dir: &TempDir) -> PathBuf {
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q", "-b", "main"]);
    let mut input = Vec::new();
    let commit =
        |input: &mut Vec<u8>, reference: &str, mark: usize, time: usize, text: &str, tail: &str| {
            write!(
                input,
                "commit {reference}\nmark :{mark}\ncommitter x <x@example.com> {time} +0000\n\
             data {}\n{text}\n{tail}\n",
                text.len()
            )
            .unwrap();
        };
    commit(
        &mut input,
        "refs/heads/main",
        1,
        100,
        "base",
        "M 100644 inline a.txt\ndata 2\na\n",
    );
    for i in 0..1_100 {
        commit(
            &mut input,
            "refs/heads/main",
            10 + i,
            200 + i,
            &format!("chain {i}"),
            &format!(
                "from :{}\nM 100644 inline a.txt\ndata 2\na\n",
                if i == 0 { 1 } else { 9 + i }
            ),
        );
    }
    commit(
        &mut input,
        "refs/tmp/i",
        2,
        150,
        "index on main: x",
        "from :1\nM 100644 inline a.txt\ndata 2\na\n",
    );
    commit(
        &mut input,
        "refs/tmp/s",
        3,
        5_000,
        "WIP on main: x",
        "from :1\nmerge :2\nM 100644 inline a.txt\ndata 2\nb\n",
    );
    let marks = fast_import(&root, &input);
    git(&root, ["update-ref", "-d", "refs/tmp/i"]);
    git(&root, ["update-ref", "-d", "refs/tmp/s"]);
    git(&root, ["reset", "-q", "--hard", "main"]);
    plant_stash(&root, marks[&3], "WIP on main: x");
    root
}

/// `merge_of_merge`: the tip of main, `top`, is a merge whose second parent `inner` is a
/// `--no-ff` merge of a one-commit branch (since deleted): `inner` has the shape of a stash
/// commit. The reflog names `inner` and `top`, in the order `inner_first` says.
pub fn merge_of_merge(dir: &TempDir, inner_first: bool) -> PathBuf {
    let root = one_commit_repo(dir);
    git(&root, ["checkout", "-q", "-b", "f"]);
    std::fs::write(root.join("f.txt"), "f\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "feature commit"]);
    git(&root, ["checkout", "-q", "main"]);
    git(&root, ["merge", "-q", "--no-ff", "--no-edit", "f"]);
    git(&root, ["branch", "-q", "-D", "f"]);
    let inner = rev(&root, "HEAD");
    git(&root, ["branch", "h"]);
    git(&root, ["reset", "-q", "--hard", "HEAD~1"]);
    std::fs::write(root.join("z.txt"), "z\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "main commit"]);
    git(&root, ["merge", "-q", "--no-ff", "--no-edit", "h"]);
    git(&root, ["branch", "-q", "-D", "h"]);
    let top = rev(&root, "HEAD");
    let mut ids = [(inner, "inner"), (top, "top")];
    if !inner_first {
        ids.reverse();
    }
    let text: String = ids
        .iter()
        .enumerate()
        .map(|(n, (id, name))| reflog_line(ZERO, &hex(*id), n + 1, &format!("WIP on main: {name}")))
        .collect();
    git(&root, ["update-ref", "refs/stash", &hex(ids[1].0)]);
    write_reflog(&root, &text);
    root
}

/// `same_second`: eight branches of one commit each, all of the same second and none the
/// ancestor of another, and a stash. Git's order of commits of one date depends on where the walk
/// started, so the stash's start may reorder them: that is the one reordering the invariant
/// allows (see `assert_invariant`).
pub fn same_second(dir: &TempDir) -> PathBuf {
    let root = base_repo(dir);
    stash(&root, &[]);
    let second = String::from_utf8(
        Command::new(system_git())
            .current_dir(&root)
            .args(["log", "-1", "--format=%ct", "refs/stash"])
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap()
    .trim()
    .to_string();
    let mut input = Vec::new();
    for i in 1..=8 {
        let message = format!("same second {i}");
        write!(
            input,
            "commit refs/heads/s{i}\nmark :{i}\ncommitter x <x@example.com> {second} +0000\ndata {}\n{message}\nfrom refs/heads/main\n\n",
            message.len()
        )
        .unwrap();
    }
    fast_import(&root, &input);
    root
}

// ---- the reviewer's attacks (clock skew, odd HEADs, planted starts, remote HEAD) -----------------

/// `git` at the date `date` seconds after a fixed start, the test identity.
pub fn git_at(root: &Path, date: u64, args: &[&str]) -> String {
    git_on(root, 1_700_000_000 + date, args.iter().copied())
}

pub fn commit_at(root: &Path, date: u64, file: &str) {
    std::fs::write(root.join(file), format!("{date}\n")).unwrap();
    git_at(root, date, &["add", "."]);
    git_at(root, date, &["commit", "-q", "-m", &format!("at {date}")]);
}

pub fn new_repo_at(dir: &TempDir) -> PathBuf {
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git_at(&root, 1, &["init", "-q", "-b", "main"]);
    root
}

/// `skew`: a stash dated before the commit it was made on (the base came from a clock that was
/// ahead), and a branch tip whose date lies between the two. Git itself puts the tip before the
/// base, because the base must wait for its new child.
pub fn skew(dir: &TempDir) -> PathBuf {
    let root = new_repo_at(dir);
    commit_at(&root, 1000, "a.txt"); // R
    commit_at(&root, 2000, "b.txt"); // B, main
    git_at(&root, 2000, &["checkout", "-q", "-b", "x"]);
    commit_at(&root, 3000, "x.txt"); // X on B
    git_at(&root, 2000, &["checkout", "-q", "-b", "y", "main~1"]);
    commit_at(&root, 1500, "y.txt"); // Y on R
    git_at(&root, 2000, &["checkout", "-q", "main"]);
    std::fs::write(root.join("b.txt"), "dirty\n").unwrap();
    git_at(&root, 1200, &["stash", "push", "-q"]);
    root
}

/// `head_at_a_tag_object`: `HEAD` detached at an annotated tag object that names a stash's index
/// commit, with no tag ref left (a hand-written `.git/HEAD`: Git refuses to write it, and reads
/// it). `git log HEAD` walks the commit the tag names.
pub fn head_at_a_tag_object(dir: &TempDir) -> PathBuf {
    let root = base_repo(dir);
    stash(&root, &[]);
    let helper = hex(rev(&root, "stash@{0}^2"));
    git(&root, ["tag", "-a", "-m", "t", "t", &helper]);
    let tag = git(&root, ["rev-parse", "t"]);
    git(&root, ["tag", "-d", "t"]);
    std::fs::write(root.join(".git/HEAD"), format!("{tag}\n")).unwrap();
    root
}

/// `broken_start`: a reflog line naming an old commit whose parent object is missing, in a
/// repository with a commit-graph or without.
pub fn broken_start(dir: &TempDir, graph: bool) -> PathBuf {
    let root = base_repo(dir);
    if graph {
        git(&root, ["commit-graph", "write", "--reachable"]);
    }
    let tree = git(&root, ["rev-parse", "HEAD^{tree}"]);
    let body = format!(
        "tree {tree}\nparent {}\nauthor x <x@e> 100 +0000\ncommitter x <x@e> 100 +0000\n\nbroken\n",
        "1".repeat(40)
    );
    let path = root.join(".git").join("broken.txt");
    std::fs::write(&path, body).unwrap();
    let id = git(
        &root,
        [
            "hash-object",
            "-t",
            "commit",
            "-w",
            "--literally",
            path.to_str().unwrap(),
        ],
    );
    std::fs::remove_file(&path).unwrap();
    write_reflog(&root, &reflog_line(ZERO, &id, 1, "WIP on main: planted"));
    root
}

/// `branch_at_a_tag_object`: a branch that points straight at an annotated tag object of a
/// helper (`--branches` walks it).
pub fn branch_at_a_tag_object(dir: &TempDir) -> PathBuf {
    let root = base_repo(dir);
    stash(&root, &[]);
    let helper = hex(rev(&root, "stash@{0}^2"));
    git(&root, ["tag", "-a", "-m", "t", "t", &helper]);
    let tag = git(&root, ["rev-parse", "t"]);
    git(&root, ["tag", "-d", "t"]);
    std::fs::write(root.join(".git/refs/heads/odd"), format!("{tag}\n")).unwrap();
    root
}

/// `head_on_a_tag`: `HEAD` symbolic to a tag ref outside `refs/heads`, a tag of a helper.
pub fn head_on_a_tag(dir: &TempDir) -> PathBuf {
    let root = base_repo(dir);
    stash(&root, &[]);
    let helper = hex(rev(&root, "stash@{0}^2"));
    git(&root, ["tag", "-a", "-m", "t", "t", &helper]);
    git(&root, ["symbolic-ref", "HEAD", "refs/tags/t"]);
    root
}

/// `remote_child_of_a_helper`: a commit made on a stash's index commit, reached only from a
/// remote-tracking branch.
pub fn remote_child_of_a_helper(dir: &TempDir) -> PathBuf {
    let root = base_repo(dir);
    stash(&root, &[]);
    let helper = hex(rev(&root, "stash@{0}^2"));
    git(&root, ["checkout", "-q", "--detach", &helper]);
    std::fs::write(root.join("c.txt"), "c\n").unwrap();
    git(&root, ["add", "c.txt"]);
    git(&root, ["commit", "-q", "-m", "child of the helper"]);
    let child = git(&root, ["rev-parse", "HEAD"]);
    git(&root, ["update-ref", "refs/remotes/origin/c", &child]);
    git(&root, ["checkout", "-q", "main"]);
    root
}

/// `remote_head_on_a_helper`: `refs/remotes/origin/HEAD` as an ordinary ref (not symbolic) that
/// points at a stash's index commit: `git log --remotes` walks it, so the helper is a row.
pub fn remote_head_on_a_helper(dir: &TempDir) -> PathBuf {
    let root = base_repo(dir);
    stash(&root, &[]);
    let helper = hex(rev(&root, "stash@{0}^2"));
    git(&root, ["update-ref", "refs/remotes/origin/HEAD", &helper]);
    root
}

/// `seam_lost`: main has R (1000) and a tip (5000); a lost commit L (2000) on R, and a stash S
/// (4000) made on L. No branch reaches L.
pub fn seam_lost(dir: &TempDir) -> PathBuf {
    let root = new_repo_at(dir);
    commit_at(&root, 1000, "a.txt");
    git_at(&root, 1000, &["checkout", "-q", "-b", "lost"]);
    commit_at(&root, 2000, "l.txt");
    std::fs::write(root.join("a.txt"), "dirty\n").unwrap();
    git_at(&root, 4000, &["stash", "push", "-q"]);
    git_at(&root, 4000, &["checkout", "-q", "main"]);
    git_at(&root, 4000, &["branch", "-q", "-D", "lost"]);
    commit_at(&root, 5000, "m.txt");
    root
}

/// `merge_and_its_second_parent`: main's tip is a `--no-ff` merge M of a one-commit branch X
/// (the branch is deleted). The reflog names M and X, in the order `x_first` says. M has the
/// shape of a stash and a ref names it; X has one parent and is M's second parent.
pub fn merge_and_its_second_parent(dir: &TempDir, x_first: bool) -> PathBuf {
    let root = new_repo_at(dir);
    commit_at(&root, 1000, "a.txt");
    git_at(&root, 1000, &["checkout", "-q", "-b", "f"]);
    commit_at(&root, 2000, "f.txt");
    let x = git_at(&root, 2000, &["rev-parse", "HEAD"]);
    git_at(&root, 3000, &["checkout", "-q", "main"]);
    git_at(&root, 3000, &["merge", "-q", "--no-ff", "--no-edit", "f"]);
    git_at(&root, 3000, &["branch", "-q", "-D", "f"]);
    let m = git_at(&root, 3000, &["rev-parse", "HEAD"]);
    let mut ids = [(x, "x"), (m, "m")];
    if !x_first {
        ids.reverse();
    }
    let text: String = ids
        .iter()
        .enumerate()
        .map(|(n, (id, name))| reflog_line(ZERO, id, n + 1, &format!("WIP on main: {name}")))
        .collect();
    write_reflog(&root, &text);
    root
}
