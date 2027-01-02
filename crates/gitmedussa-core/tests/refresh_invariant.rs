//! The invariant of the automatic refresh: once the repository is quiet, the refreshed view
//! equals what a fresh open shows. Each fixture opens a real repository, changes it, refreshes
//! the way the window does (a history load consumed by [`HistoryCheck`]), and compares the rows,
//! their parents and fields, the labels, the lanes and the refs with a fresh load.
mod load_support;
mod support;

use std::path::Path;
use std::sync::mpsc::Receiver;

use gitmedussa_core::refresh::{HistoryCheck, Step};
use gitmedussa_core::*;
use gitmedussa_testrepo::make_small_repo;
use load_support::start;
use support::*;

/// What the view holds of one load: the store, the lanes and the stashes. The store's refs are
/// the listed refs plus one label per stash, as the window's session sets them.
struct Graph {
    store: CommitTable,
    layout: LaneLayout,
    listed: Vec<GitRef>,
    stashes: Vec<Stash>,
}

impl Graph {
    fn new() -> Graph {
        Graph {
            store: CommitTable::new(),
            layout: LaneLayout::new(),
            listed: Vec::new(),
            stashes: Vec::new(),
        }
    }

    /// Applies one event as the graph view's session does. True at the last event.
    fn apply(&mut self, event: LoadEvent<CommitBatch>) -> bool {
        match event {
            LoadEvent::Opened(_) => false,
            LoadEvent::StashesKnown(stashes) => {
                self.stashes = stashes;
                self.label();
                false
            }
            LoadEvent::Commits(batch) => {
                for row in self.store.append(batch) {
                    let c = self.store.commit(row).unwrap();
                    self.layout.push_commit(c.id, c.parents);
                }
                false
            }
            LoadEvent::RefsKnown(refs) => {
                self.listed = refs;
                self.label();
                false
            }
            LoadEvent::Finished {
                stashes_unresolved, ..
            } => {
                assert!(
                    !stashes_unresolved,
                    "a load of these fixtures resolves its stashes"
                );
                true
            }
            LoadEvent::Failed(e) => panic!("load failed: {e}"),
        }
    }

    /// Sets the store's refs: the listed ones and a `stash@{n}` label per stash.
    fn label(&mut self) {
        let mut refs = self.listed.clone();
        refs.extend(self.stashes.iter().map(|s| GitRef {
            kind: RefKind::Stash,
            name: format!("stash@{{{}}}", s.index),
            target: s.id,
            is_checked_out: false,
        }));
        self.store.set_refs(refs);
    }

    /// Applies the events of `rx` to the last.
    fn drain(&mut self, rx: &Receiver<LoadEvent<CommitBatch>>) {
        while !self.apply(next(rx)) {}
    }
}

/// The options of every load here: a stash wait no busy machine reaches, so each load resolves
/// its stashes and a fresh open is the view to compare with. (A load past its wait is the
/// refresh's `Retry`, tested on its own.)
fn options() -> LoadOptions {
    LoadOptions {
        stash_wait: std::time::Duration::from_secs(120),
        ..LoadOptions::default()
    }
}

fn next(rx: &Receiver<LoadEvent<CommitBatch>>) -> LoadEvent<CommitBatch> {
    rx.recv_timeout(std::time::Duration::from_secs(60))
        .expect("the load goes on")
}

/// A fresh open of `repo`.
fn open(repo: &Path) -> Graph {
    let (handle, rx) = start(repo, options());
    let mut g = Graph::new();
    g.drain(&rx);
    handle.join();
    g
}

/// How a refresh's history load ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Took {
    Labels,
    Rebuilt,
    Restarted,
}

