//! Comparing two commits through the details worker ([`DetailsWorker::request_compare`]) against
//! real `git` (and the scripted fake, to count and to hang runs): one tree-to-tree diff from the
//! oldest commit to the newest, whatever the two are (a merge, a root commit, a stash, two
//! histories that never meet, the same tree), with both ends' summary lines.
mod load_support;
mod support;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

use gitmedussa_core::{
    ChangeStatus, CompareEnd, CompareEnds, CompareRequest, DetailsEvent, DetailsReply,
    DetailsRequest, DetailsWorker, Error, FileListing, Git, ObjectId, Repository,
};
use support::*;

/// A safety net for the waits on an event, well below the 45 s a fake git lives: past that, a run that
/// was never stopped would end by itself.
const WAIT: Duration = Duration::from_secs(30);

// ---- fixtures ------------------------------------------------------------------------------

fn write(root: &Path, name: &str, text: &str) {
    let path = root.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn rev(root: &Path, revision: &str) -> ObjectId {
    ObjectId::from_hex(&git(root, ["rev-parse", revision])).unwrap()
}

/// `main`: c1 (root) -> c2 -> c4 (the merge of `side`: c1 -> c3) -> c5 (empty, so c4's tree);
/// `lone`: u1, a root of its own with no history in common; two stashes on c5, `stashed_untracked`
/// with an untracked file and `stashed` without.
struct History {
    c1: ObjectId,
    c2: ObjectId,
    c4: ObjectId,
    c5: ObjectId,
    u1: ObjectId,
    stashed_untracked: ObjectId,
    stashed: ObjectId,
}

struct Fixture {
    dir: TempDir,
    root: PathBuf,
}

fn fixture(label: &str) -> (Fixture, History) {
    let dir = TempDir::new(label);
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    write(&root, "a.txt", "one\ntwo\nthree\n");
    write(&root, "dir/b.txt", "bee\n");
    git(&root, ["add", "-A"]);
    git(
        &root,
        [
            "commit",
            "-q",
            "-m",
            "First commit\nwrapped line\n\nBody of the first.",
        ],
    );
    let c1 = rev(&root, "HEAD");
    git(&root, ["branch", "side"]);
    write(&root, "a.txt", "one\nTWO\nthree\nfour\n");
    write(&root, "new.txt", "fresh\n");
    std::fs::remove_file(root.join("dir/b.txt")).unwrap();
    git(&root, ["add", "-A"]);
    git(&root, ["commit", "-q", "-m", "Second commit"]);
    let c2 = rev(&root, "HEAD");
    git(&root, ["checkout", "-q", "side"]);
    write(&root, "side.txt", "from the side\n");
    git(&root, ["add", "-A"]);
    git(&root, ["commit", "-q", "-m", "Side commit"]);
    git(&root, ["checkout", "-q", "main"]);
    git(
        &root,
        ["merge", "-q", "--no-ff", "side", "-m", "Merge side"],
    );
    let c4 = rev(&root, "HEAD");
    git(&root, ["commit", "-q", "--allow-empty", "-m", "Nothing"]);
    let c5 = rev(&root, "HEAD");

    git(&root, ["checkout", "-q", "--orphan", "lone"]);
    git(&root, ["rm", "-q", "-r", "-f", "."]);
    write(&root, "lone.txt", "alone\n");
    git(&root, ["add", "-A"]);
    git(&root, ["commit", "-q", "-m", "Lone root"]);
    let u1 = rev(&root, "HEAD");
    git(&root, ["checkout", "-q", "-f", "main"]);
    let _ = std::fs::remove_file(root.join("lone.txt"));

    write(&root, "a.txt", "stashed change\n");
    write(&root, "untracked.txt", "not tracked\n");
    git(&root, ["stash", "push", "-q", "-u", "-m", "with untracked"]);
    let stashed_untracked = rev(&root, "stash@{0}");
    write(&root, "new.txt", "stashed too\n");
    git(&root, ["stash", "push", "-q", "-m", "tracked only"]);
    let stashed = rev(&root, "stash@{0}");
    (
        Fixture { dir, root },
        History {
            c1,
            c2,
            c4,
            c5,
            u1,
            stashed_untracked,
            stashed,
        },
    )
}

fn repository(root: &Path) -> Repository {
    Git::start(None)
        .expect("tests need git on PATH")
        .open(root)
        .unwrap()
}

struct Harness {
    worker: DetailsWorker,
    rx: Receiver<DetailsEvent>,
}

fn harness_with(open: impl FnMut() -> Result<Repository, Error> + Send + 'static) -> Harness {
    let (tx, rx) = mpsc::channel();
    let worker = DetailsWorker::new(open, move |event| tx.send(event).is_ok());
    Harness { worker, rx }
}

fn harness(root: &Path) -> Harness {
    let root = root.to_path_buf();
    harness_with(move || Ok(repository(&root)))
}

impl Harness {
    /// The events up to and including the first that ends a request.
    fn until_done(&self) -> Vec<DetailsEvent> {
        let mut events = Vec::new();
        loop {
            let event = self.rx.recv_timeout(WAIT).expect("an event arrives");
            let done = matches!(
                event.reply,
                DetailsReply::FilesFinal(_)
                    | DetailsReply::FilesFailed(_)
                    | DetailsReply::CountsFailed(_)
                    | DetailsReply::NoDifferences
            );
            events.push(event);
            if done {
                return events;
            }
        }
    }

    fn compare(&self, oldest: ObjectId, newest: ObjectId) -> Vec<DetailsEvent> {
        let generation = self
            .worker
            .request_compare(CompareRequest { oldest, newest });
        let events = self.until_done();
        assert!(events.iter().all(|e| e.generation == generation));
        events
    }

    fn quiet_for(&self, ms: u64) -> bool {
        matches!(
            self.rx.recv_timeout(Duration::from_millis(ms)),
            Err(RecvTimeoutError::Timeout)
        )
    }
}

fn kinds(events: &[DetailsEvent]) -> Vec<&'static str> {
    events
        .iter()
        .map(|e| match e.reply {
            DetailsReply::Commit(Ok(_)) => "commit",
            DetailsReply::Commit(Err(_)) => "commit-error",
            DetailsReply::Ends(_) => "ends",
            DetailsReply::Files(_) => "files",
            DetailsReply::FilesFinal(_) => "final",
            DetailsReply::FilesFailed(_) => "files-error",
            DetailsReply::CountsFailed(_) => "counts-error",
            DetailsReply::NoDifferences => "no-differences",
        })
        .collect()
}

