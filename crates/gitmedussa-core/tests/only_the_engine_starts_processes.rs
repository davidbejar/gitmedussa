//! The Git engine's command file is the only product code that starts a process. This test scans
//! the `src/` folders of the two product crates for `Command::new` and `process::Command` and
//! compares what it finds, file by file, with the list below. A new `Command::new("git")`
//! anywhere else, or one more in a listed file, fails it; so does a listed file that lost one,
//! so the list stays exact.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Every file allowed to name a process command, with how often it does (`Command::new`,
/// `process::Command`, `process::{..Command..}`), and why.
const ALLOWED: &[(&str, usize, usize, usize, &str)] = &[
    (
        "gitmedussa-core/src/git/run/command.rs",
        1,
        1,
        1,
        "the engine: builds every typed run's command (and `CommandExt` for the Windows window \
         flag)",
    ),
    (
        "gitmedussa-core/src/git/stream.rs",
        0,
        0,
        1,
        "the engine: spawns the command the engine's command file built, and holds the child",
    ),
    (
        "gitmedussa-core/src/git/tree.rs",
        0,
        1,
        1,
        "`CommandExt` to give the engine's command its own process group; starts nothing",
    ),
    (
        "gitmedussa-core/src/git/mod.rs",
        1,
        1,
        0,
        "test code: `fixture_git`, under `#[cfg(test)]`, sets up test repositories",
    ),
    (
        "gitmedussa-core/src/git/run/open_tests.rs",
        1,
        1,
        0,
        "test code: the engine's open tests run plain `git` as a control",
    ),
    (
        "gitmedussa-core/src/work_tree/disk.rs",
        1,
        1,
        0,
        "test code: `mkfifo` makes a named pipe in a test",
    ),
    (
        "gitmedussa-core/src/work_tree/operation.rs",
        1,
        1,
        0,
        "test code: `mkfifo` makes a named pipe in a test",
    ),
    (
        "gitmedussa/src/bench/diff.rs",
        2,
        1,
        1,
        "the benchmark reads its own memory with `footprint` and `ps` (one `output_of`), and \
         a test checks `git` is on PATH",
    ),
    (
        "gitmedussa/src/bench/drawables.rs",
        3,
        1,
        0,
        "scratch probe of package I, never merged: `footprint`, `vmmap` and `ioreg` on itself",
    ),
];

/// How often `needle` occurs in `text` without an identifier character just before it (so
/// `GitCommand::new` is not `Command::new`).
fn count(text: &str, needle: &str) -> usize {
    text.match_indices(needle)
        .filter(|(at, _)| {
            !text[..*at]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_')
        })
        .count()
}

/// How many `process::{ .. }` import lists name `Command` (as a word, so `Command as C` counts
/// and `ChildStdin` does not).
fn braced_imports_of_command(text: &str) -> usize {
    text.match_indices("process::{")
        .filter(|(at, _)| {
            let list = &text[at + "process::{".len()..];
            let list = list.split('}').next().unwrap_or("");
            list.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .any(|word| word == "Command")
        })
        .count()
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn only_the_engine_command_file_starts_a_process() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut found = BTreeMap::new();
    for krate in ["gitmedussa-core", "gitmedussa"] {
        let mut files = Vec::new();
        rust_files(&crates.join(krate).join("src"), &mut files);
        assert!(!files.is_empty(), "no source found for {krate}");
        for file in files {
            let text = std::fs::read_to_string(&file).unwrap();
            let counts = (
                count(&text, "Command::new"),
                count(&text, "process::Command"),
                braced_imports_of_command(&text),
            );
            if counts != (0, 0, 0) {
                let name = file
                    .strip_prefix(crates)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                found.insert(name, counts);
            }
        }
    }
    let allowed: BTreeMap<String, (usize, usize, usize)> = ALLOWED
        .iter()
        .map(|(file, new, process, braced, _)| (file.to_string(), (*new, *process, *braced)))
        .collect();
    assert_eq!(
        found, allowed,
        "a process command outside the list (the Git engine's command file is the only product \
         code that may start one); counts are (Command::new, process::Command, process::{{..Command..}})"
    );
}

#[test]
fn a_braced_import_of_command_is_counted_under_any_name() {
    assert_eq!(
        braced_imports_of_command("use std::process::{Command as C};"),
        1
    );
    assert_eq!(
        braced_imports_of_command("use std::process::{Child, Command, Stdio};"),
        1
    );
    assert_eq!(
        braced_imports_of_command("use std::process::{ChildStdin, ExitStatus};"),
        0
    );
    assert_eq!(braced_imports_of_command("use std::process::Command;"), 0);
}
