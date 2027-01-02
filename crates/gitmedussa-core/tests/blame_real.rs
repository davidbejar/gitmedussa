//! Blame against real `git`: a file whose lines come from several commits, a rename, moved and
//! copied lines, an older commit, the root commit, an empty file, a file with no last line end,
//! CRLF, paths that are not there, names that look like options, the file on disk (modified,
//! staged, both), the way it ends (stopping, dropping), the text of the file and the diff view's
//! limits, and a repository whose config would change the answer.
mod load_support;
mod support;

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use gitmedussa_core::{
    Attribution, BlameBatch, BlameFile, BlameModel, BlameOptions, BlameRun, BlameSource, Error,
    FileText, Git, ObjectId, ObjectReader, PathAt, Repository, blame_file_at, blame_file_on_disk,
    path_at,
};
use gitmedussa_testrepo::BlameRepo;
use load_support::install_fake;
use support::*;

const WAIT: Duration = Duration::from_secs(30);
const NONE: BlameOptions = BlameOptions {
    moved: false,
    copied: false,
};
const MOVED: BlameOptions = BlameOptions {
    moved: true,
    copied: false,
};
const COPIED: BlameOptions = BlameOptions {
    moved: false,
    copied: true,
};

// ---- helpers -------------------------------------------------------------------------------

fn new_repo(label: &str) -> (TempDir, BlameRepo) {
    let dir = TempDir::new(label);
    let repo = BlameRepo::init(&dir.path().join("r"), &system_git()).unwrap();
    (dir, repo)
}

fn open(root: &Path) -> Repository {
    Git::start(None)
        .expect("tests need git on PATH")
        .open(root)
        .unwrap()
}

fn id(hex: &str) -> ObjectId {
    ObjectId::from_hex(hex).unwrap()
}

/// `n` numbered lines, each with a word of 40 letters in it (a block of them is a copy or a move
/// that Git's thresholds see).
fn block(word: &str, n: usize) -> String {
    (1..=n)
        .map(|i| format!("{word} {word} {word} {word} {word} {word} {word} {word} {word} {i}\n"))
        .collect()
}

fn text_at(repo: &Repository, commit: &str, path: &[u8]) -> FileText {
    let mut reader = ObjectReader::new(repo);
    match blame_file_at(&mut reader, id(commit), path, false).unwrap() {
        BlameFile::Text(text) => text,
        other => panic!("not text: {other:?}"),
    }
}

/// The blame of `path` as the view makes it: the text first, then the run into a model of that
/// many lines.
fn blame_at(
    repo: &Repository,
    commit: &str,
    path: &[u8],
    options: BlameOptions,
) -> Result<BlameModel, Error> {
    let lines = text_at(repo, commit, path).lines;
    let mut model = BlameModel::new(lines);
    BlameRun::start(repo, BlameSource::Commit(id(commit)), path, options)?.read_into(&mut model)?;
    Ok(model)
}

/// Who each line is blamed on: the commit id, or `-` for not committed yet.
fn owners(model: &BlameModel) -> Vec<String> {
    (0..model.line_count())
        .map(
            |line| match model.line(line).expect("every line is blamed") {
                l if l.attribution == Attribution::NotCommitted => "-".to_string(),
                l => l.commit.unwrap().id.to_hex().as_str().to_string(),
            },
        )
        .collect()
}

fn dump(model: &BlameModel) -> Vec<String> {
    (0..model.line_count())
        .map(|line| format!("{:?}", model.line(line)))
        .collect()
}

fn same(expected: &[&String]) -> Vec<String> {
    expected.iter().map(|s| s.to_string()).collect()
}

// ---- the lines of a file come from several commits -----------------------------------------

#[test]
fn a_file_whose_lines_come_from_several_commits() {
    let (_d, mut r) = new_repo("several");
    r.write(b"f.txt", b"a1\na2\na3\na4\na5\n").unwrap();
    let c1 = r.commit(b"Ann", "first").unwrap();
    r.write(b"f.txt", b"a1\nB2\na3\nB4\na5\n").unwrap();
    let c2 = r.commit(b"Bob", "change two lines").unwrap();
    r.write(b"f.txt", b"a1\nB2\na3\nB4\na5\nC6\n").unwrap();
    let c3 = r.commit(b"Cy", "add one").unwrap();
    let repo = open(r.dir());
    let model = blame_at(&repo, &c3, b"f.txt", NONE).unwrap();
    assert!(model.is_complete());
    assert_eq!(owners(&model), same(&[&c1, &c2, &c1, &c2, &c1, &c3]));
    let line = model.line(1).unwrap();
    let commit = line.commit.unwrap();
    assert_eq!(commit.author, "Bob");
    assert_eq!(commit.mail, "bob@example.com");
    assert_eq!(commit.summary, "change two lines");
    assert_eq!(commit.time, 1_893_456_060);
    assert_eq!(commit.tz_minutes, 0);
    assert_eq!(line.file, b"f.txt");
    assert_eq!(line.source_line, 1);
    assert_eq!(line.previous.unwrap().commit, id(&c1));
    // The gutter: one run for each stretch of one commit.
    let runs: Vec<_> = (0..6).map(|l| model.gutter_run(l).unwrap().lines).collect();
    assert_eq!(runs, [0..1, 1..2, 2..3, 3..4, 4..5, 5..6]);
}

#[test]
fn blame_at_an_older_commit_does_not_see_the_newer_ones() {
    let (_d, mut r) = new_repo("older");
    r.write(b"f.txt", b"a1\na2\na3\n").unwrap();
    let c1 = r.commit(b"Ann", "first").unwrap();
    r.write(b"f.txt", b"a1\nB2\na3\n").unwrap();
    let c2 = r.commit(b"Bob", "second").unwrap();
    r.write(b"f.txt", b"a1\nB2\nC3\nC4\n").unwrap();
    let c3 = r.commit(b"Cy", "third").unwrap();
    let repo = open(r.dir());
    assert_eq!(
        owners(&blame_at(&repo, &c2, b"f.txt", NONE).unwrap()),
        same(&[&c1, &c2, &c1])
    );
    assert_eq!(
        owners(&blame_at(&repo, &c1, b"f.txt", NONE).unwrap()),
        same(&[&c1, &c1, &c1])
    );
    assert_eq!(
        owners(&blame_at(&repo, &c3, b"f.txt", NONE).unwrap()),
        same(&[&c1, &c2, &c3, &c3])
    );
}

#[test]
fn a_root_commit_is_a_boundary_and_no_other_is() {
    let (_d, mut r) = new_repo("root");
    r.write(b"f.txt", b"a1\na2\n").unwrap();
    let c1 = r.commit(b"Ann", "root").unwrap();
    r.write(b"f.txt", b"a1\nB2\n").unwrap();
    let c2 = r.commit(b"Bob", "second").unwrap();
    let repo = open(r.dir());
    let model = blame_at(&repo, &c2, b"f.txt", NONE).unwrap();
    let first = model.line(0).unwrap();
    assert_eq!(first.commit.unwrap().id, id(&c1));
    assert!(first.commit.unwrap().boundary);
    assert_eq!(first.previous, None, "nothing before the root");
    assert!(!model.line(1).unwrap().commit.unwrap().boundary);
}

// ---- renames -------------------------------------------------------------------------------

