//! A stand-in `git` for the commit loader's tests. Standard library only.
//!
//! `--version` answers `git version 2.99.0` (`2.20.0` in the mode `too-old`). Every other command
//! is handed to the real `git` named in `real-git.txt` beside this program, with the same
//! arguments, except where `mode.txt` (first line: the mode, the other lines: its parameter) says
//! otherwise:
//!
//! - `replay` + exit code: for `log`, write the bytes of `log.bin`, then exit with the code.
//! - `replay-hang`: for `log`, write `log.bin`, flush, then beat `heartbeat` forever.
//! - `replay` and `replay-hang` work for `diff-tree` as well (the changed-files tests, which start
//!   two `diff-tree` runs: the one with `--raw` and the one with `--numstat`): the `--raw` run
//!   writes `log.bin`, the `--numstat` run writes `numstat.bin` (nothing if it is missing).
//! - `replay`, `replay-hang` and `replay-chunks` work for `blame` as well: `log.bin` is written, in
//!   `replay-chunks` in pieces of 37 bytes, each flushed and followed by 2 ms of waiting, so that
//!   a reader sees the output arrive in many chunks that end inside lines.
//! - `counts-hang`: for `diff-tree`, the `--raw` run replays `log.bin` and exits 0; the
//!   `--numstat` run beats `heartbeat` forever without writing.
//! - `counts-fail` + exit code: the `--raw` run as above; the `--numstat` run prints
//!   `fatal: counts boom` on stderr and exits with the code.
//! - `log-hang`: for `log`, beat `heartbeat` forever without writing anything.
//! - `refs-hang`: for `for-each-ref`, beat `heartbeat` forever.
//! - `merge-base-hang`: for `merge-base`, beat `heartbeat` forever.
//! - `refs-fail`: for `for-each-ref`, print `fatal: refs boom` on stderr and exit 3.
//! - `open-fail` + message: for `rev-parse`, print the message on stderr and exit 128.
//! - `log-fail-no-head`: for `log` with `HEAD` among the arguments, behave like Git on an unborn
//!   branch (an error, exit 128); without it, pass through.
//!
//! - `log-fail-always`: for `log`, the same refusal of `HEAD`, whatever the arguments.
//! - `too-old`: `--version` answers a Git older than the minimum; everything else passes through.
//! - anything else (for example `pass`): everything goes to the real `git`.
//!
//! Every `log`, `for-each-ref` and `diff-tree` run appends its arguments, joined by spaces, to
//! `runs.txt`.
//!
//! `cat-file` (the object reader's long-lived process) also appends to `runs.txt`, as
//! `cat-file <pid> <arguments>`, and in the `cat-*` modes below it is answered by this program
//! itself, speaking the `--batch` and `--batch-check` protocol. The object for a requested id is
//! made up from the id: its first byte `b` decides, `0xee` is missing, anything else is a blob of
//! `b * 16384` bytes whose byte `i` is `(i + b) % 251`. A mode's parameter is on the second line;
//! a parameter containing `beat` makes the process beat a `heartbeat` file for as long as it
//! lives.
//!
//! - `cat-serve`: answer every request; on the end of stdin write `clean-exit` and exit 0.
//! - `cat-die-start`: print `fatal: no repository` on stderr and exit 128 before reading.
//! - `cat-die-after` + `N [beat]`: answer N requests, then print `fatal: boom` and exit 128.
//! - `cat-truncate`: send a header and half the content, then exit 0.
//! - `cat-garbage`: answer with `hello world`.
//! - `cat-wrong-id`: answer with the header of another object.
//! - `cat-bad-trailer`: send the content followed by `X` instead of a line feed.
//! - `cat-long-header`: answer with a header line of 1000 bytes.
//! - `cat-hang-once`: the first process (no `hung-once` file yet) reads a request and then beats
//!   `heartbeat` forever without answering; later processes answer.
//! - `cat-hang-mid-body`: like `cat-hang-once`, but hangs after the header and half the content.
//! - `cat-ignore-eof` + `beat`: answers requests; when stdin ends, beats `heartbeat` forever.
//! - `cat-reply-marker`: objects are `b` bytes (not `b * 16384`), so a whole reply fits one pipe
//!   write; after each reply the process writes a `replied` file.
//! - `cat-flood`: writes 8 MiB on stderr while answering requests.
//! - `cat-size-mismatch`: `--batch-check` reports every blob 5 bytes larger than `--batch` sends.
//! - `die-once`: the first `cat-file` (no `died-once` file yet) reads a request, prints `fatal:
//!   died once` and exits 128 without answering; every later one is the real `git`'s.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, exit};
use std::time::{Duration, Instant};

fn beside(name: &str) -> PathBuf {
    std::env::current_exe()
        .expect("current_exe")
        .with_file_name(name)
}

/// How long a hanging fake lives at most. It must outlast every wait of the tests that use it
/// (the longest is 30 s); beyond that it ends by itself, so a hung fake never lingers.
const MAX_LIFE: Duration = Duration::from_secs(45);

/// What the fake started as: its start time and its parent. A fake whose parent is gone (the
/// test binary ended, failed or was killed with the fake still running) was re-parented, and
/// ends at its next beat instead of becoming an orphan.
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

