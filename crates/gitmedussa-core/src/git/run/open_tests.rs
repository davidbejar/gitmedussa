//! Opening a repository, with the real `git`, in tiny repositories made with plain git commands;
//! the runs on an opened repository start in it and read it, whatever its config says. Also
//! shows that a repository's own config cannot undo the engine's protections. Some checks need
//! a run no typed run makes (`config --get`, `rev-parse --show-prefix`, a coloured format): they
//! build it here, with the same start every typed run gets.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::command::GitCommand;
use super::{in_repository, reading_work_tree, DIFF_SAFE};
use crate::error::{Error, UnsupportedReason};
use crate::git::{CommitGraph, ConversionConfig, Git, Repository};
use crate::test_support::*;

/// A `log` run on `repo` with the safe diff options.
fn log(repo: &Repository) -> GitCommand {
    in_repository(repo).arg("log").args(DIFF_SAFE)
}

/// A `show` run on `repo` with the safe diff options.
fn show(repo: &Repository) -> GitCommand {
    in_repository(repo).arg("show").args(DIFF_SAFE)
}

/// A `status` run on `repo` with every filter switched off, as the typed run starts.
fn status(repo: &Repository) -> GitCommand {
    let config = ConversionConfig::read(repo).unwrap();
    reading_work_tree(repo, &config)
        .unwrap()
        .args(["status", "--ignore-submodules=dirty"])
}

fn engine() -> Git {
    Git::start(None).expect("the test machines have a current git on PATH")
}

#[test]
fn the_root_of_a_work_tree_opens_that_repository() {
    let dir = TempDir::new("root");
    let root = make_repo(&dir.path().join("repo"), 1);
    let repo = engine().open(&root).unwrap();
    assert!(same_folder(repo.work_tree().unwrap(), &root));
    assert!(same_folder(repo.git_dir(), &root.join(".git")));
    assert!(same_folder(repo.common_dir(), &root.join(".git")));
    assert!(!repo.is_bare());
    assert_eq!(repo.commit_graph(), CommitGraph::Missing);
}

#[test]
fn a_folder_inside_a_work_tree_opens_the_repository_around_it() {
    let dir = TempDir::new("inside");
    let root = make_repo(&dir.path().join("repo"), 1);
    let deep = root.join("a").join("b");
    std::fs::create_dir_all(&deep).unwrap();
    let repo = engine().open(&deep).unwrap();
    assert!(same_folder(repo.work_tree().unwrap(), &root));
}

#[test]
fn a_folder_that_is_not_a_repository_says_so() {
    let dir = TempDir::new("plain");
    let plain = dir.path().join("notes");
    std::fs::create_dir_all(&plain).unwrap();
    assert_eq!(
        engine().open(&plain).unwrap_err(),
        Error::NotARepository { path: plain }
    );
}

#[test]
fn a_folder_that_does_not_exist_is_not_a_repository() {
    let dir = TempDir::new("nowhere");
    let missing = dir.path().join("missing");
    assert_eq!(
        engine().open(&missing).unwrap_err(),
        Error::NotARepository { path: missing }
    );
}

#[test]
fn a_file_is_not_a_repository() {
    let dir = TempDir::new("file");
    let file = dir.path().join("readme.txt");
    std::fs::write(&file, "hi").unwrap();
    assert_eq!(
        engine().open(&file).unwrap_err(),
        Error::NotARepository { path: file }
    );
}

#[test]
fn a_bare_repository_opens_without_a_work_tree() {
    let dir = TempDir::new("bare");
    let source = make_repo(&dir.path().join("source"), 2);
    git(dir.path(), ["clone", "-q", "--bare", "source", "bare.git"]);
    let bare = dir.path().join("bare.git");
    let repo = engine().open(&bare).unwrap();
    assert!(repo.is_bare());
    assert_eq!(repo.work_tree(), None);
    assert!(same_folder(repo.git_dir(), &bare));
    let head = in_repository(&repo)
        .args(["rev-parse", "HEAD"])
        .run()
        .unwrap();
    assert_eq!(
        String::from_utf8(head).unwrap().trim(),
        git(&source, ["rev-parse", "HEAD"])
    );
}

