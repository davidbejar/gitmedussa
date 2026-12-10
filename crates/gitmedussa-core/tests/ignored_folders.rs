//! The folders Git ignores as a whole, read from real repositories: what is reported, what must
//! never be (a folder holding a tracked file or a submodule), and what a hostile excludes file
//! can and cannot do.
mod support;

use std::path::{Path, PathBuf};

use gitmedussa_core::{
    ignored_folders, read_status, Git, IgnoredFolders, Repository, MAX_IGNORED_FOLDERS,
};
use support::*;

fn repository(root: &Path) -> Repository {
    Git::start(None)
        .expect("tests need git on PATH")
        .open(root)
        .unwrap()
}

fn read(root: &Path) -> IgnoredFolders {
    ignored_folders(&repository(root))
        .unwrap()
        .expect("a work tree")
}

/// A relative path from `/`-separated parts, with this system's separators.
fn rel(path: &str) -> PathBuf {
    path.split('/').collect()
}

fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(rel(path));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

/// A repository with one commit holding `src/a.rs` and the `.gitignore` given.
fn repo(dir: &TempDir, gitignore: &str) -> PathBuf {
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    // No automatic maintenance after the commit: it runs detached and may still be writing
    // (`objects/maintenance.lock`) while a test checks that the read writes nothing.
    git(&root, ["config", "maintenance.auto", "false"]);
    git(&root, ["config", "gc.auto", "0"]);
    write(&root, ".gitignore", gitignore);
    write(&root, "src/a.rs", "a\n");
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "one"]);
    root
}

#[test]
fn only_folders_ignored_as_a_whole_are_reported() {
    let dir = TempDir::new("ignored-whole");
    let root = repo(
        &dir,
        "build/\n/target\n*.log\nonly-logs/*.log\nnode_modules/\nempty/\n",
    );
    write(&root, "build/debug/a.o", "o");
    write(&root, "target/x", "x");
    write(&root, "src/x.log", "l");
    write(&root, "only-logs/1.log", "l");
    write(&root, "web/node_modules/pkg/index.js", "j");
    write(&root, "web/app.js", "j");
    write(&root, "mixed/a.log", "l");
    write(&root, "mixed/u.txt", "u");
    write(&root, "newproj/a.txt", "a");
    write(&root, "newproj/node_modules/x/y", "y");
    std::fs::create_dir_all(root.join("empty")).unwrap();

    let list = read(&root);
    assert_eq!(
        list.folders(),
        [
            rel("build"),
            rel("empty"),
            rel("target"),
            rel("newproj/node_modules"),
            rel("web/node_modules"),
        ]
    );
    assert_eq!(list.more(), 0);
}

#[test]
fn a_folder_holding_a_force_added_file_is_never_reported_at_any_depth() {
    let dir = TempDir::new("ignored-forced");
    let root = repo(&dir, "gen/\n");
    write(&root, "gen/a/b/keep.txt", "k");
    git(&root, ["add", "-f", "gen/a/b/keep.txt"]);
    git(&root, ["commit", "-q", "-m", "forced"]);
    write(&root, "gen/a/b/out.o", "o");
    write(&root, "gen/a/c/x.o", "x");
    write(&root, "gen/top.o", "t");
    write(&root, "gen/other/y.o", "y");

    let list = read(&root);
    assert_eq!(list.folders(), [rel("gen/other"), rel("gen/a/c")]);
    for held in ["gen", "gen/a", "gen/a/b"] {
        assert!(
            !list.folders().contains(&rel(held)),
            "{held} holds a tracked file"
        );
    }
}

#[test]
fn a_force_added_file_only_staged_keeps_its_folders_unreported_too() {
    let dir = TempDir::new("ignored-staged");
    let root = repo(&dir, "gen/\n");
    write(&root, "gen/a/keep.txt", "k");
    write(&root, "gen/b/x.o", "x");
    assert_eq!(read(&root).folders(), [rel("gen")]);
    git(&root, ["add", "-f", "gen/a/keep.txt"]);
    assert_eq!(read(&root).folders(), [rel("gen/b")]);
}

