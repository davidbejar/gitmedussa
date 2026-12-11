//! The history of one file against real `git`, on repositories written by the scripted builder of
//! `gitmedussa-testrepo`: renames, edits, deletions, merges, a start that is not `HEAD`, the later
//! commits, hostile paths, config that would change the output, stopping, and long histories.
mod support;

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use gitmedussa_core::{
    Error, FileLogBatch, FileLogRequest, FileLogRun, FileLogStatus, Git, LaterCommitsRequest,
    ObjectId, Repository,
};
use gitmedussa_testrepo::{Script, ScriptCommit, BASE_TIME};
use support::*;

// ---- fixtures ------------------------------------------------------------------------------

struct Fixture {
    _dir: TempDir,
    root: std::path::PathBuf,
    repo: Repository,
    ids: Vec<ObjectId>,
}

fn fixture(label: &str, script: &Script) -> Fixture {
    let dir = TempDir::new(label);
    let root = dir.path().join("repo");
    let built = script
        .build(&system_git(), &root)
        .expect("the script builds");
    let ids = built
        .ids
        .iter()
        .map(|id| ObjectId::from_hex(id).unwrap())
        .collect();
    let repo = Git::start(None)
        .expect("tests need git on PATH")
        .open(&root)
        .unwrap();
    Fixture {
        _dir: dir,
        root,
        repo,
        ids,
    }
}

/// `n` lines that start with `prefix`.
fn lines(prefix: &str, n: usize) -> String {
    (0..n).map(|i| format!("{prefix} line {i}\n")).collect()
}

/// One commit of a file's history, copied out of a batch.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Row {
    id: ObjectId,
    parents: Vec<ObjectId>,
    name: String,
    email: String,
    time: i64,
    offset: i16,
    subject: String,
    status: FileLogStatus,
    path: Vec<u8>,
    /// The old path of a rename, or the source of a copy.
    from: Option<Vec<u8>>,
}

fn rows_of(batch: &FileLogBatch) -> Vec<Row> {
    batch
        .iter()
        .map(|e| Row {
            id: e.id(),
            parents: e.parents().to_vec(),
            name: String::from_utf8_lossy(e.author_name()).into_owned(),
            email: String::from_utf8_lossy(e.author_email()).into_owned(),
            time: e.time(),
            offset: e.utc_offset_minutes(),
            subject: String::from_utf8_lossy(e.subject()).into_owned(),
            status: e.status(),
            path: e.path().to_vec(),
            from: e.renamed_from().or(e.copied_from()).map(<[u8]>::to_vec),
        })
        .collect()
}

/// Everything a run delivered: the rows in order and the size of each batch.
#[derive(Debug)]
struct Delivered {
    rows: Vec<Row>,
    batches: Vec<usize>,
    count: usize,
}

fn deliver(run: FileLogRun) -> Result<Delivered, Error> {
    let mut rows = Vec::new();
    let mut batches = Vec::new();
    let count = run.collect_with(|batch| {
        assert!(!batch.is_empty(), "an empty batch is never sent");
        batches.push(batch.len());
        rows.extend(rows_of(&batch));
        true
    })?;
    Ok(Delivered {
        rows,
        batches,
        count,
    })
}

fn earlier(f: &Fixture, start: usize, path: &[u8]) -> Result<Delivered, Error> {
    let run = FileLogRun::start(
        &f.repo,
        &FileLogRequest {
            start: f.ids[start],
            path: path.to_vec(),
        },
    )?;
    deliver(run)
}

fn later(f: &Fixture, start: usize, head: usize, path: &[u8]) -> Result<Option<Delivered>, Error> {
    let run = FileLogRun::start_later(
        &f.repo,
        &LaterCommitsRequest {
            start: f.ids[start],
            head: f.ids[head],
            path: path.to_vec(),
        },
    )?;
    run.map(deliver).transpose()
}

fn ids_of(d: &Delivered, f: &Fixture) -> Vec<usize> {
    d.rows
        .iter()
        .map(|r| {
            f.ids
                .iter()
                .position(|i| *i == r.id)
                .expect("a known commit")
        })
        .collect()
}

fn statuses(d: &Delivered) -> Vec<FileLogStatus> {
    d.rows.iter().map(|r| r.status).collect()
}

use FileLogStatus::{Added, Copied, Deleted, Modified, Renamed};

// ---- the earlier history -------------------------------------------------------------------

#[test]
fn a_linear_history_lists_the_commits_that_changed_the_file_newest_first() {
    let mut s = Script::new();
    s.add(
        ScriptCommit::new("add f")
            .write("f.txt", &lines("a", 6))
            .write("other.txt", "o\n"),
    );
    s.add(ScriptCommit::new("touch other").write("other.txt", "o2\n"));
    s.add(ScriptCommit::new("edit f").write("f.txt", &lines("b", 6)));
    s.add(ScriptCommit::new("edit f again").write("f.txt", &lines("c", 6)));
    let f = fixture("linear", &s);
    let d = earlier(&f, 3, b"f.txt").unwrap();
    assert_eq!(
        ids_of(&d, &f),
        [3, 2, 0],
        "the commit that left the file alone is not listed"
    );
    assert_eq!(statuses(&d), [Modified, Modified, Added]);
    assert_eq!(d.count, 3);
    let top = &d.rows[0];
    assert_eq!(top.parents, [f.ids[2]]);
    assert_eq!(top.name, "Ines Marquardt");
    assert_eq!(top.email, "ines.marquardt@example.de");
    assert_eq!(top.time, BASE_TIME + 60 * 3);
    assert_eq!(top.offset, 60);
    assert_eq!(top.subject, "edit f again");
    assert_eq!(top.path, b"f.txt");
    assert_eq!(top.from, None);
    assert!(
        d.rows[2].parents.is_empty(),
        "the first commit has no parent"
    );
}

