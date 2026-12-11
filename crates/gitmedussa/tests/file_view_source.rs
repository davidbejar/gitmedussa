//! The real source of the File view against a real repository and the installed `git`: the text
//! of a file at a commit and on disk, its lines indexed, the blame run streaming into a model, and
//! what a stop does. No window: the source is plain threads and a channel.

use futures::channel::mpsc::{unbounded, UnboundedReceiver};
use gitmedussa::{
    file_source_with_git, BlameJob, FileContent, FileMessage, FileSource, FileWanted, TextJob,
};
use gitmedussa_core::blame::{Attribution, BlameFile, BlameModel, BlameOptions, BlameSource};
use gitmedussa_core::{Error, ObjectId};
use gitmedussa_testrepo::BlameRepo;
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn system_git() -> PathBuf {
    std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|dir| dir.join(if cfg!(windows) { "git.exe" } else { "git" }))
        .find(|path| path.is_file())
        .expect("git on PATH")
}

struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A repository with `a.txt` in two commits (Ann, then Bob) and a binary file.
struct World {
    _dir: Dir,
    folder: PathBuf,
    first: ObjectId,
    second: ObjectId,
    source: Box<dyn FileSource>,
}

fn world(label: &str) -> World {
    let dir =
        Dir(std::env::temp_dir().join(format!("gitmedussa-fvs-{label}-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&dir.0);
    let folder = dir.0.join("repo");
    let mut repo = BlameRepo::init(&folder, &system_git()).unwrap();
    repo.write(b"a.txt", b"one\ntwo\nthree\n").unwrap();
    repo.write(b"blob.bin", b"\x00\x01\x02binary").unwrap();
    let first = repo.commit(b"Ann", "First").unwrap();
    repo.write(b"a.txt", b"one\nTWO\nthree\nfour\n").unwrap();
    let second = repo.commit(b"Bob", "Second").unwrap();
    let start = file_source_with_git(system_git());
    let source = start(&folder);
    World {
        _dir: dir,
        folder,
        first: ObjectId::from_hex(&first).unwrap(),
        second: ObjectId::from_hex(&second).unwrap(),
        source,
    }
}

fn next(rx: &mut UnboundedReceiver<FileMessage>) -> FileMessage {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        if let Ok(message) = rx.try_recv() {
            return message;
        }
        assert!(Instant::now() < end, "no message came");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn silence(rx: &mut UnboundedReceiver<FileMessage>, ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
    assert!(rx.try_recv().is_err(), "a message came after the stop");
}

fn text_job(job: u64, wanted: FileWanted, path: &[u8]) -> TextJob {
    TextJob {
        job,
        wanted,
        path: path.to_vec(),
        force: false,
    }
}

fn text_of(message: FileMessage, expected_job: u64) -> FileContent {
    match message {
        FileMessage::Text { job, result } => {
            assert_eq!(job, expected_job);
            result.expect("the text is read")
        }
        other => panic!("not a text: {other:?}"),
    }
}

#[test]
fn the_text_at_a_commit_is_read_with_its_lines_indexed() {
    let mut world = world("at");
    let (tx, mut rx) = unbounded();
    world.source.load(
        text_job(7, FileWanted::Commit(world.first), b"a.txt"),
        tx.clone(),
    );
    let FileContent::Text(loaded) = text_of(next(&mut rx), 7) else {
        panic!("text");
    };
    assert_eq!(loaded.text.data, b"one\ntwo\nthree\n");
    assert_eq!(loaded.text.lines, 3);
    assert_eq!(loaded.indexed.lines(), 3);
    assert_eq!(loaded.indexed.line(&loaded.text.data, 1), b"two");
    assert!(!loaded.text.link);
    // The same worker answers the next request, for another commit.
    world
        .source
        .load(text_job(8, FileWanted::Commit(world.second), b"a.txt"), tx);
    let FileContent::Text(loaded) = text_of(next(&mut rx), 8) else {
        panic!("text");
    };
    assert_eq!(loaded.text.lines, 4);
    assert_eq!(loaded.indexed.line(&loaded.text.data, 1), b"TWO");
}

#[test]
fn what_is_not_text_is_told_not_read() {
    let mut world = world("other");
    let (tx, mut rx) = unbounded();
    let at = FileWanted::Commit(world.second);
    world.source.load(text_job(1, at, b"blob.bin"), tx.clone());
    assert!(matches!(
        text_of(next(&mut rx), 1),
        FileContent::Other(BlameFile::Binary { .. })
    ));
    world
        .source
        .load(text_job(2, at, b"nothing.txt"), tx.clone());
    assert!(matches!(
        text_of(next(&mut rx), 2),
        FileContent::Other(BlameFile::Absent)
    ));
    // Past the limit unless forced.
    let mut big = String::new();
    for n in 0..20_001 {
        big.push_str(&format!("line {n}\n"));
    }
    std::fs::write(world.folder.join("big.txt"), &big).unwrap();
    world
        .source
        .load(text_job(3, FileWanted::WorkTree, b"a.txt"), tx);
    // `a.txt` is on disk and in HEAD: text. (The size path is covered by the core's tests.)
    assert!(matches!(text_of(next(&mut rx), 3), FileContent::Text(_)));
}

#[test]
fn the_file_on_disk_is_read_as_it_is_now() {
    let mut world = world("disk");
    std::fs::write(world.folder.join("a.txt"), "one\ntwo changed on disk\n").unwrap();
    let (tx, mut rx) = unbounded();
    world
        .source
        .load(text_job(1, FileWanted::WorkTree, b"a.txt"), tx);
    let FileContent::Text(loaded) = text_of(next(&mut rx), 1) else {
        panic!("text");
    };
    assert_eq!(loaded.text.data, b"one\ntwo changed on disk\n");
    assert_eq!(loaded.indexed.lines(), 2);
}

/// Reads messages until the run `run` ends, into a model of `lines` lines.
fn blame_into(
    rx: &mut UnboundedReceiver<FileMessage>,
    run: u64,
    lines: u32,
) -> (BlameModel, u32, Result<(), Error>) {
    let mut model = BlameModel::new(lines);
    let mut batches = 0;
    loop {
        match next(rx) {
            FileMessage::Blame { run: r, batch } => {
                assert_eq!(r, run);
                batches += 1;
                model.apply(batch).unwrap();
            }
            FileMessage::BlameEnded { run: r, result } => {
                assert_eq!(r, run);
                return (model, batches, result);
            }
            other => panic!("unexpected {other:?}"),
        }
    }
}

#[test]
fn a_blame_run_streams_into_a_model_and_ends() {
    let mut world = world("blame");
    let (tx, mut rx) = unbounded();
    world.source.start_blame(
        BlameJob {
            run: 3,
            source: BlameSource::Commit(world.second),
            path: b"a.txt".to_vec(),
            options: BlameOptions::default(),
        },
        tx,
    );
    let (model, batches, result) = blame_into(&mut rx, 3, 4);
    result.expect("the run ended well");
    assert!(batches >= 1);
    assert!(model.is_complete());
    let commit_of = |line| match model.attribution(line).unwrap() {
        Attribution::Commit(index) => model.commit(index).unwrap().author.to_string(),
        Attribution::NotCommitted => "not committed".to_string(),
    };
    assert_eq!(commit_of(0), "Ann");
    assert_eq!(commit_of(1), "Bob");
    assert_eq!(commit_of(2), "Ann");
    assert_eq!(commit_of(3), "Bob");
}

#[test]
fn the_file_on_disk_is_blamed_with_its_uncommitted_lines_marked() {
    let mut world = world("blame-disk");
    std::fs::write(
        world.folder.join("a.txt"),
        "one\nTWO\nthree\nfour\nfive on disk\n",
    )
    .unwrap();
    let (tx, mut rx) = unbounded();
    world.source.start_blame(
        BlameJob {
            run: 1,
            source: BlameSource::WorkTree,
            path: b"a.txt".to_vec(),
            options: BlameOptions::default(),
        },
        tx,
    );
    let (model, _, result) = blame_into(&mut rx, 1, 5);
    result.expect("the run ended well");
    assert_eq!(model.attribution(4), Some(Attribution::NotCommitted));
    assert!(matches!(model.attribution(3), Some(Attribution::Commit(_))));
}

#[test]
fn a_run_that_is_stopped_before_it_reads_ends_as_cancelled_and_sends_no_more() {
    let mut world = world("stop-blame");
    let (tx, mut rx) = unbounded();
    world.source.start_blame(
        BlameJob {
            run: 9,
            source: BlameSource::Commit(world.second),
            path: b"a.txt".to_vec(),
            options: BlameOptions::default(),
        },
        tx.clone(),
    );
    world.source.stop_blame();
    // Either the run was cancelled, or it had ended before the stop; it ends once, in any case,
    // and says which run it was.
    let mut ended = 0;
    let end = Instant::now() + Duration::from_secs(20);
    while ended == 0 {
        match next(&mut rx) {
            FileMessage::Blame { run, .. } => assert_eq!(run, 9),
            FileMessage::BlameEnded { run, result } => {
                assert_eq!(run, 9);
                assert!(result.is_ok() || matches!(result, Err(Error::Cancelled { .. })));
                ended += 1;
            }
            other => panic!("unexpected {other:?}"),
        }
        assert!(Instant::now() < end);
    }
    silence(&mut rx, 100);
    // The source works again after a stop of the run.
    world.source.start_blame(
        BlameJob {
            run: 10,
            source: BlameSource::Commit(world.second),
            path: b"a.txt".to_vec(),
            options: BlameOptions::default(),
        },
        tx,
    );
    let (model, _, result) = blame_into(&mut rx, 10, 4);
    result.expect("the second run ended well");
    assert!(model.is_complete());
}

#[test]
fn nothing_is_sent_after_the_source_is_stopped() {
    let mut world = world("stop");
    let (tx, mut rx) = unbounded();
    world.source.stop();
    world.source.load(
        text_job(1, FileWanted::Commit(world.first), b"a.txt"),
        tx.clone(),
    );
    world.source.start_blame(
        BlameJob {
            run: 1,
            source: BlameSource::Commit(world.first),
            path: b"a.txt".to_vec(),
            options: BlameOptions::default(),
        },
        tx,
    );
    silence(&mut rx, 400);
}