#[test]
fn a_submodule_under_an_ignored_folder_is_not_reported() {
    let dir = TempDir::new("ignored-submodule");
    let root = repo(&dir, "vendor/\n");
    let sub = root.join("vendor").join("lib");
    std::fs::create_dir_all(&sub).unwrap();
    git(&sub, ["init", "-q"]);
    write(&sub, "s.txt", "s");
    git(&sub, ["add", "s.txt"]);
    git(&sub, ["commit", "-q", "-m", "sub"]);
    let head = git(&sub, ["rev-parse", "HEAD"]);
    git(
        &root,
        [
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("160000,{head},vendor/lib"),
        ],
    );
    git(&root, ["commit", "-q", "-m", "submodule"]);
    write(&root, "vendor/other/o.txt", "o");
    write(&sub, "build/x.o", "x");

    let list = read(&root);
    assert_eq!(list.folders(), [rel("vendor/other")]);
}

#[test]
fn an_ignored_nested_repository_is_one_folder() {
    let dir = TempDir::new("ignored-nested");
    let root = repo(&dir, "nested/\n");
    let nested = root.join("nested");
    std::fs::create_dir_all(&nested).unwrap();
    git(&nested, ["init", "-q"]);
    write(&nested, "n.txt", "n");
    git(&nested, ["add", "n.txt"]);
    git(&nested, ["commit", "-q", "-m", "n"]);

    assert_eq!(read(&root).folders(), [rel("nested")]);
}

#[test]
fn info_exclude_and_the_excludes_file_are_honoured() {
    let dir = TempDir::new("ignored-exclude");
    let root = repo(&dir, "");
    let excludes = dir.path().join("global-ignore");
    std::fs::write(&excludes, "global-out/\n").unwrap();
    let info = root.join(".git").join("info");
    std::fs::create_dir_all(&info).unwrap();
    std::fs::write(info.join("exclude"), "cache/\n").unwrap();
    git(
        &root,
        [
            "config",
            "core.excludesFile",
            &excludes.to_string_lossy().replace('\\', "/"),
        ],
    );
    write(&root, "cache/c", "c");
    write(&root, "global-out/g", "g");
    write(&root, "plain/p", "p");

    assert_eq!(read(&root).folders(), [rel("cache"), rel("global-out")]);
}

#[test]
fn an_excludes_file_that_ignores_everything_still_cannot_hide_a_tracked_folder() {
    // A hostile `core.excludesFile` only makes Git read a file. Ignoring every path is what an
    // ignore rule may do; claiming a folder that holds a tracked file would be a lie.
    let dir = TempDir::new("ignored-hostile");
    let root = repo(&dir, "");
    write(&root, "src/deep/b.rs", "b");
    git(&root, ["add", "src/deep/b.rs"]);
    git(&root, ["commit", "-q", "-m", "deep"]);
    let excludes = dir.path().join("everything");
    std::fs::write(&excludes, "*\n!src/\n*\n").unwrap();
    git(
        &root,
        [
            "config",
            "core.excludesFile",
            &excludes.to_string_lossy().replace('\\', "/"),
        ],
    );
    write(&root, "src/deep/gen/x", "x");
    write(&root, "untracked/u", "u");

    let list = read(&root);
    assert_eq!(list.folders(), [rel("untracked"), rel("src/deep/gen")]);

    // A missing excludes file is no rules. One that is a folder can make Git stop (Git 2.54 on
    // macOS does, for a plain status too): then the status read fails as well. Whatever Git
    // does, no folder is reported.
    let set_excludes = |target: &Path| {
        git(
            &root,
            [
                "config",
                "core.excludesFile",
                &target.to_string_lossy().replace('\\', "/"),
            ],
        );
    };
    set_excludes(&dir.path().join("missing"));
    assert!(read(&root).folders().is_empty());
    set_excludes(dir.path());
    match ignored_folders(&repository(&root)) {
        Err(_) => assert!(read_status(&repository(&root)).is_err()),
        Ok(list) => assert!(list.expect("a work tree").folders().is_empty()),
    }
}

#[test]
fn past_the_limit_the_shallowest_folders_are_kept_and_the_rest_counted() {
    let dir = TempDir::new("ignored-limit");
    let root = repo(&dir, "out*/\n");
    for i in 0..MAX_IGNORED_FOLDERS {
        write(&root, &format!("out{i:04}/f"), "f");
    }
    write(&root, "deep/a/out-deep/f", "f");
    write(&root, "deep/b/out-deeper/f", "f");

    let list = read(&root);
    assert_eq!(list.folders().len(), MAX_IGNORED_FOLDERS);
    assert_eq!(list.more(), 2);
    assert!(list.folders().iter().all(|f| f.components().count() == 1));
    assert_eq!(list.folders()[0], rel("out0000"));
}