#[test]
fn a_rename_gives_the_path_at_each_commit_and_the_commit_that_renamed() {
    let mut s = Script::new();
    s.add(ScriptCommit::new("add").write("old/f.txt", &lines("a", 8)));
    s.add(ScriptCommit::new("edit").write("old/f.txt", &(lines("a", 8) + "more\n")));
    s.add(ScriptCommit::new("move").rename("old/f.txt", "new/g.txt"));
    s.add(ScriptCommit::new("edit after").write("new/g.txt", &(lines("a", 8) + "more\nmore\n")));
    let f = fixture("rename", &s);
    let d = earlier(&f, 3, b"new/g.txt").unwrap();
    assert_eq!(ids_of(&d, &f), [3, 2, 1, 0]);
    assert_eq!(statuses(&d), [Modified, Renamed, Modified, Added]);
    assert_eq!(d.rows[0].path, b"new/g.txt");
    assert_eq!(d.rows[1].path, b"new/g.txt", "the name the commit gave it");
    assert_eq!(d.rows[1].from.as_deref(), Some(&b"old/f.txt"[..]));
    assert_eq!(
        d.rows[2].path, b"old/f.txt",
        "before the move it had the old name"
    );
    assert_eq!(d.rows[2].from, None);
    assert_eq!(d.rows[3].path, b"old/f.txt");
}

#[test]
fn a_rename_with_an_edit_in_one_commit_is_still_a_rename() {
    let mut s = Script::new();
    s.add(ScriptCommit::new("add").write("f.txt", &lines("a", 10)));
    s.add(
        ScriptCommit::new("move and edit")
            .rename("f.txt", "g.txt")
            .write("g.txt", &(lines("a", 9) + "changed\n")),
    );
    let f = fixture("rename-edit", &s);
    let d = earlier(&f, 1, b"g.txt").unwrap();
    assert_eq!(ids_of(&d, &f), [1, 0]);
    assert_eq!(statuses(&d), [Renamed, Added]);
    assert_eq!(d.rows[0].from.as_deref(), Some(&b"f.txt"[..]));
    assert_eq!(d.rows[1].path, b"f.txt");
}

#[test]
fn a_file_added_deleted_and_added_again_shows_each_step() {
    let mut s = Script::new();
    s.add(ScriptCommit::new("add").write("f.txt", &lines("a", 6)));
    s.add(ScriptCommit::new("edit").write("f.txt", &lines("b", 6)));
    s.add(ScriptCommit::new("delete").delete("f.txt"));
    s.add(ScriptCommit::new("other").write("other.txt", "o\n"));
    s.add(ScriptCommit::new("add again").write("f.txt", &lines("z", 9)));
    let f = fixture("readd", &s);
    let d = earlier(&f, 4, b"f.txt").unwrap();
    assert_eq!(ids_of(&d, &f), [4, 2, 1, 0]);
    assert_eq!(statuses(&d), [Added, Deleted, Modified, Added]);
    assert_eq!(
        d.rows[1].path, b"f.txt",
        "a deletion names the path it removed"
    );
    // Started at the deletion, the history is the same from there back.
    let from_delete = earlier(&f, 2, b"f.txt").unwrap();
    assert_eq!(ids_of(&from_delete, &f), [2, 1, 0]);
}

/// Merges are listed when they differ from their first parent in the file, as in the changed
/// files of the commit (which compares a merge with its first parent only); a merge that leaves
/// the file as its first parent had it is not.
#[test]
fn a_merge_that_changed_the_file_against_its_first_parent_is_listed_once() {
    let mut s = Script::new();
    let base = s.add(ScriptCommit::new("base").write("f.txt", "1\n2\n3\n"));
    let side = s.add(
        ScriptCommit::new("side")
            .branch("side")
            .parents(&[base])
            .write("f.txt", "1\n2 side\n3\n"),
    );
    let main = s.add(
        ScriptCommit::new("main")
            .parents(&[base])
            .write("f.txt", "1\n2 main\n3\n"),
    );
    let merge = s.add(
        ScriptCommit::new("merge")
            .parents(&[main, side])
            .write("f.txt", "1\nresolved\n3\n"),
    );
    let quiet = s.add(
        ScriptCommit::new("quiet side")
            .branch("quiet")
            .parents(&[merge])
            .write("other.txt", "x\n"),
    );
    let calm = s.add(ScriptCommit::new("calm merge").parents(&[merge, quiet]));
    let f = fixture("merge", &s);
    let d = earlier(&f, calm, b"f.txt").unwrap();
    assert_eq!(ids_of(&d, &f), [merge, main, side, base]);
    assert_eq!(d.rows[0].parents, [f.ids[main], f.ids[side]]);
    assert_eq!(d.rows[0].status, Modified);
}

/// The visible consequence of listing merges against their first parent: an ordinary merge that
/// brings in a branch which changed the file is a row of its own, next to the branch's own commit
/// (the two show the same change, one as the branch made it, one as it arrived). Merged the other
/// way round, where the first parent is the branch, the merge changes nothing in the file against
/// its first parent and is not a row.
#[test]
fn a_clean_merge_of_a_branch_that_changed_the_file_is_a_row_of_its_own() {
    let mut s = Script::new();
    let base = s.add(
        ScriptCommit::new("base")
            .write("f.txt", &lines("a", 6))
            .write("o.txt", "o\n"),
    );
    let side = s.add(
        ScriptCommit::new("side")
            .branch("side")
            .parents(&[base])
            .write("f.txt", &lines("b", 6)),
    );
    let main = s.add(
        ScriptCommit::new("main")
            .parents(&[base])
            .write("o.txt", "o2\n"),
    );
    // Main takes the branch: the file differs from the first parent (main).
    let into_main = s.add(
        ScriptCommit::new("merge side into main")
            .branch("into-main")
            .parents(&[main, side])
            .write("f.txt", &lines("b", 6)),
    );
    // The branch takes main: the file is as the first parent (the branch) has it.
    let into_side = s.add(
        ScriptCommit::new("merge main into side")
            .branch("into-side")
            .parents(&[side, main])
            .write("o.txt", "o2\n"),
    );
    let f = fixture("clean-merge", &s);
    let d = earlier(&f, into_main, b"f.txt").unwrap();
    assert_eq!(ids_of(&d, &f), [into_main, side, base]);
    assert_eq!(d.rows[0].status, Modified);
    let d = earlier(&f, into_side, b"f.txt").unwrap();
    assert_eq!(
        ids_of(&d, &f),
        [side, base],
        "the merge left the file as its first parent had it"
    );
}

