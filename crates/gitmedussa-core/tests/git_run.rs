//! Running `git` safely: the command line and environment every run gets, run to completion, and
//! the streaming run (large outputs, a flood on stderr, failures, early drop, cancel from another
//! thread). Uses the fake `git` so each case is exact and fast.
mod support;

use std::io::{BufRead, BufReader, Read};

use gitmedussa_core::{Error, Git};
use support::*;

fn fake(dir: &TempDir, mode: &str) -> Git {
    let program = install_fake_git(&dir.path().join("bin"), mode);
    Git::at(program).expect("the fake answers --version with 2.99.0")
}

fn report(git: &Git, args: &[&str]) -> (Vec<String>, Vec<String>) {
    let out = git.command().args(args).run().expect("report runs");
    let text = String::from_utf8(out).unwrap();
    let mut lines = text.lines().map(str::to_string);
    let args: Vec<String> = lines.by_ref().take_while(|l| l != "--env--").collect();
    (args, lines.collect())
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
fn a_caller_can_add_an_environment_variable() {
    let dir = TempDir::new("env-add");
    let git = fake(&dir, "report");
    let out = git
        .command()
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
    let err = git.command().args(["rev-parse", "-1"]).run().unwrap_err();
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
        git.command().arg("rev-parse").run()
    });
    assert_eq!(out.unwrap(), b"ok\n");
}

#[test]
fn a_failure_after_a_stderr_flood_keeps_a_short_excerpt() {
    let dir = TempDir::new("flood-fail");
    let git = fake(&dir, "flood\n5");
    let err = within(30, "a failing run with 8 MiB on stderr", move || {
        git.command().arg("rev-parse").run()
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
    std::fs::remove_file(git.program()).unwrap();
    assert_eq!(
        git.command().arg("rev-parse").run(),
        Err(Error::GitNotFound)
    );
}

#[test]
fn a_stream_hands_over_the_whole_output_then_reports_success() {
    let dir = TempDir::new("stream");
    let git = fake(&dir, "lines\n200000");
    let mut stream = git.command().arg("rev-parse").stream().unwrap();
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
    let mut stream = git.command().arg("rev-parse").stream().unwrap();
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
        let mut stream = git.command().arg("rev-parse").stream().unwrap();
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
        let mut stream = git.command().arg("rev-parse").stream().unwrap();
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
        let mut stream = git.command().arg("rev-parse").stream().unwrap();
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
    let mut stream = git.command().arg("rev-parse").stream().unwrap();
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
    let mut stream = git.command().arg("rev-parse").stream().unwrap();
    let cancel = stream.canceller();
    let mut out = String::new();
    stream.read_to_string(&mut out).unwrap();
    assert_eq!(stream.finish(), Ok(()));
    cancel.cancel();
}

#[test]
fn errors_name_the_subcommand_after_the_global_options() {
    // A caller's global option is refused (only the builders set them), and the refusal names
    // the subcommand after it; a failing run names its subcommand too.
    let dir = TempDir::new("label");
    let git = fake(&dir, "fail-run");
    let err = git
        .command()
        .args(["-c", "x.y=z", "for-each-ref", "--format=%(refname)"])
        .run()
        .unwrap_err();
    assert!(
        matches!(&err, Error::GitIo { command, .. } if command == "git for-each-ref"),
        "{err:?}"
    );
    let err = git
        .command()
        .args(["for-each-ref", "--format=%(refname)"])
        .run()
        .unwrap_err();
    assert!(
        matches!(&err, Error::GitFailed { command, .. } if command == "git for-each-ref"),
        "{err:?}"
    );
}
