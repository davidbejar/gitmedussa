//! The door stays shut: a run of a subcommand that can print patches is refused unless it was
//! built by the safe builder (`diff_command`). Uses the fake `git`, whose `marker` mode leaves a
//! file behind when it is started at all, so "refused" means "never started".
mod support;

use gitmedussa_core::{DiffSubcommand, Error, Git};
use support::*;

struct Fake {
    _dir: TempDir,
    git: Git,
    marker: std::path::PathBuf,
}

fn fake() -> Fake {
    let dir = TempDir::new("diff-guard");
    let program = install_fake_git(&dir.path().join("bin"), "marker");
    let marker = dir.path().join("bin").join("marker");
    let git = Git::at(program).unwrap();
    Fake {
        _dir: dir,
        git,
        marker,
    }
}

/// Subcommands that can print a patch (and so run an external diff or a textconv filter).
const GUARDED: [&str; 13] = [
    "diff",
    "diff-tree",
    "diff-index",
    "diff-files",
    "show",
    "log",
    "whatchanged",
    "format-patch",
    "range-diff",
    "blame",
    "annotate",
    "reflog",
    "stash",
];

fn refusal(e: &Error, command: &str) {
    let Error::GitIo {
        command: got,
        detail,
    } = e
    else {
        panic!("expected a refusal, got {e:?}");
    };
    assert_eq!(got, command);
    assert!(detail.contains("diff_command"), "{detail}");
}

#[test]
fn a_plain_run_of_a_subcommand_that_prints_patches_is_refused_and_never_started() {
    let f = fake();
    for name in GUARDED {
        let err = f.git.command().arg(name).run().unwrap_err();
        refusal(&err, &format!("git {name}"));
        let err = f.git.command().arg(name).stream().unwrap_err();
        refusal(&err, &format!("git {name}"));
        assert!(!f.marker.exists(), "{name} was started");
    }
}

#[test]
fn a_plain_run_of_a_subcommand_that_reads_working_files_is_refused_and_never_started() {
    // `status` and `ls-files` can run clean filters: only `work_tree_command` starts them.
    let f = fake();
    for args in [
        vec!["status"],
        vec!["ls-files"],
        vec![
            "-c",
            "a.b=c",
            "--literal-pathspecs",
            "status",
            "--porcelain",
        ],
        vec!["-C", "somewhere", "ls-files", "--modified"],
    ] {
        let err = f.git.command().args(&args).run().unwrap_err();
        let Error::GitIo { detail, .. } = &err else {
            panic!("expected a refusal, got {err:?}");
        };
        assert!(detail.contains("work_tree_command"), "{args:?}: {detail}");
        assert!(!f.marker.exists(), "{args:?} was started");
    }
}

#[test]
fn global_options_before_the_subcommand_do_not_hide_it() {
    let f = fake();
    for args in [
        vec!["-c", "a.b=c", "log"],
        vec!["-C", "somewhere", "log"],
        vec!["--git-dir=x", "--work-tree=y", "log"],
        vec!["--git-dir", "x", "log"],
        vec!["--work-tree", "y", "-c", "k=v", "show"],
        vec!["--no-pager", "--namespace", "ns", "diff"],
        vec!["--attr-source", "HEAD", "diff"],
        vec!["--attr-source=HEAD", "diff"],
        vec!["--shallow-file", "some-file", "log"],
        vec![
            "--config-env=a.b=VAR",
            "--literal-pathspecs",
            "--no-optional-locks",
            "show",
        ],
        vec![
            "--exec-path=somewhere",
            "--bare",
            "--no-replace-objects",
            "log",
        ],
    ] {
        let err = f.git.command().args(&args).run().unwrap_err();
        assert!(matches!(err, Error::GitIo { .. }), "{args:?}: {err:?}");
        assert!(!f.marker.exists(), "{args:?} was started");
    }
}

#[test]
fn other_subcommands_run_as_before() {
    let f = fake();
    for name in [
        "config",
        "rev-parse",
        "for-each-ref",
        "cat-file",
        "--version",
    ] {
        let _ = std::fs::remove_file(&f.marker);
        f.git.command().arg(name).run().unwrap();
        assert!(f.marker.exists() || name == "--version", "{name}");
    }
    // A word that is only an argument of another subcommand is not a subcommand.
    let _ = std::fs::remove_file(&f.marker);
    f.git
        .command()
        .args(["rev-parse", "log", "show", "diff"])
        .run()
        .unwrap();
    assert!(f.marker.exists());
}

#[test]
fn the_safe_builder_starts_every_one_of_its_subcommands() {
    let f = fake();
    for sub in [
        DiffSubcommand::DiffTree,
        DiffSubcommand::Show,
        DiffSubcommand::Log,
    ] {
        let _ = std::fs::remove_file(&f.marker);
        assert!(GUARDED.contains(&sub.name()), "{}", sub.name());
        f.git.diff_command(sub).arg("HEAD").run().unwrap();
        assert!(f.marker.exists(), "{} was not started", sub.name());
    }
}