#[test]
fn a_start_that_is_not_head_gives_only_the_history_before_it() {
    let mut s = Script::new();
    for i in 0..6 {
        s.add(ScriptCommit::new(&format!("edit {i}")).write("f.txt", &lines(&format!("v{i}"), 5)));
    }
    let f = fixture("not-head", &s);
    let d = earlier(&f, 2, b"f.txt").unwrap();
    assert_eq!(ids_of(&d, &f), [2, 1, 0]);
    // A start commit that left the file alone: the list begins at the last commit that changed it.
    let mut t = Script::new();
    t.add(ScriptCommit::new("add").write("f.txt", &lines("a", 5)));
    t.add(ScriptCommit::new("elsewhere").write("g.txt", "g\n"));
    let g = fixture("quiet-start", &t);
    let d = earlier(&g, 1, b"f.txt").unwrap();
    assert_eq!(ids_of(&d, &g), [0]);
}

#[test]
fn an_unknown_path_is_an_empty_result_not_an_error() {
    let mut s = Script::new();
    s.add(ScriptCommit::new("add").write("f.txt", &lines("a", 5)));
    let f = fixture("unknown", &s);
    let mut calls = 0;
    let run = FileLogRun::start(
        &f.repo,
        &FileLogRequest {
            start: f.ids[0],
            path: b"no/such/file".to_vec(),
        },
    )
    .unwrap();
    let count = run
        .collect_with(|_| {
            calls += 1;
            true
        })
        .unwrap();
    assert_eq!((count, calls), (0, 0), "nothing is sent for nothing");
}

#[test]
fn a_start_that_is_not_in_the_repository_is_a_git_failure() {
    let mut s = Script::new();
    s.add(ScriptCommit::new("add").write("f.txt", &lines("a", 5)));
    let f = fixture("missing-start", &s);
    let run = FileLogRun::start(
        &f.repo,
        &FileLogRequest {
            start: ObjectId::from_hex(&"1".repeat(40)).unwrap(),
            path: b"f.txt".to_vec(),
        },
    )
    .unwrap();
    assert!(matches!(deliver(run), Err(Error::GitFailed { .. })));
}

// ---- the later commits ---------------------------------------------------------------------

fn later_script() -> Script {
    let mut s = Script::new();
    s.add(ScriptCommit::new("add").write("f.txt", &lines("a", 5)));
    s.add(ScriptCommit::new("edit 1").write("f.txt", &lines("b", 5)));
    s.add(ScriptCommit::new("elsewhere").write("g.txt", "g\n"));
    s.add(ScriptCommit::new("edit 2").write("f.txt", &lines("c", 5)));
    s.add(ScriptCommit::new("edit 3").write("f.txt", &lines("d", 5)));
    s
}

#[test]
fn the_later_commits_are_those_after_the_start_up_to_head_newest_first() {
    let f = fixture("later", &later_script());
    let d = later(&f, 1, 4, b"f.txt")
        .unwrap()
        .expect("the start is on the branch");
    assert_eq!(
        ids_of(&d, &f),
        [4, 3],
        "the start itself and the quiet commit are not in it"
    );
    assert_eq!(statuses(&d), [Modified, Modified]);
    assert_eq!(d.rows[0].path, b"f.txt");
    assert_eq!(d.rows[0].from, None);
    assert_eq!(d.count, 2);
}

#[test]
fn no_later_commits_is_an_empty_run_and_not_a_missing_one() {
    let f = fixture("no-later", &later_script());
    // The start is the head.
    let d = later(&f, 4, 4, b"f.txt")
        .unwrap()
        .expect("a commit is part of itself");
    assert_eq!(d.count, 0);
    // Later commits that leave the file alone.
    let d = later(&f, 1, 2, b"f.txt").unwrap().expect("on the branch");
    assert_eq!(d.count, 0);
}

#[test]
fn a_start_that_is_not_part_of_head_has_no_later_run() {
    let mut s = later_script();
    let side = s.add(
        ScriptCommit::new("on a side branch")
            .branch("side")
            .parents(&[1])
            .write("f.txt", &lines("s", 5)),
    );
    let f = fixture("not-ancestor", &s);
    assert!(later(&f, side, 4, b"f.txt").unwrap().is_none());
    // A head that is older than the start is no head of it either.
    assert!(later(&f, 4, 1, b"f.txt").unwrap().is_none());
}

/// A merge that leaves the file as its first parent had it is not a later commit: Git prints it
/// for a plain path log (with no status record), and it must not become a row of its own.
#[test]
fn a_later_merge_that_left_the_file_as_its_first_parent_had_it_is_not_listed() {
    let mut s = Script::new();
    s.add(
        ScriptCommit::new("base")
            .write("f.txt", &lines("a", 6))
            .write("x.txt", "x\n"),
    );
    let start = s.add(ScriptCommit::new("base edits f").write("f.txt", &lines("b", 6)));
    let feat = s.add(
        ScriptCommit::new("feat touches x")
            .branch("feat")
            .parents(&[start])
            .write("x.txt", "x2\n"),
    );
    let main = s.add(
        ScriptCommit::new("main edits f")
            .parents(&[start])
            .write("f.txt", &lines("c", 6)),
    );
    let merge = s.add(ScriptCommit::new("merge feat").parents(&[main, feat]));
    let f = fixture("later-merge", &s);
    let d = later(&f, start, merge, b"f.txt")
        .unwrap()
        .expect("on the branch");
    assert_eq!(ids_of(&d, &f), [main], "{:?}", d.rows);
    assert_eq!(statuses(&d), [Modified]);
}

/// Neither run simplifies history: a side branch whose change a merge then overrode (`-s ours`:
/// the merge has the first parent's file) is still listed, in the earlier and in the later run.
#[test]
fn a_side_commit_whose_change_a_merge_overrode_is_listed_in_both_runs() {
    let mut s = Script::new();
    let base = s.add(ScriptCommit::new("base").write("f.txt", &lines("a", 6)));
    let side = s.add(
        ScriptCommit::new("side edit")
            .branch("side")
            .parents(&[base])
            .write("f.txt", &lines("s", 6)),
    );
    let main = s.add(
        ScriptCommit::new("main other")
            .parents(&[base])
            .write("o.txt", "o\n"),
    );
    let merge = s.add(ScriptCommit::new("merge ours").parents(&[main, side]));
    let f = fixture("overridden", &s);
    let d = earlier(&f, merge, b"f.txt").unwrap();
    assert_eq!(ids_of(&d, &f), [side, base], "{:?}", d.rows);
    let d = later(&f, base, merge, b"f.txt")
        .unwrap()
        .expect("on branch");
    assert_eq!(ids_of(&d, &f), [side], "{:?}", d.rows);
}

