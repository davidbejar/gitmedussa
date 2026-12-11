//! The history source on real small repositories: the rows of a file that was added, changed,
//! renamed, copied and deleted, and for each row the two blobs the diff is asked for. The
//! expected blobs are what `git rev-parse <commit>:<path>` says.

use futures::channel::mpsc::unbounded;
use futures::executor::block_on;
use futures::StreamExt;
use gitmedussa::{real_source, HistoryChunk, HistoryMessage, HistorySides, SidesJob};
use gitmedussa_core::{FileLogRequest, FileLogStatus, ObjectId};
use std::path::{Path, PathBuf};

fn git_in(folder: &Path, args: &[&str]) -> String {
    let output = std::process::Command::new("git")
        .current_dir(folder)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.org"])
        .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

struct Repo {
    folder: PathBuf,
}

impl Repo {
    fn new(name: &str) -> Repo {
        let folder = std::env::temp_dir().join(format!(
            "gitmedussa-history-real-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        git_in(&folder, &["init", "-q", "-b", "main"]);
        Repo { folder }
    }

    fn write(&self, path: &str, text: &str) {
        std::fs::write(self.folder.join(path), text).unwrap();
    }

    fn commit(&self, message: &str) -> ObjectId {
        git_in(&self.folder, &["add", "-A"]);
        git_in(&self.folder, &["commit", "-q", "-m", message]);
        self.head()
    }

    fn head(&self) -> ObjectId {
        ObjectId::from_hex(&git_in(&self.folder, &["rev-parse", "HEAD"])).unwrap()
    }

    fn blob(&self, commit: ObjectId, path: &str) -> Option<ObjectId> {
        let output = std::process::Command::new("git")
            .current_dir(&self.folder)
            .args(["rev-parse", "--verify", "-q", &format!("{commit}:{path}")])
            .output()
            .unwrap();
        output
            .status
            .success()
            .then(|| ObjectId::from_hex(String::from_utf8(output.stdout).unwrap().trim()).unwrap())
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// Every row of the history of `path` from `start`, and what the sides job of each answered.
fn rows_with_sides(
    repo: &Repo,
    start: ObjectId,
    path: &str,
) -> Vec<(SidesJob, Result<HistorySides, String>)> {
    let mut source = real_source()(&repo.folder);
    let (out, mut inbox) = unbounded::<HistoryMessage>();
    source.start_log(
        FileLogRequest {
            start,
            path: path.as_bytes().to_vec(),
        },
        out.clone(),
    );
    let mut jobs = Vec::new();
    block_on(async {
        loop {
            match inbox.next().await.expect("the run ends with a message") {
                HistoryMessage::Rows(chunk) => jobs.extend(jobs_of(&chunk, jobs.len())),
                HistoryMessage::Ended(result) => {
                    result.expect("the log run succeeds");
                    break;
                }
                _ => {}
            }
        }
    });
    let mut answered = Vec::new();
    for job in jobs {
        source.start_sides(job.clone(), out.clone());
        let result = block_on(async {
            loop {
                if let HistoryMessage::Sides {
                    job: number,
                    result,
                } = inbox.next().await.expect("a sides answer")
                {
                    if number == job.job {
                        return result.map_err(|error| error.to_string());
                    }
                }
            }
        });
        answered.push((job, result));
    }
    source.stop();
    answered
}

fn jobs_of(chunk: &HistoryChunk, already: usize) -> Vec<SidesJob> {
    (0..chunk.len())
        .map(|ix| {
            let row = chunk.get(ix).unwrap();
            SidesJob {
                job: (already + ix + 1) as u64,
                commit: row.id(),
                parent: row.first_parent(),
                status: row.status(),
                path: row.path().to_vec(),
                old_path: row.old_path().map(<[u8]>::to_vec),
            }
        })
        .collect()
}

fn text(job: &SidesJob) -> String {
    String::from_utf8_lossy(&job.path).into_owned()
}

/// Checks every answered job against what Git says about the same commits.
fn check(repo: &Repo, answered: &[(SidesJob, Result<HistorySides, String>)]) {
    for (job, result) in answered {
        let sides = result
            .as_ref()
            .unwrap_or_else(|e| panic!("{}: {e}", text(job)));
        let path = text(job);
        let old_path = job
            .old_path
            .as_ref()
            .map(|p| String::from_utf8_lossy(p).into_owned())
            .unwrap_or_else(|| path.clone());
        let new = repo.blob(job.commit, &path);
        let old = job.parent.and_then(|parent| repo.blob(parent, &old_path));
        match job.status {
            FileLogStatus::Added => assert_eq!(sides.old, None, "an added file has no old side"),
            FileLogStatus::Deleted => assert_eq!(sides.new, None, "a deleted file has no new side"),
            _ => {}
        }
        assert_eq!(
            sides.new.map(|s| s.blob),
            new,
            "new side of {path} at {}",
            job.commit
        );
        assert_eq!(
            sides.old.map(|s| s.blob),
            old,
            "old side of {path} at {}",
            job.commit
        );
    }
}

#[test]
fn a_file_that_was_added_changed_and_renamed_has_the_right_sides_for_every_row() {
    let repo = Repo::new("rename");
    let body: String = (0..40).map(|n| format!("line {n} of the file\n")).collect();
    repo.write("a.txt", &body);
    repo.commit("Add");
    repo.write("a.txt", &body.replace("line 7 ", "line seven "));
    repo.commit("Change");
    git_in(&repo.folder, &["mv", "a.txt", "b.txt"]);
    repo.commit("Rename");
    repo.write("b.txt", &body.replace("line 7 ", "line SEVEN "));
    let head = repo.commit("Change again");
    let answered = rows_with_sides(&repo, head, "b.txt");
    let statuses: Vec<_> = answered.iter().map(|(job, _)| job.status).collect();
    assert_eq!(
        statuses,
        [
            FileLogStatus::Modified,
            FileLogStatus::Renamed,
            FileLogStatus::Modified,
            FileLogStatus::Added
        ]
    );
    let renamed = &answered[1].0;
    assert_eq!(renamed.old_path.as_deref(), Some(&b"a.txt"[..]));
    assert_eq!(renamed.path, b"b.txt");
    check(&repo, &answered);
}

#[test]
fn a_deleted_file_has_no_new_side() {
    let repo = Repo::new("delete");
    repo.write("a.txt", "one\n");
    repo.commit("Add");
    repo.write("other.txt", "x\n");
    repo.commit("Other");
    std::fs::remove_file(repo.folder.join("a.txt")).unwrap();
    let deleted = repo.commit("Delete");
    let answered = rows_with_sides(&repo, deleted, "a.txt");
    assert_eq!(answered[0].0.status, FileLogStatus::Deleted);
    check(&repo, &answered);
}

#[test]
fn a_copied_file_is_diffed_against_its_source() {
    let repo = Repo::new("copy");
    let body: String = (0..60).map(|n| format!("a line number {n}\n")).collect();
    repo.write("a.txt", &body);
    repo.commit("Add");
    repo.write("c.txt", &format!("{body}one more\n"));
    let copied = repo.commit("Copy");
    let answered = rows_with_sides(&repo, copied, "c.txt");
    let (job, _) = &answered[0];
    if job.status == FileLogStatus::Copied {
        assert_eq!(job.old_path.as_deref(), Some(&b"a.txt"[..]));
    }
    check(&repo, &answered);
}

#[test]
fn a_merge_row_is_diffed_against_its_first_parent() {
    let repo = Repo::new("merge");
    repo.write("a.txt", "base\n");
    repo.commit("Add");
    git_in(&repo.folder, &["checkout", "-q", "-b", "side"]);
    repo.write("a.txt", "side\n");
    let side = repo.commit("Side change");
    git_in(&repo.folder, &["checkout", "-q", "main"]);
    repo.write("b.txt", "main\n");
    repo.commit("Main change");
    git_in(
        &repo.folder,
        &[
            "merge", "-q", "--no-ff", "-X", "theirs", "side", "-m", "Merge",
        ],
    );
    let merge = repo.head();
    let answered = rows_with_sides(&repo, merge, "a.txt");
    let merge_row = answered
        .iter()
        .find(|(job, _)| job.commit == merge)
        .map(|(job, _)| job.clone());
    if let Some(job) = merge_row {
        assert_ne!(job.parent, Some(side), "the first parent is the main line");
    }
    check(&repo, &answered);
}
