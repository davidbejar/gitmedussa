//! Diffs of uncommitted files: staged (two blobs), unstaged (the index against the file on disk)
//! and untracked (all added), made by gitMedussa itself, never by a program the repository names.
mod support;

use std::path::{Path, PathBuf};

use gitmedussa_core::{
    read_status, work_tree_diff, DiffOutcome, Git, ObjectId, ObjectReader, Repository,
    UnchangedReason, WorkTreeDiff, WorkTreeFileRequest, WorkTreeSide,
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

fn diff(root: &Path, request: &WorkTreeFileRequest) -> WorkTreeDiff {
    let repo = repository(root);
    let mut reader = ObjectReader::new(&repo);
    work_tree_diff(&repo, &mut reader, request)
}

/// The added and removed lines of a text diff; (0, 0) for "unchanged".
fn counts(outcome: &WorkTreeDiff) -> (u32, u32) {
    match outcome {
        WorkTreeDiff::Diff(DiffOutcome::Text(text)) => {
            let stats = text.diff.stats();
            (stats.added, stats.removed)
        }
        WorkTreeDiff::Diff(DiffOutcome::Unchanged(_)) => (0, 0),
        other => panic!("expected a text diff, got {other:?}"),
    }
}

/// A repository with `a.txt` (three lines) committed.
fn base(dir: &TempDir) -> PathBuf {
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    std::fs::write(root.join("a.txt"), "one\ntwo\nthree\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "one"]);
    root
}

/// The unstaged request for `path`, against what the index holds.
fn unstaged(root: &Path, path: &str) -> WorkTreeFileRequest {
    WorkTreeFileRequest {
        side: WorkTreeSide::Unstaged,
        path: path.as_bytes().into(),
        old_blob: Some(id(&git(root, ["rev-parse", &format!(":{path}")]))),
        old_mode: 0o100644,
        new_blob: None,
        new_mode: 0o100644,
        ignore_whitespace: false,
        force: false,
    }
}

#[test]
fn an_unstaged_edit_is_the_index_against_the_file_on_disk() {
    let dir = TempDir::new("wtdiff-unstaged");
    let root = base(&dir);
    std::fs::write(root.join("a.txt"), "one\nTWO\nthree\nfour\n").unwrap();
    let s = read_status(&repository(&root)).unwrap().unwrap();
    let entry = s.unstaged().next().unwrap();
    let outcome = diff(&root, &WorkTreeFileRequest::unstaged(&entry));
    assert_eq!(counts(&outcome), (2, 1));
    let WorkTreeDiff::Diff(DiffOutcome::Text(text)) = outcome else {
        unreachable!()
    };
    assert_eq!(text.old, b"one\ntwo\nthree\n");
    assert_eq!(text.new, b"one\nTWO\nthree\nfour\n");
}

#[test]
fn a_staged_edit_is_head_against_the_index() {
    let dir = TempDir::new("wtdiff-staged");
    let root = base(&dir);
    std::fs::write(root.join("a.txt"), "one\nstaged\nthree\n").unwrap();
    git(&root, ["add", "a.txt"]);
    std::fs::write(root.join("a.txt"), "disk only\n").unwrap();
    let s = read_status(&repository(&root)).unwrap().unwrap();
    let entry = s.staged().next().unwrap();
    let outcome = diff(&root, &WorkTreeFileRequest::staged(&entry));
    let WorkTreeDiff::Diff(DiffOutcome::Text(text)) = outcome else {
        panic!("expected a text diff, got {outcome:?}");
    };
    assert_eq!(text.new, b"one\nstaged\nthree\n", "the index, not the disk");
    assert_eq!((text.diff.stats().added, text.diff.stats().removed), (1, 1));
}

#[test]
fn staged_additions_and_deletions_have_one_side() {
    let dir = TempDir::new("wtdiff-staged-sides");
    let root = base(&dir);
    std::fs::write(root.join("new.txt"), "n1\nn2\n").unwrap();
    git(&root, ["add", "new.txt"]);
    git(&root, ["rm", "-q", "a.txt"]);
    let s = read_status(&repository(&root)).unwrap().unwrap();
    let outcomes: Vec<(u32, u32)> = s
        .staged()
        .map(|e| counts(&diff(&root, &WorkTreeFileRequest::staged(&e))))
        .collect();
    assert_eq!(outcomes, [(0, 3), (2, 0)], "a.txt deleted, new.txt added");
}

#[test]
fn a_deleted_file_is_all_removed_and_an_untracked_file_all_added() {
    let dir = TempDir::new("wtdiff-deleted-untracked");
    let root = base(&dir);
    std::fs::remove_file(root.join("a.txt")).unwrap();
    std::fs::write(root.join("u.txt"), "u1\nu2\n").unwrap();
    let mut request = unstaged(&root, "a.txt");
    request.new_mode = 0;
    assert_eq!(counts(&diff(&root, &request)), (0, 3));
    let outcome = diff(&root, &WorkTreeFileRequest::untracked(b"u.txt"));
    assert_eq!(counts(&outcome), (2, 0));
}

/// The request that the file history's "Uncommitted changes" row makes: `HEAD`'s blob and mode as
/// the old side, and the file on disk as the new side (its mode, or 0 for a file gone). No core
/// piece is needed for it: an unstaged request already reads its new side from disk, and the
/// old side is whatever blob it names.
fn head_to_disk(root: &Path, path: &str, disk_mode: u32) -> WorkTreeFileRequest {
    WorkTreeFileRequest {
        side: WorkTreeSide::Unstaged,
        path: path.as_bytes().into(),
        old_blob: Some(id(&git(root, ["rev-parse", &format!("HEAD:{path}")]))),
        old_mode: 0o100644,
        new_blob: None,
        new_mode: disk_mode,
        ignore_whitespace: false,
        force: false,
    }
}

#[test]
fn a_request_with_the_head_blob_as_old_side_is_head_against_the_disk() {
    let dir = TempDir::new("wtdiff-head-to-disk");
    let root = base(&dir);
    // A staged edit and another, unstaged, edit of the same file: both are in the answer.
    std::fs::write(root.join("a.txt"), "one\nstaged\nthree\n").unwrap();
    git(&root, ["add", "a.txt"]);
    std::fs::write(root.join("a.txt"), "one\nstaged\nthree\nfour\n").unwrap();
    let outcome = diff(&root, &head_to_disk(&root, "a.txt", 0o100644));
    let WorkTreeDiff::Diff(DiffOutcome::Text(text)) = outcome else {
        panic!("expected a text diff, got {outcome:?}");
    };
    assert_eq!(text.old, b"one\ntwo\nthree\n", "HEAD, not the index");
    assert_eq!(
        text.new, b"one\nstaged\nthree\nfour\n",
        "the disk, not the index"
    );
    // A file deleted on disk is all removed (new mode 0); one staged for deletion too.
    std::fs::remove_file(root.join("a.txt")).unwrap();
    assert_eq!(
        counts(&diff(&root, &head_to_disk(&root, "a.txt", 0))),
        (0, 3)
    );
    // The limits and the refusals are the ones of every working-file diff.
    let mut large = head_to_disk(&root, "a.txt", 0o100644);
    std::fs::write(root.join("a.txt"), "x".repeat(6 * 1024 * 1024)).unwrap();
    let outcome = diff(&root, &large);
    assert!(
        matches!(
            outcome,
            WorkTreeDiff::Diff(DiffOutcome::TooLarge { forcible: true, .. })
        ),
        "{outcome:?}"
    );
    large.force = true;
    assert!(matches!(
        diff(&root, &large),
        WorkTreeDiff::Diff(DiffOutcome::Text(_))
    ));
    std::fs::write(root.join("a.txt"), b"bin\0ary").unwrap();
    assert!(matches!(
        diff(&root, &head_to_disk(&root, "a.txt", 0o100644)),
        WorkTreeDiff::Diff(DiffOutcome::Binary { .. })
    ));
}

/// A caller that stops a read while its first runs (`git config`, `git check-attr`) are still
/// going has no request in flight to cancel. The ticket it gave the reader before the call
/// must therefore still count when the reads start: they are refused, and no `cat-file` is
/// started for a read that was stopped.
#[test]
fn a_cancel_before_the_reads_start_refuses_them() {
    let dir = TempDir::new("wtdiff-early-cancel");
    let root = base(&dir);
    std::fs::write(root.join("a.txt"), "one\nedited\nthree\n").unwrap();
    let repo = repository(&root);
    let mut reader = ObjectReader::new(&repo);
    let canceller = reader.canceller();
    reader.set_ticket(canceller.ticket());
    canceller.cancel();
    let outcome = work_tree_diff(&repo, &mut reader, &unstaged(&root, "a.txt"));
    assert!(
        matches!(
            outcome,
            WorkTreeDiff::Diff(DiffOutcome::Failed(
                gitmedussa_core::Error::Cancelled { .. }
            ))
        ),
        "{outcome:?}"
    );
}

/// With no ticket from the caller, the diff takes the mark itself, at its first read, and the
/// reader keeps it: a cancel that comes later refuses the reader's next request. That is why a
/// reader is for one call (see the documentation of `work_tree_diff`).
#[test]
fn with_no_caller_ticket_the_mark_is_taken_by_the_diff_and_kept_by_the_reader() {
    let dir = TempDir::new("wtdiff-own-ticket");
    let root = base(&dir);
    std::fs::write(root.join("a.txt"), "one\nedited\nthree\n").unwrap();
    let repo = repository(&root);
    let mut reader = ObjectReader::new(&repo);
    let request = unstaged(&root, "a.txt");
    let first = work_tree_diff(&repo, &mut reader, &request);
    assert!(
        matches!(first, WorkTreeDiff::Diff(DiffOutcome::Text(_))),
        "{first:?}"
    );
    reader.canceller().cancel();
    let second = work_tree_diff(&repo, &mut reader, &request);
    assert!(
        matches!(
            second,
            WorkTreeDiff::Diff(DiffOutcome::Failed(
                gitmedussa_core::Error::Cancelled { .. }
            ))
        ),
        "a reader used after a cancel refuses: {second:?}"
    );
}

#[test]
fn a_file_gone_since_the_status_is_not_on_disk() {
    let dir = TempDir::new("wtdiff-gone");
    let root = base(&dir);
    // Untracked when the status was read, deleted since.
    let outcome = diff(&root, &WorkTreeFileRequest::untracked(b"vanished.txt"));
    assert!(matches!(outcome, WorkTreeDiff::NotOnDisk), "{outcome:?}");
    // Modified when the status was read, deleted since.
    std::fs::remove_file(root.join("a.txt")).unwrap();
    let outcome = diff(&root, &unstaged(&root, "a.txt"));
    assert!(matches!(outcome, WorkTreeDiff::NotOnDisk), "{outcome:?}");
    // A folder where the file was.
    std::fs::create_dir_all(root.join("a.txt")).unwrap();
    let outcome = diff(&root, &unstaged(&root, "a.txt"));
    assert!(matches!(outcome, WorkTreeDiff::NotOnDisk), "{outcome:?}");
}

#[test]
fn an_unchanged_file_and_a_mode_only_change_are_unchanged() {
    let dir = TempDir::new("wtdiff-same");
    let root = base(&dir);
    let outcome = diff(&root, &unstaged(&root, "a.txt"));
    assert!(
        matches!(
            outcome,
            WorkTreeDiff::Diff(DiffOutcome::Unchanged(UnchangedReason::SameBlob))
        ),
        "{outcome:?}"
    );
    let mut request = unstaged(&root, "a.txt");
    request.new_mode = 0o100755;
    assert!(matches!(
        diff(&root, &request),
        WorkTreeDiff::Diff(DiffOutcome::Unchanged(UnchangedReason::SameBlob))
    ));
}

#[test]
fn whitespace_can_be_ignored() {
    let dir = TempDir::new("wtdiff-whitespace");
    let root = base(&dir);
    std::fs::write(root.join("a.txt"), "one\n  two\nthree\n").unwrap();
    let mut request = unstaged(&root, "a.txt");
    assert_eq!(counts(&diff(&root, &request)), (1, 1));
    request.ignore_whitespace = true;
    assert!(matches!(
        diff(&root, &request),
        WorkTreeDiff::Diff(DiffOutcome::Unchanged(UnchangedReason::Whitespace))
    ));
}

#[test]
fn a_binary_file_gives_its_sizes() {
    let dir = TempDir::new("wtdiff-binary");
    let root = base(&dir);
    std::fs::write(root.join("bin.dat"), b"abc\0def").unwrap();
    let outcome = diff(&root, &WorkTreeFileRequest::untracked(b"bin.dat"));
    assert!(
        matches!(
            outcome,
            WorkTreeDiff::Diff(DiffOutcome::Binary {
                old_size: None,
                new_size: Some(7)
            })
        ),
        "{outcome:?}"
    );
}

#[test]
fn a_large_file_is_too_large_unless_forced() {
    let dir = TempDir::new("wtdiff-large");
    let root = base(&dir);
    let line = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n";
    let big = line.repeat(6 * 1024 * 1024 / line.len() + 1);
    std::fs::write(root.join("big.txt"), &big).unwrap();
    let mut request = WorkTreeFileRequest::untracked(b"big.txt");
    let outcome = diff(&root, &request);
    assert!(
        matches!(
            outcome,
            WorkTreeDiff::Diff(DiffOutcome::TooLarge { forcible: true, .. })
        ),
        "{outcome:?}"
    );
    request.force = true;
    let lines = big.lines().count() as u32;
    assert_eq!(counts(&diff(&root, &request)), (lines, 0));
}

#[test]
fn a_submodule_answers_without_reading_anything() {
    let dir = TempDir::new("wtdiff-submodule");
    let root = base(&dir);
    let commit = id(&git(&root, ["rev-parse", "HEAD"]));
    let request = WorkTreeFileRequest {
        side: WorkTreeSide::Unstaged,
        path: b"sub"[..].into(),
        old_blob: Some(commit),
        old_mode: 0o160000,
        new_blob: None,
        new_mode: 0o160000,
        ignore_whitespace: false,
        force: false,
    };
    assert!(matches!(
        diff(&root, &request),
        WorkTreeDiff::Diff(DiffOutcome::Submodule {
            old: Some(old),
            new: None
        }) if old == commit
    ));
}

#[test]
fn a_bare_repository_has_no_work_tree_to_diff() {
    let dir = TempDir::new("wtdiff-bare");
    let root = dir.path().join("bare.git");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q", "--bare"]);
    assert!(matches!(
        diff(&root, &WorkTreeFileRequest::untracked(b"x")),
        WorkTreeDiff::NoWorkTree
    ));
}

struct FilterTrap {
    _dir: TempDir,
    root: PathBuf,
    marker: PathBuf,
}

/// `a.txt` and `*.new` use a filter whose clean and process commands are the trap program.
fn filter_trap() -> FilterTrap {
    let dir = TempDir::new("wtdiff-filter");
    let root = base(&dir);
    std::fs::write(
        root.join(".gitattributes"),
        "a.txt filter=x\n*.new filter=x\n",
    )
    .unwrap();
    let (program, marker) = marker_program(&dir.path().join("trap"));
    git(&root, ["config", "filter.x.clean", &program]);
    git(&root, ["config", "filter.x.process", &program]);
    std::fs::write(root.join("a.txt"), "edited\n").unwrap();
    std::fs::write(root.join("b.new"), "new\n").unwrap();
    FilterTrap {
        _dir: dir,
        root,
        marker,
    }
}

#[test]
fn a_file_with_a_filter_is_not_diffed_and_nothing_runs() {
    let t = filter_trap();
    assert!(matches!(
        diff(&t.root, &unstaged(&t.root, "a.txt")),
        WorkTreeDiff::UsesFilter
    ));
    assert!(matches!(
        diff(&t.root, &WorkTreeFileRequest::untracked(b"b.new")),
        WorkTreeDiff::UsesFilter
    ));
    assert!(!t.marker.exists(), "a filter ran");
    // The control: Git itself would run it for this file.
    git_lenient(&t.root, ["diff", "--", "a.txt"]);
    assert!(t.marker.exists(), "the filter is not armed");
}

#[test]
fn a_filter_named_but_not_defined_converts_nothing() {
    let dir = TempDir::new("wtdiff-filter-undefined");
    let root = base(&dir);
    std::fs::write(root.join(".gitattributes"), "a.txt filter=nowhere\n").unwrap();
    std::fs::write(root.join("a.txt"), "one\ntwo\n").unwrap();
    assert_eq!(counts(&diff(&root, &unstaged(&root, "a.txt"))), (0, 1));
}

#[test]
fn a_staged_file_with_a_filter_shows_its_blobs_and_runs_nothing() {
    let t = filter_trap();
    let old = id(&git(&t.root, ["rev-parse", "HEAD:a.txt"]));
    let new = id(&git(
        &t.root,
        ["hash-object", "-w", "--no-filters", "a.txt"],
    ));
    let request = WorkTreeFileRequest {
        side: WorkTreeSide::Staged,
        path: b"a.txt"[..].into(),
        old_blob: Some(old),
        old_mode: 0o100644,
        new_blob: Some(new),
        new_mode: 0o100644,
        ignore_whitespace: false,
        force: false,
    };
    assert_eq!(counts(&diff(&t.root, &request)), (1, 3));
    assert!(!t.marker.exists(), "a filter ran");
}

#[test]
fn a_working_tree_encoding_is_not_converted() {
    let dir = TempDir::new("wtdiff-encoding");
    let root = base(&dir);
    std::fs::write(
        root.join(".gitattributes"),
        "a.txt working-tree-encoding=UTF-16\nu.txt working-tree-encoding=utf-8\n",
    )
    .unwrap();
    assert!(matches!(
        diff(&root, &unstaged(&root, "a.txt")),
        WorkTreeDiff::UsesEncoding
    ));
    // UTF-8 is Git's own encoding: nothing to convert.
    std::fs::write(root.join("u.txt"), "u\n").unwrap();
    assert_eq!(
        counts(&diff(&root, &WorkTreeFileRequest::untracked(b"u.txt"))),
        (1, 0)
    );
}

#[cfg(unix)]
#[test]
fn a_symlink_is_its_target_and_a_symlinked_folder_is_never_read() {
    let dir = TempDir::new("wtdiff-symlink");
    let root = base(&dir);
    std::os::unix::fs::symlink("a.txt", root.join("link")).unwrap();
    git(&root, ["add", "link"]);
    git(&root, ["commit", "-q", "-m", "link"]);
    std::fs::remove_file(root.join("link")).unwrap();
    std::os::unix::fs::symlink("elsewhere.txt", root.join("link")).unwrap();
    let mut request = unstaged(&root, "link");
    request.old_mode = 0o120000;
    request.new_mode = 0o120000;
    let WorkTreeDiff::Diff(DiffOutcome::Text(text)) = diff(&root, &request) else {
        panic!("expected a text diff");
    };
    assert_eq!(text.old, b"a.txt");
    assert_eq!(text.new, b"elsewhere.txt");

    // `dir/f.txt` is tracked; then `dir` becomes a symlink to a folder outside the work tree
    // that holds a file of the same name. Git sees `dir/f.txt` as deleted: so does the diff,
    // and the outside file is never read.
    std::fs::create_dir_all(root.join("dir")).unwrap();
    std::fs::write(root.join("dir").join("f.txt"), "inside\n").unwrap();
    git(&root, ["add", "dir"]);
    git(&root, ["commit", "-q", "-m", "dir"]);
    let outside = dir.path().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("f.txt"), "outside secret\n").unwrap();
    std::fs::remove_dir_all(root.join("dir")).unwrap();
    std::os::unix::fs::symlink(&outside, root.join("dir")).unwrap();
    let outcome = diff(&root, &unstaged(&root, "dir/f.txt"));
    assert!(
        matches!(outcome, WorkTreeDiff::NotOnDisk),
        "read through a symlinked folder: {outcome:?}"
    );
    // Asked for as the deletion Git reports, it is all removed.
    let mut request = unstaged(&root, "dir/f.txt");
    request.new_mode = 0;
    assert_eq!(counts(&diff(&root, &request)), (0, 1));
}

/// Git converts the line endings of regular files only: a symlink's target is its content as it
/// is, even under `text`.
#[cfg(unix)]
#[test]
fn a_symlink_target_is_never_converted() {
    let dir = TempDir::new("wtdiff-symlink-crlf");
    let root = base(&dir);
    std::fs::write(root.join(".gitattributes"), "* text\n").unwrap();
    std::os::unix::fs::symlink("x\r\ny", root.join("link")).unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "link"]);
    age_file_to(&root.join(".gitattributes"), 1_000_000_000);
    assert_eq!(git(&root, ["diff", "--numstat"]), "");
    let mut request = unstaged(&root, "link");
    request.old_mode = 0o120000;
    request.new_mode = 0o120000;
    assert!(matches!(
        diff(&root, &request),
        WorkTreeDiff::Diff(DiffOutcome::Unchanged(UnchangedReason::SameBlob))
    ));
}