/// A copy is told as a copy, with its source, and the history goes on in the source's name.
#[test]
fn a_copy_is_reported_with_its_source_and_the_history_goes_on_under_the_source_name() {
    let mut s = Script::new();
    s.add(ScriptCommit::new("add src").write("src.txt", &lines("a", 20)));
    s.add(ScriptCommit::new("edit src").write("src.txt", &(lines("a", 19) + "edited\n")));
    s.add(
        ScriptCommit::new("copy")
            .copy("src.txt", "dst.txt")
            .write("dst.txt", &(lines("a", 19) + "copied\n")),
    );
    s.add(ScriptCommit::new("edit dst").write("dst.txt", &(lines("a", 18) + "dst\n")));
    let f = fixture("copy", &s);
    let d = earlier(&f, 3, b"dst.txt").unwrap();
    assert_eq!(ids_of(&d, &f), [3, 2, 1, 0], "{:?}", d.rows);
    assert_eq!(statuses(&d), [Modified, Copied, Modified, Added]);
    assert_eq!(d.rows[1].path, b"dst.txt");
    assert_eq!(d.rows[1].from.as_deref(), Some(&b"src.txt"[..]));
    assert_eq!(
        d.rows[2].path, b"src.txt",
        "after a copy the rows are the source's, under its name"
    );
    assert_eq!(d.rows[3].path, b"src.txt");
}

// ---- a file moved after the start ----------------------------------------------------------

#[test]
fn a_rename_after_the_start_is_followed_to_the_new_name() {
    let mut s = Script::new();
    s.add(ScriptCommit::new("add").write("f.txt", &lines("a", 8)));
    let start = s.add(ScriptCommit::new("edit").write("f.txt", &(lines("a", 8) + "x\n")));
    s.add(ScriptCommit::new("edit before move").write("f.txt", &(lines("a", 8) + "x\ny\n")));
    s.add(ScriptCommit::new("move").rename("f.txt", "d/g.txt"));
    s.add(ScriptCommit::new("elsewhere").write("o.txt", "o\n"));
    let edit = s
        .add(ScriptCommit::new("edit after move").write("d/g.txt", &(lines("a", 8) + "x\ny\nz\n")));
    let f = fixture("later-follow", &s);
    let d = later(&f, start, edit, b"f.txt")
        .unwrap()
        .expect("on the branch");
    assert_eq!(ids_of(&d, &f), [5, 3, 2], "{:?}", d.rows);
    assert_eq!(statuses(&d), [Modified, Renamed, Modified]);
    assert_eq!(d.rows[0].path, b"d/g.txt", "a row has the name of its time");
    assert_eq!(d.rows[1].path, b"d/g.txt");
    assert_eq!(d.rows[1].from.as_deref(), Some(&b"f.txt"[..]));
    assert_eq!(d.rows[2].path, b"f.txt");
    assert_eq!(d.count, 3);
    // Asked with the name it has at head, there is nothing between the move and head but the edit.
    let d = later(&f, 3, edit, b"d/g.txt").unwrap().expect("on branch");
    assert_eq!(ids_of(&d, &f), [5]);
}

#[test]
fn two_renames_after_the_start_are_followed_one_after_the_other() {
    let mut s = Script::new();
    let start = s.add(ScriptCommit::new("add").write("f.txt", &lines("a", 8)));
    s.add(ScriptCommit::new("first move").rename("f.txt", "g.txt"));
    s.add(ScriptCommit::new("edit g").write("g.txt", &(lines("a", 8) + "g\n")));
    s.add(ScriptCommit::new("second move").rename("g.txt", "h.txt"));
    let head = s.add(ScriptCommit::new("edit h").write("h.txt", &(lines("a", 8) + "g\nh\n")));
    let f = fixture("later-chain", &s);
    let d = later(&f, start, head, b"f.txt")
        .unwrap()
        .expect("on the branch");
    assert_eq!(ids_of(&d, &f), [4, 3, 2, 1], "{:?}", d.rows);
    assert_eq!(statuses(&d), [Modified, Renamed, Modified, Renamed]);
    let paths: Vec<&[u8]> = d.rows.iter().map(|r| r.path.as_slice()).collect();
    assert_eq!(paths, [&b"h.txt"[..], b"h.txt", b"g.txt", b"g.txt"]);
    assert_eq!(d.rows[1].from.as_deref(), Some(&b"g.txt"[..]));
    assert_eq!(d.rows[3].from.as_deref(), Some(&b"f.txt"[..]));
}

/// The chain is followed up to a cap (32 moves); after that the move shows as a deletion.
#[test]
fn a_very_long_chain_of_moves_is_followed_up_to_a_cap() {
    let mut s = Script::new();
    let start = s.add(ScriptCommit::new("add").write("n0.txt", &lines("a", 8)));
    let mut head = start;
    for i in 0..35 {
        head =
            s.add(ScriptCommit::new("move").rename(format!("n{i}.txt"), format!("n{}.txt", i + 1)));
    }
    let f = fixture("later-cap", &s);
    let d = later(&f, start, head, b"n0.txt")
        .unwrap()
        .expect("on the branch");
    assert_eq!(d.count, 33, "32 moves followed, then the one that is not");
    assert_eq!(d.rows[0].status, Deleted);
    assert!(d.rows[1..].iter().all(|r| r.status == Renamed));
}

#[test]
fn a_real_deletion_after_the_start_stays_a_deletion() {
    let mut s = Script::new();
    let start = s.add(
        ScriptCommit::new("add")
            .write("f.txt", &lines("a", 8))
            .write("o.txt", "o\n"),
    );
    s.add(ScriptCommit::new("edit").write("f.txt", &lines("b", 8)));
    let head = s.add(ScriptCommit::new("delete").delete("f.txt"));
    let f = fixture("later-delete", &s);
    let d = later(&f, start, head, b"f.txt")
        .unwrap()
        .expect("on the branch");
    assert_eq!(ids_of(&d, &f), [2, 1]);
    assert_eq!(statuses(&d), [Deleted, Modified]);
}