#[test]
fn a_rename_keeps_the_original_commit_and_reports_the_name_it_had() {
    let (_d, mut r) = new_repo("rename");
    r.write(b"story.txt", b"one\ntwo\nthree\nfour\n").unwrap();
    let c1 = r.commit(b"Ann", "story").unwrap();
    r.rename(b"story.txt", b"docs/tale.txt").unwrap();
    let c2 = r.commit(b"Bob", "rename").unwrap();
    r.write(b"docs/tale.txt", b"one\ntwo\nTHREE\nfour\n")
        .unwrap();
    let c3 = r.commit(b"Cy", "edit").unwrap();
    let repo = open(r.dir());
    let model = blame_at(&repo, &c3, b"docs/tale.txt", NONE).unwrap();
    assert_eq!(owners(&model), same(&[&c1, &c1, &c3, &c1]));
    assert_eq!(model.line(0).unwrap().file, b"story.txt", "the name then");
    assert_eq!(model.line(2).unwrap().file, b"docs/tale.txt");
    let edit = model.line(2).unwrap().previous.unwrap();
    assert_eq!(
        (edit.commit, edit.file),
        (id(&c2), b"docs/tale.txt".as_slice())
    );
    // At the rename's own commit nothing is blamed on it: it changed no line.
    let at_rename = blame_at(&repo, &c2, b"docs/tale.txt", NONE).unwrap();
    assert_eq!(owners(&at_rename), same(&[&c1, &c1, &c1, &c1]));
}

// ---- -M and -C -----------------------------------------------------------------------------

#[test]
fn detecting_moved_lines_changes_the_attribution() {
    let (_d, mut r) = new_repo("moved");
    let (a, b) = (block("alpha", 4), block("bravo", 4));
    r.write(b"f.txt", format!("{a}{b}").as_bytes()).unwrap();
    let c1 = r.commit(b"Ann", "two blocks").unwrap();
    r.write(b"f.txt", format!("{b}{a}").as_bytes()).unwrap();
    let c2 = r.commit(b"Bob", "swap them").unwrap();
    let repo = open(r.dir());
    let plain = owners(&blame_at(&repo, &c2, b"f.txt", NONE).unwrap());
    assert_eq!(
        plain.iter().filter(|o| **o == c2).count(),
        4,
        "one block is Bob's"
    );
    assert_eq!(plain.iter().filter(|o| **o == c1).count(), 4);
    let moved = owners(&blame_at(&repo, &c2, b"f.txt", MOVED).unwrap());
    assert_eq!(moved, vec![c1.clone(); 8], "both blocks are Ann's");
    // The two switches are separate requests.
    let copied = owners(&blame_at(&repo, &c2, b"f.txt", COPIED).unwrap());
    assert_eq!(copied, moved, "-C includes what -M finds");
}

#[test]
fn detecting_copied_lines_finds_a_block_copied_from_another_file() {
    let (_d, mut r) = new_repo("copied");
    let shared = block("charlie", 5);
    r.write(b"other.txt", format!("head\n{shared}tail\n").as_bytes())
        .unwrap();
    r.write(b"main.txt", b"m1\nm2\n").unwrap();
    let c1 = r.commit(b"Ann", "other and main").unwrap();
    // The source file changes in the same commit, as `-C` needs.
    r.write(b"other.txt", format!("HEAD\n{shared}tail\n").as_bytes())
        .unwrap();
    r.write(b"main.txt", format!("m1\nm2\n{shared}").as_bytes())
        .unwrap();
    let c2 = r.commit(b"Bob", "copy the block").unwrap();
    let repo = open(r.dir());
    let plain = blame_at(&repo, &c2, b"main.txt", NONE).unwrap();
    assert_eq!(owners(&plain), same(&[&c1, &c1, &c2, &c2, &c2, &c2, &c2]));
    for options in [
        COPIED,
        BlameOptions {
            moved: true,
            copied: true,
        },
    ] {
        let copied = blame_at(&repo, &c2, b"main.txt", options).unwrap();
        assert_eq!(owners(&copied), vec![c1.clone(); 7], "{options:?}");
        assert_eq!(
            copied.line(3).unwrap().file,
            b"other.txt",
            "the file it was copied from"
        );
        assert_eq!(copied.line(0).unwrap().file, b"main.txt");
    }
    let moved = blame_at(&repo, &c2, b"main.txt", MOVED).unwrap();
    assert_eq!(
        owners(&moved),
        owners(&plain),
        "-M alone does not look in other files"
    );
}

// ---- the shape of the text -----------------------------------------------------------------

#[test]
fn an_empty_file_has_no_lines_and_a_complete_blame() {
    let (_d, mut r) = new_repo("empty");
    r.write(b"empty.txt", b"").unwrap();
    let c1 = r.commit(b"Ann", "empty").unwrap();
    let repo = open(r.dir());
    let text = text_at(&repo, &c1, b"empty.txt");
    assert_eq!((text.data.len(), text.lines), (0, 0));
    let model = blame_at(&repo, &c1, b"empty.txt", NONE).unwrap();
    assert!(model.is_complete());
    assert_eq!(model.line_count(), 0);
}

#[test]
fn the_lines_blame_covers_are_the_lines_of_the_text_whatever_its_ends() {
    let (_d, mut r) = new_repo("ends");
    let files: [(&[u8], &[u8], u32); 8] = [
        (b"no-last-end.txt", b"a\nb\nlast", 3),
        (b"one-line-no-end.txt", b"x", 1),
        (b"crlf.txt", b"a\r\nb\r\nc\r\n", 3),
        (b"crlf-no-end.txt", b"a\r\nb", 2),
        (b"lone-cr.txt", b"a\rb\nc\n", 2),
        (b"blank-lines.txt", b"\n\n\n", 3),
        (b"only-lf.txt", b"\n", 1),
        (b"utf8.txt", "caf\u{e9}\nna\u{ef}ve\n".as_bytes(), 2),
    ];
    for (name, bytes, _) in files {
        r.write(name, bytes).unwrap();
    }
    let c1 = r.commit(b"Ann", "shapes").unwrap();
    let repo = open(r.dir());
    for (name, bytes, lines) in files {
        let shown = text_at(&repo, &c1, name);
        assert_eq!(shown.data, bytes);
        assert_eq!(shown.lines, lines, "{}", String::from_utf8_lossy(name));
        let model = blame_at(&repo, &c1, name, NONE).unwrap();
        assert!(model.is_complete(), "{}", String::from_utf8_lossy(name));
        assert_eq!(model.line_count(), lines);
    }
}

// ---- paths that are not there, and ones that look like something else -----------------------

#[test]
fn a_path_that_is_not_in_the_commit_is_an_error_value() {
    let (_d, mut r) = new_repo("absent");
    r.write(b"f.txt", b"a\n").unwrap();
    r.write(b"dir/g.txt", b"b\n").unwrap();
    let c1 = r.commit(b"Ann", "first").unwrap();
    r.write(b"later.txt", b"c\n").unwrap();
    let c2 = r.commit(b"Bob", "second").unwrap();
    let repo = open(r.dir());
    // The tree walk says so without a run.
    let mut reader = ObjectReader::new(&repo);
    assert_eq!(
        path_at(&mut reader, id(&c1), b"later.txt").unwrap(),
        PathAt::Absent
    );
    assert_eq!(
        path_at(&mut reader, id(&c1), b"nope/x").unwrap(),
        PathAt::Absent
    );
    assert_eq!(
        path_at(&mut reader, id(&c1), b"f.txt/x").unwrap(),
        PathAt::Absent
    );
    assert_eq!(
        path_at(&mut reader, id(&c1), b"dir").unwrap(),
        PathAt::Directory
    );
    assert!(matches!(
        path_at(&mut reader, id(&c1), b"dir/g.txt").unwrap(),
        PathAt::File { .. }
    ));
    assert_eq!(
        blame_file_at(&mut reader, id(&c1), b"later.txt", false).unwrap(),
        BlameFile::Absent
    );
    assert_eq!(
        blame_file_at(&mut reader, id(&c1), b"dir", false).unwrap(),
        BlameFile::Directory
    );
    // And the run's own failure, when it is started anyway: Git's refusal, as a value.
    let run = BlameRun::start(&repo, BlameSource::Commit(id(&c1)), b"later.txt", NONE).unwrap();
    let error = run.read(|_| {}).unwrap_err();
    assert!(
        matches!(&error, Error::GitFailed { stderr, .. } if stderr.contains("later.txt")),
        "{error:?}"
    );
    // A path that exists in another commit does not help.
    let run = BlameRun::start(&repo, BlameSource::Commit(id(&c2)), b"later.txt", NONE).unwrap();
    run.read(|_| {}).unwrap();
}