/// A `git status` that prints the folders and then fails is an error, never a short list.
#[test]
fn a_status_run_that_fails_after_its_output_is_an_error() {
    let dir = TempDir::new("ignored-fails");
    let root = repo(&dir, "build/\n");
    write(&root, "build/x", "x");
    assert_eq!(read(&root).folders(), [rel("build")]);
    let fake = install_fake_git(
        &dir.path().join("proxy"),
        &format!("proxy\n{}\nfail-after-status\n", system_git().display()),
    );
    let repo = Git::start(Some(&fake)).unwrap().open(&root).unwrap();
    assert!(ignored_folders(&repo).is_err());
}

#[test]
fn a_bare_repository_has_no_folders_to_report() {
    let dir = TempDir::new("ignored-bare");
    let root = dir.path().join("bare.git");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q", "--bare"]);
    assert_eq!(ignored_folders(&repository(&root)).unwrap(), None);
}

#[test]
fn reading_writes_nothing() {
    let dir = TempDir::new("ignored-no-write");
    let root = repo(&dir, "build/\n");
    write(&root, "build/x", "x");
    write(&root, "src/a.rs", "changed\n");
    age_file(&root.join("src").join("a.rs"));
    let before = snapshot(dir.path());
    let list = read(&root);
    assert_eq!(list.folders(), [rel("build")]);
    assert_eq!(snapshot(dir.path()), before);
}

#[cfg(unix)]
#[test]
fn an_ignored_symlink_to_a_folder_is_not_a_folder() {
    let dir = TempDir::new("ignored-symlink");
    let root = repo(&dir, "link\nreal/\n");
    write(&root, "real/x", "x");
    std::os::unix::fs::symlink("real", root.join("link")).unwrap();
    assert_eq!(read(&root).folders(), [rel("real")]);
}

/// Item 20: Git that keeps case (`core.ignoreCase` false, or not set, which Git reads as false)
/// on a volume that ignores it can report a folder under a name the watcher's paths do not
/// match. The read then reports no folder at all, so nothing is silenced wrongly.
#[cfg(any(target_os = "macos", windows))]
#[test]
fn a_repository_that_keeps_case_on_a_volume_that_ignores_it_reports_no_folder() {
    let dir = TempDir::new("ignored-case");
    let root = repo(&dir, "build/\n");
    write(&root, "build/a.o", "o");
    git(&root, ["config", "core.ignorecase", "true"]);
    assert_eq!(read(&root).folders(), [rel("build")]);
    git(&root, ["config", "core.ignorecase", "false"]);
    let list = read(&root);
    assert!(list.folders().is_empty(), "{:?}", list.folders());
    assert_eq!(list.more(), 0);
    git(&root, ["config", "--unset", "core.ignorecase"]);
    let list = read(&root);
    assert!(
        list.folders().is_empty(),
        "not set is false, as Git reads it: {:?}",
        list.folders()
    );
}

/// Whether the read of `root` reported no folder: the guard fired. `root` ignores `build/`, which
/// holds a file, so a read the guard lets through reports it.
#[cfg(any(target_os = "macos", windows))]
fn guarded(root: &Path) -> bool {
    let list = read(root);
    match list.folders() {
        [] => true,
        [folder] if *folder == rel("build") => false,
        other => panic!("unexpected folders: {other:?}"),
    }
}

/// `core.ignoreCase` is read as Git reads a boolean: every spelling Git accepts, a key without a
/// value (true), an empty value (false), and the last value when it is set more than once.
#[cfg(any(target_os = "macos", windows))]
#[test]
fn the_guard_reads_core_ignore_case_as_git_parses_a_boolean() {
    let dir = TempDir::new("ignored-case-spellings");
    let root = repo(&dir, "build/\n");
    write(&root, "build/a.o", "o");
    for (value, keeps_case) in [
        ("true", false),
        ("yes", false),
        ("on", false),
        ("TRUE", false),
        ("On", false),
        ("1", false),
        ("-1", false),
        ("0x10", false),
        ("010", false),
        ("1k", false),
        ("false", true),
        ("no", true),
        ("off", true),
        ("nO", true),
        ("0", true),
        ("-0", true),
        ("0k", true),
        ("", true),
    ] {
        git(&root, ["config", "core.ignorecase", value]);
        assert_eq!(guarded(&root), keeps_case, "core.ignorecase={value:?}");
    }

    // A key without a value is true.
    let _ = git_lenient(&root, ["config", "--unset-all", "core.ignorecase"]);
    append_local_config(&root, "[core]\n\tignorecase\n");
    assert!(!guarded(&root), "a key without a value");

    // Set more than once: the last value wins.
    let _ = git_lenient(&root, ["config", "--unset-all", "core.ignorecase"]);
    git(&root, ["config", "--add", "core.ignorecase", "true"]);
    git(&root, ["config", "--add", "core.ignorecase", "false"]);
    assert!(guarded(&root), "true, then false");
    let _ = git_lenient(&root, ["config", "--unset-all", "core.ignorecase"]);
    git(&root, ["config", "--add", "core.ignorecase", "false"]);
    git(&root, ["config", "--add", "core.ignorecase", "yes"]);
    assert!(!guarded(&root), "false, then yes");
}