#[test]
fn a_deletion_and_a_new_file_of_the_same_name_is_not_taken_for_a_rename() {
    let mut s = Script::new();
    let start = s.add(ScriptCommit::new("add").write("f.txt", &lines("a", 8)));
    s.add(ScriptCommit::new("delete").delete("f.txt"));
    let head = s.add(ScriptCommit::new("new file of the name").write("f.txt", &lines("z", 12)));
    let f = fixture("later-readd", &s);
    let d = later(&f, start, head, b"f.txt")
        .unwrap()
        .expect("on the branch");
    assert_eq!(ids_of(&d, &f), [2, 1]);
    assert_eq!(statuses(&d), [Added, Deleted]);
}

#[test]
fn a_start_that_is_the_head_needs_no_git_run_at_all() {
    let f = fixture("later-same", &later_script());
    // An id that is not in the repository: asking Git about it would be an error.
    let unknown = ObjectId::from_hex(&"2".repeat(40)).unwrap();
    let run = FileLogRun::start_later(
        &f.repo,
        &LaterCommitsRequest {
            start: unknown,
            head: unknown,
            path: b"f.txt".to_vec(),
        },
    )
    .unwrap()
    .expect("a commit is part of itself");
    let d = deliver(run).unwrap();
    assert_eq!(d.count, 0);
}

/// The same move made on two branches that were then merged: the commit of the other branch is
/// not listed twice (once as what the new name's history found, once as the old name's deletion).
#[test]
fn the_same_move_made_on_two_branches_lists_each_commit_once() {
    let mut s = Script::new();
    let st = s.add(ScriptCommit::new("add").write("f.txt", &lines("a", 10)));
    let w = s.add(
        ScriptCommit::new("side: same move")
            .branch("side")
            .parents(&[st])
            .rename("f.txt", "g.txt"),
    );
    let x = s.add(
        ScriptCommit::new("main: move")
            .parents(&[st])
            .rename("f.txt", "g.txt"),
    );
    let merge = s.add(ScriptCommit::new("merge").parents(&[x, w]));
    let f = fixture("later-two-moves", &s);
    let d = later(&f, st, merge, b"f.txt")
        .unwrap()
        .expect("on the branch");
    let ids = ids_of(&d, &f);
    assert_eq!(ids, [w, x], "{:?}", d.rows);
    assert_eq!(d.count, d.rows.len());
    assert_eq!(d.rows[1].status, Renamed, "the commit that was followed");
}

/// A move made by a merge commit (against its first parent) is followed; the side branch's own
/// commit of the same move stays a row of the old name, as a deletion.
#[test]
fn a_move_made_by_a_merge_is_followed_and_the_side_commit_stays_a_deletion() {
    let mut s = Script::new();
    let st = s.add(ScriptCommit::new("add").write("f.txt", &lines("a", 10)));
    let x = s.add(
        ScriptCommit::new("side: move")
            .branch("side")
            .parents(&[st])
            .rename("f.txt", "g.txt"),
    );
    let y = s.add(
        ScriptCommit::new("side: edit g")
            .branch("side")
            .parents(&[x])
            .write("g.txt", &(lines("a", 10) + "side\n")),
    );
    let m = s.add(
        ScriptCommit::new("main: edit f")
            .parents(&[st])
            .write("f.txt", &("main\n".to_owned() + &lines("a", 10))),
    );
    let merge = s.add(
        ScriptCommit::new("merge side")
            .parents(&[m, y])
            .rename("f.txt", "g.txt")
            .write("g.txt", &("main\n".to_owned() + &lines("a", 10) + "side\n")),
    );
    let head = s.add(ScriptCommit::new("edit g on main").write(
        "g.txt",
        &("main\n".to_owned() + &lines("a", 10) + "side\nmore\n"),
    ));
    let f = fixture("later-merge-move", &s);
    let d = later(&f, st, head, b"f.txt")
        .unwrap()
        .expect("on the branch");
    assert_eq!(ids_of(&d, &f), [head, merge, m, x], "{:?}", d.rows);
    assert_eq!(
        statuses(&d),
        [Modified, Renamed, Modified, Deleted],
        "the merge is the move; the side branch's commit of it stays a deletion"
    );
    assert_eq!(d.rows[1].path, b"g.txt");
    assert_eq!(d.rows[1].from.as_deref(), Some(&b"f.txt"[..]));
}

/// On Windows a name with a backslash cannot be asked for: the move into it is left as a deletion
/// and the run goes on, instead of failing as a whole. (Elsewhere the name is an ordinary one.)
#[test]
fn a_move_into_a_name_the_system_cannot_ask_for_stays_a_deletion_and_does_not_fail_the_run() {
    let mut s = Script::new();
    let st = s.add(ScriptCommit::new("add").write("f.txt", &lines("a", 10)));
    s.add(ScriptCommit::new("edit f").write("f.txt", &lines("b", 10)));
    s.add(ScriptCommit::new("move").rename("f.txt", "dir\\g.txt"));
    let head =
        s.add(ScriptCommit::new("edit moved").write("dir\\g.txt", &(lines("b", 10) + "x\n")));
    let f = fixture("later-backslash", &s);
    let d = later(&f, st, head, b"f.txt")
        .unwrap()
        .expect("on the branch");
    if cfg!(windows) {
        assert_eq!(statuses(&d), [Deleted, Modified], "{:?}", d.rows);
    } else {
        assert_eq!(statuses(&d), [Modified, Renamed, Modified], "{:?}", d.rows);
    }
}

/// A file with many quick edits at the newest end and a long quiet walk behind them: every row
/// arrives while Git is still walking, not when it ends.
#[test]
fn a_burst_of_entries_before_a_long_quiet_walk_is_delivered_before_the_walk_ends() {
    let mut s = Script::new();
    s.add(ScriptCommit::new("add").write("f.txt", "0\n"));
    for i in 0..40_000 {
        s.add(ScriptCommit::new("filler").write("o.txt", &format!("{i}\n")));
    }
    let mut head = 0;
    for i in 0..40 {
        head = s.add(ScriptCommit::new("edit").write("f.txt", &format!("{}\n", i + 1)));
    }
    let f = fixture("burst", &s);
    let run = FileLogRun::start(
        &f.repo,
        &FileLogRequest {
            start: f.ids[head],
            path: b"f.txt".to_vec(),
        },
    )
    .unwrap();
    let begun = std::time::Instant::now();
    let mut seen = 0;
    let mut when_all = None;
    let count = run
        .collect_with(|b| {
            seen += b.len();
            if seen >= 40 && when_all.is_none() {
                when_all = Some(begun.elapsed());
            }
            true
        })
        .unwrap();
    let end = begun.elapsed();
    assert_eq!(count, 41);
    let when_all = when_all.expect("the 40 edits were delivered");
    // The walk behind the edits takes Git a while; without a long walk the test shows nothing.
    if end < std::time::Duration::from_millis(150) {
        eprintln!("the walk took only {end:?}: nothing to show");
        return;
    }
    assert!(
        when_all + std::time::Duration::from_millis(60) < end,
        "the 40 edits came at {when_all:?}, the run ended at {end:?}"
    );
}

