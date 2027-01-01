//! The commit loader against the real `git`, in small repositories made by the generator or by
//! plain git commands.
mod load_support;
mod support;

use std::collections::HashMap;

use gitmedussa_core::*;
use gitmedussa_testrepo::{Options, generate, make_small_repo};
use load_support::*;
use support::*;

/// The history as plain Git prints it, as an independent oracle.
fn oracle(repo: &std::path::Path) -> Vec<Vec<String>> {
    let out = git(
        repo,
        [
            "log",
            "--date-order",
            "--format=%H%x09%P%x09%an%x09%ae%x09%at%x09%ai%x09%s",
            "--branches",
            "--remotes",
            "--tags",
            "HEAD",
        ],
    );
    out.lines()
        .map(|l| l.split('\t').map(str::to_string).collect())
        .collect()
}

fn offset_minutes(ai: &str) -> i16 {
    let tz = ai.rsplit(' ').next().unwrap();
    let sign = if tz.starts_with('-') { -1 } else { 1 };
    let n: i16 = tz[1..].parse().unwrap();
    sign * ((n / 100) * 60 + n % 100)
}

#[test]
fn a_generated_repository_loads_exactly_as_git_prints_it() {
    let dir = TempDir::new("gen");
    let repo = dir.path().join("repo");
    let summary = make_small_repo(&repo, 400, 3).unwrap();
    let l = load(&repo, LoadOptions::default());
    assert_eq!(l.total(), Some(summary.commits), "{:?}", l.shape());
    let expected = oracle(&repo);
    assert_eq!(expected.len() as u32, summary.commits);
    assert_eq!(l.store.row_count(), summary.commits);
    for (row, want) in expected.iter().enumerate() {
        let c = l.store.commit(row as u32).unwrap();
        assert_eq!(c.id.to_hex().as_str(), want[0], "row {row}");
        let parents: Vec<String> = c.parents.iter().map(|p| p.to_hex().to_string()).collect();
        assert_eq!(parents.join(" "), want[1], "row {row}");
        assert_eq!(c.author_name, want[2]);
        assert_eq!(c.author_email, want[3]);
        assert_eq!(c.author_time.to_string(), want[4]);
        assert_eq!(c.author_utc_offset_minutes, offset_minutes(&want[5]));
        assert_eq!(c.subject, want[6]);
    }
    assert!(l.store.commit(summary.commits).is_none());
    assert!(l.store.author_count() > 1);
}

#[test]
fn every_parent_comes_below_its_children() {
    let dir = TempDir::new("order");
    let repo = dir.path().join("repo");
    let summary = make_small_repo(&repo, 600, 11).unwrap();
    assert!(summary.merges > 0);
    let l = load(&repo, LoadOptions::default());
    let mut row_of = HashMap::new();
    for row in 0..l.store.row_count() {
        row_of.insert(l.store.commit(row).unwrap().id, row);
    }
    for row in 0..l.store.row_count() {
        for p in l.store.commit(row).unwrap().parents {
            assert!(row_of[p] > row, "parent of row {row} is above it");
        }
    }
}

#[test]
fn events_come_in_order_opened_first_finished_last() {
    let dir = TempDir::new("events");
    let repo = dir.path().join("repo");
    make_small_repo(&repo, 300, 1).unwrap();
    let l = load(&repo, LoadOptions::default());
    let shape = l.shape();
    assert_eq!(shape[0], "opened");
    assert_eq!(*shape.last().unwrap(), "finished");
    assert_eq!(shape.iter().filter(|s| **s == "opened").count(), 1);
    assert_eq!(shape.iter().filter(|s| **s == "refs").count(), 1);
    assert_eq!(shape.iter().filter(|s| **s == "finished").count(), 1);
    assert!(shape.contains(&"commits"));
}