#[test]
fn an_option_that_undoes_the_safe_options_is_refused_even_through_the_builder() {
    let f = fake();
    for bad in [
        "--ext-diff",
        "--textconv",
        "--ext-d",
        "--textc",
        "--submodule",
        "--submodule=diff",
        "--submodule=log",
    ] {
        let err = f
            .git
            .diff_command(DiffSubcommand::Log)
            .args(["-p", bad])
            .run()
            .unwrap_err();
        assert!(matches!(err, Error::GitIo { .. }), "{bad}: {err:?}");
        assert!(!f.marker.exists(), "{bad} was started");
    }
}

#[test]
fn the_external_diff_variable_is_refused_even_through_the_builder() {
    let f = fake();
    for key in ["GIT_EXTERNAL_DIFF", "git_external_diff"] {
        let err = f
            .git
            .diff_command(DiffSubcommand::Show)
            .env(key, "some-program")
            .arg("HEAD")
            .run()
            .unwrap_err();
        assert!(matches!(err, Error::GitIo { .. }), "{key}: {err:?}");
        assert!(!f.marker.exists(), "{key} was started");
    }
    // Other variables are the caller's business.
    f.git
        .diff_command(DiffSubcommand::Show)
        .env("GIT_FLUSH", "0")
        .run()
        .unwrap();
    assert!(f.marker.exists());
}

#[test]
fn the_refusals_say_what_to_do_in_plain_words() {
    let f = fake();
    let err = f
        .git
        .command()
        .args(["-c", "a.b=c", "log"])
        .run()
        .unwrap_err();
    assert_eq!(
        err.to_string(),
        "Git could not be run: `git log`: gitMedussa runs `log` only through `diff_command`, \
         which keeps a repository's config from starting an external diff or textconv program."
    );
    let err = f
        .git
        .diff_command(DiffSubcommand::Show)
        .arg("--ext-diff")
        .run()
        .unwrap_err();
    assert_eq!(
        err.to_string(),
        "Git could not be run: `git show`: the option `--ext-diff` would undo the safe options \
         of `diff_command`."
    );
    let err = f
        .git
        .diff_command(DiffSubcommand::Show)
        .env("GIT_EXTERNAL_DIFF", "x")
        .run()
        .unwrap_err();
    assert_eq!(
        err.to_string(),
        "Git could not be run: `git show`: the variable `GIT_EXTERNAL_DIFF` would undo the safe \
         options of `diff_command`."
    );
}

#[test]
fn ordinary_options_and_paths_are_not_refused() {
    let f = fake();
    // `--text` is a different, harmless option; after `--` everything is a path.
    f.git
        .diff_command(DiffSubcommand::Show)
        .args([
            "--text",
            "--stat",
            "HEAD",
            "--",
            "--ext-diff",
            "--submodule=diff",
        ])
        .run()
        .unwrap();
    assert!(f.marker.exists());
}

#[test]
fn runs_that_can_start_a_filter_or_textconv_program_are_refused() {
    // `hash-object` runs clean filters on the files it hashes, `grep` can run textconv and open
    // a pager program, and `cat-file --filters` or `--textconv` run them on blobs.
    let f = fake();
    for args in [
        vec!["hash-object", "file.txt"],
        vec!["hash-object", "--stdin"],
        vec!["hash-object", "file.txt", "--", "--no-filters"],
        vec!["grep", "word"],
        vec!["cat-file", "--filters", "HEAD:a.txt"],
        vec!["cat-file", "--textconv", "HEAD:a.txt"],
        vec!["cat-file", "--batch", "--filters"],
        vec!["cat-file", "--batch=%(objectname)", "--textconv"],
        vec!["cat-file", "--filt", "HEAD:a.txt"],
        vec!["cat-file", "--tex", "HEAD:a.txt"],
        vec!["-C", "somewhere", "cat-file", "--filters", "HEAD:a.txt"],
    ] {
        let err = f.git.command().args(&args).run().unwrap_err();
        assert!(matches!(err, Error::GitIo { .. }), "{args:?}: {err:?}");
        assert!(!f.marker.exists(), "{args:?} was started");
    }
    // The object reader's runs, and `hash-object --no-filters`, still start.
    for args in [
        vec!["hash-object", "--no-filters", "file.txt"],
        vec!["cat-file", "--batch"],
        vec!["cat-file", "--batch-check"],
        vec!["cat-file", "-p", "HEAD:a.txt"],
        vec!["cat-file", "-t", "HEAD"],
    ] {
        let _ = std::fs::remove_file(&f.marker);
        f.git.command().args(&args).run().unwrap();
        assert!(f.marker.exists(), "{args:?} was not started");
    }
}
