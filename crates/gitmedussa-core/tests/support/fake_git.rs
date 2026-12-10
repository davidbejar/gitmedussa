//! A stand-in `git` for the Git engine's tests. Standard library only, so it builds and runs the
//! same on macOS and Windows (a shell script cannot be a `git.exe`).
//!
//! The tests copy this program into a temporary folder as `git` (`git.exe` on Windows) and write
//! a `mode.txt` beside it. The first line of `mode.txt` picks the behaviour; the second line, if
//! any, is its parameter. The engine controls the command line and clears `GIT_*` variables, so
//! the mode cannot travel through either.
//!
//! Modes:
//! - `version` + text: print the text for `--version`.
//! - `garbage`: print `hello`.
//! - `fail`: print `fatal: boom` on stderr and exit 3, `--version` included.
//! - `xcrun`: what Apple's `/usr/bin/git` prints without the command line tools; exit 1.
//!
//! Every mode below answers `--version` with `git version 2.99.0`, so the start-up check passes,
//! and does its thing for any other command line:
//!
//! - `fail-run`: print `fatal: boom` on stderr and exit 3.
//! - `report`: print every argument on its own line, then `--env--`, then every `GIT_*`,
//!   `LC_ALL` and `LANGUAGE` variable as `NAME=value`, sorted.
//! - `flood` + exit code: write 8 MiB to stderr, then `ok` to stdout, and exit with the code.
//! - `lines` + count: print that many lines.
//! - `hang`: create a `heartbeat` file beside the program, print `started`, then beat the file
//!   forever.
//! - `silent-hang`: beat the `heartbeat` file forever without printing.
//! - `trickle` + milliseconds: print a line, wait that long, and again, forever.
//! - `rows-then-silent` + count: print that many lines, then beat the `heartbeat` file forever
//!   without printing more.
//! - `late-line` + milliseconds: print nothing for that long, then print `late` and exit 0.
//! - `answer-on-go`: write the `heartbeat` file once, wait until a `go` file exists beside the
//!   program, then print `late` and exit 0. The test decides when Git "answers".
//! - `ignore-term`: like `silent-hang`, but on unix it first ignores `SIGTERM`, `SIGINT` and
//!   `SIGHUP`, so only `SIGKILL` ends it.
//! - `cat-silent-once`: the first `cat-file` run beats `heartbeat` forever and answers nothing;
//!   later runs answer every request line on stdin with `<line> missing`, and end with stdin.
//! - `wrapper`: start a copy of itself as a grandchild (like Git for Windows' `cmd\git.exe`),
//!   which prints `started` and beats `grandchild-heartbeat`; wait for it.
//! - `marker`: create a `marker` file beside the program (to show it was run) and exit 0.
//! - `proxy` + the path of the real `git`, then one directive per line: runs the real `git` with
//!   the same arguments, standard input and output (so a test can watch or disturb one kind of
//!   run of a real repository), after the directives: `record` (as the `record` mode),
//!   `refuse-stdin` (a history run with `--stdin` fails at once with an error, as a `git` that
//!   cannot start it would), `fail-after-history` (a history run, `--branches`, prints what the
//!   real `git` prints and then exits with an error), `fail-starts-after-history` (the same for a
//!   history run that has `--stdin` only: Git dying in the middle of a walk that began at the stash
//!   commits), `cut-starts-after <n>` (a history run that has `--stdin` prints the first `n`
//!   records of what the real `git` prints, and fails: Git dying in the middle of a walk that began
//!   at the stash commits), `delay-refs <ms>` (the `for-each-ref` run waits that long first),
//!   `fail-refs` (the `for-each-ref` run fails at once), `fail-after-status` (a `status` run prints
//!   what the real `git` prints and then exits with an error), `slow-counting <ms>` (the
//!   `for-each-ref` run that counts every local branch (`refs/heads` and a format with
//!   `upstream:track`, not the count of one branch) sleeps that long first: a count that only a
//!   kill can end in time), `slow-batches <ms>` (a `for-each-ref` run that counts a batch of
//!   branches, one whose format has `%(objectname)` and `upstream:track`, sleeps that long
//!   first), `slow-batch-with <ref> <ms>` (such a batch run that names the full ref `<ref>`
//!   sleeps that long first), `fail-batch-with <ref>` (such a batch run that names the full ref
//!   `<ref>` fails at once), `refs-unresolved` (the `for-each-ref` run prints what the real `git`
//!   prints and one more line: a tag whose tag is no commit, as Git 2.31 prints for a tag of a tag,
//!   which `git log --tags` still walks). For the stash listing (a run with `-g`): `delay-stashes
//!   <ms>` (it waits that long first), `fail-stashes` (it fails at once), `hang-stashes` (it writes
//!   `heartbeat`, prints nothing and beats forever), `odd-stashes` (it prints a list of another
//!   shape and ends well), `flood-stashes` (it prints the real list again and again, over 16 MiB),
//!   `history-first` (a history run writes `history-started` beside the program; a format run,
//!   `--show-ref-format`, and a listing wait up to 20 s for it, before they are recorded, and fail
//!   without it: they run only once the history has started, and are recorded after it),
//!   `fail-format` (a format run fails at once), `refs-after-stashes <ms>` (the `for-each-ref` run
//!   waits until a listing has ended, which writes `stashes-ended` beside the program, then that
//!   long), `stashes-after-refs <ms>` (the listing waits until a `for-each-ref` run has ended,
//!   which writes `refs-ended`, then that long). It answers `--version` like the real `git`.
//! - `record`: append every argument and then every environment variable (`NAME=value`, sorted)
//!   to `record.txt` beside the program, each on its own line, after a `--run--` line; `--version`
//!   included. Prints nothing else and exits 0.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{exit, Command};
use std::time::{Duration, Instant};

