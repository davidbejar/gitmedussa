//! Running `git`: the command line and environment every run gets, run to completion, and the
//! streaming run (large outputs, a flood on stderr, failures, early drop, cancel from another
//! thread). Uses the fake `git` so each case is exact and fast.

use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};

use super::{is_scrubbed, GitCommand};
use crate::error::Error;
use crate::test_support::*;

fn fake(dir: &TempDir, mode: &str) -> PathBuf {
    install_fake_git(&dir.path().join("bin"), mode)
}

fn report(git: &Path, args: &[&str]) -> (Vec<String>, Vec<String>) {
    let out = GitCommand::new(git).args(args).run().expect("report runs");
    let text = String::from_utf8(out).unwrap();
    let mut lines = text.lines().map(str::to_string);
    let args: Vec<String> = lines.by_ref().take_while(|l| l != "--env--").collect();
    (args, lines.collect())
}

#[test]
fn the_label_is_the_subcommand() {
    let cmd = |args: &[&str]| GitCommand::new(Path::new("git")).args(args);
    assert_eq!(cmd(&["log", "--date-order"]).label(), "git log");
    assert_eq!(cmd(&["--version"]).label(), "git --version");
    assert_eq!(
        cmd(&[
            "--git-dir=/r/.git",
            "--work-tree=/r",
            "--literal-pathspecs",
            "status"
        ])
        .label(),
        "git status"
    );
    assert_eq!(cmd(&[]).label(), "git");
    // The value of a `-c` is not the subcommand.
    assert_eq!(
        cmd(&["--git-dir=/r/.git", "-c", "blame.showRoot=false", "blame"]).label(),
        "git blame"
    );
}

#[test]
fn git_variables_and_program_names_are_scrubbed_in_any_case() {
    for name in [
        "GIT_DIR",
        "git_dir",
        "GIT_TRACE2_EVENT",
        "GIT_CONFIG_GLOBAL",
        "GIT_EXEC_PATH",
        "GIT_EXTERNAL_DIFF",
        "GIT_ATTR_SOURCE",
        "LANGUAGE",
        "PAGER",
        "pager",
        "EDITOR",
        "VISUAL",
        "SSH_ASKPASS",
    ] {
        assert!(is_scrubbed(OsStr::new(name)), "{name}");
    }
    for name in [
        "GITHUB_TOKEN",
        "PATH",
        "HOME",
        "LANG",
        "LC_ALL",
        "XDG_CONFIG_HOME",
        "PAGERX",
    ] {
        assert!(!is_scrubbed(OsStr::new(name)), "{name}");
    }
}

#[test]
fn a_variable_name_with_non_ascii_letters_is_not_a_crash() {
    // Byte 4 falls inside a two-byte letter: slicing the name as text there would panic, and a
    // panic aborts the app.
    assert!(!is_scrubbed(OsStr::new("GIT\u{e9}X")));
    assert!(!is_scrubbed(OsStr::new("a\u{c4}\u{d6}")));
    assert!(is_scrubbed(OsStr::new("GIT_\u{e9}")));
}

#[test]
fn a_run_can_have_a_piped_stdin() {
    let dir = TempDir::new("stdin");
    git(dir.path(), ["init", "-q"]);
    let mut stream = GitCommand::new(&system_git())
        .current_dir(dir.path())
        .args(["cat-file", "--batch-check"])
        .piped_stdin()
        .stream()
        .unwrap();
    let mut stdin = stream.take_stdin().expect("stdin was piped");
    stdin
        .write_all(b"ce013625030ba8dba906f756967f9e9ca394464a\n")
        .unwrap();
    drop(stdin);
    let mut out = String::new();
    stream.read_to_string(&mut out).unwrap();
    stream.finish().unwrap();
    assert_eq!(
        out.trim(),
        "ce013625030ba8dba906f756967f9e9ca394464a missing"
    );
}

#[test]
fn a_run_without_a_piped_stdin_has_none() {
    let mut stream = GitCommand::new(&system_git())
        .arg("--version")
        .stream()
        .unwrap();
    assert!(stream.take_stdin().is_none());
    std::io::copy(&mut stream, &mut std::io::sink()).unwrap();
    stream.finish().unwrap();
}

