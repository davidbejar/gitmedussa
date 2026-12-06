//! The commit loader with stashes, against the real `git`: a stash is one row of its own with its
//! base commit as its only parent, the helper commits Git makes for it are never rows, and a
//! stash on a commit no branch reaches still has its row and its base.
mod load_support;
mod support;

use std::path::{Path, PathBuf};

use gitmedussa_core::*;
use load_support::*;
use support::*;

fn rev(root: &Path, spec: &str) -> ObjectId {
    ObjectId::from_hex(&git(root, ["rev-parse", spec])).unwrap()
}

/// A repository with `main` holding two commits and a tracked file.
fn base_repo(dir: &TempDir) -> PathBuf {
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    std::fs::write(root.join("a.txt"), "one\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "first"]);
    std::fs::write(root.join("b.txt"), "two\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "second"]);
    root
}

fn row_of(l: &Load, id: ObjectId) -> Option<u32> {
    l.row_ids().iter().position(|x| *x == id).map(|r| r as u32)
}

#[test]
fn a_stash_is_one_row_above_its_base_with_the_base_as_its_only_parent() {
    let dir = TempDir::new("load-stash-one");
    let root = base_repo(&dir);
    std::fs::write(root.join("a.txt"), "changed\n").unwrap();
    git(&root, ["stash", "push", "-q", "-m", "half done"]);
    let stash = rev(&root, "stash@{0}");
    let base = rev(&root, "HEAD");

    let l = load(&root, LoadOptions::default());
    assert_eq!(l.total(), Some(3), "{:?}", l.shape());
    let stashes = l.stashes().expect("the stashes are announced");
    assert_eq!(stashes.len(), 1);
    assert_eq!(stashes[0].id, stash);
    let (stash_row, base_row) = (row_of(&l, stash).unwrap(), row_of(&l, base).unwrap());
    assert!(stash_row < base_row);
    let commit = l.store.commit(stash_row).unwrap();
    assert_eq!(commit.parents, [base]);
    assert_eq!(commit.subject, "On main: half done");
    assert_eq!(commit.author_name, "Test");
}

#[test]
fn the_stashes_are_announced_before_the_first_batch() {
    let dir = TempDir::new("load-stash-order");
    let root = base_repo(&dir);
    std::fs::write(root.join("a.txt"), "changed\n").unwrap();
    git(&root, ["stash", "push", "-q"]);
    let l = load(&root, LoadOptions::default());
    let shape = l.shape();
    let stashes = shape.iter().position(|w| *w == "stashes").unwrap();
    let first_batch = shape.iter().position(|w| *w == "commits").unwrap();
    assert!(shape[0] == "opened" && stashes < first_batch, "{shape:?}");
    assert_eq!(shape.iter().filter(|w| **w == "stashes").count(), 1);
}

#[test]
fn the_helper_commits_are_never_rows_even_with_untracked_files_and_a_ref_on_them() {
    let dir = TempDir::new("load-stash-helpers");
    let root = base_repo(&dir);
    std::fs::write(root.join("a.txt"), "changed\n").unwrap();
    std::fs::write(root.join("loose.txt"), "loose\n").unwrap();
    git(&root, ["stash", "push", "-q", "-u"]);
    let index_commit = rev(&root, "stash@{0}^2");
    let untracked_commit = rev(&root, "stash@{0}^3");
    // A branch on one helper and a tag on the other: Git then walks them as branch tips.
    git(
        &root,
        ["branch", "on-index", &index_commit.to_hex().to_string()],
    );
    git(
        &root,
        [
            "tag",
            "on-untracked",
            &untracked_commit.to_hex().to_string(),
        ],
    );

    let l = load(&root, LoadOptions::default());
    assert_eq!(l.total(), Some(3), "{:?}", l.shape());
    let ids = l.row_ids();
    assert!(!ids.contains(&index_commit));
    assert!(!ids.contains(&untracked_commit));
    let stash = l.stashes().unwrap()[0].clone();
    assert_eq!(stash.untracked_commit, Some(untracked_commit));
}

#[test]
fn a_ref_on_the_stash_commit_does_not_make_a_second_row() {
    let dir = TempDir::new("load-stash-ref");
    let root = base_repo(&dir);
    std::fs::write(root.join("a.txt"), "changed\n").unwrap();
    git(&root, ["stash", "push", "-q"]);
    let stash = rev(&root, "stash@{0}");
    git(&root, ["branch", "on-stash", &stash.to_hex().to_string()]);
    let l = load(&root, LoadOptions::default());
    assert_eq!(l.total(), Some(3));
    assert_eq!(l.row_ids().iter().filter(|id| **id == stash).count(), 1);
    let row = row_of(&l, stash).unwrap();
    assert_eq!(l.store.commit(row).unwrap().parents.len(), 1);
}

#[test]
fn several_stashes_on_one_base_are_several_rows() {
    let dir = TempDir::new("load-stash-many");
    let root = base_repo(&dir);
    for n in 0..3 {
        std::fs::write(root.join("a.txt"), format!("change {n}\n")).unwrap();
        git(&root, ["stash", "push", "-q", "-m", &format!("stash {n}")]);
    }
    let base = rev(&root, "HEAD");
    let l = load(&root, LoadOptions::default());
    assert_eq!(l.total(), Some(5), "{:?}", l.shape());
    let stashes = l.stashes().unwrap();
    assert_eq!(stashes.len(), 3);
    for stash in stashes {
        let row = row_of(&l, stash.id).expect("each stash has a row");
        assert_eq!(l.store.commit(row).unwrap().parents, [base]);
    }
    // Newest first, as the list says.
    let messages: Vec<String> = stashes
        .iter()
        .map(|s| String::from_utf8_lossy(&s.message).into_owned())
        .collect();
    assert_eq!(
        messages,
        ["On main: stash 2", "On main: stash 1", "On main: stash 0"]
    );
}

#[test]
fn a_stash_on_a_commit_no_branch_reaches_still_has_its_row_and_its_base() {
    let dir = TempDir::new("load-stash-orphan");
    let root = base_repo(&dir);
    git(&root, ["checkout", "-q", "--detach"]);
    std::fs::write(root.join("c.txt"), "lost\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "detached work"]);
    let lost = rev(&root, "HEAD");
    std::fs::write(root.join("c.txt"), "lost and changed\n").unwrap();
    git(&root, ["stash", "push", "-q"]);
    let stash = rev(&root, "stash@{0}");
    git(&root, ["checkout", "-q", "main"]);

    let l = load(&root, LoadOptions::default());
    assert_eq!(l.total(), Some(4), "{:?}", l.shape());
    let (stash_row, lost_row) = (row_of(&l, stash).unwrap(), row_of(&l, lost).unwrap());
    assert!(stash_row < lost_row);
    assert_eq!(l.store.commit(stash_row).unwrap().parents, [lost]);
}

#[test]
fn a_repository_without_stashes_announces_none_and_loads_as_before() {
    let dir = TempDir::new("load-stash-none");
    let root = base_repo(&dir);
    let l = load(&root, LoadOptions::default());
    assert!(l.stashes().is_none());
    assert!(!l.shape().contains(&"stashes"));
    assert_eq!(l.total(), Some(2));
    // A stash that was dropped leaves no entry either.
    std::fs::write(root.join("a.txt"), "changed\n").unwrap();
    git(&root, ["stash", "push", "-q"]);
    git(&root, ["stash", "drop", "-q"]);
    let l = load(&root, LoadOptions::default());
    assert!(l.stashes().is_none());
    assert_eq!(l.total(), Some(2));
}

#[test]
fn a_stash_whose_base_is_missing_costs_the_history_nothing() {
    let dir = TempDir::new("load-stash-broken");
    let root = base_repo(&dir);
    let head = rev(&root, "HEAD");
    let tree = git(&root, ["rev-parse", "HEAD^{tree}"]);
    // A commit shaped like a stash (two parents) whose first parent is not in the repository,
    // written to the stash reflog by hand.
    let missing = "1".repeat(40);
    let body = format!(
        "tree {tree}\nparent {missing}\nparent {}\nauthor T <t@example.com> 1700000000 +0000\n\
         committer T <t@example.com> 1700000000 +0000\n\nWIP on main: broken\n",
        head.to_hex()
    );
    let file = dir.path().join("broken-commit");
    std::fs::write(&file, body).unwrap();
    let broken = git(
        &root,
        [
            "hash-object",
            "-t",
            "commit",
            "-w",
            "--literally",
            file.to_str().unwrap(),
        ],
    );
    git(
        &root,
        [
            "update-ref",
            "--create-reflog",
            "-m",
            "WIP on main: broken",
            "refs/stash",
            &broken,
        ],
    );

    let l = load(&root, LoadOptions::default());
    assert_eq!(l.total(), Some(2), "{:?}", l.shape());
    assert!(l.failure().is_none());
}

/// Writes `count` real-shaped stashes (a stash commit with the base and an index commit as
/// parents) straight into the object store with `git fast-import`, and their reflog by hand:
/// `git stash` would take minutes. Returns the stash commit ids, newest first.
fn many_stashes(root: &Path, count: usize) -> Vec<ObjectId> {
    use std::io::Write;
    use std::process::{Command, Stdio};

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
    let marks = root.join("..").join("marks.txt");
    let mut child = Command::new(system_git())
        .current_dir(root)
        .arg("fast-import")
        .arg("--quiet")
        .arg(format!("--export-marks={}", marks.display()))
        .stdin(Stdio::piped())
        .spawn()
        .expect("git fast-import starts");
    child.stdin.take().unwrap().write_all(&input).unwrap();
    assert!(child.wait().unwrap().success());
    git(root, ["update-ref", "-d", "refs/tmp/i"]);
    git(root, ["update-ref", "-d", "refs/tmp/s"]);
    let marks = std::fs::read_to_string(&marks).unwrap();
    let by_mark: std::collections::HashMap<usize, ObjectId> = marks
        .lines()
        .map(|line| {
            let (mark, id) = line.split_once(' ').unwrap();
            (
                mark.trim_start_matches(':').parse().unwrap(),
                ObjectId::from_hex(id).unwrap(),
            )
        })
        .collect();
    let id_of = |mark: usize| by_mark[&mark];
    let ids: Vec<ObjectId> = (1..=count).map(|i| id_of(2 * i + 1)).collect();
    let mut log = String::new();
    let mut previous = "0".repeat(40);
    for (i, id) in ids.iter().enumerate() {
        let id = id.to_hex().to_string();
        log.push_str(&format!(
            "{previous} {id} x <x@example.com> {} +0000\tWIP on main: {}\n",
            1_001 + i,
            i + 1
        ));
        previous = id;
    }
    git(
        root,
        [
            "update-ref",
            "refs/stash",
            &ids.last().unwrap().to_hex().to_string(),
        ],
    );
    // After the ref, so that its own reflog entry is replaced by the whole list.
    std::fs::create_dir_all(root.join(".git/logs/refs")).unwrap();
    std::fs::write(root.join(".git/logs/refs/stash"), log).unwrap();
    ids.into_iter().rev().collect()
}

fn one_commit_repo(dir: &TempDir) -> PathBuf {
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    std::fs::write(root.join("a.txt"), "one\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "first"]);
    root
}

/// A thousand stashes are more than a Windows command line holds (565 fixed characters and 41
/// per start against 32,767), so the starts cannot be arguments.
#[test]
fn a_thousand_stashes_all_load() {
    let dir = TempDir::new("load-stash-1000");
    let root = one_commit_repo(&dir);
    let ids = many_stashes(&root, 1_000);
    let l = load(&root, LoadOptions::default());
    assert!(l.failure().is_none(), "{:?}", l.failure());
    assert_eq!(l.total(), Some(1_001));
    assert_eq!(l.stashes().map(Vec::len), Some(1_000));
    let rows = l.row_ids();
    assert!(ids.iter().all(|id| rows.contains(id)));
}

/// Thirty thousand ids are 1.2 MB: more than the command line of macOS holds (1 MiB).
#[test]
fn thirty_thousand_stashes_all_load() {
    let dir = TempDir::new("load-stash-30000");
    let root = one_commit_repo(&dir);
    many_stashes(&root, 30_000);
    let l = load(&root, LoadOptions::default());
    assert!(l.failure().is_none(), "{:?}", l.failure());
    assert_eq!(l.total(), Some(30_001));
    assert_eq!(l.stashes().map(Vec::len), Some(30_000));
}
