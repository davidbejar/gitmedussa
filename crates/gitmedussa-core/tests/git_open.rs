//! Opening a repository, with the real `git`, in tiny repositories made with plain git commands.
//! Also shows that a repository's own config cannot undo the engine's protections.
mod support;

use std::path::{Path, PathBuf};
use std::process::Command;

use gitmedussa_core::{CommitGraph, Error, Git, UnsupportedReason};
use support::*;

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
    let head = repo.command().args(["rev-parse", "HEAD"]).run().unwrap();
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
    repo.command()
        .args(["log", "--date-order", "--format=%H"])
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
    let out = repo.command().args(["rev-parse", "HEAD"]).run().unwrap();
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
        let out = repo.command().args(["config", "--get", key]).run().unwrap();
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
    for args in [
        &["log", "-1", "--format=%C(auto)%d %h"][..],
        &["branch"][..],
    ] {
        let out = repo.command().args(args).run().unwrap();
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
    let engine_read = repo
        .command()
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
    let engine_read = repo
        .command()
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
    let head = repo.command().args(["rev-parse", "HEAD"]).run().unwrap();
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
    let out = repo
        .command()
        .args(["log", "-1", "--format=%s"])
        .run()
        .unwrap();
    assert_eq!(out, "caf\u{e9}\n".as_bytes());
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
    repo.command()
        .args(["log", "-1", "--format=%H"])
        .run()
        .unwrap();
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
    repo.command()
        .args(["status", "--porcelain"])
        .run()
        .unwrap();
    assert!(
        !marker.exists(),
        "the engine's git status ran the fsmonitor hook"
    );
}