#[test]
fn a_commit_that_is_not_there_is_an_error_value() {
    let (_d, mut r) = new_repo("nocommit");
    r.write(b"f.txt", b"a\n").unwrap();
    r.commit(b"Ann", "first").unwrap();
    let repo = open(r.dir());
    let missing = id(&"ab".repeat(20));
    let run = BlameRun::start(&repo, BlameSource::Commit(missing), b"f.txt", NONE).unwrap();
    assert!(matches!(run.read(|_| {}), Err(Error::GitFailed { .. })));
    let mut reader = ObjectReader::new(&repo);
    assert!(path_at(&mut reader, missing, b"f.txt").is_err());
}

#[test]
fn paths_that_are_not_one_file_name_never_reach_git() {
    let (_d, mut r) = new_repo("badpaths");
    r.write(b"f.txt", b"a\n").unwrap();
    let c1 = r.commit(b"Ann", "first").unwrap();
    let repo = open(r.dir());
    for bad in [
        b"".as_slice(),
        b"..",
        b"../f.txt",
        b"a/../f.txt",
        b"./f.txt",
        b"/f.txt",
        b"f.txt/",
        b"a\0b",
    ] {
        assert!(
            BlameRun::start(&repo, BlameSource::Commit(id(&c1)), bad, NONE).is_err(),
            "{}",
            String::from_utf8_lossy(bad)
        );
        let mut reader = ObjectReader::new(&repo);
        assert_eq!(
            blame_file_at(&mut reader, id(&c1), bad, false).unwrap(),
            BlameFile::Absent
        );
    }
}

#[test]
fn names_that_look_like_options_patterns_or_lines_are_files_like_any_other() {
    let (_d, mut r) = new_repo("hostile-names");
    // Names every file system takes.
    let mut names: Vec<&[u8]> = vec![
        b"-x",
        b"--output=out.txt",
        b"-p",
        b"[ab].txt",
        b"with space.txt",
        b"HEAD",
        b"dir/-z",
    ];
    // Windows refuses these characters in a name; Unix does not.
    if cfg!(unix) {
        names.extend_from_slice(&[
            b"a\nb.txt",
            b"*",
            b"*.txt",
            b"quo\"te.txt",
            b":(top)x",
            b":/y",
            b"tab\there.txt",
            b"back\\slash.txt",
            b"caf\xc3\xa9.txt",
        ]);
    }
    // Linux keeps any bytes in a name; macOS and Windows file systems refuse some.
    if cfg!(target_os = "linux") {
        names.push(b"not-utf8-\xff.txt");
    }
    for (i, name) in names.iter().enumerate() {
        r.write(name, format!("first {i}\nsecond {i}\n").as_bytes())
            .unwrap();
    }
    let c1 = r.commit(b"Ann", "names").unwrap();
    for (i, name) in names.iter().enumerate() {
        r.write(name, format!("first {i}\nchanged {i}\n").as_bytes())
            .unwrap();
    }
    let c2 = r.commit(b"Bob", "change them").unwrap();
    let repo = open(r.dir());
    for name in names {
        let shown = String::from_utf8_lossy(name).into_owned();
        let model = blame_at(&repo, &c2, name, NONE).unwrap_or_else(|e| panic!("{shown}: {e}"));
        assert_eq!(owners(&model), same(&[&c1, &c2]), "{shown}");
        assert_eq!(
            model.line(0).unwrap().file,
            name,
            "{shown}: the name comes back as it was"
        );
        // The work-tree variant reads the same file by the same rules.
        let mut disk = BlameModel::new(2);
        BlameRun::start(&repo, BlameSource::WorkTree, name, NONE)
            .unwrap()
            .read_into(&mut disk)
            .unwrap_or_else(|e| panic!("{shown} on disk: {e}"));
        assert_eq!(owners(&disk), same(&[&c1, &c2]), "{shown} on disk");
    }
}

// ---- the file on disk ----------------------------------------------------------------------

fn on_disk(repo: &Repository, path: &[u8], options: BlameOptions) -> BlameModel {
    let BlameFile::Text(text) = blame_file_on_disk(repo, path, false).unwrap() else {
        panic!("not text");
    };
    let mut model = BlameModel::new(text.lines);
    BlameRun::start(repo, BlameSource::WorkTree, path, options)
        .unwrap()
        .read_into(&mut model)
        .unwrap();
    model
}

#[test]
fn lines_changed_on_disk_are_not_committed_yet() {
    let (_d, mut r) = new_repo("disk-modified");
    r.write(b"f.txt", b"a1\na2\na3\na4\n").unwrap();
    let c1 = r.commit(b"Ann", "first").unwrap();
    let repo = open(r.dir());
    assert_eq!(
        owners(&on_disk(&repo, b"f.txt", NONE)),
        same(&[&c1, &c1, &c1, &c1])
    );
    // Modified and not staged.
    r.write(b"f.txt", b"a1\nNEW\na3\na4\nadded\n").unwrap();
    let model = on_disk(&repo, b"f.txt", NONE);
    assert_eq!(
        owners(&model),
        vec![c1.clone(), "-".into(), c1.clone(), c1.clone(), "-".into()]
    );
    let line = model.line(1).unwrap();
    assert_eq!(line.attribution, Attribution::NotCommitted);
    assert!(line.commit.is_none(), "not a fake commit");
    assert_eq!(model.commit_count(), 1, "only Ann's commit is in the table");
    assert_eq!(line.file, b"f.txt");
    assert_eq!(line.previous.unwrap().commit, id(&c1));
    assert_eq!(
        model.gutter_run(4).unwrap().attribution,
        Attribution::NotCommitted
    );
}

#[test]
fn staged_lines_are_not_committed_yet_and_so_are_staged_and_edited_ones() {
    let (_d, mut r) = new_repo("disk-staged");
    r.write(b"f.txt", b"a1\na2\na3\n").unwrap();
    r.write(b"g.txt", b"g1\ng2\n").unwrap();
    let c1 = r.commit(b"Ann", "first").unwrap();
    let repo = open(r.dir());
    // Staged, and the disk is the same as the index.
    r.write(b"f.txt", b"a1\nSTAGED\na3\n").unwrap();
    r.git(&["add", "f.txt"]).unwrap();
    assert_eq!(
        owners(&on_disk(&repo, b"f.txt", NONE)),
        vec![c1.clone(), "-".into(), c1.clone()]
    );
    // Staged, then edited again on disk: both changes are not committed.
    r.write(b"f.txt", b"a1\nSTAGED\nEDITED\n").unwrap();
    assert_eq!(
        owners(&on_disk(&repo, b"f.txt", NONE)),
        vec![c1.clone(), "-".into(), "-".into()]
    );
    // Staged and then put back on disk as it was: the file on disk is what is blamed.
    r.write(b"g.txt", b"g1\nSTAGED\n").unwrap();
    r.git(&["add", "g.txt"]).unwrap();
    r.write(b"g.txt", b"g1\ng2\n").unwrap();
    assert_eq!(owners(&on_disk(&repo, b"g.txt", NONE)), same(&[&c1, &c1]));
}

#[test]
fn the_file_on_disk_is_blamed_with_moved_and_copied_lines_too() {
    let (_d, mut r) = new_repo("disk-moved");
    let (a, b) = (block("alpha", 4), block("bravo", 4));
    r.write(b"f.txt", format!("{a}{b}").as_bytes()).unwrap();
    let c1 = r.commit(b"Ann", "two blocks").unwrap();
    r.write(b"f.txt", format!("{b}{a}").as_bytes()).unwrap();
    let repo = open(r.dir());
    assert!(owners(&on_disk(&repo, b"f.txt", NONE)).contains(&"-".to_string()));
    assert_eq!(owners(&on_disk(&repo, b"f.txt", MOVED)), vec![c1; 8]);
}