/// Refreshes `shown` as the window does, and says how.
fn refresh(repo: &Path, shown: &mut Graph) -> Took {
    let (handle, rx) = start(repo, options());
    // As the product does for a comparison: small batches, full ones again once it rebuilds.
    handle.set_compare_batches(true);
    let mut check = HistoryCheck::new();
    let took = loop {
        match check.feed(&shown.store, next(&rx)) {
            Step::Continue => {}
            Step::Same { refs, stashes } => {
                shown.apply(LoadEvent::StashesKnown(stashes));
                shown.apply(LoadEvent::RefsKnown(refs));
                break Took::Labels;
            }
            Step::Rebuild {
                first,
                refs,
                stashes,
            } => {
                handle.set_compare_batches(false);
                let mut fresh = Graph::new();
                if let Some(stashes) = stashes {
                    fresh.apply(LoadEvent::StashesKnown(stashes));
                }
                if let Some(refs) = refs {
                    fresh.apply(LoadEvent::RefsKnown(refs));
                }
                fresh.apply(LoadEvent::Commits(first));
                fresh.drain(&rx);
                *shown = fresh;
                break Took::Rebuilt;
            }
            Step::Restart => {
                handle.cancel();
                *shown = open(repo);
                break Took::Restarted;
            }
            Step::Retry => panic!("no fixture leaves its stashes unresolved"),
            Step::Failed(e) => panic!("the refresh failed: {e}"),
        }
    };
    handle.join();
    took
}

/// Panics with the first difference between `a` and `b`.
fn assert_same_view(a: &mut Graph, b: &mut Graph, what: &str) {
    assert_eq!(a.store.row_count(), b.store.row_count(), "{what}: rows");
    for row in 0..a.store.row_count() {
        assert_eq!(
            a.store.commit(row),
            b.store.commit(row),
            "{what}: row {row}"
        );
        assert_eq!(
            a.store.labels(row),
            b.store.labels(row),
            "{what}: labels of row {row}"
        );
    }
    let mut refs_a = a.store.refs().to_vec();
    let mut refs_b = b.store.refs().to_vec();
    for refs in [&mut refs_a, &mut refs_b] {
        refs.sort_by(|x, y| (x.kind, &x.name).cmp(&(y.kind, &y.name)));
    }
    assert_eq!(refs_a, refs_b, "{what}: refs");
    assert_eq!(a.stashes, b.stashes, "{what}: stashes");
    let n = a.store.row_count();
    let (mut wa, mut wb) = (RowWindow::new(), RowWindow::new());
    a.layout.fill_window(0..n, &mut wa);
    b.layout.fill_window(0..n, &mut wb);
    for i in 0..n as usize {
        assert_eq!(wa.get(i), wb.get(i), "{what}: lanes of row {i}");
    }
}

/// A generated repository, long enough for a comparison to be cut into several small batches
/// (see `COMPARE_BATCH`), with a topic branch, a tag and a remote-tracking branch.
fn fixture(dir: &TempDir) -> std::path::PathBuf {
    let repo = dir.path().join("repo");
    make_small_repo(&repo, 1700, 11).unwrap();
    git(&repo, ["config", "core.hooksPath", "/dev/null"]);
    git(&repo, ["branch", "-f", "topic", "HEAD~5"]);
    git(&repo, ["update-ref", "refs/remotes/origin/main", "HEAD~2"]);
    git(
        &repo,
        [
            "config",
            "remote.origin.url",
            "https://example.invalid/r.git",
        ],
    );
    repo
}

fn commit(repo: &Path, message: &str) {
    git(repo, ["commit", "-q", "--allow-empty", "-m", message]);
}

/// A commit object on `parent`, dated `date`, made without moving any ref.
fn commit_tree(repo: &Path, parent: &str, date: &str, message: &str) -> String {
    let tree = git(repo, ["rev-parse", &format!("{parent}^{{tree}}")]);
    git_dated(
        repo,
        date,
        &["commit-tree", &tree, "-p", parent, "-m", message],
    )
}