/// Must run first in `main`.
fn remember_origin(watch_parent: bool) {
    let _ = ORIGIN.set((Instant::now(), if watch_parent { parent() } else { None }));
}

/// The parent check is valid only where the fake's parent is the process under test (here it
/// always is: this fake starts only the real `git`, never another fake).
///
/// Ends the process when it has outlived `MAX_LIFE` or lost its parent.
fn exit_if_abandoned() {
    let (start, first_parent) = *ORIGIN.get_or_init(|| (Instant::now(), parent()));
    if start.elapsed() > MAX_LIFE || (first_parent.is_some() && parent() != first_parent) {
        exit(0);
    }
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

/// The subcommand: the first argument that is not an option (skipping `-c` values).
fn subcommand(args: &[String]) -> &str {
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "-c" || a == "-C" {
            it.next();
        } else if !a.starts_with('-') {
            return a;
        }
    }
    ""
}

fn pass_through(args: &[String]) -> ! {
    let real = std::fs::read_to_string(beside("real-git.txt")).expect("real-git.txt");
    let status = Command::new(real.trim())
        .args(args)
        .status()
        .expect("run the real git");
    exit(status.code().unwrap_or(1));
}

fn lines_param_first(param: &str) -> String {
    param.lines().next().unwrap_or("").trim().to_string()
}

fn start_beating() {
    std::thread::spawn(|| beat_forever(&beside("heartbeat")));
}

/// The made-up object for a requested id: `None` when it is missing.
fn made_up(request: &str, unit: usize) -> Option<Vec<u8>> {
    let b = u8::from_str_radix(request.get(..2)?, 16).ok()?;
    if b == 0xee {
        return None;
    }
    Some(
        (0..usize::from(b) * unit)
            .map(|i| ((i + usize::from(b)) % 251) as u8)
            .collect(),
    )
}

/// Speaks `cat-file --batch` / `--batch-check` as the mode says. Never returns.
fn cat_file(mode: &str, param: &str, args: &[String]) -> ! {
    let check = args.iter().any(|a| a == "--batch-check");
    let beat = param.contains("beat");
    if beat {
        start_beating();
    }
    if mode == "cat-die-start" {
        eprintln!("fatal: no repository");
        exit(128);
    }
    if mode == "cat-flood" {
        std::thread::spawn(|| {
            let mut err = std::io::stderr().lock();
            let line = [b'x'; 1023];
            for _ in 0..8 * 1024 {
                if err.write_all(&line).is_err() || err.write_all(b"\n").is_err() {
                    return;
                }
            }
        });
    }
    let hang_first = mode == "cat-hang-once" || mode == "cat-hang-mid-body";
    let hangs = hang_first && !beside("hung-once").exists();
    let die_after: Option<u64> = (mode == "cat-die-after")
        .then(|| param.split_whitespace().next().and_then(|n| n.parse().ok()))
        .flatten();
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    let mut served = 0u64;
    let mut request = String::new();
    loop {
        request.clear();
        match stdin.read_line(&mut request) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let request = request.trim_end_matches('\n');
        if die_after == Some(served) {
            eprintln!("fatal: boom");
            exit(128);
        }
        served += 1;
        let object = made_up(request, if mode == "cat-reply-marker" { 1 } else { 16384 });
        let header = match &object {
            None => format!("{request} missing\n"),
            Some(data) if check && mode == "cat-size-mismatch" => {
                format!("{request} blob {}\n", data.len() + 5)
            }
            Some(data) => format!("{request} blob {}\n", data.len()),
        };
        let content = if check {
            &[][..]
        } else {
            object.as_deref().unwrap_or(&[])
        };
        match mode {
            "cat-garbage" => {
                out.write_all(b"hello world\n").unwrap();
            }
            "cat-wrong-id" => {
                out.write_all(format!("{} blob 1\n", "ab".repeat(20)).as_bytes())
                    .unwrap();
            }
            "cat-long-header" => {
                out.write_all("x".repeat(1000).as_bytes()).unwrap();
                out.write_all(b"\n").unwrap();
            }
            "cat-truncate" if object.is_some() => {
                out.write_all(header.as_bytes()).unwrap();
                out.write_all(&content[..content.len() / 2]).unwrap();
                out.flush().unwrap();
                exit(0);
            }
            _ if hangs && mode == "cat-hang-once" => {
                let _ = std::fs::write(beside("hung-once"), "1");
                beat_forever(&beside("heartbeat"));
            }
            _ if hangs && object.is_some() => {
                let _ = std::fs::write(beside("hung-once"), "1");
                out.write_all(header.as_bytes()).unwrap();
                out.write_all(&content[..content.len() / 2]).unwrap();
                out.flush().unwrap();
                beat_forever(&beside("heartbeat"));
            }
            _ => {
                out.write_all(header.as_bytes()).unwrap();
                if object.is_some() && !check {
                    out.write_all(content).unwrap();
                    out.write_all(if mode == "cat-bad-trailer" {
                        b"X"
                    } else {
                        b"\n"
                    })
                    .unwrap();
                }
            }
        }
        if out.flush().is_err() {
            exit(141);
        }
        if mode == "cat-reply-marker" {
            let _ = std::fs::write(beside("replied"), "1");
        }
    }
    if mode == "cat-ignore-eof" {
        beat_forever(&beside("heartbeat"));
    }
    if mode == "cat-serve" {
        // Left only by a process that saw the end of its stdin and exited by itself.
        let _ = std::fs::write(beside("clean-exit"), "1");
    }
    exit(0);
}