#[test]
fn the_first_batch_is_small_and_later_ones_obey_the_size() {
    let dir = TempDir::new("batches");
    let repo = dir.path().join("repo");
    make_small_repo(&repo, 500, 2).unwrap();
    let l = load(
        &repo,
        LoadOptions {
            first_batch: 7,
            batch: 50,
            ..LoadOptions::default()
        },
    );
    let sizes = l.batch_sizes();
    assert!(sizes[0] >= 1 && sizes[0] <= 7, "{sizes:?}");
    assert!(
        sizes[1..].iter().all(|&n| (1..=50).contains(&n)),
        "{sizes:?}"
    );
    assert_eq!(sizes.iter().sum::<usize>(), 500);
    assert!(sizes.len() >= 10);
}

#[test]
fn opened_reports_the_work_tree_and_the_commit_graph() {
    let dir = TempDir::new("opened");
    let with = dir.path().join("with");
    make_small_repo(&with, 50, 1).unwrap();
    let without = dir.path().join("without");
    generate(
        &without,
        &Options {
            commit_graph: false,
            ..Options::small(50)
        },
    )
    .unwrap();
    let a = load(&with, LoadOptions::default());
    let info = a.opened().unwrap();
    assert_eq!(info.commit_graph, CommitGraph::Single);
    assert!(same_folder(info.work_tree.as_ref().unwrap(), &with));
    assert!(!info.is_bare);
    let b = load(&without, LoadOptions::default());
    assert_eq!(b.opened().unwrap().commit_graph, CommitGraph::Missing);
    assert_eq!(b.total(), Some(50));
}

#[test]
fn a_folder_inside_the_work_tree_loads_the_repository() {
    let dir = TempDir::new("inside");
    let repo = make_repo(&dir.path().join("repo"), 3);
    let deep = repo.join("x").join("y");
    std::fs::create_dir_all(&deep).unwrap();
    let l = load(&deep, LoadOptions::default());
    assert_eq!(l.total(), Some(3));
    assert!(same_folder(
        l.opened().unwrap().work_tree.as_ref().unwrap(),
        &repo
    ));
}

#[test]
fn refs_label_the_right_rows_with_the_checked_out_branch_first() {
    let dir = TempDir::new("refs");
    let repo = dir.path().join("repo");
    let summary = make_small_repo(&repo, 300, 5).unwrap();
    let l = load(&repo, LoadOptions::default());
    let refs = l.refs();
    assert_eq!(refs.len(), 1);
    let refs = refs[0];
    let count = |k: RefKind| refs.iter().filter(|r| r.kind == k).count() as u32;
    assert_eq!(count(RefKind::LocalBranch), summary.branches);
    assert_eq!(count(RefKind::RemoteBranch), summary.remote_branches);
    assert_eq!(count(RefKind::Tag), summary.tags);
    assert_eq!(count(RefKind::Head), 0, "HEAD is on a branch");
    let checked: Vec<_> = refs.iter().filter(|r| r.is_checked_out).collect();
    assert_eq!(checked.len(), 1);
    assert_eq!(checked[0].name, "main");
    assert_eq!(checked[0].target.to_hex().as_str(), summary.head);
    // The checked-out branch's row shows it first.
    let head_row = (0..l.store.row_count())
        .find(|&r| l.store.commit(r).unwrap().id.to_hex().as_str() == summary.head)
        .unwrap();
    assert_eq!(l.store.labels(head_row)[0].name, "main");
    // Every tag, annotated or not, points at the commit `git` peels it to.
    for tag in refs.iter().filter(|r| r.kind == RefKind::Tag) {
        let want = git(
            &repo,
            ["rev-parse", &format!("refs/tags/{}^{{commit}}", tag.name)],
        );
        assert_eq!(tag.target.to_hex().as_str(), want, "tag {}", tag.name);
    }
    assert!(summary.annotated_tags > 0);
    // Every label sits on the row of its target.
    for row in 0..l.store.row_count() {
        for label in l.store.labels(row) {
            assert_eq!(label.target, l.store.commit(row).unwrap().id);
        }
    }
    let labelled: usize = (0..l.store.row_count())
        .map(|r| l.store.labels(r).len())
        .sum();
    assert_eq!(labelled, refs.len(), "every ref found its commit");
    // No stash, no notes, no remote HEAD.
    assert!(
        refs.iter()
            .all(|r| r.kind != RefKind::Stash && !r.name.ends_with("/HEAD"))
    );
}