#[test]
fn the_git_folder_itself_opens_the_repository_without_a_work_tree() {
    let dir = TempDir::new("dotgit");
    let root = make_repo(&dir.path().join("repo"), 1);
    let repo = engine().open(&root.join(".git")).unwrap();
    assert!(!repo.is_bare());
    assert_eq!(repo.work_tree(), None);
    assert!(same_folder(repo.git_dir(), &root.join(".git")));
}

#[test]
fn a_linked_worktree_opens_with_its_own_git_dir_and_the_shared_common_dir() {
    let dir = TempDir::new("worktree");
    let root = make_repo(&dir.path().join("main"), 1);
    git(&root, ["worktree", "add", "-q", "../linked"]);
    let linked = dir.path().join("linked");
    let repo = engine().open(&linked).unwrap();
    assert!(same_folder(repo.work_tree().unwrap(), &linked));
    assert!(same_folder(repo.common_dir(), &root.join(".git")));
    assert!(same_folder(
        repo.git_dir(),
        &root.join(".git").join("worktrees").join("linked")
    ));
}

#[test]
fn a_commit_graph_file_is_reported() {
    let dir = TempDir::new("graph-single");
    let root = make_repo(&dir.path().join("repo"), 3);
    git(&root, ["commit-graph", "write", "--reachable"]);
    assert_eq!(
        engine().open(&root).unwrap().commit_graph(),
        CommitGraph::Single
    );
}

#[test]
fn a_commit_graph_chain_is_reported() {
    let dir = TempDir::new("graph-chain");
    let root = make_repo(&dir.path().join("repo"), 3);
    git(&root, ["commit-graph", "write", "--reachable", "--split"]);
    assert_eq!(
        engine().open(&root).unwrap().commit_graph(),
        CommitGraph::Chain
    );
}

#[test]
fn a_linked_worktree_sees_the_commit_graph_of_the_shared_objects() {
    let dir = TempDir::new("graph-linked");
    let root = make_repo(&dir.path().join("main"), 2);
    git(&root, ["commit-graph", "write", "--reachable"]);
    git(&root, ["worktree", "add", "-q", "../linked"]);
    let repo = engine().open(&dir.path().join("linked")).unwrap();
    assert_eq!(repo.commit_graph(), CommitGraph::Single);
}

#[test]
fn opening_does_not_write_a_commit_graph() {
    let dir = TempDir::new("graph-none");
    let root = make_repo(&dir.path().join("repo"), 3);
    let repo = engine().open(&root).unwrap();
    log(&repo)
        .args(["--date-order", "--format=%H"])
        .run()
        .unwrap();
    let info = root.join(".git").join("objects").join("info");
    assert!(!info.join("commit-graph").exists());
    assert!(!info.join("commit-graphs").exists());
}

#[test]
fn a_sha256_repository_is_unsupported() {
    let dir = TempDir::new("sha256");
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q", "--object-format=sha256"]);
    assert_eq!(
        engine().open(&root).unwrap_err(),
        Error::UnsupportedRepository(UnsupportedReason::Sha256)
    );
}

#[test]
fn commands_run_inside_the_repository() {
    let dir = TempDir::new("command");
    let root = make_repo(&dir.path().join("repo"), 2);
    let sub = root.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    let repo = engine().open(&sub).unwrap();
    let out = in_repository(&repo)
        .args(["rev-parse", "HEAD"])
        .run()
        .unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap().trim(),
        git(&root, ["rev-parse", "HEAD"])
    );
}

#[test]
fn a_repository_config_cannot_undo_the_neutralised_settings() {
    let dir = TempDir::new("config");
    let root = make_repo(&dir.path().join("repo"), 1);
    for (key, value) in [
        ("color.ui", "always"),
        ("color.diff", "always"),
        ("color.branch", "always"),
        ("color.status", "always"),
        ("log.showSignature", "true"),
        ("log.mailmap", "true"),
        ("core.quotePath", "true"),
        ("i18n.logOutputEncoding", "ISO-8859-1"),
        ("protocol.allow", "always"),
    ] {
        git(&root, ["config", key, value]);
    }
    let repo = engine().open(&root).unwrap();
    for (key, expected) in [
        ("color.ui", "false"),
        ("color.diff", "false"),
        ("color.branch", "false"),
        ("color.status", "false"),
        ("log.showSignature", "false"),
        ("log.mailmap", "false"),
        ("core.quotePath", "false"),
        ("i18n.logOutputEncoding", "UTF-8"),
        ("protocol.allow", "never"),
    ] {
        let out = in_repository(&repo)
            .args(["config", "--get", key])
            .run()
            .unwrap();
        assert_eq!(String::from_utf8(out).unwrap().trim(), expected, "{key}");
    }
}