#[test]
fn a_file_that_is_not_in_head_or_not_on_disk_fails_as_a_value() {
    let (_d, mut r) = new_repo("disk-missing");
    r.write(b"f.txt", b"a\n").unwrap();
    r.commit(b"Ann", "first").unwrap();
    r.write(b"new.txt", b"x\n").unwrap();
    let repo = open(r.dir());
    // Untracked: Git has no such path in HEAD. The disk check says so first.
    assert_eq!(
        blame_file_on_disk(&repo, b"new.txt", false).unwrap(),
        BlameFile::NotInHead
    );
    assert!(matches!(
        BlameRun::start(&repo, BlameSource::WorkTree, b"new.txt", NONE)
            .unwrap()
            .read(|_| {}),
        Err(Error::GitFailed { .. })
    ));
    // Deleted on disk since the commit.
    r.remove(b"f.txt").unwrap();
    assert_eq!(
        blame_file_on_disk(&repo, b"f.txt", false).unwrap(),
        BlameFile::NotOnDisk
    );
    assert!(
        BlameRun::start(&repo, BlameSource::WorkTree, b"f.txt", NONE).is_err(),
        "the disk check refuses to start the run"
    );
}

#[test]
fn the_file_on_disk_needs_a_work_tree_that_may_be_read() {
    let (d, mut r) = new_repo("disk-bare");
    r.write(b"f.txt", b"a\n").unwrap();
    let c1 = r.commit(b"Ann", "first").unwrap();
    let bare = d.path().join("bare.git");
    git(
        d.path(),
        [
            "clone",
            "-q",
            "--bare",
            r.dir().to_str().unwrap(),
            bare.to_str().unwrap(),
        ],
    );
    let repo = open(&bare);
    assert!(repo.work_tree().is_none());
    assert_eq!(
        blame_file_on_disk(&repo, b"f.txt", false).unwrap(),
        BlameFile::NoWorkTree
    );
    assert!(BlameRun::start(&repo, BlameSource::WorkTree, b"f.txt", NONE).is_err());
    // A file at a commit needs no work tree.
    let model = blame_at(&repo, &c1, b"f.txt", NONE).unwrap();
    assert_eq!(owners(&model), same(&[&c1]));
}

// ---- config that would change the answer ---------------------------------------------------

#[test]
fn the_users_blame_and_diff_settings_do_not_change_the_answer() {
    let (d, mut r) = new_repo("config");
    let old = "  {\n  }\n    a\n    b\n\n  x\n  {\n  }\n";
    r.write(b"f.txt", old.as_bytes()).unwrap();
    r.write(b"g.dat", b"one\ntwo\n").unwrap();
    let c1 = r.commit(b"Ann", "first").unwrap();
    let new = "  {\n  }\n    a\n    b\n\n  x\n\n  {\n  }\n    b\n  {\n  }\n";
    r.write(b"f.txt", new.as_bytes()).unwrap();
    r.write(b"g.dat", b"one\nTWO\nthree\n").unwrap();
    let c2 = r.commit(b"Bob", "second").unwrap();
    // The third commit changes a line that was there: ignoring it hands the line back to the
    // commit before.
    r.write(b"f.txt", new.replacen("  {\n", "  {x\n", 1).as_bytes())
        .unwrap();
    let c3 = r.commit(b"Cy", "third").unwrap();
    let repo = open(r.dir());
    let clean = [
        dump(&blame_at(&repo, &c3, b"f.txt", NONE).unwrap()),
        dump(&blame_at(&repo, &c3, b"g.dat", NONE).unwrap()),
        dump(
            &blame_at(
                &repo,
                &c3,
                b"f.txt",
                BlameOptions {
                    moved: true,
                    copied: true,
                },
            )
            .unwrap(),
        ),
    ];

    // Everything a repository, or a user, can set that the Git runs of blame read.
    let ignore = d.path().join("ignore-revs");
    std::fs::write(&ignore, format!("{c3}\n{c2}\n")).unwrap();
    let (program, marker) = marker_program(&d.path().join("trap"));
    for (key, value) in [
        ("blame.ignoreRevsFile", ignore.to_str().unwrap()),
        ("blame.markIgnoredLines", "true"),
        ("blame.markUnblamableLines", "true"),
        ("blame.showRoot", "true"),
        ("blame.blankBoundary", "true"),
        ("blame.showEmail", "true"),
        ("blame.coloring", "highlightRecent"),
        ("blame.date", "relative"),
        ("diff.algorithm", "patience"),
        ("diff.indentHeuristic", "false"),
        ("diff.renameLimit", "1"),
        ("diff.renames", "false"),
        ("diff.trap.textconv", program.as_str()),
        ("diff.trap.cachetextconv", "true"),
        ("color.ui", "always"),
        ("i18n.logOutputEncoding", "ISO-8859-1"),
        ("core.quotePath", "true"),
    ] {
        r.git(&["config", key, value]).unwrap();
    }
    std::fs::create_dir_all(r.dir().join(".git").join("info")).unwrap();
    std::fs::write(
        r.dir().join(".git").join("info").join("attributes"),
        "*.dat diff=trap\n",
    )
    .unwrap();

    // The traps are armed: plain Git runs the textconv program, and the ignore list changes
    // the answer.
    let plain = |path: &str| git_lenient(r.dir(), ["blame", "--incremental", &c3, "--", path]);
    plain("g.dat");
    assert!(
        marker.exists(),
        "plain git blame did not run the textconv program"
    );
    std::fs::remove_file(&marker).unwrap();
    let unignored = {
        r.git(&["config", "--unset", "blame.ignoreRevsFile"])
            .unwrap();
        let out = plain("f.txt").1;
        r.git(&["config", "blame.ignoreRevsFile", ignore.to_str().unwrap()])
            .unwrap();
        out
    };
    assert_ne!(
        plain("f.txt").1,
        unignored,
        "the ignore list did not change plain Git's answer"
    );
    let _ = std::fs::remove_file(&marker);

    let armed = [
        dump(&blame_at(&repo, &c3, b"f.txt", NONE).unwrap()),
        dump(&blame_at(&repo, &c3, b"g.dat", NONE).unwrap()),
        dump(
            &blame_at(
                &repo,
                &c3,
                b"f.txt",
                BlameOptions {
                    moved: true,
                    copied: true,
                },
            )
            .unwrap(),
        ),
    ];
    assert_eq!(armed, clean);
    assert!(!marker.exists(), "a textconv program ran");
    let _ = c1;
}

#[test]
fn the_indent_heuristic_setting_does_not_change_the_answer() {
    // A pair of versions of a file where Git's default and `diff.indentHeuristic=false` draw the
    // changed lines differently (found by a random search of small indented files).
    let (_d, mut r) = new_repo("indent");
    r.write(b"f.txt", "\n  x\n  {\n{\n    b\n  {\n    a\n  }\n  x\n{\n    b\n}\n  }\n    b\n  {\n    b\n}\n\n    a\n}\n    a\n  }\n    a\n{\n    a\n    a\n  {\n  {\n    b\n    b\n".as_bytes()).unwrap();
    r.commit(b"Ann", "first").unwrap();
    r.write(b"f.txt", "\n  x\n  x\n  {\n{\n    b\n    a\n  {\n    a\n  }\n  x\n  x\n    b\n{\n    b\n    b\n}\n  }\n    b\n  {\n    b\n}\n\n    a\n}\n\n    a\n  }\n    a\n{\n    a\n    a\n  {\n  {\n    b\n    b\n".as_bytes()).unwrap();
    let c2 = r.commit(b"Bob", "second").unwrap();
    let repo = open(r.dir());
    let clean = dump(&blame_at(&repo, &c2, b"f.txt", NONE).unwrap());
    let plain = || git_lenient(r.dir(), ["blame", "--incremental", &c2, "--", "f.txt"]).1;
    let default = plain();
    r.git(&["config", "diff.indentHeuristic", "false"]).unwrap();
    assert_ne!(
        plain(),
        default,
        "the setting did not change plain Git's answer"
    );
    assert_eq!(dump(&blame_at(&repo, &c2, b"f.txt", NONE).unwrap()), clean);
}