#[cfg(unix)]
#[test]
fn a_named_pipe_is_never_opened() {
    let dir = TempDir::new("wtdiff-fifo");
    let root = base(&dir);
    std::fs::remove_file(root.join("a.txt")).unwrap();
    let made = std::process::Command::new("mkfifo")
        .arg(root.join("a.txt"))
        .status()
        .unwrap();
    assert!(made.success());
    let outcome = within(10, "a diff of a named pipe", move || {
        let root = root;
        matches!(
            diff(&root, &unstaged(&root, "a.txt")),
            WorkTreeDiff::NotOnDisk
        )
    });
    assert!(outcome);
}

// ---- line endings, against Git's own `diff --numstat` -------------------------------------

/// Commits `content` as the blob of `path` exactly as given (no conversion), then writes `disk`
/// to the file.
fn committed_as_is(root: &Path, path: &str, content: &[u8], disk: &[u8]) {
    std::fs::write(root.join(path), content).unwrap();
    let blob = git(root, ["hash-object", "-w", "--no-filters", path]);
    git(
        root,
        [
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("100644,{blob},{path}"),
        ],
    );
    std::fs::write(root.join(path), disk).unwrap();
}

/// Git's own added and removed lines for `path`, with `autocrlf` as the config value.
fn git_numstat(root: &Path, path: &str, autocrlf: &str) -> (u32, u32) {
    let setting = format!("core.autocrlf={autocrlf}");
    let out = git(root, ["-c", &setting, "diff", "--numstat", "--", path]);
    if out.is_empty() {
        return (0, 0);
    }
    let mut parts = out.split('\t');
    let added = parts.next().unwrap().parse().unwrap();
    let removed = parts.next().unwrap().parse().unwrap();
    (added, removed)
}