fn beside(name: &str) -> PathBuf {
    let exe = std::env::current_exe().expect("current_exe");
    exe.with_file_name(name)
}

/// How long a hanging fake lives at most. It must outlast every wait of the tests that use it
/// (the largest is 30 s: the `within(30, ...)` calls in `tests/git_run.rs`, `changed_files.rs`
/// and `object_reader.rs`, and the 30 s receive in `changed_files.rs`); beyond that it ends by
/// itself, so a hung fake never lingers.
const MAX_LIFE: Duration = Duration::from_secs(45);

/// What the fake started as: its start time and the parent it watches, if any. A fake whose
/// parent is gone (the test binary ended, failed or was killed with the fake still running) was
/// re-parented, and ends at its next beat instead of becoming an orphan.
///
/// The parent check is valid only where the fake's parent is the process under test (the test
/// binary, or the product's own process). A fake whose parent is another fake must not use it:
/// the `--fake-grandchild` of the `wrapper` mode has to survive its wrapper being killed, so
/// that the product's kill of the whole process group is what the test measures. Such a fake
/// is bounded by `MAX_LIFE` only.
static ORIGIN: std::sync::OnceLock<(Instant, Option<u32>)> = std::sync::OnceLock::new();

fn parent() -> Option<u32> {
    #[cfg(unix)]
    {
        Some(std::os::unix::process::parent_id())
    }
    #[cfg(not(unix))]
    {
        None // no cheap re-parenting check on Windows: only `MAX_LIFE` bounds the fake
    }
}

/// Must run first in `main`; `watch_parent` is false for a fake whose parent is another fake.
fn remember_origin(watch_parent: bool) {
    let _ = ORIGIN.set((Instant::now(), if watch_parent { parent() } else { None }));
}

/// Ends the process when it has outlived `MAX_LIFE` or lost its parent.
fn exit_if_abandoned() {
    let (start, first_parent) = *ORIGIN.get_or_init(|| (Instant::now(), parent()));
    if start.elapsed() > MAX_LIFE || (first_parent.is_some() && parent() != first_parent) {
        exit(0);
    }
}