fn ends(events: &[DetailsEvent]) -> &CompareEnds {
    match &events[0].reply {
        DetailsReply::Ends(ends) => ends,
        other => panic!("the ends come first, not {other:?}"),
    }
}

fn end(result: &Result<CompareEnd, Error>) -> &CompareEnd {
    result.as_ref().expect("the end was read")
}

fn final_list(events: &[DetailsEvent]) -> &FileListing {
    match &events.last().unwrap().reply {
        DetailsReply::FilesFinal(listing) => listing,
        other => panic!("a final list, not {other:?}"),
    }
}

fn changes(listing: &FileListing) -> Vec<(String, ChangeStatus)> {
    listing
        .files()
        .iter()
        .map(|f| (String::from_utf8_lossy(f.path()).into_owned(), f.status()))
        .collect()
}

fn change(path: &str, status: ChangeStatus) -> (String, ChangeStatus) {
    (path.to_string(), status)
}

// ---- the answer ------------------------------------------------------------------------------

#[test]
fn a_comparison_is_answered_by_both_ends_then_the_list_then_the_counts() {
    let (f, h) = fixture("cmp-order");
    let w = harness(&f.root);
    let events = w.compare(h.c1, h.c4);
    assert_eq!(kinds(&events), ["ends", "files", "final"]);

    let ends = ends(&events);
    let (oldest, newest) = (end(&ends.oldest), end(&ends.newest));
    assert_eq!(oldest.id, h.c1);
    assert_eq!(oldest.subject, "First commit wrapped line");
    let author = oldest.author.as_ref().unwrap();
    assert_eq!(author.name, "Test");
    assert!(author.time > 0);
    assert_eq!(oldest.third_parent, None);
    assert_eq!(newest.id, h.c4);
    assert_eq!(newest.subject, "Merge side");
    assert_eq!(newest.third_parent, None);

    // One diff from the root commit's tree to the merge's: what the root commit itself added
    // (a.txt, dir/b.txt) is not shown as added.
    assert_eq!(
        changes(final_list(&events)),
        [
            change("a.txt", ChangeStatus::Modified),
            change("dir/b.txt", ChangeStatus::Deleted),
            change("new.txt", ChangeStatus::Added),
            change("side.txt", ChangeStatus::Added),
        ]
    );
}