#[test]
fn no_colour_codes_even_when_the_repository_asks_for_them() {
    // `color.ui` is only the default: `color.diff` (which `%C(auto)` and `log -p` follow) and
    // `color.branch` override it, so each family is switched off.
    let dir = TempDir::new("colour");
    let root = make_repo(&dir.path().join("repo"), 1);
    git(&root, ["config", "color.diff", "always"]);
    git(&root, ["config", "color.branch", "always"]);
    let repo = engine().open(&root).unwrap();
    // `branch` is not run by the engine at all; `show` stands for the other coloured
    // subcommand.
    for args in [
        &["log", "-1", "--format=%C(auto)%d %h"][..],
        &["show", "-s", "--format=%C(auto)%d %h"][..],
    ] {
        let out = match args.split_first() {
            Some((&"log", rest)) => log(&repo).args(rest).run(),
            Some((&"show", rest)) => show(&repo).args(rest).run(),
            _ => in_repository(&repo).args(args).run(),
        }
        .unwrap();
        assert!(
            !out.contains(&0x1b),
            "{args:?}: {}",
            String::from_utf8_lossy(&out)
        );
    }
}

#[test]
fn a_partial_clone_does_not_fetch_missing_objects() {
    let dir = TempDir::new("partial");
    let source = make_repo(&dir.path().join("source"), 0);
    std::fs::write(source.join("file.txt"), "content").unwrap();
    git(&source, ["add", "file.txt"]);
    git(&source, ["commit", "-q", "-m", "file"]);
    git(&source, ["config", "uploadpack.allowFilter", "true"]);
    let source_path = source.to_string_lossy().replace('\\', "/");
    let url = if source_path.starts_with('/') {
        format!("file://{source_path}")
    } else {
        format!("file:///{source_path}")
    };
    git(
        dir.path(),
        [
            "clone",
            "-q",
            "--no-checkout",
            "--filter=blob:none",
            &url,
            "partial",
        ],
    );
    let partial = dir.path().join("partial");

    let repo = engine().open(&partial).unwrap();
    let engine_read = in_repository(&repo)
        .args(["cat-file", "-p", "HEAD:file.txt"])
        .run();
    assert!(engine_read.is_err(), "the engine fetched: {engine_read:?}");

    // Control: plain git fetches the missing blob from the promisor remote.
    assert_eq!(
        git(&partial, ["cat-file", "-p", "HEAD:file.txt"]),
        "content"
    );
}

#[test]
fn a_partial_clone_that_allows_its_own_protocol_still_does_not_fetch() {
    // `protocol.allow` is only the default: a repository's own `protocol.<name>.allow` beats it.
    // Git before 2.45 ignores `GIT_NO_LAZY_FETCH`; setting it to 0 here plays that older Git.
    let dir = TempDir::new("partial-allow");
    let source = make_repo(&dir.path().join("source"), 0);
    std::fs::write(source.join("file.txt"), "content").unwrap();
    git(&source, ["add", "file.txt"]);
    git(&source, ["commit", "-q", "-m", "file"]);
    git(&source, ["config", "uploadpack.allowFilter", "true"]);
    let source_path = source.to_string_lossy().replace('\\', "/");
    let url = if source_path.starts_with('/') {
        format!("file://{source_path}")
    } else {
        format!("file:///{source_path}")
    };
    git(
        dir.path(),
        [
            "clone",
            "-q",
            "--no-checkout",
            "--filter=blob:none",
            &url,
            "partial",
        ],
    );
    let partial = dir.path().join("partial");
    git(&partial, ["config", "protocol.file.allow", "always"]);
    git(&partial, ["config", "protocol.allow", "always"]);

    let repo = engine().open(&partial).unwrap();
    let engine_read = in_repository(&repo)
        .env("GIT_NO_LAZY_FETCH", "0")
        .args(["cat-file", "-p", "HEAD:file.txt"])
        .run();
    assert!(engine_read.is_err(), "the engine fetched: {engine_read:?}");
}