/// Appends this run's arguments and environment to `record.txt` (the `record` mode).
fn record(args: &[String]) {
    let mut text = String::from("--run--\n");
    for a in args {
        text.push_str(a);
        text.push('\n');
    }
    text.push_str("--env--\n");
    let mut vars: Vec<(String, String)> = std::env::vars_os()
        .map(|(k, v)| {
            (
                k.to_string_lossy().into_owned(),
                v.to_string_lossy().into_owned(),
            )
        })
        .collect();
    vars.sort();
    for (k, v) in vars {
        text.push_str(&format!("{k}={v}\n"));
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(beside("record.txt"))
        .expect("open record.txt");
    file.write_all(text.as_bytes()).expect("write record.txt");
}

fn beat_forever(file: &Path) -> ! {
    let mut n: u64 = 0;
    loop {
        exit_if_abandoned();
        n += 1;
        let _ = std::fs::write(file, n.to_string());
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Ignores the signals a polite stop would send (unix); `SIGKILL` cannot be ignored.
#[cfg(unix)]
fn ignore_polite_signals() {
    extern "C" {
        fn signal(sig: i32, handler: usize) -> usize;
    }
    const SIG_IGN: usize = 1;
    for sig in [1, 2, 15] {
        // SAFETY: `signal` takes two integers and the handler value `SIG_IGN`; this stand-in
        // program has no other threads and no state the call could touch.
        unsafe {
            signal(sig, SIG_IGN);
        }
    }
}

#[cfg(not(unix))]
fn ignore_polite_signals() {}

/// Sleeps `ms` milliseconds in short steps, ending the process if it was abandoned.
fn sleep_checking(ms: u64) {
    let end = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < end {
        exit_if_abandoned();
        std::thread::sleep(Duration::from_millis(10).min(end - Instant::now()));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    remember_origin(args.first().map(String::as_str) != Some("--fake-grandchild"));
    if args.first().map(String::as_str) == Some("--fake-grandchild") {
        let _ = std::fs::write(beside("grandchild-heartbeat"), "0");
        println!("started");
        let _ = std::io::stdout().flush();
        beat_forever(&beside("grandchild-heartbeat"));
    }

    let mode_text = std::fs::read_to_string(beside("mode.txt")).unwrap_or_default();
    let mut lines = mode_text.lines();
    let mode = lines.next().unwrap_or("").trim().to_string();
    let param = lines.next().unwrap_or("").trim().to_string();

    let mut out = std::io::stdout().lock();
    if mode == "record" {
        record(&args);
    }
    let start_up_modes = ["version", "garbage", "fail", "xcrun", "proxy"];
    if !start_up_modes.contains(&mode.as_str()) && args.iter().any(|a| a == "--version") {
        writeln!(out, "git version 2.99.0").unwrap();
        return;
    }
    match mode.as_str() {
        "version" => {
            if args.iter().any(|a| a == "--version") {
                writeln!(out, "{param}").unwrap();
            }
        }
        "garbage" => writeln!(out, "hello").unwrap(),
        "fail" | "fail-run" => {
            eprintln!("fatal: boom");
            exit(3);
        }
        "xcrun" => {
            eprintln!(
                "xcrun: error: invalid active developer path (/Library/Developer/CommandLineTools), \
                 missing xcrun at: /Library/Developer/CommandLineTools/usr/bin/xcrun"
            );
            exit(1);
        }
        "report" => {
            for a in &args {
                writeln!(out, "{a}").unwrap();
            }
            writeln!(out, "--env--").unwrap();
            let mut vars: Vec<(String, String)> = std::env::vars()
                .filter(|(k, _)| {
                    let k = k.to_ascii_uppercase();
                    k.starts_with("GIT_") || k == "LC_ALL" || k == "LANGUAGE"
                })
                .collect();
            vars.sort();
            for (k, v) in vars {
                writeln!(out, "{k}={v}").unwrap();
            }
        }
        "flood" => {
            let code: i32 = param.parse().unwrap_or(0);
            let mut err = std::io::stderr().lock();
            let line = [b'x'; 1023];
            for _ in 0..8 * 1024 {
                err.write_all(&line).unwrap();
                err.write_all(b"\n").unwrap();
            }
            drop(err);
            writeln!(out, "ok").unwrap();
            out.flush().unwrap();
            exit(code);
        }
        "lines" => {
            let n: u64 = param.parse().unwrap_or(0);
            for i in 0..n {
                if writeln!(out, "line {i}").is_err() {
                    exit(141);
                }
            }
        }
        "hang" => {
            let _ = std::fs::write(beside("heartbeat"), "0");
            writeln!(out, "started").unwrap();
            out.flush().unwrap();
            beat_forever(&beside("heartbeat"));
        }
        "silent-hang" => beat_forever(&beside("heartbeat")),
        "ignore-term" => {
            ignore_polite_signals();
            beat_forever(&beside("heartbeat"))
        }
        "trickle" => {
            let ms: u64 = param.parse().unwrap_or(50);
            loop {
                if writeln!(out, "row").is_err() || out.flush().is_err() {
                    exit(141);
                }
                sleep_checking(ms);
            }
        }
        "rows-then-silent" => {
            let n: u64 = param.parse().unwrap_or(0);
            for i in 0..n {
                writeln!(out, "row {i}").unwrap();
            }
            out.flush().unwrap();
            beat_forever(&beside("heartbeat"))
        }
        "late-line" => {
            sleep_checking(param.parse().unwrap_or(0));
            writeln!(out, "late").unwrap();
        }
        "answer-on-go" => {
            let _ = std::fs::write(beside("heartbeat"), "0");
            while !beside("go").exists() {
                sleep_checking(10);
            }
            writeln!(out, "late").unwrap();
        }
        "cat-silent-once" => {
            let marker = beside("cat-once");
            if !marker.exists() {
                std::fs::write(&marker, b"x").unwrap();
                beat_forever(&beside("heartbeat"));
            }
            let mut line = String::new();
            let stdin = std::io::stdin();
            while stdin.read_line(&mut line).unwrap_or(0) > 0 {
                writeln!(out, "{} missing", line.trim_end()).unwrap();
                out.flush().unwrap();
                line.clear();
            }
        }
        "wrapper" => {
            let exe = std::env::current_exe().unwrap();
            let status = Command::new(exe)
                .arg("--fake-grandchild")
                .status()
                .expect("start the grandchild");
            exit(status.code().unwrap_or(1));
        }
        "marker" => {
            std::fs::write(beside("marker"), b"run").unwrap();
        }
        "record" => {}
        "proxy" => {
            let directives: Vec<&str> = mode_text.lines().skip(2).map(str::trim).collect();
            let has = |word: &str| args.iter().any(|a| a == word);
            // `history-first`: the format run and the listing wait before they are recorded, the
            // history marks its start after it is, so the record shows the history first.
            let history_first = directives.contains(&"history-first");
            if history_first && (has("-g") || has("--show-ref-format")) {
                let start = Instant::now();
                while !beside("history-started").exists() {
                    if start.elapsed() > Duration::from_secs(20) {
                        eprintln!("fatal: the history had not started");
                        exit(3);
                    }
                    sleep_checking(10);
                }
            }
            if directives.contains(&"record") {
                record(&args);
            }
            if history_first && has("--branches") {
                std::fs::write(beside("history-started"), b"x").unwrap();
            }
            if directives.contains(&"refuse-stdin") && has("--stdin") && has("--branches") {
                eprintln!("fatal: refused by the fake git");
                exit(3);
            }
            // `refs-after-stashes <ms>`: the refs run waits (up to 20 s) until a listing has
            // ended, then that long.
            let after_stashes = directives
                .iter()
                .find_map(|d| d.strip_prefix("refs-after-stashes "))
                .and_then(|ms| ms.trim().parse::<u64>().ok());
            if let (Some(ms), true) = (after_stashes, has("for-each-ref")) {
                let start = Instant::now();
                while !beside("stashes-ended").exists() && start.elapsed() < Duration::from_secs(20)
                {
                    sleep_checking(10);
                }
                sleep_checking(ms);
            }
            let refs_delay = directives
                .iter()
                .find_map(|d| d.strip_prefix("delay-refs "))
                .and_then(|ms| ms.trim().parse::<u64>().ok());
            if let (Some(ms), true) = (refs_delay, has("for-each-ref")) {
                std::thread::sleep(Duration::from_millis(ms));
            }
            let counting_delay = directives
                .iter()
                .find_map(|d| d.strip_prefix("slow-counting "))
                .and_then(|ms| ms.trim().parse::<u64>().ok());
            if let (Some(ms), true) = (
                counting_delay,
                has("for-each-ref")
                    && has("refs/heads")
                    && args.iter().any(|a| a.contains("upstream:track")),
            ) {
                std::thread::sleep(Duration::from_millis(ms));
            }
            let batch = has("for-each-ref")
                && args
                    .iter()
                    .any(|a| a.contains("%(objectname)") && a.contains("upstream:track"));
            let batch_delay = directives
                .iter()
                .find_map(|d| d.strip_prefix("slow-batches "))
                .and_then(|ms| ms.trim().parse::<u64>().ok());
            if let (Some(ms), true) = (batch_delay, batch) {
                sleep_checking(ms);
            }
            let slow_one = directives
                .iter()
                .find_map(|d| d.strip_prefix("slow-batch-with "))
                .and_then(|rest| rest.trim().split_once(' '))
                .and_then(|(name, ms)| Some((name, ms.trim().parse::<u64>().ok()?)));
            if let (Some((name, ms)), true) = (slow_one, batch) {
                if has(name) {
                    sleep_checking(ms);
                }
            }
            let failing = directives
                .iter()
                .find_map(|d| d.strip_prefix("fail-batch-with "))
                .map(str::trim);
            if let (Some(name), true) = (failing, batch) {
                if has(name) {
                    eprintln!("fatal: the fake git failed the batch with {name}");
                    exit(3);
                }
            }
            if directives.contains(&"fail-format") && has("--show-ref-format") {
                eprintln!("fatal: the fake git failed the format run");
                exit(3);
            }
            if has("-g") {
                stash_listing(&param, &args, &directives);
            }
            if directives.contains(&"fail-refs") && has("for-each-ref") {
                eprintln!("fatal: refused by the fake git");
                exit(3);
            }
            if directives.contains(&"refs-unresolved") && has("for-each-ref") {
                let output = Command::new(&param)
                    .args(&args)
                    .output()
                    .expect("start the real git");
                out.write_all(&output.stdout).unwrap();
                let id = "1".repeat(40);
                writeln!(out, "refs/tags/outer\0tag\0{id}\0tag\0{id}\0 ").unwrap();
                out.flush().unwrap();
                exit(output.status.code().unwrap_or(1));
            }
            let cut = directives
                .iter()
                .find_map(|d| d.strip_prefix("cut-starts-after "))
                .and_then(|n| n.trim().parse::<usize>().ok());
            if let (Some(records), true, true) = (cut, has("--stdin"), has("--branches")) {
                let output = Command::new(&param)
                    .args(&args)
                    .stdin(std::process::Stdio::inherit())
                    .output()
                    .expect("start the real git");
                // A record is six fields, each ended by a NUL.
                let mut fields = 0;
                let mut end = output.stdout.len();
                for (at, byte) in output.stdout.iter().enumerate() {
                    if *byte == 0 {
                        fields += 1;
                        if fields == 6 * records {
                            end = at + 1;
                            break;
                        }
                    }
                }
                out.write_all(&output.stdout[..end]).unwrap();
                out.flush().unwrap();
                eprintln!("fatal: Failed to traverse parents of commit (cut by the fake git)");
                exit(128);
            }
            let status = Command::new(&param)
                .args(&args)
                .status()
                .expect("start the real git");
            if has("-g") {
                // For `refs-after-stashes`: the listing has ended (its output is all written).
                let _ = std::fs::write(beside("stashes-ended"), b"x");
            }
            if has("for-each-ref") {
                // For `stashes-after-refs`: the refs run has ended.
                let _ = std::fs::write(beside("refs-ended"), b"x");
            }
            if directives.contains(&"fail-starts-after-history")
                && has("--branches")
                && has("--stdin")
            {
                eprintln!("fatal: the fake git failed after its output (a walk from starts)");
                exit(3);
            }
            if directives.contains(&"fail-after-status") && has("status") {
                eprintln!("fatal: the fake git failed after its output");
                exit(3);
            }
            if directives.contains(&"fail-after-history") && has("--branches") {
                eprintln!("fatal: the fake git failed after its output");
                exit(3);
            }
            exit(status.code().unwrap_or(1));
        }
        other => {
            eprintln!("fake git: unknown mode {other:?}");
            exit(99);
        }
    }
}

/// The `proxy` directives for the stash listing (a run with `-g`); returns only to let the real
/// `git` run it.
fn stash_listing(git: &str, args: &[String], directives: &[&str]) {
    let delay = directives
        .iter()
        .find_map(|d| d.strip_prefix("delay-stashes "))
        .and_then(|ms| ms.trim().parse::<u64>().ok());
    if let Some(ms) = delay {
        sleep_checking(ms);
    }
    let after_refs = directives
        .iter()
        .find_map(|d| d.strip_prefix("stashes-after-refs "))
        .and_then(|ms| ms.trim().parse::<u64>().ok());
    if let Some(ms) = after_refs {
        let start = Instant::now();
        while !beside("refs-ended").exists() && start.elapsed() < Duration::from_secs(20) {
            sleep_checking(10);
        }
        sleep_checking(ms);
    }
    if directives.contains(&"fail-stashes") {
        eprintln!("fatal: the fake git failed the stash list");
        exit(3);
    }
    if directives.contains(&"hang-stashes") {
        beat_forever(&beside("heartbeat"));
    }
    let mut out = std::io::stdout().lock();
    if directives.contains(&"odd-stashes") {
        out.write_all(b"not\0a\0stash list\0").unwrap();
        exit(0);
    }
    if directives.contains(&"flood-stashes") {
        let real = Command::new(git)
            .args(args)
            .output()
            .expect("start the real git");
        assert!(!real.stdout.is_empty(), "flood-stashes needs a stash");
        let mut written = 0;
        while written <= 17 * 1024 * 1024 {
            if out.write_all(&real.stdout).is_err() {
                exit(141);
            }
            written += real.stdout.len();
        }
        let _ = out.flush();
        exit(0);
    }
}
