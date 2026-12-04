//! The safe builder for diff-related runs: a repository's config or `.gitattributes` must never
//! make gitMedussa start an external diff program or a textconv filter.
//!
//! Each test first shows the trap armed: the same run through the plain builder starts the
//! program (a marker file appears). Only then does it run through `diff_command` and check that
//! the marker never appears and the output is the plain diff.
mod support;

use std::path::{Path, PathBuf};

use gitmedussa_core::{DiffSubcommand, Git, Repository};
use support::*;

struct Trap {
    _dir: TempDir,
    root: PathBuf,
    /// Created by the program the config points at, if it ever runs.
    marker: PathBuf,
    first: String,
    second: String,
}

/// A repository with two commits changing `a.txt` from `old` to `new` lines, and a program that
/// writes `marker` when it is run (the fake `git`'s `marker` mode, which prints nothing).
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
    let program = install_fake_git(&dir.path().join("trap"), "marker");
    let marker = dir.path().join("trap").join("marker");
    // Git reads this value as a command line: forward slashes keep it one word on Windows too.
    let program = program.to_string_lossy().replace('\\', "/");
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

/// The same run through plain `git`, outside the engine (which refuses to start these
/// subcommands except through `diff_command`): the control that shows the trap is armed.
fn unprotected(root: &Path, subcommand: &str, args: &[String]) -> String {
    git(
        root,
        std::iter::once(subcommand.to_string()).chain(args.iter().cloned()),
    )
}

fn repository(root: &Path) -> Repository {
    Git::start(None)
        .expect("tests need git on PATH")
        .open(root)
        .unwrap()
}

/// The run for `sub` that shows the change between the two commits.
fn arguments(sub: DiffSubcommand, t: &Trap) -> Vec<String> {
    let (a, b) = (t.first.clone(), t.second.clone());
    match sub {
        DiffSubcommand::Diff => vec![a, b],
        DiffSubcommand::DiffTree => vec!["-p".into(), a, b],
        DiffSubcommand::Show => vec![b],
        DiffSubcommand::Log => vec!["-p".into(), "-1".into(), b],
        other => panic!("not part of this test: {other:?}"),
    }
}

fn subcommand_name(sub: DiffSubcommand) -> &'static str {
    sub.name()
}

const ALL: [DiffSubcommand; 4] = [
    DiffSubcommand::Diff,
    DiffSubcommand::DiffTree,
    DiffSubcommand::Show,
    DiffSubcommand::Log,
];

fn is_plain_diff(out: &[u8]) -> bool {
    let text = String::from_utf8_lossy(out);
    text.contains("-old line") && text.contains("+new line")
}

#[test]
fn the_trap_is_armed_the_plain_builder_runs_the_external_program() {
    // Without this, the tests below could pass because the config was never honoured.
    let t = trap();
    let out = unprotected(&t.root, "diff", &arguments(DiffSubcommand::Diff, &t)).into_bytes();
    assert!(t.marker.exists(), "git did not run diff.external");
    assert!(
        !is_plain_diff(&out),
        "the external program replaced the diff"
    );
}

#[test]
fn the_trap_is_armed_the_plain_builder_runs_textconv_for_diff_show_and_log() {
    let t = trap();
    // Only textconv and the attribute driver: no diff.external.
    git(&t.root, ["config", "--unset", "diff.external"]);
    for sub in [
        DiffSubcommand::Diff,
        DiffSubcommand::Show,
        DiffSubcommand::Log,
    ] {
        let _ = std::fs::remove_file(&t.marker);
        let out = unprotected(&t.root, subcommand_name(sub), &arguments(sub, &t)).into_bytes();
        assert!(
            t.marker.exists(),
            "git did not run the textconv or driver program for {}",
            subcommand_name(sub)
        );
        assert!(!is_plain_diff(&out), "{}", subcommand_name(sub));
    }
}

#[test]
fn diff_command_never_runs_an_external_diff_program_or_textconv() {
    let t = trap();
    let repo = repository(&t.root);
    for sub in ALL {
        let _ = std::fs::remove_file(&t.marker);
        let out = repo
            .diff_command(sub)
            .args(arguments(sub, &t))
            .run()
            .unwrap();
        assert!(
            !t.marker.exists(),
            "{}: an external program ran",
            subcommand_name(sub)
        );
        assert!(
            is_plain_diff(&out),
            "{}: not the plain diff:\n{}",
            subcommand_name(sub),
            String::from_utf8_lossy(&out)
        );
    }
}

