//! Stashes, read from the reflog of `refs/stash` through the safe `git log` builder: every
//! entry, its helper commits, its files (the untracked ones it saved included) and their diffs.
mod support;

use std::path::{Path, PathBuf};

use gitmedussa_core::{
    list_stashes, stash_file_diff, stash_files, DiffOutcome, FileRequest, Git, ObjectId,
    ObjectReader, Repository, Stash,
};
use support::*;

fn repository(root: &Path) -> Repository {
    Git::start(None)
        .expect("tests need git on PATH")
        .open(root)
        .unwrap()
}

fn id(text: &str) -> ObjectId {
    ObjectId::from_hex(text).unwrap()
}

fn rev(root: &Path, spec: &str) -> ObjectId {
    id(&git(root, ["rev-parse", spec]))
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Three stashes, oldest first: on `main` with untracked files and a message; on `main` with a
/// staged new file; on a detached `HEAD`.
fn repo(dir: &TempDir) -> PathBuf {
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    std::fs::write(root.join("a.txt"), "one\ntwo\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "first"]);

    std::fs::write(root.join("a.txt"), "one\nTWO\n").unwrap();
    std::fs::write(root.join("loose.txt"), "loose\n").unwrap();
    git(&root, ["stash", "push", "-q", "-u", "-m", "my message"]);

    std::fs::write(root.join("new.txt"), "new\n").unwrap();
    git(&root, ["add", "new.txt"]);
    git(&root, ["stash", "push", "-q"]);

    git(&root, ["checkout", "-q", "--detach"]);
    std::fs::write(root.join("a.txt"), "detached\n").unwrap();
    git(&root, ["stash", "push", "-q"]);
    git(&root, ["checkout", "-q", "main"]);
    root
}

#[test]
fn a_repository_without_stashes_lists_none() {
    let dir = TempDir::new("stash-none");
    let root = dir.path().join("repo");
    make_repo(&root, 1);
    assert_eq!(list_stashes(&repository(&root)).unwrap(), []);
}

#[test]
fn a_repository_without_any_commit_lists_none() {
    let dir = TempDir::new("stash-unborn");
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    assert_eq!(list_stashes(&repository(&root)).unwrap(), []);
}

#[test]
fn every_stash_is_listed_newest_first_with_its_commits() {
    let dir = TempDir::new("stash-list");
    let root = repo(&dir);
    let stashes = list_stashes(&repository(&root)).unwrap();
    assert_eq!(stashes.len(), 3);
    let first = rev(&root, "HEAD");
    for (n, stash) in stashes.iter().enumerate() {
        assert_eq!(stash.index, n);
        assert_eq!(stash.id, rev(&root, &format!("stash@{{{n}}}")));
        assert_eq!(stash.base, first);
        assert_eq!(stash.index_commit, rev(&root, &format!("stash@{{{n}}}^2")));
        assert!(stash.time > 1_000_000_000);
    }
    assert_eq!(
        text(&stashes[0].message),
        format!(
            "WIP on (no branch): {} first",
            &first.to_hex().as_str()[..7]
        )
    );
    assert_eq!(stashes[0].branch, None);
    assert!(text(&stashes[1].message).starts_with("WIP on main: "));
    assert_eq!(stashes[1].branch.as_deref(), Some(&b"main"[..]));
    assert_eq!(text(&stashes[2].message), "On main: my message");
    assert_eq!(stashes[2].branch.as_deref(), Some(&b"main"[..]));
    assert_eq!(stashes[0].untracked_commit, None);
    assert_eq!(stashes[2].untracked_commit, Some(rev(&root, "stash@{2}^3")));
}

#[test]
fn a_stash_shaped_wrongly_is_skipped_and_the_others_keep_their_number() {
    let dir = TempDir::new("stash-odd");
    let root = repo(&dir);
    // Anything can be written to the stash reflog: here a plain commit.
    git(
        &root,
        ["update-ref", "-m", "not a stash", "refs/stash", "HEAD"],
    );
    let stashes = list_stashes(&repository(&root)).unwrap();
    let numbers: Vec<usize> = stashes.iter().map(|s| s.index).collect();
    assert_eq!(numbers, [1, 2, 3]);
}

fn names(files: &gitmedussa_core::ChangedFiles) -> Vec<String> {
    files.iter().map(|f| text(f.path())).collect()
}

fn by_index(stashes: &[Stash], n: usize) -> &Stash {
    stashes.iter().find(|s| s.index == n).unwrap()
}

#[test]
fn a_stash_holds_its_tracked_files_and_the_untracked_ones_it_saved() {
    let dir = TempDir::new("stash-files");
    let root = repo(&dir);
    let repo = repository(&root);
    let stashes = list_stashes(&repo).unwrap();

    let with_untracked = stash_files(&repo, by_index(&stashes, 2)).unwrap();
    assert_eq!(names(&with_untracked.tracked), ["a.txt"]);
    assert_eq!(
        names(with_untracked.untracked.as_ref().unwrap()),
        ["loose.txt"]
    );

    let staged_new = stash_files(&repo, by_index(&stashes, 1)).unwrap();
    assert_eq!(names(&staged_new.tracked), ["new.txt"]);
    assert!(staged_new.untracked.is_none());
}

#[test]
fn each_file_diffs_against_the_commit_the_stash_was_made_on() {
    let dir = TempDir::new("stash-diff");
    let root = repo(&dir);
    let repo = repository(&root);
    let stashes = list_stashes(&repo).unwrap();
    let stash = by_index(&stashes, 2);
    let files = stash_files(&repo, stash).unwrap();
    let mut reader = ObjectReader::new(&repo);

    let tracked = files.tracked.iter().next().unwrap();
    let outcome = stash_file_diff(&mut reader, &FileRequest::new(stash.id, &tracked));
    let DiffOutcome::Text(text) = outcome else {
        panic!("expected a text diff, got {outcome:?}");
    };
    assert_eq!(text.old, b"one\ntwo\n");
    assert_eq!(text.new, b"one\nTWO\n");

    let untracked = files.untracked.as_ref().unwrap().iter().next().unwrap();
    let outcome = stash_file_diff(&mut reader, &FileRequest::new(stash.id, &untracked));
    let DiffOutcome::Text(text) = outcome else {
        panic!("expected a text diff, got {outcome:?}");
    };
    assert!(text.old.is_empty());
    assert_eq!(text.new, b"loose\n");
}

#[test]
fn a_stash_whose_base_is_on_no_branch_still_works() {
    let dir = TempDir::new("stash-orphan-base");
    let root = repo(&dir);
    git(&root, ["checkout", "-q", "-b", "gone"]);
    std::fs::write(root.join("b.txt"), "b\n").unwrap();
    git(&root, ["add", "b.txt"]);
    git(&root, ["commit", "-q", "-m", "on a branch that will go"]);
    let base = rev(&root, "HEAD");
    std::fs::write(root.join("b.txt"), "b changed\n").unwrap();
    git(&root, ["stash", "push", "-q"]);
    git(&root, ["checkout", "-q", "main"]);
    git(&root, ["branch", "-q", "-D", "gone"]);

    let repo = repository(&root);
    let stashes = list_stashes(&repo).unwrap();
    let stash = by_index(&stashes, 0);
    assert_eq!(stash.base, base);
    assert_eq!(stash.branch.as_deref(), Some(&b"gone"[..]));
    let files = stash_files(&repo, stash).unwrap();
    assert_eq!(names(&files.tracked), ["b.txt"]);
    let mut reader = ObjectReader::new(&repo);
    let file = files.tracked.iter().next().unwrap();
    assert!(matches!(
        stash_file_diff(&mut reader, &FileRequest::new(stash.id, &file)),
        DiffOutcome::Text(_)
    ));
}

#[test]
fn a_stash_whose_commit_is_missing_does_not_shift_the_others() {
    let dir = TempDir::new("stash-missing");
    let root = repo(&dir);
    // The middle entry (`stash@{1}`) now names a commit that does not exist: Git skips it.
    let log = root.join(".git").join("logs").join("refs").join("stash");
    let text = std::fs::read_to_string(&log).unwrap();
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    assert_eq!(lines.len(), 3);
    let mut fields: Vec<&str> = lines[1].splitn(3, ' ').collect();
    let missing = "1234567890123456789012345678901234567890";
    fields[1] = missing;
    lines[1] = fields.join(" ");
    std::fs::write(&log, lines.join("\n") + "\n").unwrap();

    let stashes = list_stashes(&repository(&root)).unwrap();
    let numbers: Vec<usize> = stashes.iter().map(|s| s.index).collect();
    assert_eq!(numbers, [0, 2]);
    assert_eq!(stashes[1].id, rev(&root, "stash@{2}"));
}

/// A stash of 12 tracked files and 8 saved untracked ones.
fn big_stash(dir: &TempDir) -> PathBuf {
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q", "-b", "main"]);
    for n in 0..12 {
        std::fs::write(root.join(format!("f{n:02}.txt")), "one\n").unwrap();
    }
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "files"]);
    for n in 0..12 {
        std::fs::write(root.join(format!("f{n:02}.txt")), "two\n").unwrap();
    }
    for n in 0..8 {
        std::fs::write(root.join(format!("u{n:02}.txt")), "loose\n").unwrap();
    }
    git(&root, ["stash", "push", "-q", "-u"]);
    root
}