/// An included file is read as Git reads it, in its place in the order.
#[cfg(any(target_os = "macos", windows))]
#[test]
fn the_guard_follows_included_config_files() {
    let dir = TempDir::new("ignored-case-include");
    let root = repo(&dir, "build/\n");
    write(&root, "build/a.o", "o");
    let outside = dir.path().join("outside.cfg");
    std::fs::write(&outside, "[core]\n\tignorecase = false\n").unwrap();
    let include = outside.to_string_lossy().replace('\\', "/");
    let _ = git_lenient(&root, ["config", "--unset-all", "core.ignorecase"]);
    git(&root, ["config", "include.path", include.as_str()]);
    assert!(guarded(&root), "false in an included file");
    append_local_config(&root, "[core]\n\tignorecase = on\n");
    assert!(!guarded(&root), "on, after the include");
    std::fs::write(&outside, "[core]\n\tignorecase = 1\n").unwrap();
    let _ = git_lenient(&root, ["config", "--unset-all", "core.ignorecase"]);
    assert!(!guarded(&root), "1 in an included file");
}

/// A value Git does not accept as a boolean fails the read on a volume that ignores case, with
/// the error Git gives; so does one that is followed by a good value, since Git reads them all.
/// Git refuses to open a repository with such a value, so it is set after the open.
#[cfg(any(target_os = "macos", windows))]
#[test]
fn a_value_git_refuses_as_a_boolean_fails_the_read() {
    let dir = TempDir::new("ignored-case-bad");
    let root = repo(&dir, "build/\n");
    write(&root, "build/a.o", "o");
    let opened = repository(&root);
    for value in [
        "maybe",
        "0x",
        "1t",
        "1.0",
        "2147483648",
        "2097152k",
        "1 ",
        "08",
    ] {
        let _ = git_lenient(&root, ["config", "--unset-all", "core.ignorecase"]);
        git(&root, ["config", "--add", "core.ignorecase", value]);
        // Git's own error, whatever words this Git version uses for it.
        let refused = |what: &str| match ignored_folders(&opened) {
            Err(gitmedussa_core::Error::GitFailed {
                command,
                exit_code: Some(128),
                stderr,
            }) => {
                assert_eq!(command, "git config", "{what}");
                assert!(stderr.contains("core.ignorecase"), "{what}: {stderr}");
            }
            other => panic!("{what}: not refused: {other:?}"),
        };
        refused(&format!("{value:?}"));
        git(&root, ["config", "--add", "core.ignorecase", "true"]);
        refused(&format!("{value:?}, then true"));
    }
}

/// Appends `text` to the repository's own config file.
#[cfg(any(target_os = "macos", windows))]
fn append_local_config(root: &Path, text: &str) {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(root.join(".git").join("config"))
        .unwrap();
    file.write_all(text.as_bytes()).unwrap();
}

/// A config Git cannot read fails the read in its `git config` run, before any status run, as
/// it did when `core.ignoreCase` had a run of its own.
#[test]
fn a_config_git_cannot_read_fails_the_read_in_the_config_run() {
    let dir = TempDir::new("ignored-broken-config");
    let root = repo(&dir, "build/\n");
    write(&root, "build/a.o", "o");
    let opened = repository(&root);
    let mut config = std::fs::read(root.join(".git").join("config")).unwrap();
    config.extend_from_slice(b"[broken\n");
    std::fs::write(root.join(".git").join("config"), config).unwrap();
    match ignored_folders(&opened) {
        Err(gitmedussa_core::Error::GitFailed {
            command,
            exit_code: Some(128),
            ..
        }) => assert_eq!(command, "git config"),
        other => panic!("not a failed config run: {other:?}"),
    }
}

/// The subcommand of each run the recording fake `git` saw, in the order they started.
fn recorded_runs(record: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(record).unwrap_or_default();
    text.split("--run--\n")
        .skip(1)
        .map(|run| {
            let args: Vec<&str> = run.split("--env--\n").next().unwrap().lines().collect();
            let mut i = 0;
            while i < args.len() {
                match args[i] {
                    "-c" => i += 2,
                    a if a.starts_with('-') => i += 1,
                    a => return a.to_string(),
                }
            }
            String::new()
        })
        .collect()
}