#[test]
fn a_detached_head_shows_as_a_head_label_even_off_every_branch() {
    let dir = TempDir::new("detached");
    let repo = make_repo(&dir.path().join("repo"), 3);
    git(&repo, ["checkout", "-q", "--detach", "HEAD~1"]);
    git(
        &repo,
        ["commit", "-q", "--allow-empty", "-m", "detached work"],
    );
    let head = git(&repo, ["rev-parse", "HEAD"]);
    let l = load(&repo, LoadOptions::default());
    assert_eq!(
        l.total(),
        Some(4),
        "the detached commit is on no branch but is shown"
    );
    let refs = l.refs()[0];
    assert!(refs.iter().all(|r| !r.is_checked_out));
    let h: Vec<_> = refs.iter().filter(|r| r.kind == RefKind::Head).collect();
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].name, "HEAD");
    assert_eq!(h[0].target.to_hex().as_str(), head);
    let row = (0..l.store.row_count())
        .find(|&r| l.store.commit(r).unwrap().subject == "detached work")
        .expect("the detached commit is loaded");
    assert_eq!(l.store.labels(row)[0].name, "HEAD");
}

#[test]
fn an_empty_repository_finishes_with_no_commits() {
    let dir = TempDir::new("empty");
    let repo = dir.path().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, ["init", "-q"]);
    let l = load(&repo, LoadOptions::default());
    assert_eq!(l.shape(), ["opened", "refs", "finished"]);
    assert_eq!(l.total(), Some(0));
    assert!(l.refs()[0].is_empty());
}

#[test]
fn an_unborn_head_with_other_branches_still_loads_them() {
    let dir = TempDir::new("unborn");
    let repo = make_repo(&dir.path().join("repo"), 3);
    git(&repo, ["checkout", "-q", "--orphan", "fresh"]);
    let l = load(&repo, LoadOptions::default());
    assert_eq!(l.total(), Some(3), "{:?}", l.shape());
    let refs = l.refs()[0];
    assert!(refs.iter().all(|r| r.name != "HEAD"));
}

#[test]
fn tags_of_trees_do_not_break_the_load() {
    let dir = TempDir::new("treetag");
    let repo = make_repo(&dir.path().join("repo"), 2);
    let tree = git(&repo, ["rev-parse", "HEAD^{tree}"]);
    git(&repo, ["tag", "tree-tag", &tree]);
    git(&repo, ["tag", "-a", "-m", "m", "tag-of-tree", &tree]);
    git(&repo, ["tag", "-a", "-m", "m", "ok-tag", "HEAD~1"]);
    let l = load(&repo, LoadOptions::default());
    assert_eq!(l.total(), Some(2));
    let names: Vec<_> = l.refs()[0]
        .iter()
        .filter(|r| r.kind == RefKind::Tag)
        .map(|r| r.name.as_str())
        .collect();
    assert_eq!(names, ["ok-tag"]);
}

#[test]
fn a_bare_repository_loads_without_a_work_tree() {
    let dir = TempDir::new("bare");
    let repo = make_repo(&dir.path().join("repo"), 3);
    let bare = dir.path().join("bare.git");
    git(
        dir.path(),
        [
            "clone",
            "-q",
            "--bare",
            repo.to_str().unwrap(),
            bare.to_str().unwrap(),
        ],
    );
    let l = load(&bare, LoadOptions::default());
    assert_eq!(l.total(), Some(3));
    let info = l.opened().unwrap();
    assert!(info.is_bare);
    assert!(info.work_tree.is_none());
}