#[test]
fn line_endings_are_converted_as_git_converts_them() {
    // (autocrlf, .gitattributes, blob in the index, file on disk)
    let cases: &[(&str, &str, &[u8], &[u8])] = &[
        ("true", "", b"a\nb\nc\n", b"a\r\nb\r\nc\r\n"),
        ("true", "", b"a\nb\nc\n", b"a\r\nB\r\nc\r\n"),
        ("input", "", b"a\nb\nc\n", b"a\r\nb\r\nc\r\n"),
        ("false", "", b"a\nb\nc\n", b"a\r\nb\r\nc\r\n"),
        ("false", "f.txt text=auto\n", b"a\nb\n", b"a\r\nb\r\n"),
        ("false", "f.txt text\n", b"a\nb\n", b"a\r\nb\nc\r\n"),
        ("false", "f.txt eol=crlf\n", b"a\nb\n", b"a\r\nb\r\n"),
        ("false", "f.txt eol=lf\n", b"a\nb\n", b"a\r\nb\r\n"),
        ("true", "f.txt -text\n", b"a\nb\n", b"a\r\nb\r\n"),
        ("true", "f.txt crlf=input\n", b"a\nb\n", b"a\r\nb\r\n"),
        ("true", "f.txt -crlf\n", b"a\nb\n", b"a\r\nb\r\n"),
        // CR already in the index: "safer autocrlf" leaves the file alone.
        ("true", "", b"a\r\nb\n", b"a\r\nb\r\n"),
        // A lone CR makes the file binary-looking for the guess: no conversion.
        ("true", "", b"a\nb\n", b"a\rx\r\nb\r\n"),
        // `text` converts even a lone-CR file, but only CR before LF.
        ("false", "f.txt text\n", b"a\nb\n", b"a\rx\r\nb\r\n"),
    ];
    for (n, (autocrlf, attributes, blob, disk)) in cases.iter().enumerate() {
        let dir = TempDir::new(&format!("wtdiff-eol-{n}"));
        let root = base(&dir);
        git(&root, ["config", "core.autocrlf", autocrlf]);
        std::fs::write(root.join(".gitattributes"), attributes).unwrap();
        committed_as_is(&root, "f.txt", blob, disk);
        let ours = counts(&diff(&root, &unstaged(&root, "f.txt")));
        let theirs = git_numstat(&root, "f.txt", autocrlf);
        assert_eq!(ours, theirs, "case {n}: autocrlf={autocrlf} {attributes:?}");
    }
}

#[test]
fn an_untracked_file_is_converted_too() {
    let dir = TempDir::new("wtdiff-eol-untracked");
    let root = base(&dir);
    git(&root, ["config", "core.autocrlf", "true"]);
    std::fs::write(root.join("u.txt"), "a\r\nb\r\n").unwrap();
    let WorkTreeDiff::Diff(DiffOutcome::Text(text)) =
        diff(&root, &WorkTreeFileRequest::untracked(b"u.txt"))
    else {
        panic!("expected a text diff");
    };
    assert_eq!(text.new, b"a\nb\n");
}

#[test]
fn ident_keywords_are_collapsed_as_git_collapses_them() {
    let dir = TempDir::new("wtdiff-ident");
    let root = base(&dir);
    std::fs::write(root.join(".gitattributes"), "f.txt ident\n").unwrap();
    committed_as_is(
        &root,
        "f.txt",
        b"x $Id$ y\n$Id$\n",
        b"x $Id: 1234 $ y\n$Id: broken\nline $\n",
    );
    let ours = counts(&diff(&root, &unstaged(&root, "f.txt")));
    assert_eq!(ours, git_numstat(&root, "f.txt", "false"));
}
