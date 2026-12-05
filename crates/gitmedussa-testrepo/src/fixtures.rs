//! The diff fixtures: two commits with large files on top of `main`, for the diff benchmark.
//!
//! The first commit adds three files (a typical one, one just under the diff size limit, one far
//! above it); the second changes about one line in fifty of each. They are written by a second
//! `git fast-import` after the whole history, so the commits below them are the ones the history
//! alone would make, and they carry a time in the far future so that they are the first rows of
//! any date-ordered list.

use std::io::{self, Write};
use std::process::Stdio;

use crate::data::PEOPLE;
use crate::{DiffFixtures, Error, Git, FIXTURE_FORCED, FIXTURE_NEAR_LIMIT, FIXTURE_TYPICAL};

/// 2030-03-17 17:46:40 UTC: after any commit of the history.
const ADDED_AT: i64 = 1_900_000_000;
/// One minute after the first fixture commit.
const CHANGED_AT: i64 = ADDED_AT + 60;

/// One line of a fixture file: made from its place only, so the files are the same on every run.
/// Every fiftieth line differs in the changed version.
fn line(file: &str, index: u32, changed: bool) -> String {
    if changed && index % 50 == 7 {
        format!("    let {file}_{index} = compute_again(input_{index}, {index} + 1);\n")
    } else {
        format!("    let {file}_{index} = compute(input_{index}, {index});\n")
    }
}

fn file_text(file: &str, lines: u32, changed: bool) -> String {
    let mut text = String::with_capacity(lines as usize * 48);
    for index in 0..lines {
        text.push_str(&line(file, index, changed));
    }
    text
}

fn write_commit(
    sink: &mut impl Write,
    mark: u32,
    time: i64,
    message: &str,
    parent: &str,
    files: &[(&str, &str, u32, bool)],
) -> io::Result<()> {
    let who = &PEOPLE[0];
    let zone = format!("{:+03}{:02}", who.offset / 60, who.offset.abs() % 60);
    write!(
        sink,
        "commit refs/heads/main\nmark :{mark}\nauthor {} <{}> {time} {zone}\ncommitter {} <{}> {time} {zone}\ndata {}\n{message}\nfrom {parent}\n",
        who.name,
        who.email,
        who.name,
        who.email,
        message.len() + 1,
    )?;
    for (path, name, lines, changed) in files {
        let text = file_text(name, *lines, *changed);
        write!(sink, "M 100644 inline {path}\ndata {}\n", text.len())?;
        sink.write_all(text.as_bytes())?;
        sink.write_all(b"\n")?;
    }
    sink.write_all(b"\n")
}

/// Writes the two fixture commits on top of `refs/heads/main`.
pub fn append(git: &Git<'_>, sizes: &DiffFixtures) -> Result<(), Error> {
    let mut importer = git
        .command()
        .args(["fast-import", "--quiet", "--done"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut pipe =
        io::BufWriter::with_capacity(1 << 20, importer.stdin.take().expect("stdin was piped"));
    let sizes_of = |changed| {
        [
            (FIXTURE_TYPICAL, "typical", sizes.typical_lines, changed),
            (
                FIXTURE_NEAR_LIMIT,
                "near_limit",
                sizes.near_limit_lines_per_side,
                changed,
            ),
            (
                FIXTURE_FORCED,
                "forced",
                sizes.forced_lines_per_side,
                changed,
            ),
        ]
    };
    let written = write_commit(
        &mut pipe,
        1,
        ADDED_AT,
        "Add the files of the diff benchmark",
        "refs/heads/main^0",
        &sizes_of(false),
    )
    .and_then(|()| {
        write_commit(
            &mut pipe,
            2,
            CHANGED_AT,
            "Change the files of the diff benchmark",
            ":1",
            &sizes_of(true),
        )
    })
    .and_then(|()| pipe.write_all(b"done\n"))
    .and_then(|()| pipe.flush());
    drop(pipe);
    let finished = importer.wait_with_output()?;
    if !finished.status.success() {
        return Err(Git::failure(&["fast-import"], &finished.stderr));
    }
    written?;
    Ok(())
}
