//! The product's runs that compare commits (the changed files of a commit, the history and the
//! stashes) never start an external diff program or a textconv filter that a repository's
//! config, `.gitattributes` or a submodule's config names.
//!
//! Each trap is first shown armed: plain `git` starts the program (a marker file appears). Only
//! then do the product's reads run, and the marker must never appear. The exact options that
//! hold the programs off (`--no-ext-diff --no-textconv --submodule=short` right after the
//! subcommand) are pinned by the engine's own table of typed runs.
mod support;

use std::path::{Path, PathBuf};

use gitmedussa_core::{changed_files, list_stashes, Git, ObjectId, Repository};
use support::*;

struct Trap {
    _dir: TempDir,
    root: PathBuf,
    /// Created by the program the config points at, if it ever runs.
    marker: PathBuf,
    first: String,
    second: String,
}

/// A repository with two commits changing `a.txt` from `old` to `new` lines, a stash, and a
/// program that writes `marker` when it is run (the fake `git`'s `marker` mode, which prints
/// nothing), named as the external diff, the textconv filter and the diff driver.
fn trap() -> Trap {
    let dir = TempDir::new("diff-trap");
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    std::fs::write(root.join("a.txt"), "old line\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "one"]);
    let first = git(&root, ["rev-parse", "HEAD"]);
    std::fs::write(root.join("a.txt"), "new line\n").unwrap();
    git(&root, ["commit", "-q", "-am", "two"]);
    let second = git(&root, ["rev-parse", "HEAD"]);
    std::fs::write(root.join("a.txt"), "stashed line\n").unwrap();
    git(&root, ["stash", "-q"]);
    let (program, marker) = marker_program(&dir.path().join("trap"));
    git(&root, ["config", "diff.external", &program]);
    std::fs::write(root.join(".gitattributes"), "*.txt diff=evil\n").unwrap();
    git(&root, ["config", "diff.evil.textconv", &program]);
    git(&root, ["config", "diff.evil.command", &program]);
    Trap {
        _dir: dir,
        root,
        marker,
        first,
        second,
    }
}

fn repository(root: &Path) -> Repository {
    Git::start(None)
        .expect("tests need git on PATH")
        .open(root)
        .unwrap()
}

fn id(hex: &str) -> ObjectId {
    ObjectId::from_hex(hex).unwrap()
}

#[test]
fn the_trap_is_armed_plain_git_runs_the_external_program_and_textconv() {
    // Without this, the tests below could pass because the config was never honoured.
    let t = trap();
    git(&t.root, ["diff", t.first.as_str(), t.second.as_str()]);
    assert!(t.marker.exists(), "git did not run diff.external");
    std::fs::remove_file(&t.marker).unwrap();
    git(
        &t.root,
        ["diff-tree", "-p", "--textconv", &t.first, &t.second],
    );
    assert!(t.marker.exists(), "git did not run textconv");
}

#[test]
fn the_changed_files_never_run_an_external_diff_or_textconv() {
    let t = trap();
    let repo = repository(&t.root);
    let files = changed_files(&repo, id(&t.second), Some(id(&t.first))).unwrap();
    assert!(!t.marker.exists(), "an external program ran");
    assert_eq!(files.len(), 1);
    assert_eq!(files.get(0).unwrap().path(), b"a.txt");
    let summary = files.summary();
    assert!(summary.lines_final);
    assert_eq!((summary.lines_added, summary.lines_removed), (1, 1));
    let root = changed_files(&repo, id(&t.first), None).unwrap();
    assert!(
        !t.marker.exists(),
        "an external program ran for a root commit"
    );
    assert_eq!(root.len(), 1);
}

#[test]
fn the_history_and_the_stashes_never_run_one_either() {
    let t = trap();
    let repo = repository(&t.root);
    let stashes = list_stashes(&repo).unwrap();
    assert_eq!(stashes.len(), 1);
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = gitmedussa_core::start_load(
        t.root.clone(),
        gitmedussa_core::LoadOptions::default(),
        move |event| {
            let finished = matches!(event, gitmedussa_core::LoadEvent::Finished { .. });
            let failed = matches!(event, gitmedussa_core::LoadEvent::Failed(_));
            if finished || failed {
                let _ = tx.send(finished);
            }
            true
        },
    )
    .unwrap();
    handle.join();
    assert_eq!(rx.recv().ok(), Some(true), "the history loads");
    assert!(!t.marker.exists(), "an external program ran");
}

/// A superproject whose only change between two commits is a new commit inside a submodule. With
/// `diff.submodule=diff` Git shows that change by running a child `git diff` inside the
/// submodule, which reads the *submodule's* config (`.git/modules/sub/config`): there,
/// `diff.external` names the trap program. The child does not inherit `--no-ext-diff`.
struct SubmoduleTrap {
    _dir: TempDir,
    root: PathBuf,
    marker: PathBuf,
    first: String,
    second: String,
}

fn submodule_trap() -> SubmoduleTrap {
    let dir = TempDir::new("diff-submodule-trap");
    let inner = dir.path().join("inner");
    std::fs::create_dir_all(&inner).unwrap();
    git(&inner, ["init", "-q"]);
    std::fs::write(inner.join("x.txt"), "old inner\n").unwrap();
    git(&inner, ["add", "."]);
    git(&inner, ["commit", "-q", "-m", "inner one"]);

    let root = dir.path().join("super");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    let inner_url = inner.to_string_lossy().replace('\\', "/");
    git(
        &root,
        [
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "add",
            "-q",
            inner_url.as_str(),
            "sub",
        ],
    );
    git(&root, ["commit", "-q", "-m", "super one"]);
    let first = git(&root, ["rev-parse", "HEAD"]);

    let sub = root.join("sub");
    std::fs::write(sub.join("x.txt"), "new inner\n").unwrap();
    git(&sub, ["commit", "-q", "-am", "inner two"]);
    git(&root, ["add", "sub"]);
    git(&root, ["commit", "-q", "-m", "super two"]);
    let second = git(&root, ["rev-parse", "HEAD"]);

    let (program, marker) = marker_program(&dir.path().join("trap"));
    git(&root, ["config", "diff.submodule", "diff"]);
    // Written to the submodule's own config, not the superproject's.
    git(&sub, ["config", "diff.external", &program]);
    SubmoduleTrap {
        _dir: dir,
        root,
        marker,
        first,
        second,
    }
}

#[test]
fn the_submodule_trap_is_armed_plain_git_runs_the_submodules_external_diff() {
    let t = submodule_trap();
    // `--no-ext-diff --no-textconv` alone are not enough for a submodule.
    git(
        &t.root,
        [
            "log",
            "-p",
            "-1",
            "--no-ext-diff",
            "--no-textconv",
            t.second.as_str(),
        ],
    );
    assert!(
        t.marker.exists(),
        "the submodule's diff.external did not run, so this test proves nothing"
    );
}

#[test]
fn the_changed_files_never_let_a_submodule_run_its_external_diff() {
    let t = submodule_trap();
    let repo = repository(&t.root);
    let files = changed_files(&repo, id(&t.second), Some(id(&t.first))).unwrap();
    assert!(!t.marker.exists(), "a submodule's external diff ran");
    assert_eq!(files.len(), 1);
    assert_eq!(files.get(0).unwrap().path(), b"sub");
}