#[test]
fn the_order_given_is_the_order_compared_and_a_merge_may_be_the_oldest() {
    let (f, h) = fixture("cmp-merge");
    let w = harness(&f.root);
    let events = w.compare(h.c4, h.c2);
    assert_eq!(kinds(&events), ["ends", "files", "final"]);
    assert_eq!(end(&ends(&events).oldest).id, h.c4);
    assert_eq!(
        changes(final_list(&events)),
        [change("side.txt", ChangeStatus::Deleted)]
    );
}

#[test]
fn two_commits_with_no_history_in_common_are_compared_tree_to_tree() {
    let (f, h) = fixture("cmp-unrelated");
    let w = harness(&f.root);
    let events = w.compare(h.u1, h.c2);
    assert_eq!(
        changes(final_list(&events)),
        [
            change("a.txt", ChangeStatus::Added),
            change("lone.txt", ChangeStatus::Deleted),
            change("new.txt", ChangeStatus::Added),
        ]
    );
}

#[test]
fn a_stash_compares_its_tracked_files_and_its_end_names_its_untracked_commit() {
    let (f, h) = fixture("cmp-stash");
    let w = harness(&f.root);
    let events = w.compare(h.c5, h.stashed_untracked);
    assert_eq!(
        changes(final_list(&events)),
        [change("a.txt", ChangeStatus::Modified)],
        "the untracked file is not in the stash commit's tree"
    );
    let newest = end(&ends(&events).newest);
    assert_eq!(newest.subject, "On main: with untracked");
    assert_eq!(
        newest.third_parent,
        Some(rev(&f.root, &format!("{}^3", newest.id.to_hex())))
    );

    let events = w.compare(h.c5, h.stashed);
    assert_eq!(end(&ends(&events).newest).third_parent, None);
    assert_eq!(
        changes(final_list(&events)),
        [change("new.txt", ChangeStatus::Modified)]
    );
    // A stash as the oldest end, another as the newest.
    let events = w.compare(h.stashed_untracked, h.stashed);
    assert_eq!(
        changes(final_list(&events)),
        [
            change("a.txt", ChangeStatus::Modified),
            change("new.txt", ChangeStatus::Modified),
        ]
    );
}

#[test]
fn the_same_tree_at_both_ends_is_no_differences_not_an_error() {
    let (f, h) = fixture("cmp-same");
    let w = harness(&f.root);
    let events = w.compare(h.c4, h.c5);
    assert_eq!(kinds(&events), ["ends", "no-differences"]);
    assert_eq!(end(&ends(&events).newest).subject, "Nothing");
    // The same commit twice.
    assert_eq!(kinds(&w.compare(h.c2, h.c2)), ["ends", "no-differences"]);
    assert!(w.quiet_for(200), "nothing follows");
}

#[test]
fn an_empty_diff_is_no_differences_even_when_an_end_could_not_be_read_as_a_commit() {
    let (f, h) = fixture("cmp-empty-diff");
    let tree = rev(&f.root, &format!("{}^{{tree}}", h.c4.to_hex()));
    let w = harness(&f.root);
    let events = w.compare(h.c4, tree);
    assert_eq!(kinds(&events), ["ends", "no-differences"]);
    assert!(ends(&events).newest.is_err(), "a tree is not a commit");
}

#[test]
fn an_unknown_end_is_reported_and_the_files_fail() {
    let (f, h) = fixture("cmp-unknown");
    let w = harness(&f.root);
    let unknown = ObjectId::from_hex(&"d".repeat(40)).unwrap();
    let events = w.compare(h.c1, unknown);
    assert_eq!(kinds(&events), ["ends", "files-error"]);
    let ends = ends(&events);
    assert_eq!(end(&ends.oldest).id, h.c1);
    assert!(ends.newest.is_err());
}

#[test]
fn a_repository_that_cannot_be_opened_fails_both_ends_and_the_files() {
    let w = harness_with(|| {
        Err(Error::NotARepository {
            path: PathBuf::from("nowhere"),
        })
    });
    let a = ObjectId::from_hex(&"a".repeat(40)).unwrap();
    let b = ObjectId::from_hex(&"b".repeat(40)).unwrap();
    let events = w.compare(a, b);
    assert_eq!(kinds(&events), ["ends", "files-error"]);
    let ends = ends(&events);
    assert!(matches!(ends.oldest, Err(Error::NotARepository { .. })));
    assert!(matches!(ends.newest, Err(Error::NotARepository { .. })));
}