fn main() {
    remember_origin(true);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = std::io::stdout().lock();
    let mode_text = std::fs::read_to_string(beside("mode.txt")).unwrap_or_default();
    let mut lines = mode_text.lines();
    let mode = lines.next().unwrap_or("").trim().to_string();
    if args.iter().any(|a| a == "--version") {
        let version = if mode == "too-old" {
            "2.20.0"
        } else {
            "2.99.0"
        };
        writeln!(out, "git version {version}").unwrap();
        return;
    }
    let param = lines.collect::<Vec<_>>().join("\n").trim().to_string();
    let command = subcommand(&args).to_string();
    if command == "cat-file" {
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(beside("runs.txt"))
        {
            let _ = f.write_all(
                format!("cat-file {} {}\n", std::process::id(), args.join(" ")).as_bytes(),
            );
        }
        if mode == "die-once" && !beside("died-once").exists() {
            let _ = std::fs::write(beside("died-once"), "1");
            let mut request = String::new();
            let _ = std::io::stdin().read_line(&mut request);
            eprintln!("fatal: died once");
            exit(128);
        }
        if mode.starts_with("cat-") {
            let first = lines_param_first(&param);
            cat_file(&mode, &first, &args);
        }
    }
    if command == "log" || command == "for-each-ref" || command == "diff-tree" || command == "blame"
    {
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(beside("runs.txt"))
        {
            // One write, so runs that start together do not mix their lines.
            let _ = f.write_all(format!("{}\n", args.join(" ")).as_bytes());
        }
    }
    if command == "diff-tree" {
        let numstat = args.iter().any(|a| a == "--numstat");
        match (numstat, mode.as_str()) {
            (true, "counts-hang") => beat_forever(&beside("heartbeat")),
            (true, "counts-fail") => {
                eprintln!("fatal: counts boom");
                exit(param.parse().unwrap_or(3));
            }
            (true, "replay" | "replay-hang") => {
                let bytes = std::fs::read(beside("numstat.bin")).unwrap_or_default();
                if out.write_all(&bytes).is_err() {
                    exit(141);
                }
                out.flush().unwrap();
                if mode == "replay-hang" {
                    beat_forever(&beside("heartbeat"));
                }
                exit(param.parse().unwrap_or(0));
            }
            (false, "counts-hang" | "counts-fail") => {
                let bytes = std::fs::read(beside("log.bin")).unwrap_or_default();
                if out.write_all(&bytes).is_err() {
                    exit(141);
                }
                out.flush().unwrap();
                exit(0);
            }
            _ => {}
        }
    }
    match (command.as_str(), mode.as_str()) {
        ("log" | "diff-tree", "replay") | ("log" | "diff-tree", "replay-hang") => {
            let bytes = std::fs::read(beside("log.bin")).unwrap_or_default();
            if out.write_all(&bytes).is_err() {
                exit(141);
            }
            out.flush().unwrap();
            if mode == "replay-hang" {
                beat_forever(&beside("heartbeat"));
            }
            exit(param.parse().unwrap_or(0));
        }
        ("blame", "replay" | "replay-hang") => {
            let bytes = std::fs::read(beside("log.bin")).unwrap_or_default();
            if out.write_all(&bytes).is_err() {
                exit(141);
            }
            out.flush().unwrap();
            if mode == "replay-hang" {
                beat_forever(&beside("heartbeat"));
            }
            exit(param.parse().unwrap_or(0));
        }
        ("blame", "replay-chunks") => {
            let bytes = std::fs::read(beside("log.bin")).unwrap_or_default();
            for piece in bytes.chunks(37) {
                if out.write_all(piece).is_err() || out.flush().is_err() {
                    exit(141);
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            exit(0);
        }
        ("log", "log-hang") => beat_forever(&beside("heartbeat")),
        ("for-each-ref", "refs-hang") => beat_forever(&beside("heartbeat")),
        ("merge-base", "merge-base-hang") => beat_forever(&beside("heartbeat")),
        ("for-each-ref", "refs-fail") => {
            eprintln!("fatal: refs boom");
            exit(3);
        }
        ("rev-parse", "open-fail") => {
            eprintln!("{param}");
            exit(128);
        }
        ("log", "log-fail-no-head") if args.iter().any(|a| a == "HEAD") => {
            eprintln!(
                "fatal: ambiguous argument 'HEAD': unknown revision or path not in the working tree."
            );
            exit(128);
        }
        ("log", "log-fail-always") => {
            eprintln!(
                "fatal: ambiguous argument 'HEAD': unknown revision or path not in the working tree."
            );
            exit(128);
        }
        _ => pass_through(&args),
    }
}