#[test]
fn a_commit_that_is_not_utf8_is_converted_not_refused() {
    let dir = TempDir::new("latin1");
    let repo = make_repo(&dir.path().join("repo"), 1);
    let tree = git(&repo, ["rev-parse", "HEAD^{tree}"]);
    let parent = git(&repo, ["rev-parse", "HEAD"]);
    let mut object = format!("tree {tree}\nparent {parent}\nauthor Jos").into_bytes();
    object.push(0xe9);
    object.extend_from_slice(b" <jose@example.com> 1700000000 +0100\ncommitter C <c@example.com> 1700000000 +0100\n\ncaf");
    object.push(0xe9);
    object.extend_from_slice(b"\ttab\n\nbody line\n");
    let id = {
        use std::io::Write;
        let mut child = std::process::Command::new(system_git())
            .current_dir(&repo)
            .args([
                "hash-object",
                "-t",
                "commit",
                "-w",
                "--literally",
                "--stdin",
            ])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(&object).unwrap();
        let out = child.wait_with_output().unwrap();
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    };
    git(&repo, ["update-ref", "refs/heads/odd", &id]);
    let l = load(&repo, LoadOptions::default());
    assert_eq!(l.total(), Some(2));
    let c = l.store.commit(0).unwrap();
    assert_eq!(c.id.to_hex().as_str(), id);
    assert_eq!(c.author_name, "Jos\u{fffd}");
    assert_eq!(c.subject, "caf\u{fffd}\ttab", "the subject only, no body");
    assert_eq!(c.author_utc_offset_minutes, 60);
}

#[test]
fn a_folder_that_is_not_a_repository_fails_without_opening() {
    let dir = TempDir::new("plain");
    let plain = dir.path().join("notes");
    std::fs::create_dir_all(&plain).unwrap();
    let l = load(&plain, LoadOptions::default());
    assert_eq!(l.shape(), ["failed"]);
    assert!(
        matches!(l.failure(), Some(Error::NotARepository { .. })),
        "{:?}",
        l.failure()
    );
    let l = load(&dir.path().join("missing"), LoadOptions::default());
    assert!(matches!(l.failure(), Some(Error::NotARepository { .. })));
}

#[test]
fn a_missing_git_fails_with_git_not_found() {
    let dir = TempDir::new("nogit");
    let l = load(
        dir.path(),
        LoadOptions {
            git: Some(dir.path().join(git_file_name())),
            ..LoadOptions::default()
        },
    );
    assert_eq!(l.shape(), ["failed"]);
    assert_eq!(l.failure(), Some(&Error::GitNotFound));
}

#[test]
fn a_git_that_is_too_old_fails_with_git_too_old() {
    let dir = TempDir::new("old");
    let fake = install_fake_git(dir.path(), "version\ngit version 2.30.1");
    let l = load(dir.path(), options_with(&fake));
    assert!(
        matches!(l.failure(), Some(Error::GitTooOld { .. })),
        "{:?}",
        l.failure()
    );
    assert_eq!(l.shape(), ["failed"]);
}

#[test]
fn a_sha256_repository_is_an_unsupported_repository() {
    let dir = TempDir::new("sha256");
    let repo = dir.path().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    if !std::process::Command::new(system_git())
        .current_dir(&repo)
        .args(["init", "-q", "--object-format=sha256"])
        .status()
        .unwrap()
        .success()
    {
        return; // this Git cannot make one
    }
    git(&repo, ["commit", "-q", "--allow-empty", "-m", "x"]);
    let l = load(&repo, LoadOptions::default());
    assert_eq!(
        l.failure(),
        Some(&Error::UnsupportedRepository(UnsupportedReason::Sha256))
    );
}