// ---- scripted: what runs, the cache, superseding ---------------------------------------------

struct Scripted {
    _f: Fixture,
    bin: PathBuf,
    repo_dir: PathBuf,
    program: PathBuf,
}

fn scripted(label: &str, mode: &str) -> (Scripted, History) {
    let (f, h) = fixture(label);
    let bin = f.dir.path().join("bin");
    let program = load_support::install_fake(&bin, mode, b"");
    let repo_dir = f.root.clone();
    (
        Scripted {
            _f: f,
            bin,
            repo_dir,
            program,
        },
        h,
    )
}

impl Scripted {
    fn harness(&self) -> Harness {
        let (program, repo_dir) = (self.program.clone(), self.repo_dir.clone());
        harness_with(move || Git::at(&program).unwrap().open(&repo_dir))
    }

    fn set_mode(&self, mode: &str) {
        std::fs::write(self.bin.join("mode.txt"), mode).unwrap();
    }

    fn diff_tree_runs(&self) -> usize {
        std::fs::read_to_string(self.bin.join("runs.txt"))
            .unwrap_or_default()
            .lines()
            .filter(|l| l.contains("diff-tree") && l.contains("--raw"))
            .count()
    }
}

#[test]
fn the_same_tree_at_both_ends_starts_no_diff() {
    let (s, h) = scripted("cmp-same-runs", "pass");
    let w = s.harness();
    assert_eq!(kinds(&w.compare(h.c4, h.c5)), ["ends", "no-differences"]);
    assert_eq!(s.diff_tree_runs(), 0);
}

#[test]
fn comparing_again_runs_no_git_and_a_comparison_never_answers_for_a_commit() {
    let (s, h) = scripted("cmp-cache", "pass");
    let w = s.harness();
    let first = w.compare(h.c1, h.c2);
    assert_eq!(kinds(&first), ["ends", "files", "final"]);
    assert_eq!(s.diff_tree_runs(), 1);

    let again = w.compare(h.c1, h.c2);
    assert_eq!(kinds(&again), ["ends", "final"], "complete at once");
    assert_eq!(s.diff_tree_runs(), 1, "no new run");
    assert_eq!(changes(final_list(&first)), changes(final_list(&again)));
    let (DetailsReply::Ends(a), DetailsReply::Ends(b)) = (&first[0].reply, &again[0].reply) else {
        unreachable!()
    };
    assert_eq!(end(&a.newest), end(&b.newest));

    // The commit c2 against its parent c1 lists the same files, but it is another question: it
    // is answered with the commit, not with two ends.
    w.worker.request(DetailsRequest {
        commit: h.c2,
        first_parent: Some(h.c1),
    });
    assert_eq!(kinds(&w.until_done()), ["commit", "files", "final"]);
    // And the other way round: the commit's answer does not answer the comparison.
    let compared = w.compare(h.c1, h.c2);
    assert_eq!(kinds(&compared)[0], "ends");
}

#[test]
fn a_request_for_a_commit_supersedes_a_comparison_in_progress_and_the_other_way_round() {
    let (s, h) = scripted("cmp-supersede", "replay-hang");
    let w = s.harness();
    let old = w.worker.request_compare(CompareRequest {
        oldest: h.c1,
        newest: h.c2,
    });
    wait_for_file(&s.bin.join("heartbeat"));
    s.set_mode("pass");
    let new = w.worker.request(DetailsRequest {
        commit: h.c4,
        first_parent: Some(h.c2),
    });
    let events = w.until_done();
    let (old_events, new_events): (Vec<_>, Vec<_>) =
        events.into_iter().partition(|e| e.generation == old);
    assert!(
        old_events
            .iter()
            .all(|e| matches!(e.reply, DetailsReply::Ends(_))),
        "only the ends of the comparison may have come before it was superseded"
    );
    assert!(new_events.iter().all(|e| e.generation == new));
    assert_eq!(kinds(&new_events), ["commit", "files", "final"]);
    assert!(
        heartbeat_stops(&s.bin.join("heartbeat")),
        "the comparison's run was killed"
    );

    let _ = std::fs::remove_file(s.bin.join("heartbeat"));
    s.set_mode("replay-hang");
    let old = w.worker.request(DetailsRequest {
        commit: h.c2,
        first_parent: Some(h.c1),
    });
    wait_for_file(&s.bin.join("heartbeat"));
    s.set_mode("pass");
    w.worker.request_compare(CompareRequest {
        oldest: h.c1,
        newest: h.c4,
    });
    let events = w.until_done();
    let (old_events, new_events): (Vec<_>, Vec<_>) =
        events.into_iter().partition(|e| e.generation == old);
    assert!(
        old_events
            .iter()
            .all(|e| matches!(e.reply, DetailsReply::Commit(_)))
    );
    assert_eq!(kinds(&new_events), ["ends", "files", "final"]);
    assert!(heartbeat_stops(&s.bin.join("heartbeat")));
}

