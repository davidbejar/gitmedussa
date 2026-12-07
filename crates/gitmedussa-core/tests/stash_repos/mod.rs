//! Repositories with stashes for the loader's tests, and the one check every one of them must
//! pass: **everything a load without the stashes shows is shown by the load with them**, as the
//! same rows in the same relative order with the same parents.
//!
//! Needs `mod support;` and `mod load_support;` in the test file that uses it.
#![allow(dead_code)]

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use gitmedussa_core::*;

use crate::load_support::{load, Load};
use crate::support::*;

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

/// A copy of the repository at `root` without the stash record: `logs/refs/stash`, `refs/stash`
/// and its line in `packed-refs` are gone. Only plain files and folders are copied (a pipe or a
/// link is left out).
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
}

/// The invariant. Loads the repository at `root` with `options`, and a copy of it without the
/// stash record with the default options and the real `git`; the rows of the second must be a
/// subsequence of the rows of the first, each with the parents it has there, and every parent of
/// every row of the first must be a row. Returns both loads.
pub fn assert_invariant(what: &str, root: &Path, options: LoadOptions) -> (Load, Load) {
    let with = load_bounded(root, options, what);
    assert!(with.failure().is_none(), "{what}: {:?}", with.failure());
    let scratch = TempDir::new("invariant-copy");
    let copy = scratch.path().join("copy");
    copy_without_the_stash(root, &copy);
    let without = load_bounded(&copy, LoadOptions::default(), what);
    assert!(
        without.failure().is_none(),
        "{what}: the copy: {:?}",
        without.failure()
    );
    assert_closed(&with);
    let (with_rows, without_rows) = (rows(&with), rows(&without));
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
    // The same relative order, with one allowance: Git orders commits of the same date by what
    // it walked first, which depends on where the walk starts, so two commits of one second that
    // are not each other's ancestors may swap (see the module documentation of the loader).
    // Every other pair keeps its order.
    let times = |l: &Load| -> HashMap<ObjectId, i64> {
        (0..l.store.row_count())
            .map(|row| {
                let commit = l.store.commit(row).unwrap();
                (commit.id, commit.author_time)
            })
            .collect()
    };
    let times = times(&with);
    for (i, (a, _)) in without_rows.iter().enumerate() {
        for (b, _) in &without_rows[i + 1..] {
            if with_at[a] > with_at[b] {
                assert_eq!(
                    times[a],
                    times[b],
                    "{what}: the rows {} and {} changed their order, and their dates differ",
                    hex(*a),
                    hex(*b)
                );
            }
        }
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
    assert!(Command::new("mkfifo")
        .arg(&file)
        .status()
        .unwrap()
        .success());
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