#[test]
fn the_load_leaves_the_repository_as_it_was() {
    let dir = TempDir::new("readonly");
    let repo = dir.path().join("repo");
    make_small_repo(&repo, 100, 1).unwrap();
    let before = git(&repo, ["status", "--porcelain=v1", "--ignored"]);
    let listing = |p: &std::path::Path| {
        let mut files: Vec<_> = walk(p);
        files.sort();
        files
    };
    let files = listing(&repo.join(".git"));
    load(&repo, LoadOptions::default());
    assert_eq!(
        git(&repo, ["status", "--porcelain=v1", "--ignored"]),
        before
    );
    assert_eq!(
        listing(&repo.join(".git")),
        files,
        "nothing was written under .git"
    );
}

fn walk(dir: &std::path::Path) -> Vec<(std::path::PathBuf, u64)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        let meta = entry.metadata().unwrap();
        if meta.is_dir() {
            out.extend(walk(&path));
        } else {
            out.push((path, meta.len()));
        }
    }
    out
}

#[test]
fn a_tag_of_a_tag_is_labelled_with_its_commit_or_left_out_never_an_error() {
    let dir = TempDir::new("nested");
    let repo = make_repo(&dir.path().join("repo"), 2);
    git(&repo, ["tag", "-a", "-m", "m", "inner", "HEAD"]);
    git(
        &repo,
        [
            "-c",
            "advice.nestedTag=false",
            "tag",
            "-a",
            "-m",
            "m",
            "outer",
            "inner",
        ],
    );
    let head = git(&repo, ["rev-parse", "HEAD"]);
    let l = load(&repo, LoadOptions::default());
    assert_eq!(l.total(), Some(2));
    let tags: Vec<_> = l.refs()[0]
        .iter()
        .filter(|r| r.kind == RefKind::Tag)
        .collect();
    assert!(tags.iter().any(|t| t.name == "inner"));
    // Current Git peels all the way; an older one may leave `outer` out. Either way it is
    // never pointed at the wrong commit.
    assert!(tags.iter().all(|t| t.target.to_hex().as_str() == head));
}

/// A repository whose `core.worktree` names a folder inside another repository still loads its own
/// history and refs, and `Opened` names its own git dir.
#[test]
fn a_core_worktree_inside_another_repository_does_not_change_what_is_loaded() {
    let dir = TempDir::new("worktreeredirect");
    let other = make_repo(&dir.path().join("other"), 5);
    let inside = other.join("inside");
    std::fs::create_dir_all(&inside).unwrap();
    let repo = make_repo(&dir.path().join("repo"), 2);
    // Forward slashes: a backslash in a config value is an escape.
    let value = inside.to_string_lossy().replace('\\', "/");
    git(&repo, ["config", "core.worktree", &value]);
    let l = load(&repo, LoadOptions::default());
    assert_eq!(l.total(), Some(2), "{:?}", l.failure());
    let info = l.opened().unwrap();
    assert!(same_folder(&info.git_dir, &repo.join(".git")), "{info:?}");
    let head = git(&repo, ["rev-parse", "HEAD"]);
    let first = l.store.commit(0).unwrap().id.to_hex();
    assert_eq!(first.as_str(), head.trim());
    assert!(
        l.refs()
            .iter()
            .all(|refs| refs.iter().all(|r| r.name != "inside"))
    );
}

/// `Opened` says whether the work tree holds the opened folder: it does at the top and in a
/// subfolder, and it does not when `core.worktree` names a folder elsewhere (a git dir whose work
/// tree has no `.git` of its own), which is still named as the work tree for the watcher.
#[test]
fn opened_says_whether_the_work_tree_holds_the_opened_folder() {
    let dir = TempDir::new("openedinside");
    let repo = make_repo(&dir.path().join("repo"), 2);
    let sub = repo.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    for folder in [&repo, &sub] {
        let l = load(folder, LoadOptions::default());
        let info = l.opened().unwrap();
        assert!(info.opened_inside_work_tree, "{folder:?}: {info:?}");
        assert!(same_folder(info.work_tree.as_deref().unwrap(), &repo));
    }
    let elsewhere = dir.path().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let value = elsewhere.to_string_lossy().replace('\\', "/");
    git(&repo, ["config", "core.worktree", &value]);
    let l = load(&repo, LoadOptions::default());
    assert_eq!(l.total(), Some(2), "{:?}", l.failure());
    let info = l.opened().unwrap();
    assert!(!info.opened_inside_work_tree, "{info:?}");
    assert!(
        same_folder(info.work_tree.as_deref().unwrap(), &elsewhere),
        "still named, for the watcher: {info:?}"
    );
}

