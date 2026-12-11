//! A stand-in `git` for the history screen's tests. Standard library only, so it runs the same on
//! every system (a shell script would not on Windows).
//!
//! It sits in a folder with two files beside it: `real-git.txt` (the path of the real `git`) and
//! `mode.txt` (one word, the mode). Every run appends its arguments, joined by spaces, to
//! `runs.txt`. Every command is handed to the real `git`, with the same arguments and the same
//! pipes, except the one a mode replaces:
//!
//! - `hang-log`, `hang-cat-file`, `hang-merge-base`, `hang-blame`: that command beats a file `<command>.<pid>`
//!   (a counter, replaced each 20 ms) for as long as the process lives, and prints nothing. A
//!   process that is left alive keeps changing its file, so a test can tell it from one that was
//!   stopped, and each process has a file of its own.
//! - `slow-cat-file`: `cat-file` answers every request after 30 ms with `<id> missing`, and
//!   writes a line to `spawns.txt` when it starts, so a test can count how often the screen
//!   started one.
//! - anything else: everything goes to the real `git`.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

fn beside(name: &str) -> PathBuf {
    let exe = std::env::current_exe().expect("current_exe");
    exe.parent().expect("a folder").join(name)
}

fn read(name: &str) -> String {
    std::fs::read_to_string(beside(name))
        .unwrap_or_default()
        .trim()
        .to_string()
}

fn append(name: &str, line: &str) {
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(beside(name))
    {
        let _ = writeln!(file, "{line}");
    }
}

fn beat_forever(file: &Path) -> ! {
    let mut temporary = file.as_os_str().to_owned();
    temporary.push(".tmp");
    let temporary = PathBuf::from(temporary);
    let mut n = 0u64;
    #[cfg(unix)]
    let parent = std::os::unix::process::parent_id();
    // A process nobody stopped ends by itself after two minutes, and at once when the test that
    // started it is gone (it was then re-parented). Its folder is named after the test's process
    // id, so `tools/check-test-orphans.sh` finds one that is left.
    while n < 6000 {
        #[cfg(unix)]
        if std::os::unix::process::parent_id() != parent {
            std::process::exit(0);
        }
        n += 1;
        if std::fs::write(&temporary, n.to_string()).is_ok() {
            let _ = std::fs::rename(&temporary, file);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    std::process::exit(0);
}

fn pass_through(args: &[String]) -> ! {
    let real = read("real-git.txt");
    let status = Command::new(real)
        .args(args)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status();
    std::process::exit(status.ok().and_then(|s| s.code()).unwrap_or(1));
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let joined = format!(" {} ", args.join(" "));
    append("runs.txt", &args.join(" "));
    let mode = read("mode.txt");
    let pid = std::process::id();
    let hang = |command: &str| {
        if joined.contains(&format!(" {command} ")) {
            beat_forever(&beside(&format!("{command}.{pid}")));
        }
    };
    match mode.as_str() {
        "hang-log" => hang("log"),
        "hang-cat-file" => hang("cat-file"),
        "hang-merge-base" => hang("merge-base"),
        "hang-blame" => hang("blame"),
        "slow-cat-file" if joined.contains(" cat-file ") => {
            append("spawns.txt", &pid.to_string());
            let stdin = std::io::stdin();
            let mut out = std::io::stdout();
            for line in stdin.lock().lines() {
                let Ok(line) = line else { break };
                std::thread::sleep(Duration::from_millis(30));
                if writeln!(out, "{} missing", line.trim()).is_err() || out.flush().is_err() {
                    break;
                }
            }
            std::process::exit(0);
        }
        _ => {}
    }
    pass_through(&args);
}