#[test]
fn a_missing_ignore_revs_file_in_the_config_does_not_fail_the_blame() {
    let (_d, mut r) = new_repo("ignore-missing");
    r.write(b"f.txt", b"a\nb\n").unwrap();
    let c1 = r.commit(b"Ann", "first").unwrap();
    // A common global setting: the file is in some repositories only.
    r.git(&["config", "blame.ignoreRevsFile", ".git-blame-ignore-revs"])
        .unwrap();
    let repo = open(r.dir());
    assert_eq!(
        owners(&blame_at(&repo, &c1, b"f.txt", NONE).unwrap()),
        same(&[&c1, &c1])
    );
    assert_eq!(owners(&on_disk(&repo, b"f.txt", NONE)), same(&[&c1, &c1]));
}

#[test]
fn the_diff_algorithm_setting_does_not_change_the_answer() {
    // A pair of versions of a file where `diff.algorithm=patience` and Git's default blame
    // different lines (found by a random search, checked with `git blame --incremental`).
    let (_d, mut r) = new_repo("patience");
    r.write(
        b"f.txt",
        "\ny\na\nd\nc\nx\ny\nc\nb\nx\ne\na\nb\n".as_bytes(),
    )
    .unwrap();
    r.commit(b"Ann", "first").unwrap();
    r.write(
        b"f.txt",
        "c\ny\na\nd\nd\nc\nx\ny\n\nb\nx\ne\na\nb\n".as_bytes(),
    )
    .unwrap();
    let c2 = r.commit(b"Bob", "second").unwrap();
    let repo = open(r.dir());
    let clean = dump(&blame_at(&repo, &c2, b"f.txt", NONE).unwrap());
    let plain = || git_lenient(r.dir(), ["blame", "--incremental", &c2, "--", "f.txt"]).1;
    let default = plain();
    r.git(&["config", "diff.algorithm", "patience"]).unwrap();
    assert_ne!(
        plain(),
        default,
        "the setting did not change plain Git's answer"
    );
    assert_eq!(dump(&blame_at(&repo, &c2, b"f.txt", NONE).unwrap()), clean);
}

// ---- later review fixes ---------------------------------------------------------------------