/// `Opened` names the common dir beside the git dir: the same folder for an ordinary repository,
/// the main checkout's `.git` for a linked worktree (whose refs live there).
#[test]
fn opened_names_the_common_dir_of_a_linked_worktree() {
    let dir = TempDir::new("commondir");
    let root = make_repo(&dir.path().join("main"), 2);
    git(&root, ["worktree", "add", "-q", "-b", "side", "../linked"]);
    let main = load(&root, LoadOptions::default());
    let info = main.opened().unwrap();
    assert!(same_folder(&info.common_dir, &info.git_dir), "{info:?}");
    let linked = load(&dir.path().join("linked"), LoadOptions::default());
    let info = linked.opened().unwrap();
    assert!(
        same_folder(&info.common_dir, &root.join(".git")),
        "{info:?}"
    );
    assert!(!same_folder(&info.git_dir, &info.common_dir), "{info:?}");
}

/// A file called `HEAD` in the work tree and a branch called `HEAD` (`refs/heads/HEAD`) change
/// nothing: every commit loads and the branch is a label like any other.
#[test]
fn a_file_and_a_branch_called_head_load_like_any_other() {
    let dir = TempDir::new("headnames");
    let repo = make_repo(&dir.path().join("repo"), 0);
    std::fs::write(repo.join("HEAD"), "a file\n").unwrap();
    git(&repo, ["add", "HEAD"]);
    git(&repo, ["commit", "-q", "-m", "one"]);
    git(&repo, ["commit", "-q", "--allow-empty", "-m", "two"]);
    git(&repo, ["update-ref", "refs/heads/HEAD", "HEAD~1"]);
    let l = load(&repo, LoadOptions::default());
    assert_eq!(l.total(), Some(2), "{:?}", l.failure());
    let one = git(&repo, ["rev-parse", "HEAD~1"]);
    let row = (0..2)
        .find(|&r| l.store.commit(r).unwrap().id.to_hex().as_str() == one)
        .unwrap();
    let names: Vec<_> = l
        .store
        .labels(row)
        .iter()
        .map(|r| (r.kind, r.name.as_str()))
        .collect();
    assert_eq!(names, [(RefKind::LocalBranch, "HEAD")]);
}

/// A linked worktree and the `.git` folder itself load through the pinned runs: the same rows as
/// the main checkout, and in the worktree its own branch is the checked-out one.
#[test]
fn a_linked_worktree_and_the_git_folder_load_the_whole_history() {
    let dir = TempDir::new("linkedload");
    let root = make_repo(&dir.path().join("main"), 2);
    git(&root, ["worktree", "add", "-q", "-b", "side", "../linked"]);
    let linked = dir.path().join("linked");
    git(&linked, ["commit", "-q", "--allow-empty", "-m", "on side"]);
    let l = load(&linked, LoadOptions::default());
    assert_eq!(l.total(), Some(3), "{:?}", l.failure());
    let head = git(&linked, ["rev-parse", "HEAD"]);
    assert_eq!(l.store.commit(0).unwrap().id.to_hex().as_str(), head);
    let first = l.store.labels(0);
    assert_eq!(
        (first[0].name.as_str(), first[0].is_checked_out),
        ("side", true)
    );
    assert!(
        l.refs()[0]
            .iter()
            .any(|r| r.name == "main" && !r.is_checked_out)
    );

    let g = load(&root.join(".git"), LoadOptions::default());
    assert_eq!(g.total(), Some(3), "{:?}", g.failure());
    assert!(g.opened().unwrap().work_tree.is_none());
}
