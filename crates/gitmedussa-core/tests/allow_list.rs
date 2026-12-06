//! The engine starts only the Git subcommands the product needs, each with its option checks.
//! Every other subcommand, an alias, a global option a caller puts before the subcommand, and a
//! caller's `GIT_EXEC_PATH` are refused before anything starts. Uses the fake `git` in `marker`
//! mode, so "refused" means "never started", and real Git for the traps that need its config.
mod support;

use std::path::Path;

use gitmedussa_core::{DiffSubcommand, Error, Git, Repository};
use support::*;

struct Fake {
    _dir: TempDir,
    git: Git,
    marker: std::path::PathBuf,
}

fn fake() -> Fake {
    let dir = TempDir::new("allow-list");
    let program = install_fake_git(&dir.path().join("bin"), "marker");
    let marker = dir.path().join("bin").join("marker");
    let git = Git::at(program).unwrap();
    Fake {
        _dir: dir,
        git,
        marker,
    }
}

fn refused<T: std::fmt::Debug>(result: gitmedussa_core::Result<T>, what: &str) -> String {
    match result {
        Err(Error::GitIo { detail, .. }) => detail,
        other => panic!("{what}: expected a refusal, got {other:?}"),
    }
}

#[test]
fn every_subcommand_the_product_runs_still_starts() {
    let f = fake();
    let plain: [&[&str]; 9] = [
        &["--version"],
        &["rev-parse", "HEAD"],
        &["for-each-ref", "--format=%(refname)"],
        &["cat-file", "--batch"],
        &["check-attr", "-z", "--stdin", "filter"],
        &["config", "-z", "--includes", "--get-regexp", "^filter"],
        &["config", "--get", "user.name"],
        &["remote"],
        &["remote", "-v"],
    ];
    for args in plain {
        let _ = std::fs::remove_file(&f.marker);
        f.git.command().args(args).run().unwrap();
        assert!(
            f.marker.exists() || args == ["--version"],
            "{args:?} was not started"
        );
    }
    for sub in [
        DiffSubcommand::DiffTree,
        DiffSubcommand::Show,
        DiffSubcommand::Log,
    ] {
        let _ = std::fs::remove_file(&f.marker);
        f.git.diff_command(sub).arg("HEAD").run().unwrap();
        assert!(f.marker.exists(), "{} was not started", sub.name());
    }
}

#[test]
fn every_other_subcommand_is_refused_and_never_started() {
    let f = fake();
    for args in [
        vec!["difftool", "-y"],
        vec!["mergetool"],
        vec!["help", "log"],
        vec!["web--browse", "http://example.invalid"],
        vec!["stash", "list"],
        vec!["reflog"],
        vec!["diff"],
        vec!["grep", "x"],
        vec!["hash-object", "--no-filters", "f"],
        vec!["version"],
        vec!["init"],
        vec!["fetch"],
        vec!["frobnicate"],
        vec![],
        vec!["--help"],
        vec!["--exec-path"],
        vec!["--version", "--build-options"],
    ] {
        let detail = refused(f.git.command().args(&args).run(), &format!("{args:?}"));
        assert!(!detail.is_empty());
        assert!(!f.marker.exists(), "{args:?} was started");
    }
}

#[test]
fn a_global_option_before_the_subcommand_is_refused_from_a_caller() {
    let f = fake();
    for args in [
        vec!["-c", "a.b=c", "rev-parse"],
        vec!["-C", "somewhere", "rev-parse"],
        vec!["--exec-path=somewhere", "rev-parse"],
        vec!["--git-dir=x", "rev-parse"],
        vec!["--work-tree=x", "rev-parse"],
        vec!["--namespace", "ns", "for-each-ref"],
        vec!["--config-env=a.b=VAR", "rev-parse"],
        vec!["--super-prefix=x/", "rev-parse"],
        vec!["--literal-pathspecs", "check-attr", "filter"],
        vec!["--bare", "rev-parse"],
    ] {
        refused(f.git.command().args(&args).run(), &format!("{args:?}"));
        assert!(!f.marker.exists(), "{args:?} was started");
    }
}

