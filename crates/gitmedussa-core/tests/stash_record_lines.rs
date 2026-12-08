//! The stash record file read as Git reads it. Whatever odd lines `logs/refs/stash` holds, the
//! stashes a load announces (their commits, numbers and messages) and the record a refresh reads
//! are what the installed Git lists with `git log -g refs/stash`, the list `git stash list`
//! shows. Git skips a line it cannot read and does not count it (`show_one_reflog_ent` in
//! `refs/files-backend.c`).
mod load_support;
mod support;

use std::path::{Path, PathBuf};

use gitmedussa_core::*;
use load_support::load;
use support::*;

const ZERO: &str = "0000000000000000000000000000000000000000";

/// A repository with three real stashes; their ids, oldest first.
fn three_stashes(dir: &TempDir) -> (PathBuf, Vec<String>) {
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    std::fs::write(root.join("a.txt"), "one\n").unwrap();
    git(&root, ["add", "."]);
    git(&root, ["commit", "-q", "-m", "first"]);
    let mut ids = Vec::new();
    for n in 0..3 {
        std::fs::write(root.join("a.txt"), format!("change {n}\n")).unwrap();
        git(&root, ["stash", "push", "-q", "-m", &format!("s{n}")]);
        ids.push(git(&root, ["rev-parse", "stash@{0}"]));
    }
    (root, ids)
}

/// A record line moving the ref to `id`, with `middle` between the address and the message
/// (the time and the zone) and `tail` after the zone (a tab and the message, as Git writes it).
fn line(id: &str, middle: &str, tail: &str) -> Vec<u8> {
    format!("{ZERO} {id} T <t@example.com> {middle}{tail}\n").into_bytes()
}

/// The lines of the record, each with the id of one of the stashes: the ones Git reads and the
/// ones it skips, mixed.
fn odd_lines(ids: &[String]) -> Vec<Vec<u8>> {
    let id = |n: usize| ids[n % ids.len()].as_str();
    let mut lines = vec![
        line(id(0), "1700000000 +0000", "\tOn main: first"),
        b"garbage\n".to_vec(),
        line(id(1), "0 +0000", "\tzero time"),
        line(id(2), "1700000000", "\tno zone"),
        line(id(0), "1700000000 +00a0", "\tbad zone"),
        line(id(1), "1700000000  +0000", "\ttwo spaces"),
        line(id(2), "-5 +0100", "\tnegative time"),
        line(id(0), "\t12 -0800", "\ttab before the time"),
        line(id(1), "1700000000 +0000", " no tab"),
        line(id(2), "1700000000 +0000", ""),
        line(id(0), "1700000000 +0000", "\t\ttwo tabs"),
        line(id(1), "1700000000 +0000", "\tbefore\0after"),
        line(&id(2).to_uppercase(), "1700000000 +0000", "\tupper case"),
        b"\n".to_vec(),
    ];
    // The first `>` ends the address, and the time is then `b>`.
    lines.push(
        format!(
            "{ZERO} {} T <a> b> 1700000000 +0000\tsecond address\n",
            id(0)
        )
        .into_bytes(),
    );
    // A NUL before the address ends the line for Git.
    lines.push(format!("{ZERO} {} T <a\0@b> 1700000000 +0000\tnul\n", id(1)).into_bytes());
    lines.push(line(id(2), "1700000000 +0000", "\tOn main: last"));
    lines
}

fn write_record(root: &Path, bytes: &[u8]) {
    std::fs::write(root.join(".git/logs/refs/stash"), bytes).unwrap();
}

fn without_cr(message: &[u8]) -> Vec<u8> {
    message.strip_suffix(b"\r").unwrap_or(message).to_vec()
}

/// What Git lists: id, number and message (a CR at its end is not shown by gitMedussa).
fn git_list(root: &Path) -> Vec<(ObjectId, usize, Vec<u8>)> {
    let repo = Git::start(None).unwrap().open(root).unwrap();
    let mut listed: Vec<_> = list_stashes(&repo)
        .unwrap()
        .into_iter()
        .map(|s| (s.id, s.index, without_cr(&s.message)))
        .collect();
    listed.sort_by_key(|entry| entry.1);
    listed
}

/// The load's stashes and the refresh's record against Git's list.
fn assert_as_git_lists(root: &Path, what: &str) {
    let listed = git_list(root);
    assert!(!listed.is_empty(), "{what}: Git lists something");
    let loaded = load(root, LoadOptions::default());
    assert_eq!(loaded.stashes_unresolved(), Some(false), "{what}");
    let mut announced: Vec<_> = loaded
        .stashes()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|s| (s.id, s.index, s.message.to_vec()))
        .collect();
    announced.sort_by_key(|entry| entry.1);
    assert_eq!(announced, listed, "{what}: the announced stashes");
    let repo = Git::start(None).unwrap().open(root).unwrap();
    // The record is oldest first, the list newest first.
    let mut record = read_stash_record(&repo).unwrap();
    record.sort_by_key(|entry| entry.1);
    let numbers: Vec<_> = listed.iter().map(|(id, n, _)| (*id, *n)).collect();
    assert_eq!(record, numbers, "{what}: the record a refresh reads");
}

#[test]
fn odd_lines_are_read_as_git_reads_them() {
    let dir = TempDir::new("record-lines");
    let (root, ids) = three_stashes(&dir);
    write_record(&root, &odd_lines(&ids).concat());
    assert_as_git_lists(&root, "odd lines");
}

#[test]
fn a_last_line_cut_short_is_read_as_git_reads_it() {
    let dir = TempDir::new("record-cut");
    let (root, ids) = three_stashes(&dir);
    let mut bytes = odd_lines(&ids).concat();
    bytes.pop();
    write_record(&root, &bytes);
    assert_as_git_lists(&root, "a last line cut short");
}

#[test]
fn crlf_lines_are_read_as_git_reads_them() {
    let dir = TempDir::new("record-crlf");
    let (root, ids) = three_stashes(&dir);
    let bytes: Vec<u8> = odd_lines(&ids)
        .into_iter()
        .flat_map(|mut l| {
            l.pop();
            l.extend_from_slice(b"\r\n");
            l
        })
        .collect();
    write_record(&root, &bytes);
    assert_as_git_lists(&root, "CRLF lines");
}