/// The core read keeps the cap and counts the rest: a stash of 500,000 files is not 500,000
/// records in memory.
#[test]
fn a_list_past_the_cap_keeps_the_cap_and_counts_the_rest() {
    let dir = TempDir::new("stash-cap");
    let root = big_stash(&dir);
    let repo = repository(&root);
    let stash = list_stashes(&repo).unwrap().remove(0);

    let all = stash_files(&repo, &stash).unwrap();
    assert_eq!(all.tracked.len(), 12);
    assert_eq!(all.tracked.omitted(), 0);

    let capped = gitmedussa_core::stash_files_capped(&repo, &stash, 5).unwrap();
    assert_eq!(
        names(&capped.tracked),
        ["f00.txt", "f01.txt", "f02.txt", "f03.txt", "f04.txt"]
    );
    assert_eq!((capped.tracked.omitted(), capped.tracked.total()), (7, 12));
    assert_eq!(capped.tracked.summary().modified, 12, "all are counted");
    let untracked = capped.untracked.as_ref().unwrap();
    assert_eq!(
        names(untracked),
        ["u00.txt", "u01.txt", "u02.txt", "u03.txt", "u04.txt"]
    );
    assert_eq!((untracked.omitted(), untracked.total()), (3, 8));
    assert_eq!(untracked.summary().added, 8);
    // What is kept is the cap's worth: less than the uncapped lists keep.
    assert!(
        capped.tracked.retained_bytes() < all.tracked.retained_bytes(),
        "{} against {}",
        capped.tracked.retained_bytes(),
        all.tracked.retained_bytes()
    );
    // A file that is kept still diffs.
    let mut reader = ObjectReader::new(&repo);
    let first = capped.tracked.iter().next().unwrap();
    let outcome = stash_file_diff(&mut reader, &FileRequest::new(stash.id, &first));
    assert!(matches!(outcome, DiffOutcome::Text(_)), "{outcome:?}");
}

/// The cap is a number the details panel's list limit is built on: both are a thousand files.
#[test]
fn the_cap_of_the_files_a_stash_read_keeps_is_a_thousand() {
    assert_eq!(gitmedussa_core::STASH_FILES_CAP, 1_000);
}