#[test]
fn diff_command_is_safe_with_textconv_alone_too() {
    let t = trap();
    git(&t.root, ["config", "--unset", "diff.external"]);
    let repo = repository(&t.root);
    for sub in ALL {
        let _ = std::fs::remove_file(&t.marker);
        let out = repo
            .diff_command(sub)
            .args(arguments(sub, &t))
            .run()
            .unwrap();
        assert!(!t.marker.exists(), "{}", subcommand_name(sub));
        assert!(is_plain_diff(&out), "{}", subcommand_name(sub));
    }
}

#[test]
fn the_safe_options_come_right_after_the_subcommand() {
    // The fake `git` in `report` mode prints the arguments it was given.
    let dir = TempDir::new("diff-args");
    let program = install_fake_git(&dir.path().join("bin"), "report");
    let git = Git::at(program).unwrap();
    // `report` mode answers every command line, `rev-parse` included, so a Repository cannot be
    // opened through it; the builder is the same one, so build the command from the Git.
    for sub in ALL {
        let args = git.diff_command(sub).args(["HEAD"]).run().unwrap();
        let args: Vec<String> = String::from_utf8(args)
            .unwrap()
            .lines()
            .take_while(|l| *l != "--env--")
            .map(str::to_string)
            .collect();
        let at = args
            .iter()
            .position(|a| a == subcommand_name(sub))
            .unwrap_or_else(|| panic!("{args:?}"));
        assert_eq!(
            args[at..],
            [
                subcommand_name(sub),
                "--no-ext-diff",
                "--no-textconv",
                "--submodule=short",
                "HEAD"
            ],
            "{args:?}"
        );
    }
}

#[test]
fn diff_command_keeps_the_rest_of_the_safe_setup() {
    let t = trap();
    let repo = repository(&t.root);
    let label = repo.diff_command(DiffSubcommand::Show).label();
    assert_eq!(label, "git show");
    // Colour stays off whatever the config says.
    git(&t.root, ["config", "color.diff", "always"]);
    git(&t.root, ["config", "color.ui", "always"]);
    let out = repo
        .diff_command(DiffSubcommand::Diff)
        .args(arguments(DiffSubcommand::Diff, &t))
        .run()
        .unwrap();
    assert!(!out.contains(&0x1b), "no colour codes");
}

/// A superproject whose only change between two commits is a new commit inside a submodule. With
/// `diff.submodule=diff` Git shows that change by running a child `git diff` inside the
/// submodule, which reads the *submodule's* config (`.git/modules/sub/config`): there, `diff.external`
/// names the trap program. The child does not inherit `--no-ext-diff`.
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

    let program = install_fake_git(&dir.path().join("trap"), "marker");
    let marker = dir.path().join("trap").join("marker");
    let program = program.to_string_lossy().replace('\\', "/");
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

fn submodule_arguments(sub: DiffSubcommand, t: &SubmoduleTrap) -> Vec<String> {
    let (a, b) = (t.first.clone(), t.second.clone());
    match sub {
        DiffSubcommand::Diff => vec![a, b],
        DiffSubcommand::DiffTree => vec!["-p".into(), a, b],
        DiffSubcommand::Show => vec![b],
        DiffSubcommand::Log => vec!["-p".into(), "-1".into(), b],
        other => panic!("not part of this test: {other:?}"),
    }
}

const SUBMODULE_RUNS: [DiffSubcommand; 4] = [
    DiffSubcommand::Diff,
    DiffSubcommand::DiffTree,
    DiffSubcommand::Show,
    DiffSubcommand::Log,
];

#[test]
fn the_submodule_trap_is_armed_the_plain_builder_runs_the_submodules_external_diff() {
    let t = submodule_trap();
    for sub in [
        DiffSubcommand::Diff,
        DiffSubcommand::Show,
        DiffSubcommand::Log,
    ] {
        let _ = std::fs::remove_file(&t.marker);
        // What the builder used to add: not enough for a submodule.
        let mut args = submodule_arguments(sub, &t);
        args.extend(["--no-ext-diff".to_string(), "--no-textconv".to_string()]);
        unprotected(&t.root, subcommand_name(sub), &args);
        assert!(
            t.marker.exists(),
            "{}: the submodule's diff.external did not run, so this test proves nothing",
            subcommand_name(sub)
        );
    }
}

#[test]
fn diff_command_never_lets_a_submodule_run_its_external_diff() {
    let t = submodule_trap();
    let repo = repository(&t.root);
    for sub in SUBMODULE_RUNS {
        let _ = std::fs::remove_file(&t.marker);
        repo.diff_command(sub)
            .args(submodule_arguments(sub, &t))
            .run()
            .unwrap();
        assert!(
            !t.marker.exists(),
            "{}: a submodule's external diff ran",
            subcommand_name(sub)
        );
    }
}