/// The `git` processes that are children of this test process and have `needle` in their command
/// line (`ps`: macOS and Linux).
#[cfg(unix)]
fn git_children_with(needle: &str) -> usize {
    let me = std::process::id().to_string();
    let out = std::process::Command::new("ps")
        .args(["-A", "-o", "pid=,ppid=,command="])
        .output()
        .expect("ps runs");
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| {
            let mut words = l.split_whitespace();
            words.nth(1) == Some(me.as_str()) && l.contains("git") && l.contains(needle)
        })
        .count()
}

/// A cancel during the second run (the one for the new name) stops it at once: its `git` is
/// registered with the run, so nothing is left to wait for. The new name is unique, so the
/// process list shows when that run is going.
#[cfg(unix)]
#[test]
fn a_cancel_during_the_run_for_the_new_name_is_prompt() {
    const NEW: &str = "inner-run-marker.txt";
    let mut s = Script::new();
    s.add(ScriptCommit::new("add").write("f.txt", &lines("a", 10)));
    let start = s.add(ScriptCommit::new("edit").write("f.txt", &lines("b", 10)));
    // The move is on a side branch that the head merges as its first parent; the fillers are the
    // second parent. Git has to walk them for each run of `start..head`, before it prints.
    let x = s.add(
        ScriptCommit::new("move")
            .branch("side")
            .parents(&[start])
            .rename("f.txt", NEW),
    );
    let mut tip = start;
    for i in 0..60_000 {
        tip = s.add(
            ScriptCommit::new("filler")
                .branch("main")
                .parents(&[tip])
                .write("o.txt", &format!("{i}\n")),
        );
    }
    let head = s.add(ScriptCommit::new("merge").branch("main").parents(&[x, tip]));
    let f = fixture("cancel-inner", &s);
    let request = LaterCommitsRequest {
        start: f.ids[start],
        head: f.ids[head],
        path: b"f.txt".to_vec(),
    };
    let all = deliver(
        FileLogRun::start_later(&f.repo, &request)
            .unwrap()
            .expect("on the branch"),
    )
    .unwrap();
    assert_eq!(statuses(&all), [Renamed], "{:?}", all.rows);

    let run = FileLogRun::start_later(&f.repo, &request)
        .unwrap()
        .expect("on the branch");
    let cancel = run.canceller();
    let thread = std::thread::spawn(move || run.collect_with(|_| true));
    let waited = std::time::Instant::now();
    while git_children_with(NEW) == 0 {
        assert!(
            waited.elapsed() < std::time::Duration::from_secs(60),
            "the run for the new name never started"
        );
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let at = std::time::Instant::now();
    cancel.cancel();
    let result = thread.join().unwrap();
    let took = at.elapsed();
    eprintln!("cancel during the second run took {took:?}");
    assert!(matches!(result, Err(Error::Cancelled { .. })), "{result:?}");
    assert!(
        took < std::time::Duration::from_millis(100),
        "the cancel took {took:?}"
    );
    assert_eq!(git_children_with(NEW), 0, "a git process is left");
}

// ---- config and platform quirks that would change which file is meant ----------------------

/// macOS Git rewrites a path on the command line to its composed form when
/// `core.precomposeUnicode` is on (Git sets it on a Mac), so the decomposed name of one file
/// would show the history of another. Other systems never rewrite, and the test holds there too.
#[test]
fn a_decomposed_name_is_not_taken_for_its_composed_twin() {
    let nfd: &[u8] = b"a\xcc\x88.txt";
    let nfc: &[u8] = b"\xc3\xa4.txt";
    // The decomposed file alone.
    let mut s = Script::new();
    s.add(ScriptCommit::new("add nfd").write(nfd, &lines("a", 5)));
    s.add(ScriptCommit::new("edit nfd").write(nfd, &lines("b", 5)));
    let f = fixture("nfd-alone", &s);
    git(&f.root, ["config", "core.precomposeUnicode", "true"]);
    let d = earlier(&f, 1, nfd).unwrap();
    assert_eq!(ids_of(&d, &f), [1, 0], "{:?}", d.rows);
    // Both names: each has its own history.
    let mut s = Script::new();
    s.add(ScriptCommit::new("add nfd").write(nfd, &lines("a", 5)));
    s.add(ScriptCommit::new("add nfc").write(nfc, &lines("n", 5)));
    s.add(ScriptCommit::new("edit nfc").write(nfc, &lines("m", 5)));
    s.add(ScriptCommit::new("edit nfd").write(nfd, &lines("b", 5)));
    let f = fixture("nfd-twin", &s);
    git(&f.root, ["config", "core.precomposeUnicode", "true"]);
    let d = earlier(&f, 3, nfd).unwrap();
    assert_eq!(ids_of(&d, &f), [3, 0], "{:?}", d.rows);
    let d = earlier(&f, 3, nfc).unwrap();
    assert_eq!(ids_of(&d, &f), [2, 1], "{:?}", d.rows);
    let d = later(&f, 0, 3, nfd).unwrap().expect("on the branch");
    assert_eq!(ids_of(&d, &f), [3], "{:?}", d.rows);
}

/// `-l1000` does not reach the rename search of `--follow`; `diff.renameLimit` does. With a limit
/// of one, a rename with an edit among several others was lost and the history stopped there.
#[test]
fn a_rename_among_many_is_found_whatever_rename_limit_the_repository_sets() {
    let mut s = Script::new();
    let mut add = ScriptCommit::new("add");
    let mut mv = ScriptCommit::new("move them all");
    for i in 0..6 {
        let old = format!("old{i}.txt");
        let new = format!("new{i}.txt");
        let text = lines(&format!("file {i}"), 12);
        add = add.write(&old, &text);
        mv = mv
            .rename(&old, &new)
            .write(&new, &(text + &format!("edited {i}\n")));
    }
    s.add(add);
    s.add(mv);
    let f = fixture("rename-limit", &s);
    git(&f.root, ["config", "diff.renameLimit", "1"]);
    for i in 0..6 {
        let d = earlier(&f, 1, format!("new{i}.txt").as_bytes()).unwrap();
        assert_eq!(ids_of(&d, &f), [1, 0], "file {i}: {:?}", d.rows);
        assert_eq!(statuses(&d), [Renamed, Added], "file {i}");
    }
}

/// `log.follow=true` makes `git log -- <file>` follow renames, and `--no-renames` does not stop it.
#[test]
fn log_follow_in_the_config_does_not_make_the_later_run_follow() {
    let mut s = Script::new();
    s.add(ScriptCommit::new("add").write("f.txt", &lines("a", 10)));
    let start = s.add(ScriptCommit::new("edit").write("f.txt", &lines("b", 10)));
    s.add(ScriptCommit::new("move").rename("f.txt", "g.txt"));
    let head = s.add(ScriptCommit::new("new f like g").write("f.txt", &lines("b", 10)));
    let f = fixture("log-follow", &s);
    let before = later(&f, start, head, b"f.txt")
        .unwrap()
        .expect("on branch");
    git(&f.root, ["config", "log.follow", "true"]);
    let after = later(&f, start, head, b"f.txt")
        .unwrap()
        .expect("on branch");
    assert_eq!(after.rows, before.rows);
}

// ---- stopping and batches ------------------------------------------------------------------

fn long_script(commits: usize) -> Script {
    let mut s = Script::new();
    for i in 0..commits {
        s.add(ScriptCommit::new(&format!("edit {i}")).write("long.txt", &format!("version {i}\n")));
    }
    s
}

#[test]
fn a_long_history_arrives_in_more_than_one_batch() {
    let f = fixture("long", &long_script(1500));
    let d = earlier(&f, 1499, b"long.txt").unwrap();
    assert_eq!(d.count, 1500);
    assert_eq!(d.rows.len(), 1500);
    assert!(d.batches.len() > 1, "{:?}", d.batches);
    assert!(
        d.batches.iter().all(|&n| n <= 512),
        "no batch above the default size"
    );
    assert_eq!(d.batches.iter().sum::<usize>(), 1500);
    let want: Vec<usize> = (0..1500).rev().collect();
    assert_eq!(
        ids_of(&d, &f),
        want,
        "newest first, none missing, none twice"
    );
    // A smaller batch size cuts it finer.
    let run = FileLogRun::start(
        &f.repo,
        &FileLogRequest {
            start: f.ids[1499],
            path: b"long.txt".to_vec(),
        },
    )
    .unwrap()
    .with_batch_size(100);
    let d = deliver(run).unwrap();
    assert!(
        d.batches.len() >= 15 && d.batches.iter().all(|&n| n <= 100),
        "{:?}",
        d.batches
    );
}

/// Entries are handed on in few batches: the first at once, then 512 at a time or after a pause,
/// not one batch for every few entries.
#[test]
fn a_long_history_is_not_cut_into_a_batch_for_every_few_entries() {
    let f = fixture("coalesce", &long_script(3000));
    let d = earlier(&f, 2999, b"long.txt").unwrap();
    assert_eq!(d.count, 3000);
    assert!(
        d.batches.len() <= 80,
        "{} batches: {:?}",
        d.batches.len(),
        d.batches
    );
}

#[test]
fn a_run_stopped_by_its_sink_ends_early_with_cancelled() {
    let f = fixture("stop-sink", &long_script(1500));
    let run = FileLogRun::start(
        &f.repo,
        &FileLogRequest {
            start: f.ids[1499],
            path: b"long.txt".to_vec(),
        },
    )
    .unwrap()
    .with_batch_size(50);
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&calls);
    let result = within(30, "a run stopped by its sink", move || {
        run.collect_with(|_| {
            seen.fetch_add(1, Ordering::SeqCst);
            false
        })
    });
    assert!(matches!(result, Err(Error::Cancelled { .. })), "{result:?}");
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "no batch after the one that said stop"
    );
}