#[test]
fn a_file_where_every_other_line_was_deleted_is_one_gutter_run() {
    let (_d, mut r) = new_repo("every-other");
    let n = 3_000;
    let old: String = (0..2 * n).map(|i| format!("line {i}\n")).collect();
    r.write(b"f.txt", old.as_bytes()).unwrap();
    let c1 = r.commit(b"Ann", "all the lines").unwrap();
    let kept: String = (0..2 * n)
        .filter(|i| i % 2 == 0)
        .map(|i| format!("line {i}\n"))
        .collect();
    r.write(b"f.txt", kept.as_bytes()).unwrap();
    let c2 = r.commit(b"Bob", "delete every other line").unwrap();
    let repo = open(r.dir());
    let model = blame_at(&repo, &c2, b"f.txt", NONE).unwrap();
    assert_eq!(owners(&model), vec![c1.clone(); n]);
    // Git printed one entry for each line (the source lines are not next to each other), and the
    // gutter still has one run, found without looking at the entries one by one.
    assert_eq!(model.gutter_run_count(), 1);
    assert_eq!(model.gutter_run(1_234).unwrap().lines, 0..n as u32);
    let started = std::time::Instant::now();
    for line in 0..n as u32 {
        assert!(model.gutter_run(line).is_some());
    }
    assert!(
        started.elapsed() < Duration::from_secs(20),
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn a_commit_subject_of_70000_bytes_does_not_fail_the_blame() {
    let (_d, mut r) = new_repo("long-subject");
    r.write(b"f.txt", b"a\nb\n").unwrap();
    let subject = "s".repeat(70_000);
    let c1 = r.commit(b"Ann", &subject).unwrap();
    let repo = open(r.dir());
    let model = blame_at(&repo, &c1, b"f.txt", NONE).unwrap();
    assert!(model.is_complete());
    let summary = model.line(0).unwrap().commit.unwrap().summary;
    assert!(
        summary.starts_with("sss") && summary.len() <= 2048,
        "{}",
        summary.len()
    );
    let mut disk = BlameModel::new(2);
    BlameRun::start(&repo, BlameSource::WorkTree, b"f.txt", NONE)
        .unwrap()
        .read_into(&mut disk)
        .unwrap();
    assert!(disk.is_complete());
}

#[test]
fn a_work_tree_blame_does_not_start_for_a_path_the_disk_check_refuses() {
    let (d, mut r) = new_repo("start-refused");
    r.write(b".gitattributes", b"*.big filter=trap\n").unwrap();
    r.write(b"a.big", b"one\n").unwrap();
    r.write(b"enc.u16", b"x\0\n\0").unwrap();
    r.write(b"dir/passwd", b"shared\nx\n").unwrap();
    r.write(b"gone.txt", b"g\n").unwrap();
    r.write(b"ok.txt", b"ok\n").unwrap();
    r.commit(b"Ann", "first").unwrap();
    let (program, marker) = marker_program(&d.path().join("trap"));
    r.git(&["config", "filter.trap.clean", &program]).unwrap();
    r.write(
        b".gitattributes",
        b"*.big filter=trap\n*.u16 working-tree-encoding=UTF-16LE\n",
    )
    .unwrap();
    let repo = open(r.dir());
    let start = |path: &[u8]| BlameRun::start(&repo, BlameSource::WorkTree, path, NONE);
    assert!(start(b"ok.txt").is_ok());
    assert!(start(b"a.big").is_err(), "a file a clean filter converts");
    assert!(
        start(b"enc.u16").is_err(),
        "a file with a working-tree encoding"
    );
    r.remove(b"gone.txt").unwrap();
    assert!(start(b"gone.txt").is_err(), "a file that is not on disk");
    assert!(start(b"nope/x.txt").is_err(), "a path that is not on disk");
    assert!(!marker.exists(), "a clean filter ran");
    #[cfg(unix)]
    {
        // A folder replaced by a link to a folder outside the work tree.
        let outside = d.path().join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("passwd"), "secret1\nsecret2\nshared\n").unwrap();
        std::fs::remove_dir_all(r.dir().join("dir")).unwrap();
        std::os::unix::fs::symlink(&outside, r.dir().join("dir")).unwrap();
        assert_eq!(
            blame_file_on_disk(&repo, b"dir/passwd", false).unwrap(),
            BlameFile::NotOnDisk
        );
        assert!(
            start(b"dir/passwd").is_err(),
            "a file reached through a link to another folder"
        );
    }
    // A blame of a commit has no disk to check.
    assert!(
        BlameRun::start(
            &repo,
            BlameSource::Commit(id(&"ab".repeat(20))),
            b"a.big",
            NONE
        )
        .is_ok()
    );
}

#[test]
fn a_path_that_is_not_in_head_is_told_before_any_run_starts() {
    let (_d, mut r) = new_repo("not-in-head");
    // No commit yet.
    r.write(b"first.txt", b"x\n").unwrap();
    let unborn = open(r.dir());
    assert_eq!(
        blame_file_on_disk(&unborn, b"first.txt", false).unwrap(),
        BlameFile::NotInHead
    );
    r.commit(b"Ann", "first").unwrap();
    let repo = open(r.dir());
    assert!(matches!(
        blame_file_on_disk(&repo, b"first.txt", false).unwrap(),
        BlameFile::Text(_)
    ));
    // Untracked, and new in the index only.
    r.write(b"untracked.txt", b"u\n").unwrap();
    r.write(b"staged.txt", b"s\n").unwrap();
    r.git(&["add", "staged.txt"]).unwrap();
    assert_eq!(
        blame_file_on_disk(&repo, b"untracked.txt", false).unwrap(),
        BlameFile::NotInHead
    );
    assert_eq!(
        blame_file_on_disk(&repo, b"staged.txt", false).unwrap(),
        BlameFile::NotInHead
    );
    // A folder of HEAD where the file is on disk.
    r.write(b"dir/x.txt", b"x\n").unwrap();
    r.commit(b"Ann", "a folder").unwrap();
    std::fs::remove_dir_all(r.dir().join("dir")).unwrap();
    r.write(b"dir", b"now a file\n").unwrap();
    assert_eq!(
        blame_file_on_disk(&repo, b"dir", false).unwrap(),
        BlameFile::NotInHead
    );
}

#[cfg(unix)]
#[test]
fn a_link_is_marked_so_the_view_can_say_so() {
    let (_d, mut r) = new_repo("link-flag");
    r.write(b"f.txt", b"a\n").unwrap();
    std::os::unix::fs::symlink("f.txt", r.dir().join("link")).unwrap();
    let c1 = r.commit(b"Ann", "file and link").unwrap();
    let repo = open(r.dir());
    assert!(!text_at(&repo, &c1, b"f.txt").link);
    let link = text_at(&repo, &c1, b"link");
    assert!(link.link);
    assert_eq!(link.data, b"f.txt");
    let BlameFile::Text(on_disk_link) = blame_file_on_disk(&repo, b"link", false).unwrap() else {
        panic!("not text");
    };
    assert!(on_disk_link.link);
    let BlameFile::Text(on_disk_file) = blame_file_on_disk(&repo, b"f.txt", false).unwrap() else {
        panic!("not text");
    };
    assert!(!on_disk_file.link);
}

/// During a merge Git adds `MERGE_HEAD` as a parent of the file on disk: lines that came from
/// the merged branch are blamed on their commits, not "not committed yet". Pinned so the view's
/// author knows; the behaviour is Git's.
#[test]
fn during_a_merge_the_work_tree_blame_credits_the_merged_branch() {
    let (_d, mut r) = new_repo("merge");
    r.write(b"f.txt", b"a\nb\nc\n").unwrap();
    let c1 = r.commit(b"Ann", "base").unwrap();
    let main = r
        .git(&["rev-parse", "--abbrev-ref", "HEAD"])
        .unwrap()
        .trim()
        .to_string();
    r.git(&["checkout", "-qb", "side"]).unwrap();
    r.write(b"f.txt", b"a\nb\nSIDE\n").unwrap();
    let side = r.commit(b"Sid", "side").unwrap();
    r.git(&["checkout", "-q", &main]).unwrap();
    r.write(b"f.txt", b"MAIN\nb\nc\n").unwrap();
    let on_main = r.commit(b"Mae", "main").unwrap();
    // A merge that is clean, not yet committed.
    r.git(&[
        "-c",
        "user.name=M",
        "-c",
        "user.email=m@example.com",
        "merge",
        "-q",
        "--no-commit",
        "--no-ff",
        "side",
    ])
    .unwrap();
    let repo = open(r.dir());
    assert_eq!(
        std::fs::read(r.dir().join("f.txt")).unwrap(),
        b"MAIN\nb\nSIDE\n"
    );
    assert_eq!(
        owners(&on_disk(&repo, b"f.txt", NONE)),
        same(&[&on_main, &c1, &side])
    );
    r.git(&["merge", "--abort"]).unwrap();
    // A merge that conflicts: the markers are not committed, the lines of each side are its own
    // (the merged branch's too, as Git adds `MERGE_HEAD` as a parent of the file on disk).
    r.write(b"f.txt", b"a\nb\nMAIN3\n").unwrap();
    let on_main = r.commit(b"Mae", "main again").unwrap();
    let _ = r.git(&[
        "-c",
        "user.name=M",
        "-c",
        "user.email=m@example.com",
        "merge",
        "-q",
        "side",
    ]);
    let conflicted = std::fs::read_to_string(r.dir().join("f.txt")).unwrap();
    assert!(
        conflicted.contains("<<<<<<<") && conflicted.contains(">>>>>>>"),
        "{conflicted}"
    );
    let owners = owners(&on_disk(&repo, b"f.txt", NONE));
    assert_eq!(
        owners,
        vec![
            on_main.clone(),
            c1.clone(),
            "-".into(),
            on_main,
            "-".into(),
            side,
            "-".into()
        ]
    );
}

/// One good entry, then a line that is not blame output, then Git goes on running silently: the
/// read ends with the parse error at once and Git does not outlive it.
#[test]
fn a_parse_error_kills_git_and_the_read_ends() {
    let (d, mut r) = new_repo("parse-error");
    r.write(b"f.txt", b"a\nb\n").unwrap();
    let c1 = r.commit(b"Ann", "first").unwrap();
    let mut log = blame_output(r.dir(), &c1, "f.txt");
    log.extend_from_slice(b"this is not blame output\n");
    let (repo, fake) = fake_repo(d.path(), r.dir(), "replay-hang", &log);
    let run = BlameRun::start(&repo, BlameSource::Commit(id(&c1)), b"f.txt", NONE).unwrap();
    wait_for_file(&heartbeat(&fake));
    let result = within(30, "the read ends with the error", move || run.read(|_| {}));
    assert!(
        matches!(result, Err(Error::MalformedOutput { .. })),
        "{result:?}"
    );
    assert!(heartbeat_stops(&heartbeat(&fake)), "git is still running");
}

#[test]
fn a_cancel_that_comes_with_a_parse_error_is_a_cancel() {
    let (d, mut r) = new_repo("parse-error-cancel");
    r.write(b"f.txt", b"a\nb\n").unwrap();
    let c1 = r.commit(b"Ann", "first").unwrap();
    let mut log = blame_output(r.dir(), &c1, "f.txt");
    log.extend_from_slice(b"this is not blame output\n");
    let (repo, _fake) = fake_repo(d.path(), r.dir(), "replay-hang", &log);
    let run = BlameRun::start(&repo, BlameSource::Commit(id(&c1)), b"f.txt", NONE).unwrap();
    run.canceller().cancel();
    let result = within(30, "the read ends", move || run.read(|_| {}));
    assert!(matches!(result, Err(Error::Cancelled { .. })), "{result:?}");
}

// ---- reading in pieces, and stopping --------------------------------------------------------

fn blame_output(root: &Path, commit: &str, path: &str) -> Vec<u8> {
    let out = std::process::Command::new(system_git())
        .current_dir(root)
        .args(["blame", "--incremental", commit, "--", path])
        .output()
        .unwrap();
    assert!(out.status.success());
    out.stdout
}

fn fake_repo(dir: &Path, root: &Path, mode: &str, log: &[u8]) -> (Repository, PathBuf) {
    let fake = install_fake(&dir.join("bin"), mode, log);
    let repo = Git::at(&fake).unwrap().open(root).unwrap();
    (repo, fake)
}

#[test]
fn results_that_arrive_in_many_chunks_make_the_same_model() {
    let (d, mut r) = new_repo("chunks");
    let mut text = String::new();
    let mut ids = Vec::new();
    for i in 0..6 {
        text.push_str(&format!("line {i}\n"));
        r.write(b"f.txt", text.as_bytes()).unwrap();
        ids.push(
            r.commit(format!("Author {i}").as_bytes(), &format!("commit {i}"))
                .unwrap(),
        );
    }
    let real = open(r.dir());
    let whole = blame_at(&real, &ids[5], b"f.txt", NONE).unwrap();
    let log = blame_output(r.dir(), &ids[5], "f.txt");
    let (repo, _fake) = fake_repo(d.path(), r.dir(), "replay-chunks", &log);
    let lines = text_at(&real, &ids[5], b"f.txt").lines;
    let mut model = BlameModel::new(lines);
    let mut sizes = Vec::new();
    let run = BlameRun::start(&repo, BlameSource::Commit(id(&ids[5])), b"f.txt", NONE).unwrap();
    run.read(|batch: BlameBatch| {
        sizes.push(batch.entries.len());
        model.apply(batch).unwrap();
    })
    .unwrap();
    assert!(sizes.len() > 2, "{} batches: {sizes:?}", sizes.len());
    assert!(sizes.iter().all(|&n| n <= 6));
    assert!(model.is_complete());
    assert_eq!(dump(&model), dump(&whole));
}

#[test]
fn a_blame_that_stops_halfway_leaves_a_model_that_is_not_complete() {
    let (d, mut r) = new_repo("halfway");
    r.write(b"f.txt", b"a\nb\nc\n").unwrap();
    let c1 = r.commit(b"Ann", "first").unwrap();
    r.write(b"f.txt", b"a\nB\nc\n").unwrap();
    let c2 = r.commit(b"Bob", "second").unwrap();
    let real = open(r.dir());
    // Only the first entry arrives, and then Git ends well: the lines left over are an error.
    let full = String::from_utf8(blame_output(r.dir(), &c2, "f.txt")).unwrap();
    let first_entry: String = {
        let mut lines = full.lines();
        let mut out = String::new();
        for line in lines.by_ref() {
            out.push_str(line);
            out.push('\n');
            if line.starts_with("filename ") {
                break;
            }
        }
        out
    };
    let (repo, _fake) = fake_repo(d.path(), r.dir(), "replay", first_entry.as_bytes());
    let mut model = BlameModel::new(text_at(&real, &c2, b"f.txt").lines);
    let error = BlameRun::start(&repo, BlameSource::Commit(id(&c2)), b"f.txt", NONE)
        .unwrap()
        .read_into(&mut model)
        .unwrap_err();
    assert!(matches!(error, Error::MalformedOutput { .. }), "{error:?}");
    assert!(!model.is_complete() && model.attributed_lines() > 0);
    let _ = c1;
}

fn heartbeat(fake: &Path) -> PathBuf {
    fake.with_file_name("heartbeat")
}

/// A scripted Git that prints one entry and then goes on running, silent.
fn hanging(label: &str) -> (TempDir, Repository, PathBuf, String) {
    let (d, mut r) = new_repo(label);
    r.write(b"f.txt", b"a\nb\nc\n").unwrap();
    let c1 = r.commit(b"Ann", "first").unwrap();
    r.write(b"f.txt", b"a\nB\nc\n").unwrap();
    let c2 = r.commit(b"Bob", "second").unwrap();
    let log = blame_output(r.dir(), &c2, "f.txt");
    let full = String::from_utf8(log).unwrap();
    let end = full.find("filename ").unwrap();
    let end = end + full[end..].find('\n').unwrap() + 1;
    let (repo, fake) = fake_repo(d.path(), r.dir(), "replay-hang", &full.as_bytes()[..end]);
    let _ = c1;
    (d, repo, fake, c2)
}

#[test]
fn stopping_in_the_middle_kills_git_and_ends_the_read() {
    let (_d, repo, fake, c2) = hanging("stop");
    let run = BlameRun::start(&repo, BlameSource::Commit(id(&c2)), b"f.txt", NONE).unwrap();
    let cancel = run.canceller();
    let (tx, rx) = mpsc::channel();
    let reader = std::thread::spawn(move || {
        run.read(move |batch| {
            let _ = tx.send(batch.entries.len());
        })
    });
    // The first entry arrives while Git is still running.
    assert!(rx.recv_timeout(WAIT).unwrap() >= 1);
    wait_for_file(&heartbeat(&fake));
    cancel.cancel();
    let result = within(30, "the read ends after the cancel", move || {
        reader.join().unwrap()
    });
    assert!(matches!(result, Err(Error::Cancelled { .. })), "{result:?}");
    assert!(heartbeat_stops(&heartbeat(&fake)), "git is still running");
    cancel.cancel(); // after the end: harmless
}

#[test]
fn dropping_a_run_kills_git() {
    let (_d, repo, fake, c2) = hanging("drop");
    let run = BlameRun::start(&repo, BlameSource::Commit(id(&c2)), b"f.txt", NONE).unwrap();
    wait_for_file(&heartbeat(&fake));
    drop(run);
    assert!(heartbeat_stops(&heartbeat(&fake)), "git is still running");
}

#[test]
fn a_cancel_before_the_read_ends_it_at_once() {
    let (_d, repo, fake, c2) = hanging("early");
    let run = BlameRun::start(&repo, BlameSource::Commit(id(&c2)), b"f.txt", NONE).unwrap();
    // `heartbeat_stops` is false for a file that never appeared, so the fake must have begun to
    // beat before the cancel for the check to mean that the beat stopped.
    wait_for_file(&heartbeat(&fake));
    run.canceller().cancel();
    let result = within(30, "the read ends", move || run.read(|_| {}));
    assert!(matches!(result, Err(Error::Cancelled { .. })), "{result:?}");
    assert!(heartbeat_stops(&heartbeat(&fake)));
}

// ---- the text and the diff view's limits ---------------------------------------------------

#[test]
fn binary_and_large_files_are_refused_by_the_diff_views_rules() {
    let (_d, mut r) = new_repo("limits");
    let mut nul_late = vec![b'a'; 9000];
    nul_late[8500] = 0;
    let mut nul_early = vec![b'a'; 9000];
    nul_early[7999] = 0;
    r.write(b"nul-late.txt", &nul_late).unwrap();
    r.write(b"nul-early.dat", &nul_early).unwrap();
    r.write(b"lines.txt", "x\n".repeat(20_000).as_bytes())
        .unwrap();
    r.write(b"too-many-lines.txt", "x\n".repeat(20_001).as_bytes())
        .unwrap();
    r.write(b"too-big.txt", &vec![b'y'; 5 * 1024 * 1024 + 1])
        .unwrap();
    let c1 = r.commit(b"Ann", "files").unwrap();
    let repo = open(r.dir());
    let mut reader = ObjectReader::new(&repo);
    let mut at =
        |name: &[u8], force: bool| blame_file_at(&mut reader, id(&c1), name, force).unwrap();

    // A NUL after the first 8,000 bytes does not make a file binary (Git's rule).
    assert!(matches!(at(b"nul-late.txt", false), BlameFile::Text(_)));
    assert_eq!(
        at(b"nul-early.dat", false),
        BlameFile::Binary { size: 9000 }
    );
    assert_eq!(
        at(b"nul-early.dat", true),
        BlameFile::Binary { size: 9000 },
        "forcing does not show binary"
    );
    // Exactly the limit is allowed; one more line is "too large" until it is forced.
    assert!(matches!(at(b"lines.txt", false), BlameFile::Text(t) if t.lines == 20_000));
    assert_eq!(
        at(b"too-many-lines.txt", false),
        BlameFile::TooLarge {
            size: 40_002,
            lines: Some(20_001),
            forcible: true
        }
    );
    assert!(matches!(at(b"too-many-lines.txt", true), BlameFile::Text(t) if t.lines == 20_001));
    // Over 5 MiB the size alone says so, before anything is read.
    assert_eq!(
        at(b"too-big.txt", false),
        BlameFile::TooLarge {
            size: 5 * 1024 * 1024 + 1,
            lines: None,
            forcible: true
        }
    );
    assert!(matches!(at(b"too-big.txt", true), BlameFile::Text(t) if t.lines == 1));
}

#[test]
fn a_submodule_and_a_missing_blob_are_told_apart() {
    let (_d, mut r) = new_repo("kinds");
    r.write(b"f.txt", b"a\n").unwrap();
    let c1 = r.commit(b"Ann", "first").unwrap();
    // A gitlink: an entry of mode 160000 in the tree, made without a submodule behind it.
    r.git(&[
        "update-index",
        "--add",
        "--cacheinfo",
        &format!("160000,{c1},sub"),
    ])
    .unwrap();
    let c2 = r.commit_staged(b"Ann", "a submodule").unwrap();
    let repo = open(r.dir());
    let mut reader = ObjectReader::new(&repo);
    assert_eq!(
        path_at(&mut reader, id(&c2), b"sub").unwrap(),
        PathAt::Submodule
    );
    assert_eq!(
        blame_file_at(&mut reader, id(&c2), b"sub", false).unwrap(),
        BlameFile::Submodule
    );
    // A tree that names a blob the repository does not have, made with `mktree --missing`.
    let ghost = "cd".repeat(20);
    let tree = {
        let listing = format!("100644 blob {ghost}\tghost.txt\n");
        let path = r.dir().join(".git").join("ghost-listing");
        std::fs::write(&path, listing).unwrap();
        let out = std::process::Command::new(system_git())
            .current_dir(r.dir())
            .args(["mktree", "--missing"])
            .stdin(std::fs::File::open(&path).unwrap())
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    };
    let c3 = r
        .git(&[
            "-c",
            "user.name=A",
            "-c",
            "user.email=a@example.com",
            "commit-tree",
            &tree,
            "-m",
            "a blob that is gone",
        ])
        .unwrap();
    let mut reader = ObjectReader::new(&repo);
    assert_eq!(
        blame_file_at(&mut reader, id(c3.trim()), b"ghost.txt", false).unwrap(),
        BlameFile::Missing
    );
}

#[test]
fn a_file_that_uses_a_filter_on_disk_is_refused_and_no_filter_runs() {
    let (d, mut r) = new_repo("filter");
    r.write(b".gitattributes", b"*.big filter=trap\n").unwrap();
    r.write(b"a.big", b"one\ntwo\n").unwrap();
    r.write(b"b.txt", b"x\n").unwrap();
    let c1 = r.commit(b"Ann", "first").unwrap();
    let (program, marker) = marker_program(&d.path().join("trap"));
    r.git(&["config", "filter.trap.clean", &program]).unwrap();
    r.git(&["config", "filter.trap.process", &program]).unwrap();
    r.git(&["config", "filter.trap.required", "true"]).unwrap();
    r.write(b"a.big", b"one\nTWO\n").unwrap();
    let repo = open(r.dir());
    assert_eq!(
        blame_file_on_disk(&repo, b"a.big", false).unwrap(),
        BlameFile::UsesFilter
    );
    assert!(!marker.exists());
    // The run does not start for it either (blame of the work tree converts the file).
    assert!(BlameRun::start(&repo, BlameSource::WorkTree, b"a.big", NONE).is_err());
    assert!(!marker.exists(), "a clean filter ran");
    // And a file that no filter touches is read as usual.
    assert!(matches!(
        blame_file_on_disk(&repo, b"b.txt", false).unwrap(),
        BlameFile::Text(_)
    ));
    let _ = c1;
}

#[test]
fn a_file_with_a_working_tree_encoding_is_refused_on_disk() {
    let (_d, mut r) = new_repo("encoding-attr");
    r.write(b".gitattributes", b"*.u16 working-tree-encoding=UTF-16LE\n")
        .unwrap();
    r.write(b"a.u16", b"x\0\n\0").unwrap();
    r.write(b"b.txt", b"x\n").unwrap();
    r.commit(b"Ann", "first").unwrap();
    let repo = open(r.dir());
    assert_eq!(
        blame_file_on_disk(&repo, b"a.u16", false).unwrap(),
        BlameFile::UsesEncoding
    );
    assert!(matches!(
        blame_file_on_disk(&repo, b"b.txt", false).unwrap(),
        BlameFile::Text(_)
    ));
}

#[test]
fn the_file_on_disk_follows_the_diff_views_limits_and_does_not_follow_links() {
    let (_d, mut r) = new_repo("disk-limits");
    r.write(b"f.txt", b"a\n").unwrap();
    r.write(b"big.txt", &vec![b'y'; 5 * 1024 * 1024 + 1])
        .unwrap();
    r.write(b"many.txt", "x\n".repeat(20_001).as_bytes())
        .unwrap();
    let mut nul = vec![b'a'; 100];
    nul[10] = 0;
    r.write(b"zero.dat", &nul).unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("f.txt", r.dir().join("link")).unwrap();
        r.write(b"real/g.txt", b"g\n").unwrap();
        std::os::unix::fs::symlink("real", r.dir().join("via")).unwrap();
    }
    r.commit(b"Ann", "first").unwrap();
    let repo = open(r.dir());
    assert!(matches!(
        blame_file_on_disk(&repo, b"big.txt", false).unwrap(),
        BlameFile::TooLarge { forcible: true, .. }
    ));
    assert!(matches!(
        blame_file_on_disk(&repo, b"big.txt", true).unwrap(),
        BlameFile::Text(_)
    ));
    assert!(matches!(
        blame_file_on_disk(&repo, b"many.txt", false).unwrap(),
        BlameFile::TooLarge {
            lines: Some(20_001),
            forcible: true,
            ..
        }
    ));
    assert!(matches!(
        blame_file_on_disk(&repo, b"many.txt", true).unwrap(),
        BlameFile::Text(t) if t.lines == 20_001
    ));
    assert_eq!(
        blame_file_on_disk(&repo, b"zero.dat", false).unwrap(),
        BlameFile::Binary { size: 100 }
    );
    #[cfg(unix)]
    {
        // Git blames a link's target path as its text; the link is not followed.
        match blame_file_on_disk(&repo, b"link", false).unwrap() {
            BlameFile::Text(t) => assert_eq!(t.data, b"f.txt"),
            other => panic!("{other:?}"),
        }
        assert_eq!(
            blame_file_on_disk(&repo, b"via/g.txt", false).unwrap(),
            BlameFile::NotOnDisk
        );
    }
}

