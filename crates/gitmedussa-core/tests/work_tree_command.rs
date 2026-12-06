//! The safe builder for runs that read working files (`status`, `ls-files`): a repository's
//! config or attributes must never make gitMedussa start a clean filter, a process filter or
//! anything inside a submodule.
//!
//! Each trap is first shown armed: plain `git` runs the program (a marker file appears). Only
//! then is the same read made through `work_tree_command`, and the marker must never appear.
mod support;

use std::path::{Path, PathBuf};

use gitmedussa_core::{DiffSubcommand, Error, Git, Repository, WorkTreeSubcommand};
use support::*;

fn repository(root: &Path) -> Repository {
    Git::start(None)
        .expect("tests need git on PATH")
        .open(root)
        .unwrap()
}

struct FilterTrap {
    _dir: TempDir,
    root: PathBuf,
    marker: PathBuf,
}

/// A repository with `a.txt` (attribute `filter=x`) and `b.txt` (attribute `filter=p`, set in
/// `.git/info/attributes`), committed before the filters are configured. Then `filter.x.clean`
/// and `filter.p.process` (required) name the trap program, and both files get an old
/// modification time with the same size, so Git must compare their content.
fn filter_trap() -> FilterTrap {
    let dir = TempDir::new("wt-filter-trap");
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    std::fs::write(root.join(".gitattributes"), "a.txt filter=x\n").unwrap();
    std::fs::write(root.join("a.txt"), "hello\n").unwrap();
    std::fs::write(root.join("b.txt"), "world\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "one"]);
    std::fs::write(
        root.join(".git").join("info").join("attributes"),
        "b.txt filter=p\n",
    )
    .unwrap();
    let (program, marker) = marker_program(&dir.path().join("trap"));
    git(&root, ["config", "filter.x.clean", &program]);
    git(&root, ["config", "filter.p.process", &program]);
    git(&root, ["config", "filter.p.required", "true"]);
    age_file(&root.join("a.txt"));
    age_file(&root.join("b.txt"));
    FilterTrap {
        _dir: dir,
        root,
        marker,
    }
}

#[test]
fn the_filter_trap_is_armed_plain_git_status_runs_the_filter() {
    let t = filter_trap();
    git_lenient(&t.root, ["status", "--porcelain=v2"]);
    assert!(
        t.marker.exists(),
        "plain git status did not run the filter, so the tests below prove nothing"
    );
}

#[test]
fn status_through_the_builder_never_runs_a_clean_or_process_filter() {
    let t = filter_trap();
    let repo = repository(&t.root);
    let out = repo
        .work_tree_command(WorkTreeSubcommand::Status)
        .unwrap()
        .args(["--porcelain=v2", "-z"])
        .run()
        .unwrap();
    assert!(!t.marker.exists(), "a filter ran");
    // The raw content equals what was committed: nothing is modified.
    assert_eq!(String::from_utf8_lossy(&out), "");
}

#[test]
fn ls_files_through_the_builder_never_runs_a_filter_either() {
    let t = filter_trap();
    let repo = repository(&t.root);
    // `--modified` compares content, the same path status takes.
    repo.work_tree_command(WorkTreeSubcommand::LsFiles)
        .unwrap()
        .args(["--modified", "-z"])
        .run()
        .unwrap();
    assert!(!t.marker.exists(), "a filter ran");
}

#[test]
fn filters_from_an_included_file_with_odd_names_are_neutralised_too() {
    let t = filter_trap();
    let (program, marker) = marker_program(&t.root.parent().unwrap().join("trap2"));
    // A file included from the repository's config, as a system or user file could be: a name
    // with `=`, dots and capitals, which `-c` could not even express.
    let include = t.root.parent().unwrap().join("included.gitconfig");
    std::fs::write(
        &include,
        format!("[filter \"Odd=na.me\"]\n\tclean = {program}\n\trequired = true\n"),
    )
    .unwrap();
    let include_value = include.to_string_lossy().replace('\\', "/");
    git(&t.root, ["config", "include.path", &include_value]);
    // The working `.gitattributes` is what Git reads first; it need not be committed.
    std::fs::write(t.root.join(".gitattributes"), "a.txt filter=Odd=na.me\n").unwrap();

    git_lenient(&t.root, ["status", "--porcelain=v2"]);
    assert!(marker.exists(), "the included filter is not armed");
    std::fs::remove_file(&marker).unwrap();

    let repo = repository(&t.root);
    repo.work_tree_command(WorkTreeSubcommand::Status)
        .unwrap()
        .args(["--porcelain=v2"])
        .run()
        .unwrap();
    assert!(!marker.exists(), "the included filter ran");
}

struct SubmoduleTrap {
    _dir: TempDir,
    root: PathBuf,
    marker: PathBuf,
}

/// A superproject with a submodule whose *own* config names a clean filter and an fsmonitor
/// hook, with a touched file inside it.
fn submodule_trap() -> SubmoduleTrap {
    let dir = TempDir::new("wt-submodule-trap");
    let inner = dir.path().join("inner");
    std::fs::create_dir_all(&inner).unwrap();
    git(&inner, ["init", "-q"]);
    std::fs::write(inner.join(".gitattributes"), "x.txt filter=x\n").unwrap();
    std::fs::write(inner.join("x.txt"), "inner\n").unwrap();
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
    let (program, marker) = marker_program(&dir.path().join("trap"));
    let sub = root.join("sub");
    git(&sub, ["config", "filter.x.clean", &program]);
    age_file(&sub.join("x.txt"));
    SubmoduleTrap {
        _dir: dir,
        root,
        marker,
    }
}

#[test]
fn the_submodule_trap_is_armed_plain_git_status_runs_the_submodules_filter() {
    let t = submodule_trap();
    git_lenient(&t.root, ["status", "--porcelain=v2"]);
    assert!(
        t.marker.exists(),
        "plain git status did not run the submodule's filter, so the test below proves nothing"
    );
}

#[test]
fn status_through_the_builder_never_runs_anything_in_a_submodule() {
    let t = submodule_trap();
    let repo = repository(&t.root);
    repo.work_tree_command(WorkTreeSubcommand::Status)
        .unwrap()
        .args(["--porcelain=v2"])
        .run()
        .unwrap();
    assert!(!t.marker.exists(), "the submodule's filter ran");
}

fn refused(result: gitmedussa_core::Result<Vec<u8>>) -> String {
    match result {
        Err(Error::GitIo { detail, .. }) => detail,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn plain_status_and_ls_files_are_refused() {
    let t = filter_trap();
    let repo = repository(&t.root);
    for sub in ["status", "ls-files"] {
        let detail = refused(repo.command().arg(sub).run());
        assert!(detail.contains("work_tree_command"), "{sub}: {detail}");
        let detail = refused(repo.git().command().arg("-C").arg(&t.root).arg(sub).run());
        assert!(detail.contains("work_tree_command"), "{sub}: {detail}");
    }
    assert!(!t.marker.exists());
}

#[test]
fn options_and_variables_that_undo_the_builder_are_refused() {
    let t = filter_trap();
    let repo = repository(&t.root);
    let status = || repo.work_tree_command(WorkTreeSubcommand::Status).unwrap();
    let ls_files = || repo.work_tree_command(WorkTreeSubcommand::LsFiles).unwrap();
    for arg in [
        "--ignore-submodules=none",
        "--ignore-submodules",
        "--ignore-sub=untracked",
        "--ignore-",
    ] {
        refused(status().arg(arg).run());
    }
    for arg in ["--recurse-submodules", "--recurse"] {
        refused(ls_files().arg(arg).run());
    }
    for key in [
        "GIT_CONFIG_COUNT",
        "GIT_CONFIG_KEY_0",
        "GIT_CONFIG_PARAMETERS",
        "git_config_count",
    ] {
        refused(status().env(key, "0").run());
    }
    // Other options pass, and a path after `--` is not examined.
    status()
        .args([
            "--porcelain=v2",
            "--ignored=no",
            "--",
            "--ignore-submodules",
        ])
        .run()
        .unwrap();
    assert!(!t.marker.exists());
}

#[test]
fn the_negated_ignore_submodules_option_is_refused_in_every_form() {
    // `--no-ignore-submodules` resets the builder's `--ignore-submodules=dirty` to `none`, so
    // Git would run `status` inside the submodule with its own config.
    let t = submodule_trap();
    let repo = repository(&t.root);
    for arg in [
        "--no-ignore-submodules",
        "--no-ignore-sub",
        "--no-ignore-",
        "--no-ignore-submodules=all",
    ] {
        refused(
            repo.work_tree_command(WorkTreeSubcommand::Status)
                .unwrap()
                .args(["--porcelain=v2", arg])
                .run(),
        );
    }
    assert!(!t.marker.exists(), "the submodule's filter ran");
}

#[test]
fn a_pathspec_is_never_a_pattern() {
    // Without `--literal-pathspecs` from the builder, `[a].txt` would also match `a.txt`.
    let dir = TempDir::new("wt-literal");
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    std::fs::write(root.join("[a].txt"), "1").unwrap();
    std::fs::write(root.join("a.txt"), "2").unwrap();
    git(&root, ["add", "."]);
    let out = repository(&root)
        .work_tree_command(WorkTreeSubcommand::LsFiles)
        .unwrap()
        .args(["-z", "--", "[a].txt"])
        .run()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&out), "[a].txt\0");
}

#[test]
fn no_diff_builder_compares_the_work_tree() {
    // `git diff` without two revisions compares the working files, through their clean filter.
    // No diff builder may start such a run: `diff` has none (and, with `--no-index` too, is
    // refused as a plain run), and the others compare objects only.
    let t = filter_trap();
    let repo = repository(&t.root);
    for args in [vec!["diff"], vec!["diff", "--no-index", "a.txt", "b.txt"]] {
        refused(repo.command().args(args).run());
    }
    for sub in [
        DiffSubcommand::DiffTree,
        DiffSubcommand::Show,
        DiffSubcommand::Log,
    ] {
        let _ = repo.diff_command(sub).run();
        let _ = repo.diff_command(sub).arg("HEAD").run();
    }
    assert!(!t.marker.exists(), "a filter ran");
}