#[test]
fn a_run_cancelled_from_another_thread_ends_with_cancelled() {
    let f = fixture("stop-cancel", &long_script(1500));
    let run = FileLogRun::start(
        &f.repo,
        &FileLogRequest {
            start: f.ids[1499],
            path: b"long.txt".to_vec(),
        },
    )
    .unwrap()
    .with_batch_size(50);
    let cancel = run.canceller();
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&calls);
    let result = within(30, "a cancelled run", move || {
        run.collect_with(|_| {
            if seen.fetch_add(1, Ordering::SeqCst) == 0 {
                cancel.cancel();
            }
            true
        })
    });
    assert!(matches!(result, Err(Error::Cancelled { .. })), "{result:?}");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

// ---- hostile paths -------------------------------------------------------------------------

/// A history of `name` (two commits) among files that a pattern or an option would also reach.
fn hostile_script(name: &[u8]) -> Script {
    let mut s = Script::new();
    let mut decoys = ScriptCommit::new("decoys");
    for decoy in [&b"a"[..], b"b", b"ab", b"x", b"xy", b"output", b"n1", b"0"] {
        decoys = decoys.write(decoy, "decoy\n");
    }
    s.add(decoys);
    s.add(ScriptCommit::new("add the file").write(name, &lines("a", 5)));
    s.add(
        ScriptCommit::new("decoys change")
            .write("a", "d2\n")
            .write("x", "d2\n"),
    );
    s.add(ScriptCommit::new("edit the file").write(name, &lines("b", 5)));
    s
}

fn assert_only_the_named_file(label: &str, name: &[u8]) {
    let f = fixture(label, &hostile_script(name));
    let d = earlier(&f, 3, name).unwrap_or_else(|e| panic!("{label}: {e}"));
    assert_eq!(ids_of(&d, &f), [3, 1], "{label}");
    assert!(d.rows.iter().all(|r| r.path == name), "{label}");
    // Nothing was written into the work tree by an option read from the path.
    for stray in ["x", "xy", "output", "n1", "0"] {
        assert!(!f.root.join(stray).exists(), "{label}: {stray} was written");
    }
}