// ---- names and encodings --------------------------------------------------------------------

/// Writes a commit object from raw bytes, as `git hash-object` takes them.
fn raw_commit(r: &BlameRepo, bytes: &[u8]) -> String {
    use std::io::Write;
    let mut child = std::process::Command::new(system_git())
        .current_dir(r.dir())
        .args(["hash-object", "-t", "commit", "-w", "--stdin"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(bytes).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

#[test]
fn authors_in_other_encodings_come_out_as_text() {
    let (_d, r) = new_repo("encoding");
    r.write(b"f.txt", b"a\nb\n").unwrap();
    r.git(&["add", "-A"]).unwrap();
    let tree1 = r.git(&["write-tree"]).unwrap().trim().to_string();
    r.write(b"f.txt", b"a\nB\n").unwrap();
    r.git(&["add", "-A"]).unwrap();
    let tree2 = r.git(&["write-tree"]).unwrap().trim().to_string();
    // No `encoding` header and a byte that is not UTF-8: the name gets a replacement character.
    let mut first = format!("tree {tree1}\nauthor Andr").into_bytes();
    first.push(0xe9);
    first.extend_from_slice(b" <a@example.com> 1893456000 +0000\ncommitter C <c@example.com> 1893456000 +0000\n\nfirst\n");
    let c1 = raw_commit(&r, &first);
    // With an `encoding` header Git converts the name to the UTF-8 the engine asks for.
    let mut second = format!("tree {tree2}\nparent {c1}\nauthor Ren").into_bytes();
    second.push(0xe9);
    second.extend_from_slice(b"e <r@example.com> 1893456060 +0000\ncommitter C <c@example.com> 1893456060 +0000\nencoding ISO-8859-1\n\nsecond\n");
    let c2 = raw_commit(&r, &second);
    let repo = open(r.dir());
    let model = blame_at(&repo, &c2, b"f.txt", NONE).unwrap();
    assert_eq!(model.line(0).unwrap().commit.unwrap().id, id(&c1));
    assert_eq!(
        model.line(0).unwrap().commit.unwrap().author,
        "Andr\u{fffd}"
    );
    assert_eq!(model.line(1).unwrap().commit.unwrap().author, "Ren\u{e9}e");
}

#[test]
fn blame_applies_the_repositorys_mailmap_which_the_graph_does_not() {
    let (_d, mut r) = new_repo("mailmap");
    r.write(b"f.txt", b"a\n").unwrap();
    let c1 = r.commit(b"Ann", "first").unwrap();
    r.write(b".mailmap", b"Ann Mapped <ann@example.com>\n")
        .unwrap();
    let repo = open(r.dir());
    let model = blame_at(&repo, &c1, b"f.txt", NONE).unwrap();
    // A fact the report states: `log.mailmap=false` does not reach blame.
    assert_eq!(model.line(0).unwrap().commit.unwrap().author, "Ann Mapped");
}