#[test]
fn every_run_neutralises_config_before_the_callers_arguments() {
    let dir = TempDir::new("args");
    let git = fake(&dir, "report");
    let (args, _) = report(&git, &["rev-parse", "--format=%H"]);
    let n = args.len();
    assert_eq!(&args[n - 2..], ["rev-parse", "--format=%H"], "{args:?}");
    let globals = &args[..n - 2];
    assert_eq!(globals[0], "--no-pager", "{args:?}");
    for setting in [
        "core.quotePath=false",
        "color.ui=false",
        "color.diff=false",
        "color.branch=false",
        "color.status=false",
        "color.grep=false",
        "color.showBranch=false",
        "log.showSignature=false",
        "log.mailmap=false",
        "i18n.logOutputEncoding=UTF-8",
        "core.fsmonitor=",
        "protocol.allow=never",
    ] {
        let at = globals
            .iter()
            .position(|a| a == setting)
            .unwrap_or_else(|| panic!("{setting} missing from {args:?}"));
        assert_eq!(globals[at - 1], "-c", "{args:?}");
    }
}

#[test]
fn every_run_sets_a_quiet_english_environment() {
    let dir = TempDir::new("env");
    let git = fake(&dir, "report");
    let (_, env) = report(&git, &["rev-parse"]);
    for var in [
        "GIT_TERMINAL_PROMPT=0",
        "GIT_OPTIONAL_LOCKS=0",
        "GIT_NO_LAZY_FETCH=1",
        "GIT_ALLOW_PROTOCOL=none",
        "LC_ALL=C",
    ] {
        assert!(env.iter().any(|e| e == var), "{var} missing from {env:?}");
    }
    assert!(!env.iter().any(|e| e.starts_with("LANGUAGE=")), "{env:?}");
}

#[test]
fn a_runs_own_variable_comes_after_the_fixed_ones() {
    let dir = TempDir::new("env-add");
    let git = fake(&dir, "report");
    let out = GitCommand::new(&git)
        .arg("rev-parse")
        .env("GIT_FLUSH", "0")
        .run()
        .unwrap();
    assert!(String::from_utf8(out).unwrap().contains("\nGIT_FLUSH=0\n"));
}

#[test]
fn a_non_zero_exit_is_git_failed_with_the_command_and_stderr() {
    let dir = TempDir::new("fail");
    let git = fake(&dir, "fail-run");
    let err = GitCommand::new(&git)
        .args(["rev-parse", "-1"])
        .run()
        .unwrap_err();
    assert_eq!(
        err,
        Error::GitFailed {
            command: "git rev-parse".into(),
            exit_code: Some(3),
            stderr: "fatal: boom".into()
        }
    );
}

#[test]
fn megabytes_on_stderr_do_not_block_a_run() {
    let dir = TempDir::new("flood");
    let git = fake(&dir, "flood\n0");
    let out = within(30, "a run with 8 MiB on stderr", move || {
        GitCommand::new(&git).arg("rev-parse").run()
    });
    assert_eq!(out.unwrap(), b"ok\n");
}

#[test]
fn a_failure_after_a_stderr_flood_keeps_a_short_excerpt() {
    let dir = TempDir::new("flood-fail");
    let git = fake(&dir, "flood\n5");
    let err = within(30, "a failing run with 8 MiB on stderr", move || {
        GitCommand::new(&git).arg("rev-parse").run()
    })
    .unwrap_err();
    let Error::GitFailed {
        exit_code, stderr, ..
    } = err
    else {
        panic!("wrong error: {err:?}");
    };
    assert_eq!(exit_code, Some(5));
    assert!(stderr.len() < 2000, "{} bytes", stderr.len());
    assert!(stderr.starts_with("xxx"));
}

#[test]
fn a_program_that_disappeared_is_git_not_found() {
    let dir = TempDir::new("gone");
    let git = fake(&dir, "report");
    std::fs::remove_file(&git).unwrap();
    assert_eq!(
        GitCommand::new(&git).arg("rev-parse").run(),
        Err(Error::GitNotFound)
    );
}

#[test]
fn a_stream_hands_over_the_whole_output_then_reports_success() {
    let dir = TempDir::new("stream");
    let git = fake(&dir, "lines\n200000");
    let mut stream = GitCommand::new(&git).arg("rev-parse").stream().unwrap();
    let mut count = 0;
    let mut reader = BufReader::with_capacity(64 * 1024, &mut stream);
    let mut line = String::new();
    while reader.read_line(&mut line).unwrap() > 0 {
        assert_eq!(line, format!("line {count}\n"));
        count += 1;
        line.clear();
    }
    drop(reader);
    assert_eq!(count, 200_000);
    assert_eq!(stream.finish(), Ok(()));
}