#[test]
fn a_path_that_looks_like_an_option_is_a_path() {
    for (label, name) in [
        ("dash", &b"-x"[..]),
        ("output", b"--output=x"),
        ("follow", b"--follow"),
        ("count", b"-n1"),
        ("end", b"--end-of-options"),
        ("double dash", b"--"),
    ] {
        assert_only_the_named_file(label, name);
    }
}

#[test]
fn a_path_that_looks_like_a_pattern_or_pathspec_magic_is_literal() {
    for (label, name) in [
        ("star", &b"*"[..]),
        ("question", b"?"),
        ("bracket", b"[ab]"),
        ("glob", b":(glob)*"),
        ("top", b":(top)x"),
        ("exclude", b":!x"),
        ("slash", b":/x"),
        ("colon", b":"),
        ("star in a folder", b"dir/*"),
    ] {
        if cfg!(windows) && name.contains(&b':') {
            continue; // a colon is no part of a name on Windows: refused there
        }
        assert_only_the_named_file(label, name);
    }
}

#[test]
fn a_path_with_spaces_quotes_or_a_line_feed_is_one_path() {
    for (label, name) in [
        ("space", &b"a b"[..]),
        ("quote", b"say \"hi\""),
        ("line feed", b"two\nlines"),
        ("tab", b"a\tb"),
        ("return", b"a\r"),
        ("backslash in a folder", b"dir\\x"),
    ] {
        if cfg!(windows) && name.contains(&b'\\') {
            continue; // refused on Windows, see `a_backslash_is_refused_on_windows`
        }
        assert_only_the_named_file(label, name);
    }
}

#[test]
fn a_path_that_is_not_utf8_is_passed_as_the_bytes_it_is() {
    let name: &[u8] = b"caf\xe9/\xff\xfe.txt";
    let f = fixture("not-utf8", &hostile_script(name));
    let result = earlier(&f, 3, name);
    if cfg!(windows) {
        // A command line holds text there: the run is refused with a message, never lossy.
        assert!(result.is_err(), "{result:?}");
    } else {
        let d = result.unwrap();
        assert_eq!(ids_of(&d, &f), [3, 1]);
        assert_eq!(
            d.rows[0].path, name,
            "the path comes back as the bytes it went in as"
        );
    }
}

#[test]
fn a_path_must_not_be_empty_or_hold_a_nul() {
    let f = fixture("bad-path", &long_script(2));
    for path in [&b""[..], b"a\0b", b"\0"] {
        let request = FileLogRequest {
            start: f.ids[1],
            path: path.to_vec(),
        };
        assert!(FileLogRun::start(&f.repo, &request).is_err(), "{path:?}");
        let request = LaterCommitsRequest {
            start: f.ids[0],
            head: f.ids[1],
            path: path.to_vec(),
        };
        assert!(
            FileLogRun::start_later(&f.repo, &request).is_err(),
            "{path:?}"
        );
    }
}

// ---- what the repository's config must not change -----------------------------------------

#[test]
fn config_that_changes_git_logs_output_changes_nothing_here() {
    let mut s = Script::new();
    s.add(ScriptCommit::new("add").write("d/f.txt", &lines("a", 10)));
    s.add(
        ScriptCommit::new("move and edit")
            .rename("d/f.txt", "d/g.txt")
            .write("d/g.txt", &(lines("a", 9) + "x\n")),
    );
    s.add(ScriptCommit::new("edit").write("d/g.txt", &(lines("b", 4) + &lines("a", 6))));
    let f = fixture("config", &s);
    let before = earlier(&f, 2, b"d/g.txt").unwrap();
    assert_eq!(statuses(&before), [Modified, Renamed, Added]);
    let later_before = later(&f, 0, 2, b"d/f.txt").unwrap().expect("on the branch");
    for (key, value) in [
        ("diff.renames", "false"),
        ("diff.renameLimit", "1"),
        ("diff.relative", "true"),
        ("diff.ignoreSubmodules", "all"),
        ("diff.noprefix", "true"),
        ("diff.mnemonicPrefix", "true"),
        ("log.showRoot", "false"),
        ("log.follow", "true"),
        ("log.date", "iso"),
        ("log.decorate", "full"),
        ("log.abbrevCommit", "true"),
        ("log.mailmap", "true"),
        ("log.showSignature", "true"),
        ("format.pretty", "oneline"),
        ("format.signoff", "true"),
        ("color.ui", "always"),
        ("core.quotePath", "true"),
        ("i18n.logOutputEncoding", "latin1"),
        ("core.abbrev", "4"),
    ] {
        git(&f.root, ["config", key, value]);
    }
    std::fs::write(
        f.root.join(".mailmap"),
        "Someone Else <x@example.org> <ines.marquardt@example.de>\n",
    )
    .unwrap();
    let after = earlier(&f, 2, b"d/g.txt").unwrap();
    assert_eq!(after.rows, before.rows);
    let later_run = later(&f, 0, 2, b"d/f.txt").unwrap().expect("on the branch");
    assert_eq!(later_run.rows, later_before.rows);
    assert_eq!(statuses(&later_run), [Modified, Renamed]);
}

#[test]
fn a_bare_repository_has_a_file_history_too() {
    let mut s = Script::new();
    s.add(ScriptCommit::new("add").write("f.txt", &lines("a", 5)));
    s.add(ScriptCommit::new("edit").write("f.txt", &lines("b", 5)));
    let f = fixture("bare-source", &s);
    let bare = f.root.parent().unwrap().join("bare.git");
    git(
        f.root.parent().unwrap(),
        [
            "clone",
            "-q",
            "--bare",
            f.root.to_str().unwrap(),
            bare.to_str().unwrap(),
        ],
    );
    let repo = Git::start(None).unwrap().open(&bare).unwrap();
    assert!(repo.work_tree().is_none());
    let run = FileLogRun::start(
        &repo,
        &FileLogRequest {
            start: f.ids[1],
            path: b"f.txt".to_vec(),
        },
    )
    .unwrap();
    let d = deliver(run).unwrap();
    assert_eq!(d.count, 2);
    let _: &Path = &bare;
}