#[test]
fn options_of_allowed_subcommands_that_start_programs_or_write_are_refused() {
    let f = fake();
    for args in [
        // An editor.
        vec!["config", "--edit"],
        vec!["config", "-e"],
        vec!["config", "edit"],
        // Writes, or no read action at all.
        vec!["config", "user.name", "someone"],
        vec!["config", "--unset", "user.name"],
        vec!["config"],
        // Network and writes.
        vec!["remote", "update"],
        vec!["remote", "add", "x", "url"],
        vec!["remote", "prune", "origin"],
        // Signature checks start `gpg.program`.
        vec!["for-each-ref", "--format=%(signature)"],
    ] {
        refused(f.git.command().args(&args).run(), &format!("{args:?}"));
        assert!(!f.marker.exists(), "{args:?} was started");
    }
    for args in [
        vec!["--show-signature", "-1"],
        vec!["--show-sig", "-1"],
        vec!["-1", "--format=%G?"],
        vec!["-1", "--pretty=format:%GS"],
    ] {
        refused(
            f.git.diff_command(DiffSubcommand::Log).args(&args).run(),
            &format!("log {args:?}"),
        );
        assert!(!f.marker.exists(), "log {args:?} was started");
    }
}

#[test]
fn a_callers_exec_path_is_refused() {
    let f = fake();
    refused(
        f.git
            .command()
            .arg("rev-parse")
            .env("GIT_EXEC_PATH", "somewhere")
            .run(),
        "GIT_EXEC_PATH",
    );
    refused(
        f.git
            .command()
            .arg("rev-parse")
            .env("git_exec_path", "somewhere")
            .run(),
        "git_exec_path",
    );
    assert!(!f.marker.exists());
}

#[test]
fn cat_file_refuses_every_abbreviation_of_filters_and_textconv() {
    // Git accepts any unique prefix and fails on an ambiguous one: every prefix from `--f` and
    // `--t` on is refused, whichever it resolves to.
    let f = fake();
    for option in [
        "--t",
        "--te",
        "--tex",
        "--textconv",
        "--f",
        "--fi",
        "--filters",
        "--t=x",
    ] {
        refused(
            f.git.command().args(["cat-file", option, "HEAD:f"]).run(),
            option,
        );
        assert!(!f.marker.exists(), "{option} was started");
    }
}

fn repository(root: &Path) -> Repository {
    Git::start(None)
        .expect("tests need git on PATH")
        .open(root)
        .unwrap()
}

/// A repository with a change and a difftool, an alias and a textconv driver that all name the
/// trap program.
fn armed(dir: &TempDir) -> (std::path::PathBuf, std::path::PathBuf) {
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    std::fs::write(root.join("f.txt"), "one\n").unwrap();
    std::fs::write(root.join(".gitattributes"), "f.txt diff=t\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "one"]);
    std::fs::write(root.join("f.txt"), "two\n").unwrap();
    let (program, marker) = marker_program(&dir.path().join("trap"));
    for (key, value) in [
        ("diff.tool", "evil".to_string()),
        ("difftool.evil.cmd", program.clone()),
        ("difftool.prompt", "false".to_string()),
        ("diff.t.textconv", program.clone()),
        ("alias.evil", format!("!{program}")),
        ("alias.rev-parse", format!("!{program}")),
    ] {
        git(&root, ["config", key, value.as_str()]);
    }
    (root, marker)
}

#[test]
fn the_armed_traps_fire_for_plain_git() {
    let dir = TempDir::new("allow-armed");
    let (root, marker) = armed(&dir);
    for args in [
        vec!["difftool", "-y"],
        vec!["evil"],
        vec!["cat-file", "--t", "HEAD:f.txt"],
    ] {
        let _ = std::fs::remove_file(&marker);
        git_lenient(&root, &args);
        assert!(marker.exists(), "{args:?}: the trap did not fire");
    }
}

#[test]
fn difftool_an_alias_and_cat_file_abbreviations_never_run_the_trap() {
    let dir = TempDir::new("allow-traps");
    let (root, marker) = armed(&dir);
    let repo = repository(&root);
    refused(repo.command().args(["difftool", "-y"]).run(), "difftool");
    refused(repo.command().arg("evil").run(), "alias");
    refused(
        repo.command().args(["cat-file", "--t", "HEAD:f.txt"]).run(),
        "cat-file --t",
    );
    // An alias cannot shadow a built-in command: the real `rev-parse` runs.
    let out = repo.command().args(["rev-parse", "HEAD"]).run().unwrap();
    assert_eq!(out.len(), 41);
    assert!(!marker.exists(), "a trap ran");
}
