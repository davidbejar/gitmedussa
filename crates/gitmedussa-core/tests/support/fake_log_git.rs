//! A stand-in `git` for the commit loader's tests. Standard library only.
//!
//! `--version` answers `git version 2.99.0` (`2.20.0` in the mode `too-old`). Every other command is handed to the real `git` named
//! in `real-git.txt` beside this program, with the same arguments, except where `mode.txt`
//! (first line: the mode, the other lines: its parameter) says otherwise:
//!
//! - `replay` + exit code: for `log`, write the bytes of `log.bin`, then exit with the code.
//! - `replay-hang`: for `log`, write `log.bin`, flush, then beat `heartbeat` forever.
//! - `log-hang`: for `log`, beat `heartbeat` forever without writing anything.
//! - `refs-hang`: for `for-each-ref`, beat `heartbeat` forever.
//! - `refs-fail`: for `for-each-ref`, print `fatal: refs boom` on stderr and exit 3.
//! - `open-fail` + message: for `rev-parse`, print the message on stderr and exit 128.
//! - `log-fail-no-head`: for `log` with `HEAD` among the arguments, behave like Git on an unborn
//!   branch (an error, exit 128); without it, pass through.
//!
//! - `log-fail-always`: for `log`, the same refusal of `HEAD`, whatever the arguments.
//! - `too-old`: `--version` answers a Git older than the minimum; everything else passes through.
//! - anything else (for example `pass`): everything goes to the real `git`.
//!
//! Every `log` and `for-each-ref` run appends its arguments, joined by spaces, to `runs.txt`.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{exit, Command};
use std::time::Duration;

fn beside(name: &str) -> PathBuf {
    std::env::current_exe()
        .expect("current_exe")
        .with_file_name(name)
}

fn beat_forever(file: &Path) -> ! {
    let mut n: u64 = 0;
    loop {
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

fn main() {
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
    if command == "log" || command == "for-each-ref" {
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(beside("runs.txt"))
        {
            // One write, so runs that start together do not mix their lines.
            let _ = f.write_all(format!("{}\n", args.join(" ")).as_bytes());
        }
    }
    match (command.as_str(), mode.as_str()) {
        ("log", "replay") | ("log", "replay-hang") => {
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
        ("log", "log-hang") => beat_forever(&beside("heartbeat")),
        ("for-each-ref", "refs-hang") => beat_forever(&beside("heartbeat")),
        ("for-each-ref", "refs-fail") => {
            eprintln!("fatal: refs boom");
            exit(3);
        }
        ("rev-parse", "open-fail") => {
            eprintln!("{param}");
            exit(128);
        }
        ("log", "log-fail-no-head") if args.iter().any(|a| a == "HEAD") => {
            eprintln!("fatal: ambiguous argument 'HEAD': unknown revision or path not in the working tree.");
            exit(128);
        }
        ("log", "log-fail-always") => {
            eprintln!("fatal: ambiguous argument 'HEAD': unknown revision or path not in the working tree.");
            exit(128);
        }
        _ => pass_through(&args),
    }
}