/// What `std::fs::canonicalize` returns on Windows, and so what a caller may well pass.
#[cfg(windows)]
#[test]
fn a_verbatim_windows_path_opens_the_repository() {
    let dir = TempDir::new("verbatim");
    let root = make_repo(&dir.path().join("repo"), 1);
    let verbatim = std::fs::canonicalize(&root).unwrap();
    assert!(
        verbatim.to_string_lossy().starts_with(r"\\?\"),
        "{}",
        verbatim.display()
    );
    let repo = engine().open(&verbatim).unwrap();
    assert!(same_folder(repo.work_tree().unwrap(), &root));
    assert!(same_folder(repo.git_dir(), &root.join(".git")));
    let head = in_repository(&repo)
        .args(["rev-parse", "HEAD"])
        .run()
        .unwrap();
    assert_eq!(
        String::from_utf8(head).unwrap().trim(),
        git(&root, ["rev-parse", "HEAD"])
    );
}

#[test]
fn commit_messages_come_out_as_utf8_whatever_the_repository_says() {
    let dir = TempDir::new("encoding");
    let root = make_repo(&dir.path().join("repo"), 0);
    git(&root, ["commit", "-q", "--allow-empty", "-m", "caf\u{e9}"]);
    git(&root, ["config", "i18n.logOutputEncoding", "ISO-8859-1"]);
    let repo = engine().open(&root).unwrap();
    let out = log(&repo).args(["-1", "--format=%s"]).run().unwrap();
    assert_eq!(out, "caf\u{e9}\n".as_bytes());
}

/// The output of a run that starts like every typed run on `repo` (with the safe diff options
/// for `log`), trimmed.
fn engine_out(repo: &Repository, args: &[&str]) -> String {
    let out = match args.split_first() {
        Some((&"log", rest)) => log(repo).args(rest).run(),
        _ => in_repository(repo).args(args).run(),
    };
    String::from_utf8(out.unwrap_or_else(|e| panic!("{args:?}: {e}")))
        .unwrap()
        .trim()
        .to_string()
}

/// Two repositories with different histories and different branch names: `first` (branch
/// `main`, one commit) and `second` (an extra commit and the branch `only-in-second`).
fn two_repositories(dir: &Path) -> (PathBuf, PathBuf) {
    let first = make_repo(&dir.join("first"), 1);
    let second = make_repo(&dir.join("second"), 0);
    git(
        &second,
        ["commit", "-q", "--allow-empty", "-m", "second's own"],
    );
    git(&second, ["branch", "only-in-second"]);
    std::fs::create_dir_all(second.join("sub")).unwrap();
    assert_ne!(
        git(&first, ["rev-parse", "HEAD"]),
        git(&second, ["rev-parse", "HEAD"])
    );
    (first, second)
}

/// The history and refs that iteration 1 reads, through the engine, are `expected`'s.
fn assert_reads_repository(repo: &Repository, expected: &Path) {
    assert_eq!(
        engine_out(repo, &["rev-parse", "HEAD"]),
        git(expected, ["rev-parse", "HEAD"])
    );
    assert_eq!(
        engine_out(repo, &["log", "--date-order", "--format=%H"]),
        git(expected, ["log", "--date-order", "--format=%H"])
    );
    assert_eq!(
        engine_out(repo, &["for-each-ref", "--format=%(refname) %(objectname)"]),
        git(
            expected,
            ["for-each-ref", "--format=%(refname) %(objectname)"]
        )
    );
}

#[test]
fn a_core_worktree_inside_another_repository_does_not_redirect_the_reads() {
    let dir = TempDir::new("worktree-other-repo");
    let (first, second) = two_repositories(dir.path());
    std::fs::create_dir_all(first.join("deep")).unwrap();
    git(
        &first,
        ["config", "core.worktree", &config_path(&second.join("sub"))],
    );
    for opened in [first.clone(), first.join("deep"), first.join(".git")] {
        let repo = engine().open(&opened).unwrap();
        // The git dir comes from discovery, which config cannot steer; the work tree is what
        // Git itself says.
        assert!(
            same_folder(repo.git_dir(), &first.join(".git")),
            "{opened:?}"
        );
        assert!(
            same_folder(repo.common_dir(), &first.join(".git")),
            "{opened:?}"
        );
        assert!(
            same_folder(repo.work_tree().unwrap(), &second.join("sub")),
            "{opened:?}"
        );
        assert_reads_repository(&repo, &first);
    }
}

#[test]
fn a_relative_core_worktree_inside_another_repository_does_not_redirect_the_reads() {
    // A relative value is resolved against the git dir: `../../second` from `first/.git`.
    let dir = TempDir::new("worktree-relative");
    let (first, second) = two_repositories(dir.path());
    git(&first, ["config", "core.worktree", "../../second"]);
    let repo = engine().open(&first).unwrap();
    assert!(same_folder(repo.work_tree().unwrap(), &second));
    assert_reads_repository(&repo, &first);
}

#[test]
fn a_core_worktree_naming_a_plain_folder_does_not_break_the_reads() {
    let dir = TempDir::new("worktree-plain");
    let (first, _) = two_repositories(dir.path());
    let plain = dir.path().join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    git(&first, ["config", "core.worktree", &config_path(&plain)]);
    let repo = engine().open(&first).unwrap();
    assert!(same_folder(repo.work_tree().unwrap(), &plain));
    assert_reads_repository(&repo, &first);
}

#[test]
fn a_core_worktree_naming_a_missing_folder_does_not_break_the_reads() {
    let dir = TempDir::new("worktree-missing");
    let (first, _) = two_repositories(dir.path());
    let missing = dir.path().join("missing");
    git(&first, ["config", "core.worktree", &config_path(&missing)]);
    let repo = engine().open(&first).unwrap();
    // Git reports the folder although it does not exist.
    let reported = repo.work_tree().unwrap();
    assert_eq!(reported.file_name(), missing.file_name());
    assert!(same_folder(reported.parent().unwrap(), dir.path()));
    assert_reads_repository(&repo, &first);
}

#[test]
fn a_relative_core_worktree_naming_a_missing_folder_is_refused_by_git_itself() {
    // Git's own discovery tries to enter the folder and fails, so opening fails like plain git.
    let dir = TempDir::new("worktree-missing-relative");
    let (first, _) = two_repositories(dir.path());
    std::fs::write(
        first.join(".git").join("config"),
        "[core]\n\trepositoryformatversion = 0\n\tbare = false\n\tworktree = ../missing\n",
    )
    .unwrap();
    let err = engine().open(&first).unwrap_err();
    assert!(matches!(err, Error::GitFailed { .. }), "{err:?}");
}

#[test]
fn a_bare_repository_with_a_core_worktree_reads_its_own_history() {
    let dir = TempDir::new("bare-worktree");
    let (first, second) = two_repositories(dir.path());
    git(dir.path(), ["clone", "-q", "--bare", "first", "bare.git"]);
    let bare = dir.path().join("bare.git");
    git(&bare, ["config", "core.worktree", &config_path(&second)]);
    let repo = engine().open(&bare).unwrap();
    assert!(repo.is_bare());
    assert_eq!(repo.work_tree(), None);
    assert_eq!(
        engine_out(&repo, &["rev-parse", "HEAD"]),
        git(&first, ["rev-parse", "HEAD"])
    );
    assert_eq!(
        engine_out(&repo, &["for-each-ref", "--format=%(refname)"]),
        git(&bare, ["for-each-ref", "--format=%(refname)"])
    );
}

#[test]
fn a_linked_worktree_reads_its_own_head() {
    let dir = TempDir::new("linked-head");
    let main = make_repo(&dir.path().join("main"), 1);
    git(&main, ["worktree", "add", "-q", "-b", "side", "../linked"]);
    let linked = dir.path().join("linked");
    git(&linked, ["commit", "-q", "--allow-empty", "-m", "on side"]);
    let linked_head = git(&linked, ["rev-parse", "HEAD"]);
    assert_ne!(linked_head, git(&main, ["rev-parse", "HEAD"]));

    let repo = engine().open(&linked).unwrap();
    assert_eq!(engine_out(&repo, &["rev-parse", "HEAD"]), linked_head);
    assert_eq!(engine_out(&repo, &["log", "-1", "--format=%s"]), "on side");
    assert_eq!(
        engine_out(&repo, &["rev-parse", "--abbrev-ref", "HEAD"]),
        "side"
    );
    // The shared refs are all there.
    assert_eq!(
        engine_out(&repo, &["for-each-ref", "--format=%(refname)"]),
        "refs/heads/main\nrefs/heads/side"
    );
}

#[test]
fn work_tree_commands_see_the_work_tree_git_reports() {
    let dir = TempDir::new("status-worktree");
    let root = make_repo(&dir.path().join("repo"), 1);
    std::fs::write(root.join("new.txt"), "x").unwrap();
    let sub = root.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    let repo = engine().open(&sub).unwrap();
    let status = status(&repo).arg("--porcelain").run().unwrap();
    assert_eq!(String::from_utf8(status).unwrap().trim(), "?? new.txt");
    assert_eq!(engine_out(&repo, &["rev-parse", "--show-prefix"]), "");
}

#[test]
fn the_git_folder_opened_has_no_work_tree_in_later_runs_either() {
    let dir = TempDir::new("dotgit-no-worktree");
    let root = make_repo(&dir.path().join("repo"), 1);
    let repo = engine().open(&root.join(".git")).unwrap();
    assert_eq!(
        engine_out(&repo, &["rev-parse", "--is-inside-work-tree"]),
        "false"
    );
    assert_eq!(
        engine_out(&repo, &["rev-parse", "HEAD"]),
        git(&root, ["rev-parse", "HEAD"])
    );
}

/// A config value naming a program: forward slashes work for Git on both systems, also when
/// Git hands the value to a shell.
fn config_path(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

/// The real `git` with no protection at all, to show that the danger is real.
fn unprotected_git(cwd: &Path, args: &[&str]) {
    let mut cmd = Command::new(system_git());
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().to_ascii_uppercase().starts_with("GIT_") {
            cmd.env_remove(k);
        }
    }
    let _ = cmd.current_dir(cwd).args(args).output().expect("run git");
}

/// Replaces HEAD's commit with a copy that carries a (fake) signature header.
fn sign_head(root: &Path) {
    let commit = git(root, ["cat-file", "commit", "HEAD"]);
    let (headers, message) = commit.split_once("\n\n").unwrap();
    let signed = format!(
        "{headers}\ngpgsig -----BEGIN PGP SIGNATURE-----\n \n -----END PGP SIGNATURE-----\n\n{message}\n"
    );
    let file = root.join("signed-commit.txt");
    std::fs::write(&file, signed).unwrap();
    let id = git(
        root,
        ["hash-object", "-t", "commit", "-w", "signed-commit.txt"],
    );
    std::fs::remove_file(&file).unwrap();
    git(root, ["update-ref", "HEAD", &id]);
}

#[test]
fn a_repository_cannot_make_git_log_run_its_signature_program() {
    let dir = TempDir::new("gpg");
    let root = make_repo(&dir.path().join("repo"), 1);
    sign_head(&root);
    let fake_gpg = install_fake_git(&dir.path().join("gpg"), "marker");
    let marker: PathBuf = dir.path().join("gpg").join("marker");
    git(&root, ["config", "log.showSignature", "true"]);
    git(&root, ["config", "gpg.program", &config_path(&fake_gpg)]);

    // Without the engine's protection, `git log` starts the program the repository names.
    unprotected_git(&root, &["log", "-1", "--format=%H"]);
    assert!(
        marker.exists(),
        "control: plain git log should run gpg.program"
    );
    std::fs::remove_file(&marker).unwrap();

    let repo = engine().open(&root).unwrap();
    log(&repo).args(["-1", "--format=%H"]).run().unwrap();
    assert!(!marker.exists(), "the engine's git log ran gpg.program");
}

#[test]
fn a_repository_cannot_make_git_status_run_its_fsmonitor_hook() {
    let dir = TempDir::new("fsmonitor");
    let root = make_repo(&dir.path().join("repo"), 1);
    std::fs::write(root.join("file.txt"), "x").unwrap();
    git(&root, ["add", "file.txt"]);
    git(&root, ["commit", "-q", "-m", "file"]);
    let fake_hook = install_fake_git(&dir.path().join("hook"), "marker");
    let marker = dir.path().join("hook").join("marker");
    git(
        &root,
        ["config", "core.fsmonitor", &config_path(&fake_hook)],
    );

    unprotected_git(&root, &["status", "--porcelain"]);
    assert!(
        marker.exists(),
        "control: plain git status should run the hook"
    );
    std::fs::remove_file(&marker).unwrap();

    let repo = engine().open(&root).unwrap();
    status(&repo).arg("--porcelain").run().unwrap();
    assert!(
        !marker.exists(),
        "the engine's git status ran the fsmonitor hook"
    );
}