// ---- the blobs of a comparison's files -------------------------------------------------------

/// The blob `revision:path` names, `None` when the commit has no such path.
fn blob_at(root: &Path, revision: &str, path: &str) -> Option<ObjectId> {
    let out = std::process::Command::new(system_git())
        .current_dir(root)
        .args([
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{revision}:{path}"),
        ])
        .output()
        .expect("git runs");
    out.status
        .success()
        .then(|| ObjectId::from_hex(String::from_utf8_lossy(&out.stdout).trim()).unwrap())
}

/// The diff view opens a file of a comparison from the blobs of the list: the oldest end's blob
/// on the old side and the newest end's on the new side, for a modified, an added, a deleted, a
/// renamed and a binary file, across commits in between that also touched them.
#[test]
fn every_file_of_a_comparison_goes_from_the_oldest_ends_blob_to_the_newest_ends() {
    let dir = TempDir::new("cmp-blobs");
    let root = dir.path().join("repo");
    std::fs::create_dir_all(&root).unwrap();
    git(&root, ["init", "-q"]);
    let long: String = (1..=40)
        .map(|i| format!("line {i} of the moved file\n"))
        .collect();
    write(&root, "kept.txt", "one\n");
    write(&root, "gone.txt", "bye\n");
    write(&root, "old name.txt", &long);
    std::fs::write(root.join("picture.bin"), [0u8, 1, 2, 0, 255, 0, 7]).unwrap();
    git(&root, ["add", "-A"]);
    git(&root, ["commit", "-q", "-m", "Oldest"]);
    let oldest = rev(&root, "HEAD");
    // A commit in between touches every file once more.
    write(&root, "kept.txt", "one\ntwo\n");
    std::fs::write(root.join("picture.bin"), [0u8, 9, 9, 0, 255, 0]).unwrap();
    git(&root, ["commit", "-q", "-a", "-m", "Between"]);
    write(&root, "kept.txt", "one\ntwo\nthree\n");
    std::fs::remove_file(root.join("gone.txt")).unwrap();
    std::fs::remove_file(root.join("old name.txt")).unwrap();
    write(&root, "new name.txt", &format!("{long}one more line\n"));
    write(&root, "added.txt", "fresh\n");
    std::fs::write(root.join("picture.bin"), [0u8, 3, 3, 0, 255, 0, 1, 1]).unwrap();
    git(&root, ["add", "-A"]);
    git(&root, ["commit", "-q", "-m", "Newest"]);
    let newest = rev(&root, "HEAD");

    let events = harness(&root).compare(oldest, newest);
    let listing = final_list(&events);
    let mut seen = Vec::new();
    for file in listing.files().iter() {
        let path = String::from_utf8_lossy(file.path()).into_owned();
        let old_path = file
            .old_path()
            .map(|p| String::from_utf8_lossy(p).into_owned())
            .unwrap_or_else(|| path.clone());
        assert_eq!(
            file.old_blob(),
            blob_at(&root, oldest.to_hex().as_str(), &old_path),
            "the old side of {path} is the oldest end's"
        );
        assert_eq!(
            file.new_blob(),
            blob_at(&root, newest.to_hex().as_str(), &path),
            "the new side of {path} is the newest end's"
        );
        if path == "picture.bin" {
            assert_eq!(file.line_counts(), gitmedussa_core::LineCounts::Binary);
        }
        seen.push((path, old_path, file.status()));
    }
    let row = |p: &str, o: &str, s| (p.to_string(), o.to_string(), s);
    seen.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        seen,
        [
            row("added.txt", "added.txt", ChangeStatus::Added),
            row("gone.txt", "gone.txt", ChangeStatus::Deleted),
            row("kept.txt", "kept.txt", ChangeStatus::Modified),
            row("new name.txt", "old name.txt", ChangeStatus::Renamed),
            row("picture.bin", "picture.bin", ChangeStatus::Modified),
        ]
    );
}