/// Runs `git` in `repo` with every new commit dated `date`.
fn git_dated(repo: &Path, date: &str, args: &[&str]) -> String {
    let mut cmd = std::process::Command::new(system_git());
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().to_ascii_uppercase().starts_with("GIT_") {
            cmd.env_remove(k);
        }
    }
    let out = cmd
        .current_dir(repo)
        .env("GIT_AUTHOR_NAME", "T")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "T")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .env("GIT_AUTHOR_DATE", date)
        .env("GIT_COMMITTER_DATE", date)
        .args(["-c", "maintenance.auto=false", "-c", "gc.auto=0"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

/// Opens a fixture, applies `change`, refreshes and checks the invariant. Returns how the
/// refresh went.
fn case(label: &str, setup: impl FnOnce(&Path), change: impl FnOnce(&Path)) -> Took {
    let dir = TempDir::new(label);
    let repo = fixture(&dir);
    setup(&repo);
    let mut shown = open(&repo);
    change(&repo);
    let took = refresh(&repo, &mut shown);
    assert_same_view(&mut shown, &mut open(&repo), label);
    eprintln!("refresh invariant: {label}: {took:?}");
    took
}

fn nothing(_: &Path) {}

#[test]
fn nothing_changed_changes_only_the_labels() {
    assert_eq!(case("nothing", nothing, nothing), Took::Labels);
}

#[test]
fn a_branch_created_or_moved_onto_loaded_commits_changes_only_the_labels() {
    let took = case("branch-created", nothing, |r| {
        git(r, ["branch", "new-one", "HEAD~7"]);
        git(r, ["update-ref", "refs/remotes/origin/main", "HEAD"]);
    });
    assert_eq!(took, Took::Labels);
}

#[test]
fn a_checkout_changes_only_the_labels() {
    let checkout = case("checkout", nothing, |r| {
        git(r, ["checkout", "-q", "topic"]);
    });
    assert_eq!(checkout, Took::Labels);
    let detached = case("detached", nothing, |r| {
        git(r, ["checkout", "-q", "--detach", "HEAD~3"]);
    });
    assert_eq!(detached, Took::Labels);
}

#[test]
fn a_commit_on_the_current_branch_rebuilds_from_the_same_load() {
    assert_eq!(case("commit", nothing, |r| commit(r, "new")), Took::Rebuilt);
}

#[test]
fn an_amend_and_a_rebase_are_refreshed_exactly() {
    case("amend", nothing, |r| {
        git(
            r,
            ["commit", "-q", "--amend", "--allow-empty", "-m", "amended"],
        );
    });
    case(
        "rebase",
        |r| {
            git(r, ["checkout", "-q", "-b", "zz-topic", "HEAD~4"]);
            commit(r, "t1");
            commit(r, "t2");
            git(r, ["checkout", "-q", "-"]);
            commit(r, "main moves");
        },
        |r| {
            git(r, ["rebase", "-q", "HEAD", "zz-topic"]);
        },
    );
}

#[test]
fn a_fetch_dated_in_the_past_is_refreshed_exactly() {
    case("fetch-past", nothing, |r| {
        let c = commit_tree(r, "HEAD~2", "2001-01-01T00:00:00Z", "fetched");
        git(r, ["update-ref", "refs/remotes/origin/main", &c]);
    });
}

#[test]
fn a_ref_moved_back_drops_the_rows_only_it_reached() {
    let took = case(
        "reset",
        |r| {
            for i in 0..3 {
                commit(r, &format!("w{i}"));
            }
        },
        |r| {
            git(r, ["reset", "-q", "--hard", "HEAD~3"]);
        },
    );
    assert_ne!(took, Took::Labels);
}

#[test]
fn a_deleted_branch_drops_the_rows_only_it_reached() {
    let took = case(
        "deleted",
        |r| {
            git(r, ["checkout", "-q", "-b", "gone", "HEAD~6"]);
            commit(r, "only on gone");
            git(r, ["checkout", "-q", "-"]);
        },
        |r| {
            git(r, ["branch", "-q", "-D", "gone"]);
        },
    );
    assert_ne!(took, Took::Labels);
}

#[test]
fn a_difference_deep_in_the_history_restarts_the_load() {
    let took = case(
        "deep-deleted",
        |r| {
            let all = git(r, ["rev-list", "--date-order", "--all"]);
            let deep = all.lines().nth(200).expect("a deep commit").to_string();
            let old = commit_tree(r, &deep, "2000-01-01T00:00:00Z", "old and alone");
            git(r, ["branch", "old-alone", &old]);
        },
        |r| {
            git(r, ["branch", "-q", "-D", "old-alone"]);
        },
    );
    assert_eq!(took, Took::Restarted);
}

#[test]
fn tips_of_the_same_time_listed_in_another_order_are_refreshed_exactly() {
    let took = case(
        "tied-tips",
        |r| {
            let date = "2030-01-01T00:00:00Z";
            let a = commit_tree(r, "HEAD~10", date, "tie a");
            let b = commit_tree(r, "HEAD~20", date, "tie b");
            git(r, ["branch", "m-tie-a", &a]);
            git(r, ["branch", "m-tie-b", &b]);
        },
        |r| {
            git(r, ["branch", "a-first", "m-tie-b"]);
        },
    );
    eprintln!("tied tips took {took:?}");
}

#[test]
fn replace_refs_shallow_and_grafts_are_refreshed_exactly() {
    for (label, change) in [
        (
            "replace",
            (|r: &Path| {
                let c = commit_tree(r, "HEAD~8", "2002-02-02T00:00:00Z", "replacement");
                git(r, ["replace", "HEAD~3", &c]);
            }) as fn(&Path),
        ),
        ("shallow", |r: &Path| {
            let at = git(r, ["rev-parse", "HEAD~12"]);
            std::fs::write(r.join(".git/shallow"), format!("{at}\n")).unwrap();
        }),
        ("grafts", |r: &Path| {
            let at = git(r, ["rev-parse", "HEAD~9"]);
            std::fs::create_dir_all(r.join(".git/info")).unwrap();
            std::fs::write(r.join(".git/info/grafts"), format!("{at}\n")).unwrap();
        }),
    ] {
        let took = case(label, nothing, change);
        assert_ne!(took, Took::Labels, "{label} changes the history");
    }
}

#[test]
fn a_config_only_change_and_a_tag_of_a_tag_are_refreshed_exactly() {
    case("remote-renamed", nothing, |r| {
        git(r, ["remote", "rename", "origin", "upstream"]);
    });
    case("tag-of-tag", nothing, |r| {
        git(r, ["tag", "-a", "-m", "inner", "inner", "HEAD~4"]);
        git(r, ["tag", "-a", "-m", "outer", "outer", "inner"]);
    });
}

/// A stash of a change to the first file, dated `date`.
fn stash_dated(repo: &Path, message: &str, date: &str) {
    let file = git(repo, ["ls-files"]).lines().next().unwrap().to_string();
    let path = repo.join(&file);
    let mut text = std::fs::read(&path).unwrap();
    text.extend_from_slice(message.as_bytes());
    std::fs::write(&path, text).unwrap();
    git_dated(repo, date, &["stash", "push", "-q", "-m", message]);
}

/// Changes the first tracked file and stashes the change (and an untracked file with `-u`).
fn stash(repo: &Path, message: &str, untracked: bool) {
    let file = git(repo, ["ls-files"]).lines().next().unwrap().to_string();
    let path = repo.join(&file);
    let mut text = std::fs::read(&path).unwrap();
    text.extend_from_slice(message.as_bytes());
    std::fs::write(&path, text).unwrap();
    let mut args = vec!["stash", "push", "-q", "-m", message];
    if untracked {
        std::fs::write(repo.join("untracked.txt"), message).unwrap();
        args.push("-u");
    }
    git(repo, args);
}

#[test]
fn a_stash_made_dropped_or_popped_is_refreshed_exactly() {
    let made = case("stash-made", nothing, |r| stash(r, "first", false));
    assert_ne!(made, Took::Labels, "a stash is a new row");
    case("stash-made-untracked", nothing, |r| {
        stash(r, "with new", true)
    });
    case(
        "stash-made-on-another",
        |r| stash(r, "older", false),
        |r| stash(r, "newer", true),
    );
    let dropped = case(
        "stash-dropped",
        |r| {
            stash(r, "older", false);
            stash(r, "newer", false);
        },
        |r| {
            git(r, ["stash", "drop", "-q", "stash@{1}"]);
        },
    );
    assert_ne!(dropped, Took::Labels, "the dropped stash's row is gone");
    case(
        "stash-popped",
        |r| stash(r, "kept", true),
        |r| {
            git(r, ["stash", "pop", "-q"]);
        },
    );
    case(
        "stash-cleared",
        |r| {
            stash(r, "one", false);
            stash(r, "two", false);
        },
        |r| {
            git(r, ["stash", "clear"]);
        },
    );
}

#[test]
fn stashes_renumbered_or_renamed_with_the_same_rows_are_refreshed_exactly() {
    // Drop the older stash and store it again: it becomes stash@{0}, the rows stay the same.
    let reorder = case(
        "stash-reorder",
        |r| {
            stash_dated(r, "older", "2030-01-01T10:00:00Z");
            stash_dated(r, "newer", "2030-01-01T11:00:00Z");
        },
        |r| {
            let id = git(r, ["rev-parse", "stash@{1}"]);
            git(r, ["stash", "drop", "-q", "stash@{1}"]);
            git(r, ["stash", "store", "-m", "older", &id]);
        },
    );
    assert_eq!(reorder, Took::Labels, "the same rows, in the same order");
    // The same stash stored again under another message.
    let message = case(
        "stash-message",
        |r| stash(r, "first words", false),
        |r| {
            let id = git(r, ["rev-parse", "stash@{0}"]);
            git(r, ["stash", "drop", "-q"]);
            git(r, ["stash", "store", "-m", "other words", &id]);
        },
    );
    assert_eq!(message, Took::Labels, "the same rows");
}

#[test]
fn a_change_made_while_the_first_load_runs_is_caught_by_the_next_refresh() {
    let dir = TempDir::new("during-load");
    let repo = fixture(&dir);
    // The fake git holds the ref listing back until the test releases it, which it does once
    // the change is made: the change lands after the log has walked the old tips and before the
    // refs are listed, so the graph's refs are newer than its rows. (The listing once waited
    // 1.5 s, which a busy machine's commit could take longer than.)
    let program = install_fake_git(
        &dir.path().join("proxy"),
        &format!("proxy\n{}\nrefs-until-released\n", system_git().display()),
    );
    warm_up(&program);
    let release = program.with_file_name("release-refs");
    let options = LoadOptions {
        git: Some(program),
        ..options()
    };
    let (handle, rx) = start(&repo, options);
    let mut shown = Graph::new();
    let mut new_tip = None;
    loop {
        let event = next(&rx);
        if new_tip.is_none() && matches!(event, LoadEvent::Commits(_)) {
            commit(&repo, "made during the load");
            git(&repo, ["branch", "-f", "topic", "HEAD"]);
            new_tip = Some(git(&repo, ["rev-parse", "HEAD"]));
            std::fs::write(&release, b"x").unwrap();
        }
        if let LoadEvent::RefsKnown(refs) = &event {
            let tip = new_tip.as_deref().expect("the change came before the refs");
            assert!(
                refs.iter()
                    .any(|r| r.name == "topic" && r.target.to_string() == tip),
                "the listing has the change: it landed during the load"
            );
        }
        if shown.apply(event) {
            break;
        }
    }
    handle.join();
    let new_row = (0..shown.store.row_count())
        .any(|row| Some(shown.store.commit(row).unwrap().id.to_string()) == new_tip);
    assert!(!new_row, "the log walked the old tips");
    let took = refresh(&repo, &mut shown);
    assert_ne!(took, Took::Labels, "the rows were stale");
    assert_same_view(&mut shown, &mut open(&repo), "during-load");
}