#[test]
fn a_stream_that_fails_reports_it_at_finish() {
    let dir = TempDir::new("stream-fail");
    let git = fake(&dir, "fail-run");
    let mut stream = GitCommand::new(&git).arg("rev-parse").stream().unwrap();
    let mut out = Vec::new();
    stream.read_to_end(&mut out).unwrap();
    assert!(out.is_empty());
    assert!(matches!(
        stream.finish(),
        Err(Error::GitFailed {
            exit_code: Some(3),
            ..
        })
    ));
}

#[test]
fn finishing_before_the_end_does_not_hang() {
    let dir = TempDir::new("stream-early");
    let git = fake(&dir, "lines\n100000000");
    within(30, "finish with unread output", move || {
        let mut stream = GitCommand::new(&git).arg("rev-parse").stream().unwrap();
        let mut first = [0u8; 4];
        stream.read_exact(&mut first).unwrap();
        // Git is still writing; finish closes our end, so it stops with a broken pipe.
        stream.finish()
    })
    .unwrap_err();
}

#[test]
fn dropping_a_stream_kills_and_reaps_git() {
    let dir = TempDir::new("drop");
    let git = fake(&dir, "hang");
    let heartbeat = dir.path().join("bin").join("heartbeat");
    within(30, "drop of a stream whose git never exits", move || {
        let mut stream = GitCommand::new(&git).arg("rev-parse").stream().unwrap();
        let mut line = String::new();
        BufReader::new(&mut stream).read_line(&mut line).unwrap();
        assert_eq!(line, "started\n");
        drop(stream);
    });
    wait_for_file(&heartbeat);
    assert!(
        heartbeat_stops(&heartbeat),
        "git still runs after the drop: {:?}",
        std::fs::read(&heartbeat)
    );
}

#[test]
fn dropping_a_stream_also_kills_what_git_started() {
    // Git for Windows' `cmd\git.exe` is a wrapper that starts the real git and waits for it.
    let dir = TempDir::new("wrapper");
    let git = fake(&dir, "wrapper");
    let heartbeat = dir.path().join("bin").join("grandchild-heartbeat");
    within(30, "drop of a stream through a wrapper", move || {
        let mut stream = GitCommand::new(&git).arg("rev-parse").stream().unwrap();
        let mut line = String::new();
        BufReader::new(&mut stream).read_line(&mut line).unwrap();
        assert_eq!(line, "started\n");
        drop(stream);
    });
    wait_for_file(&heartbeat);
    assert!(
        heartbeat_stops(&heartbeat),
        "the grandchild still runs after the drop"
    );
}

#[test]
fn cancel_from_another_thread_ends_a_blocked_read() {
    let dir = TempDir::new("cancel");
    let git = fake(&dir, "silent-hang");
    let heartbeat = dir.path().join("bin").join("heartbeat");
    let mut stream = GitCommand::new(&git).arg("rev-parse").stream().unwrap();
    let cancel = stream.canceller();
    let reader = std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        let n = stream.read(&mut buf);
        (n.map_err(|e| e.kind()), stream.finish())
    });
    wait_for_file(&heartbeat);
    cancel.cancel();
    let (read, finish) = within(30, "a read blocked on a cancelled git", move || {
        reader.join().unwrap()
    });
    assert_eq!(read, Ok(0));
    assert!(finish.is_err(), "a cancelled git does not finish well");
    assert!(heartbeat_stops(&heartbeat));
}

#[test]
fn cancel_after_the_end_is_harmless() {
    let dir = TempDir::new("cancel-late");
    let git = fake(&dir, "lines\n3");
    let mut stream = GitCommand::new(&git).arg("rev-parse").stream().unwrap();
    let cancel = stream.canceller();
    let mut out = String::new();
    stream.read_to_string(&mut out).unwrap();
    assert_eq!(stream.finish(), Ok(()));
    cancel.cancel();
}

#[test]
fn errors_name_the_subcommand_after_the_global_options() {
    let dir = TempDir::new("label");
    let git = fake(&dir, "fail-run");
    let err = GitCommand::new(&git)
        .args([
            "--git-dir=x",
            "--work-tree=y",
            "for-each-ref",
            "--format=%(refname)",
        ])
        .run()
        .unwrap_err();
    assert!(
        matches!(&err, Error::GitFailed { command, .. } if command == "git for-each-ref"),
        "{err:?}"
    );
}
