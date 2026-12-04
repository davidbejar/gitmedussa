//! The diff engine against real `git diff --histogram` on cases where the answer is not
//! ambiguous (every line unique, or the edit is clear), so a difference in how the two algorithms
//! break ties does not show. Needs `git` on PATH.

use std::path::{Path, PathBuf};
use std::process::Command;

use gitmedussa_core::diff::{Context, DiffOptions, FileDiff, LineEnding, UnifiedRow};

struct Dir(PathBuf);

impl Dir {
    fn new(label: &str) -> Dir {
        let path =
            std::env::temp_dir().join(format!("gitmedussa-diff-{}-{label}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Dir(path)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The body of `git diff --no-index --histogram`: from the first `@@` on, hunk headers
/// normalised to always carry both counts, and the function name after the header dropped.
fn git_diff(
    dir: &Path,
    old: Option<&[u8]>,
    new: Option<&[u8]>,
    options: &DiffOptions,
) -> Vec<Vec<u8>> {
    let side = |name: &str, data: Option<&[u8]>| -> String {
        match data {
            Some(bytes) => {
                std::fs::write(dir.join(name), bytes).unwrap();
                name.to_string()
            }
            None => "/dev/null".to_string(),
        }
    };
    let (a, b) = (side("a", old), side("b", new));
    let mut cmd = Command::new("git");
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().to_ascii_uppercase().starts_with("GIT_") {
            cmd.env_remove(k);
        }
    }
    cmd.current_dir(dir)
        .args(["-c", "core.autocrlf=false", "-c", "diff.noprefix=false"])
        .args([
            "diff",
            "--no-index",
            "--no-ext-diff",
            "--histogram",
            "--indent-heuristic",
        ]);
    match options.context {
        Context::Lines(n) => cmd.arg(format!("-U{n}")),
        Context::WholeFile => cmd.arg("-U1000000"),
        // The same hunks as `-U3`; only the rows between them differ, and Git has no such mode.
        Context::WholeFileWithHeaders => cmd.arg("-U3"),
    };
    if options.ignore_whitespace {
        cmd.arg("-w");
    }
    let out = cmd.arg("--").arg(a).arg(b).output().expect("run git");
    assert!(
        matches!(out.status.code(), Some(0 | 1)),
        "git failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let mut lines: Vec<Vec<u8>> = out
        .stdout
        .split(|&c| c == b'\n')
        .map(<[u8]>::to_vec)
        .collect();
    if lines.last().is_some_and(Vec::is_empty) {
        lines.pop();
    }
    let first = lines
        .iter()
        .position(|l| l.starts_with(b"@@ "))
        .unwrap_or(lines.len());
    lines
        .into_iter()
        .skip(first)
        .map(|l| {
            if l.starts_with(b"@@ ") {
                normalise_header(&l)
            } else {
                l
            }
        })
        .collect()
}

fn normalise_header(line: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(line);
    let end = text[3..].find(" @@").unwrap() + 3;
    let ranges: Vec<String> = text[3..end]
        .split(' ')
        .map(|r| {
            let (sign, rest) = r.split_at(1);
            if rest.contains(',') {
                r.to_string()
            } else {
                format!("{sign}{rest},1")
            }
        })
        .collect();
    format!("@@ {} @@", ranges.join(" ")).into_bytes()
}

/// Our unified rows in Git's textual form.
fn ours(old: Option<&[u8]>, new: Option<&[u8]>, options: DiffOptions) -> Vec<Vec<u8>> {
    let (o, n) = (old.unwrap_or_default(), new.unwrap_or_default());
    let d = FileDiff::compute(old, new, options).unwrap();
    let mut out: Vec<Vec<u8>> = Vec::new();
    let line = |sign: u8, bytes: &[u8], ending: LineEnding, out: &mut Vec<Vec<u8>>| {
        let mut l = vec![sign];
        l.extend_from_slice(bytes);
        if ending == LineEnding::CrLf {
            l.push(b'\r');
        }
        out.push(l);
        if ending == LineEnding::None {
            out.push(b"\\ No newline at end of file".to_vec());
        }
    };
    for row in 0..d.unified_row_count() {
        match d.unified_row(row).unwrap() {
            UnifiedRow::Header(h) => out.push(d.hunks()[h].header().to_string().into_bytes()),
            UnifiedRow::Context { new: i, .. } => {
                let l = d.new_line(n, i).unwrap();
                line(b' ', l.text, l.ending, &mut out);
            }
            UnifiedRow::Removed { old: i } => {
                let l = d.old_line(o, i).unwrap();
                line(b'-', l.text, l.ending, &mut out);
            }
            UnifiedRow::Added { new: i } => {
                let l = d.new_line(n, i).unwrap();
                line(b'+', l.text, l.ending, &mut out);
            }
        }
    }
    out
}

fn show(lines: &[Vec<u8>]) -> String {
    lines
        .iter()
        .map(|l| String::from_utf8_lossy(l).into_owned())
        .collect::<Vec<_>>()
        .join("\n")
}

fn assert_same(label: &str, old: Option<&[u8]>, new: Option<&[u8]>, options: DiffOptions) {
    let dir = Dir::new(label);
    let git = git_diff(&dir.0, old, new, &options);
    let ours = ours(old, new, options);
    assert_eq!(show(&ours), show(&git), "{label} {options:?}");
}

fn numbered(n: u32) -> String {
    (1..=n).map(|i| format!("line {i}\n")).collect()
}

fn ctx(n: u32) -> DiffOptions {
    DiffOptions {
        context: Context::Lines(n),
        ignore_whitespace: false,
    }
}

#[test]
fn a_single_change() {
    let old = numbered(12);
    let new = old.replace("line 6\n", "six\n");
    assert_same("single", Some(old.as_bytes()), Some(new.as_bytes()), ctx(3));
}

#[test]
fn insertions_and_deletions_at_the_ends() {
    let old = numbered(10);
    let new = format!("first\n{}", old.replacen("line 10\n", "", 1));
    assert_same("ends", Some(old.as_bytes()), Some(new.as_bytes()), ctx(3));
}

#[test]
fn the_hunk_merge_boundary_matches_git() {
    for context in [0u32, 1, 3] {
        for gap in [2 * context, 2 * context + 1, 2 * context + 2] {
            let old = numbered(30 + gap);
            let second = 10 + gap + 1;
            let new =
                old.replacen("line 10\n", "A\n", 1)
                    .replacen(&format!("line {second}\n"), "B\n", 1);
            assert_same(
                &format!("gap-{context}-{gap}"),
                Some(old.as_bytes()),
                Some(new.as_bytes()),
                ctx(context),
            );
        }
    }
}

#[test]
fn whole_file_is_one_hunk_like_a_huge_context() {
    let whole = DiffOptions {
        context: Context::WholeFile,
        ignore_whitespace: false,
    };
    let old = numbered(40);
    let new = old.replace("line 3\n", "three\n").replace("line 33\n", "");
    assert_same("whole", Some(old.as_bytes()), Some(new.as_bytes()), whole);
    assert_same("whole-added", None, Some(b"a\nb\n"), whole);
}

#[test]
fn added_and_deleted_files() {
    assert_same("added", None, Some(b"a\nb\nc\n"), ctx(3));
    assert_same("deleted", Some(b"a\nb\n"), None, ctx(3));
}

#[test]
fn an_empty_side() {
    assert_same("empty-old", Some(b""), Some(b"a\nb\n"), ctx(3));
    assert_same("empty-new", Some(b"a\nb\n"), Some(b""), ctx(3));
}

#[test]
fn a_missing_final_newline() {
    assert_same("nonl-old", Some(b"a\nb"), Some(b"a\nb\n"), ctx(3));
    assert_same("nonl-new", Some(b"a\nb\n"), Some(b"a\nB"), ctx(3));
    assert_same("nonl-both", Some(b"a\nb\nc"), Some(b"a\nB\nc"), ctx(3));
}

#[test]
fn crlf_cases() {
    assert_same(
        "crlf-both",
        Some(b"a\r\nb\r\nc\r\n"),
        Some(b"a\r\nB\r\nc\r\n"),
        ctx(3),
    );
    assert_same("crlf-vs-lf", Some(b"a\r\nb\r\n"), Some(b"a\nb\n"), ctx(3));
}

#[test]
fn ignoring_whitespace() {
    let ws = |n| DiffOptions {
        context: Context::Lines(n),
        ignore_whitespace: true,
    };
    assert_same(
        "ws-basic",
        Some(b"a\n  b\nc\nd\ne\nf\n"),
        Some(b"a\nb  \nC\nd\ne\nf\n"),
        ws(3),
    );
    assert_same(
        "ws-inner",
        Some(b"x y\nfoo(1)\nz\n"),
        Some(b"xy\nfoo( 1 )\nZ\n"),
        ws(1),
    );
    assert_same("ws-crlf", Some(b"a\r\nb\r\nc\n"), Some(b"a\nb\nC\n"), ws(1));
}

#[test]
fn ignoring_whitespace_with_a_missing_final_newline() {
    let ws = DiffOptions {
        context: Context::Lines(3),
        ignore_whitespace: true,
    };
    assert_same("ws-nonl-same", Some(b"a\nb"), Some(b"a\nb\n"), ws);
    assert_same("ws-nonl-change", Some(b"a\nb"), Some(b"a\nc\n"), ws);
}

#[test]
fn which_bytes_git_counts_as_whitespace_under_w() {
    // Vertical tab and form feed: if Git ignores them, the two sides are equal and so are we.
    let ws = DiffOptions {
        context: Context::Lines(3),
        ignore_whitespace: true,
    };
    for (label, byte) in [("vt", 0x0bu8), ("ff", 0x0c), ("cr", b'\r'), ("tab", b'\t')] {
        let old = [b"a".as_slice(), &[byte], b"b\n"].concat();
        assert_same(&format!("ws-byte-{label}"), Some(&old), Some(b"ab\n"), ws);
    }
}

#[test]
fn random_edits_of_unique_lines() {
    let mut state = 0x1234_5678_9abc_def0u64;
    let mut next = move || {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        state.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 33
    };
    for case in 0..40u32 {
        let count = 5 + (next() % 60) as u32;
        let mut unique = 0u32;
        let fresh = |unique: &mut u32| {
            *unique += 1;
            format!("unique line {unique}\n")
        };
        let old_lines: Vec<String> = (0..count).map(|_| fresh(&mut unique)).collect();
        let mut new_lines = old_lines.clone();
        for _ in 0..(1 + next() % 6) {
            let at = (next() as usize) % (new_lines.len() + 1);
            match next() % 3 {
                0 => new_lines.insert(at, fresh(&mut unique)),
                1 if at < new_lines.len() => {
                    new_lines.remove(at);
                }
                _ if at < new_lines.len() => new_lines[at] = fresh(&mut unique),
                _ => {}
            }
        }
        let old = old_lines.concat();
        let new = new_lines.concat();
        for context in [0, 1, 3] {
            assert_same(
                &format!("rand-{case}-{context}"),
                Some(old.as_bytes()),
                Some(new.as_bytes()),
                ctx(context),
            );
        }
    }
}