/// One read of the ignored folders makes one `git config` run (the conversion config, which
/// also holds `core.ignoreCase`), then its `status` run; the guard, when it fires, stops after
/// the `config` run. On a volume that ignores case, a value whose meaning differs between Git
/// versions costs one more `git config` run, which asks Git itself.
#[test]
fn a_read_of_the_ignored_folders_makes_one_config_run() {
    let dir = TempDir::new("ignored-runs");
    let root = repo(&dir, "build/\n");
    write(&root, "build/a.o", "o");
    git(&root, ["config", "core.ignorecase", "true"]);
    let fake = install_fake_git(
        &dir.path().join("proxy"),
        &format!("proxy\n{}\nrecord\n", system_git().display()),
    );
    let repo = Git::start(Some(&fake)).unwrap().open(&root).unwrap();
    let record = dir.path().join("proxy").join("record.txt");
    let _ = std::fs::remove_file(&record);
    let list = ignored_folders(&repo).unwrap().unwrap();
    assert_eq!(list.folders(), [rel("build")]);
    assert_eq!(recorded_runs(&record), ["config", "status"]);

    if cfg!(any(target_os = "macos", windows)) {
        git(&root, ["config", "core.ignorecase", "false"]);
        std::fs::remove_file(&record).unwrap();
        let list = ignored_folders(&repo).unwrap().unwrap();
        assert!(list.folders().is_empty(), "{:?}", list.folders());
        assert_eq!(recorded_runs(&record), ["config"]);

        git(&root, ["config", "core.ignorecase", "0x1"]);
        std::fs::remove_file(&record).unwrap();
        let list = ignored_folders(&repo).unwrap().unwrap();
        assert_eq!(list.folders(), [rel("build")]);
        assert_eq!(recorded_runs(&record), ["config", "config", "status"]);

        git(&root, ["config", "core.ignorecase", "0x0"]);
        std::fs::remove_file(&record).unwrap();
        let list = ignored_folders(&repo).unwrap().unwrap();
        assert!(list.folders().is_empty(), "{:?}", list.folders());
        assert_eq!(recorded_runs(&record), ["config", "config"]);
    }
}

/// The guard reads nothing it should not and writes nothing.
#[cfg(any(target_os = "macos", windows))]
#[test]
fn the_guarded_read_writes_nothing() {
    let dir = TempDir::new("ignored-case-no-write");
    let root = repo(&dir, "build/\n");
    write(&root, "build/x", "x");
    git(&root, ["config", "core.ignorecase", "false"]);
    let before = snapshot(dir.path());
    assert!(read(&root).folders().is_empty());
    assert_eq!(snapshot(dir.path()), before);
}

/// A Windows folder made case-sensitive (`fsutil file setCaseSensitiveInfo`, as WSL does) keeps
/// case: Git there keeps case too, and the folders are reported. Skips where the switch is not
/// available, except on the CI runners (`GITMEDUSSA_TEST_MACHINE_WIDE` set), where it must be.
#[cfg(windows)]
#[test]
fn a_windows_folder_that_keeps_case_is_not_guarded() {
    let dir = TempDir::new("ignored-case-sensitive");
    let base = dir.path().join("cs");
    std::fs::create_dir_all(&base).unwrap();
    let switched = std::process::Command::new("fsutil.exe")
        .args(["file", "setCaseSensitiveInfo"])
        .arg(&base)
        .arg("enable")
        .output();
    match &switched {
        Ok(out) if out.status.success() => {}
        other => {
            assert!(
                !std::env::var("GITMEDUSSA_TEST_MACHINE_WIDE").is_ok_and(|v| !v.is_empty()),
                "the CI runners can make a case-sensitive folder: {other:?}"
            );
            eprintln!("SKIP: no case-sensitive folder here: {other:?}");
            return;
        }
    }
    // Made after the switch, so it inherits it.
    let root = base.join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    git(&root, ["config", "core.ignorecase", "false"]);
    write(&root, ".gitignore", "build/\n");
    write(&root, "a.txt", "a\n");
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "one"]);
    write(&root, "build/x", "x");
    assert!(
        std::fs::metadata(root.join(".GIT")).is_err(),
        "the folder keeps case"
    );
    assert_eq!(read(&root).folders(), [rel("build")]);
}
