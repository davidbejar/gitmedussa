//! The invariant of the loader with stashes, as `assert_invariant` (in `stash_repos`) states and
//! checks it for every repository below, each loaded twice, with and without the stash record:
//!
//! 1. every row of the load without the record is a row of the load with it, with the same parents;
//! 2. the load with the record never fails where the other succeeds, and has no row whose parent
//!    is not a row unless the other has it too;
//! 3. the rows are in exactly the order of a filter-free `git log --date-order` from the same
//!    starts, with some rows left out and none moved. That order is Git's, not the order of the
//!    load without the record: a stash dated before its base moves unrelated rows, as it does in
//!    `git log`.
//!
//! Hiding a commit and changing a row's parents may only happen to a commit no ref names (`HEAD`
//! included) and no row has as a parent, and only when the refs are known and can be used.
mod load_support;
mod stash_repos;
mod support;

use std::path::{Path, PathBuf};

use gitmedussa_core::*;
use load_support::*;
use stash_repos::*;
use support::*;

fn parents_of(l: &Load, id: ObjectId) -> Option<Vec<ObjectId>> {
    rows(l)
        .into_iter()
        .find(|(row, _)| *row == id)
        .map(|(_, parents)| parents)
}

fn is_row(l: &Load, id: ObjectId) -> bool {
    parents_of(l, id).is_some()
}

fn stash_count(l: &Load) -> usize {
    l.stashes().map_or(0, Vec::len)
}

/// A fake `git` that runs the real one and does what its directives say.
fn proxy(dir: &TempDir, directives: &str) -> PathBuf {
    let program = install_fake_git(
        &dir.path().join("proxy"),
        &format!("proxy\n{}\n{directives}\n", system_git().display()),
    );
    // The first start of a new program can fail or be slow on some systems: not the load's.
    warm_up(&program);
    program
}

fn with_git(git: PathBuf, wait: std::time::Duration) -> LoadOptions {
    LoadOptions {
        git: Some(git),
        stash_wait: wait,
        ..LoadOptions::default()
    }
}

/// Every fixture of the real repositories: loaded with and without the stash record.
fn check(what: &str, root: &Path) -> (Load, Load) {
    let loads = assert_invariant(what, root, patient());
    // An ordinary load, timely refs, decides everything: it never says it left stashes
    // unresolved, whatever the repository holds.
    assert_eq!(loads.0.stashes_unresolved(), Some(false), "{what}");
    assert_eq!(loads.1.stashes_unresolved(), Some(false), "{what}: without");
    loads
}

// ---- repositories made with `git stash` ---------------------------------------------------------

#[test]
fn a_single_stash() {
    let dir = TempDir::new("inv-one");
    let root = one_stash(&dir);
    let stash = rev(&root, "stash@{0}");
    let (with, without) = check("one stash", &root);
    assert_eq!((with.total(), without.total()), (Some(3), Some(2)));
    assert_eq!(parents_of(&with, stash), Some(vec![rev(&root, "HEAD")]));
    assert_eq!(stash_count(&with), 1);
}

#[test]
fn stashes_with_untracked_files_and_a_kept_index() {
    let dir = TempDir::new("inv-helpers");
    let root = stashes_with_helpers(&dir);
    let (with, _) = check("helpers", &root);
    assert_eq!(with.total(), Some(4));
    assert_eq!(stash_count(&with), 2);
    for spec in ["stash@{0}^2", "stash@{1}^2", "stash@{1}^3"] {
        assert!(!is_row(&with, rev(&root, spec)), "{spec} is a row");
    }
}

#[test]
fn a_hundred_stashes_with_untracked_files() {
    let dir = TempDir::new("inv-hundred");
    let root = hundred_with_untracked(&dir);
    let (with, _) = check("a hundred stashes", &root);
    assert_eq!(with.total(), Some(102));
    assert_eq!(stash_count(&with), 100);
}

#[test]
fn a_stash_on_a_commit_no_branch_reaches() {
    let dir = TempDir::new("inv-lost");
    let root = stash_on_a_lost_commit(&dir);
    let stash = rev(&root, "stash@{0}");
    let (with, _) = check("a lost base", &root);
    assert_eq!(with.total(), Some(4));
    assert_eq!(
        parents_of(&with, stash),
        Some(vec![rev(&root, "stash@{0}^1")])
    );
}

#[test]
fn a_branch_and_a_tag_on_the_helpers_keep_them_as_rows() {
    let dir = TempDir::new("inv-refs-on-helpers");
    let root = refs_on_helpers(&dir);
    let (with, _) = check("refs on helpers", &root);
    assert_eq!(with.total(), Some(5));
    assert!(is_row(&with, rev(&root, "stash@{0}^2")));
    assert!(is_row(&with, rev(&root, "stash@{0}^3")));
    assert_eq!(
        parents_of(&with, rev(&root, "stash@{0}")),
        Some(vec![rev(&root, "HEAD")])
    );
}

#[test]
fn a_commit_on_a_helper_keeps_the_helper_as_a_row() {
    let dir = TempDir::new("inv-commit-on-helper");
    let root = commit_on_a_helper(&dir);
    let (with, _) = check("a commit on a helper", &root);
    assert_eq!(with.total(), Some(5));
    assert!(is_row(&with, rev(&root, "stash@{0}^2")));
    assert_eq!(stash_count(&with), 1);
}

#[test]
fn a_stash_on_a_helper_has_the_helper_as_its_parent_row() {
    let dir = TempDir::new("inv-stash-on-helper");
    let root = stash_on_a_helper(&dir);
    let newest = rev(&root, "stash@{0}");
    let (with, _) = check("a stash on a helper", &root);
    assert_eq!(with.total(), Some(5));
    assert_eq!(
        parents_of(&with, newest),
        Some(vec![rev(&root, "stash@{1}^2")])
    );
    assert_eq!(stash_count(&with), 2);
}

#[test]
fn a_detached_head_on_a_helper_keeps_it_as_a_row() {
    let dir = TempDir::new("inv-head-on-helper");
    let root = detached_head_on_a_helper(&dir);
    let (with, _) = check("a detached head on a helper", &root);
    assert_eq!(with.total(), Some(4));
    assert!(is_row(&with, rev(&root, "HEAD")));
}

/// Rule 1: a stash commit that a ref names is an ordinary commit, with all its parents.
#[test]
fn a_branch_on_the_stash_commit_makes_it_an_ordinary_commit_with_its_helper_shown() {
    let dir = TempDir::new("inv-branch-on-stash");
    let root = branch_on_the_stash_commit(&dir);
    let stash = rev(&root, "stash@{0}");
    let (with, _) = check("a branch on the stash commit", &root);
    assert_eq!(with.total(), Some(4), "{:?}", with.shape());
    assert_eq!(parents_of(&with, stash).map(|p| p.len()), Some(2));
    assert!(is_row(&with, rev(&root, "stash@{0}^2")));
    assert_eq!(stash_count(&with), 0);
}

#[test]
fn a_tag_of_a_tag_on_a_helper_keeps_the_helper_as_a_row() {
    let dir = TempDir::new("inv-tag-of-tag");
    let root = tag_of_a_tag_on_a_helper(&dir);
    let (with, _) = check("a tag of a tag", &root);
    assert_eq!(with.total(), Some(4));
    assert!(is_row(&with, rev(&root, "stash@{0}^2")));
}

// ---- the reviewers' repositories ----------------------------------------------------------------

#[test]
fn many_stashes_are_all_rows() {
    let dir = TempDir::new("inv-many");
    let root = many(&dir);
    let (with, _) = check("many", &root);
    assert_eq!(with.total(), Some(301));
    assert_eq!(stash_count(&with), 300);
}

/// A blob, a missing object and a tree in the reflog do not cost the one real stash.
#[test]
fn odd_lines_in_the_reflog_do_not_cost_the_real_stash() {
    let dir = TempDir::new("inv-odd");
    let root = odd(&dir);
    let (with, _) = check("odd", &root);
    assert_eq!(with.total(), Some(3), "{:?}", with.shape());
    assert_eq!(stash_count(&with), 1);
}

/// One id naming a missing object among healthy stashes costs only itself.
#[test]
fn one_missing_object_among_healthy_stashes_costs_only_itself() {
    let dir = TempDir::new("inv-missing");
    let root = one_missing_among_healthy(&dir);
    let (with, _) = check("one missing", &root);
    assert_eq!(with.total(), Some(7), "{:?}", with.shape());
    assert_eq!(stash_count(&with), 6);
}

#[test]
fn an_ordinary_merge_in_the_stash_reflog_hides_nothing() {
    let dir = TempDir::new("inv-hide");
    let root = hide(&dir);
    let (with, _) = check("hide", &root);
    assert_eq!(with.total(), Some(4));
    assert_eq!(stash_count(&with), 0);
}

/// Rule 1: the merge is named by a row below it (the commit after the merge), so it is no stash
/// whatever the reflog says, and the commit it merged is not hidden.
#[test]
fn a_merge_whose_branch_was_deleted_and_the_reflog_names_is_no_stash() {
    let dir = TempDir::new("inv-hide2");
    let root = hide2(&dir);
    let merge = rev(&root, "HEAD^");
    let (with, without) = check("hide2", &root);
    assert_eq!((with.total(), without.total()), (Some(4), Some(4)));
    assert_eq!(parents_of(&with, merge).map(|p| p.len()), Some(2));
    assert_eq!(stash_count(&with), 0);
}

/// Rule 1 against the order of the reflog: a merge that is the parent of the tip of main is in
/// the set, whether the reflog names it before or after the tip, so it is no stash and the
/// commit it merged is not hidden.
#[test]
fn a_merge_that_the_tip_of_main_has_as_a_parent_is_no_stash_in_either_order() {
    for inner_first in [true, false] {
        let dir = TempDir::new("inv-mm");
        let root = merge_of_merge(&dir, inner_first);
        let (with, without) = check(&format!("merge of merge, inner first {inner_first}"), &root);
        assert_eq!(with.total(), without.total(), "{:?}", with.shape());
        assert_eq!(stash_count(&with), 0, "inner first {inner_first}");
    }
}

/// Commits of one second that no one is the ancestor of: the load with the stashes may order
/// them differently from the load without (Git breaks the tie by what it walked first), and
/// nothing else may change.
#[test]
fn commits_of_one_second_may_swap_and_nothing_else_changes() {
    let dir = TempDir::new("inv-same-second");
    let root = same_second(&dir);
    let (with, without) = check("same second", &root);
    assert_eq!(with.total().unwrap(), without.total().unwrap() + 1);
    assert_eq!(stash_count(&with), 1);
}

/// Rule 7: a line that names a history no ref reaches shows that history as ordinary rows. That
/// shows more and hides nothing, and the real stash is still a stash.
#[test]
fn a_reflog_line_naming_an_unreachable_history_shows_it_as_ordinary_rows() {
    let dir = TempDir::new("inv-dangling");
    let root = dangling(&dir);
    let (with, without) = check("dangling", &root);
    assert_eq!(without.total(), Some(2));
    assert_eq!(with.total(), Some(123), "{:?}", with.shape());
    assert_eq!(stash_count(&with), 1);
}

#[test]
fn tags_on_helpers_keep_them_as_rows() {
    let dir = TempDir::new("inv-tagged");
    let root = tagged(&dir);
    let (with, _) = check("tagged", &root);
    assert_eq!(with.total(), Some(6));
    assert!(is_row(&with, rev(&root, "stash@{0}^2")));
    assert!(is_row(&with, rev(&root, "stash@{1}^2")));
}

/// A pipe where the reflog file should be: no stash rows, and nothing waits for a writer.
#[cfg(unix)]
#[test]
fn a_pipe_where_the_reflog_file_should_be_means_no_stash_rows() {
    let dir = TempDir::new("inv-fifo");
    let root = fifo(&dir);
    // After the bound a reader that is stuck on the pipe gets its end of file, so that a load
    // that hangs on it leaves no `git` behind.
    let pipe = root.join(".git/logs/refs/stash");
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(BOUND + 3));
        let _ = std::fs::OpenOptions::new().write(true).open(pipe);
    });
    let (with, without) = check("fifo", &root);
    assert_eq!(rows(&with), rows(&without));
    assert_eq!(stash_count(&with), 0);
}

/// `.git/logs` a link to a folder outside the git dir: nothing is read through it.
#[cfg(unix)]
#[test]
fn a_linked_logs_folder_is_not_read() {
    let dir = TempDir::new("inv-linkdir");
    let root = linkdir(&dir);
    let (with, without) = check("linkdir", &root);
    assert_eq!(rows(&with), rows(&without));
    assert_eq!(stash_count(&with), 0);
}

/// The link is not the first folder on the way.
#[cfg(unix)]
#[test]
fn a_linked_logs_refs_folder_is_not_read() {
    let dir = TempDir::new("inv-linked-refs");
    let root = linked_refs_folder(&dir);
    let (with, without) = check("linked logs/refs", &root);
    assert_eq!(rows(&with), rows(&without));
    assert_eq!(stash_count(&with), 0);
}

#[cfg(unix)]
#[test]
fn a_linked_reflog_file_is_not_read() {
    let dir = TempDir::new("inv-linkfile");
    let root = one_stash(&dir);
    let file = root.join(".git/logs/refs/stash");
    let elsewhere = dir.path().join("elsewhere");
    std::fs::rename(&file, &elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &file).unwrap();
    let (with, without) = check("linked file", &root);
    assert_eq!(rows(&with), rows(&without));
    assert_eq!(stash_count(&with), 0);
}

#[test]
fn a_folder_where_the_reflog_file_should_be_means_no_stash_rows() {
    let dir = TempDir::new("inv-folder");
    let root = one_stash(&dir);
    let file = root.join(".git/logs/refs/stash");
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    let (with, without) = check("folder", &root);
    assert_eq!(rows(&with), rows(&without));
    assert_eq!(stash_count(&with), 0);
}

#[test]
fn a_reflog_file_over_the_cap_means_no_stash_rows() {
    let dir = TempDir::new("inv-large");
    let root = one_stash(&dir);
    let file = root.join(".git/logs/refs/stash");
    let line = std::fs::read_to_string(&file).unwrap();
    // 17 MiB of the same line.
    std::fs::write(&file, line.repeat(17 * 1024 * 1024 / line.len() + 1)).unwrap();
    let (with, without) = check("large", &root);
    assert_eq!(rows(&with), rows(&without));
    assert_eq!(stash_count(&with), 0);
}

/// An empty or fake `reftable` folder in a repository of the files backend: Git says it is the
/// files format, and the reflog file is read as always.
#[test]
fn a_planted_reftable_folder_is_read_as_the_files_format() {
    let dir = TempDir::new("inv-reftable");
    let root = one_stash(&dir);
    std::fs::create_dir(root.join(".git").join("reftable")).unwrap();
    let (with, _) = check("reftable", &root);
    assert_eq!(stash_count(&with), 1);
}

/// The hold limit: 1,100 commits come between the stash and its helpers.
#[test]
fn a_stash_whose_helpers_are_further_away_than_the_hold_limit_is_no_stash() {
    let dir = TempDir::new("inv-long-way");
    let root = long_way_to_the_helpers(&dir);
    let (with, _) = check("the hold limit", &root);
    assert_eq!(with.total(), Some(1_103), "{:?}", with.shape());
    assert_eq!(stash_count(&with), 0);
}

// ---- the refs ------------------------------------------------------------------------------------

/// Rule 3: refs that come after the wait: nothing is hidden or rewritten, and no entry is a stash.
#[test]
fn refs_past_the_deadline_hide_and_rewrite_nothing() {
    let dir = TempDir::new("inv-refs-late");
    let root = one_stash(&dir);
    let stash = rev(&root, "stash@{0}");
    let options = with_git(
        proxy(&dir, "delay-refs 4000"),
        std::time::Duration::from_millis(150),
    );
    let (with, _) = assert_invariant("refs late", &root, options);
    assert_eq!(
        with.stashes_unresolved(),
        Some(true),
        "the end event says so"
    );
    assert_eq!(with.total(), Some(4), "{:?}", with.shape());
    assert_eq!(stash_count(&with), 0);
    assert_eq!(parents_of(&with, stash).map(|p| p.len()), Some(2));
    assert!(is_row(&with, rev(&root, "stash@{0}^2")));
}

/// Rule 3: an entry of the refs that could not be turned into a commit (a tag of a tag, as Git
/// 2.31 lists it) means the refs are not the tips the log walks: nothing is hidden or rewritten.
#[test]
fn refs_with_an_entry_that_is_no_commit_hide_and_rewrite_nothing() {
    let dir = TempDir::new("inv-refs-unresolved");
    let root = one_stash(&dir);
    let stash = rev(&root, "stash@{0}");
    let options = with_git(proxy(&dir, "refs-unresolved"), LONG_WAIT);
    let (with, _) = assert_invariant("refs unresolved", &root, options);
    assert_eq!(
        with.stashes_unresolved(),
        Some(true),
        "the end event says so"
    );
    assert_eq!(with.total(), Some(4), "{:?}", with.shape());
    assert_eq!(stash_count(&with), 0);
    assert_eq!(parents_of(&with, stash).map(|p| p.len()), Some(2));
}

/// Rule 3: refs that fail end the load with the error; no row was changed on the way.
#[test]
fn refs_that_fail_end_the_load_and_no_row_was_changed() {
    let dir = TempDir::new("inv-refs-fail");
    let root = one_stash(&dir);
    let stash = rev(&root, "stash@{0}");
    let l = load_bounded(
        &root,
        with_git(proxy(&dir, "fail-refs"), LONG_WAIT),
        "refs that fail",
    );
    assert!(l.failure().is_some(), "{:?}", l.shape());
    assert_eq!(
        l.stashes_unresolved(),
        None,
        "a failed load has no flag: it has no end event"
    );
    assert_eq!(stash_count(&l), 0);
    if let Some(parents) = parents_of(&l, stash) {
        assert_eq!(parents.len(), 2);
    }
}

/// Rule 3: the decision is made once. A slow ref listing that comes later in the same load does
/// not make a later entry a stash: of many stashes none is, or all are.
#[test]
fn a_late_ref_listing_is_all_or_nothing_for_many_stashes() {
    let dir = TempDir::new("inv-all-or-nothing");
    let root = one_commit_repo(&dir);
    many_stashes(&root, 3_000);
    let options = with_git(
        proxy(&dir, "delay-refs 400"),
        std::time::Duration::from_millis(150),
    );
    let (with, _) = assert_invariant("all or nothing", &root, options);
    assert_eq!(with.stashes_unresolved(), Some(true));
    // Nothing is hidden: every stash commit and every index commit is a row.
    assert_eq!(with.total(), Some(6_001));
    assert_eq!(stash_count(&with), 0, "{:?}", with.shape());
}

// ---- the runs -------------------------------------------------------------------------------------

/// What the recording fake `git` saw: the arguments of each run, in the order they started.
fn runs(dir: &TempDir) -> Vec<Vec<String>> {
    let text = std::fs::read_to_string(dir.path().join("proxy").join("record.txt")).unwrap();
    text.split("--run--\n")
        .skip(1)
        .map(|run| {
            run.split("--env--\n")
                .next()
                .unwrap()
                .lines()
                .map(str::to_string)
                .collect()
        })
        .collect()
}

/// What kind of run it was: only these are made for a load, and none of them is for the stashes.
fn kind(run: &[String]) -> &'static str {
    let has = |word: &str| run.iter().any(|a| a == word);
    if has("--branches") {
        "history"
    } else if has("--show-ref-format") {
        "format"
    } else if has("for-each-ref") {
        "refs"
    } else if has("rev-parse") {
        "open"
    } else if has("--version") {
        "version"
    } else {
        "other"
    }
}

/// Rules 4 and 5: the runs of a load are the check of `git`, the opening of the repository, the
/// history and the refs: none lists the stashes, none reads their helpers, and (as a run for a
/// stash would have been) none comes before the history that is not the opening.
fn assert_only_the_runs_of_a_load(dir: &TempDir) {
    let all = runs(dir);
    for run in &all {
        assert_ne!(kind(run), "other", "a run for something else: {run:?}");
        assert_ne!(kind(run), "format", "a format run: {run:?}");
        assert!(
            !run.iter().any(|a| a == "-g"),
            "a stash listing ran: {run:?}"
        );
    }
    let history = all.iter().filter(|run| kind(run) == "history").count();
    assert_eq!(history, 1, "{all:?}");
    let refs = all.iter().filter(|run| kind(run) == "refs").count();
    assert_eq!(refs, 1, "{all:?}");
    // Everything that starts before the history is the check and the opening.
    let first = all.iter().position(|run| kind(run) == "history").unwrap();
    for run in &all[..first] {
        assert!(
            matches!(kind(run), "open" | "version" | "refs"),
            "a run before the history: {run:?}"
        );
    }
}

/// Rules 4 and 5: no run lists the stashes for a repository with a reflog file, and none is made
/// for them before the history.
#[test]
fn no_run_lists_the_stashes_and_none_comes_before_the_history() {
    let dir = TempDir::new("inv-runs");
    let root = one_stash(&dir);
    let l = load_bounded(
        &root,
        with_git(proxy(&dir, "record"), LONG_WAIT),
        "recorded",
    );
    assert_eq!(stash_count(&l), 1);
    assert_only_the_runs_of_a_load(&dir);
}

/// An ordinary repository costs nothing for the reftable format: no format run, in a load
/// without stashes (whose history then has no `--stdin`), in a load with them, and in the
/// record a refresh reads.
#[test]
fn an_ordinary_repository_makes_no_format_run() {
    let dir = TempDir::new("inv-no-format");
    let root = one_commit_repo(&dir);
    let program = proxy(&dir, "record");
    let l = load_bounded(&root, with_git(program.clone(), LONG_WAIT), "no stashes");
    assert_eq!(stash_count(&l), 0);
    assert_only_the_runs_of_a_load(&dir);
    let history: Vec<Vec<String>> = runs(&dir)
        .into_iter()
        .filter(|run| kind(run) == "history")
        .collect();
    assert!(
        !history[0].iter().any(|a| a == "--stdin"),
        "{:?}",
        history[0]
    );
    let dir = TempDir::new("inv-no-format-stash");
    let root = one_stash(&dir);
    let program = proxy(&dir, "record");
    let l = load_bounded(&root, with_git(program.clone(), LONG_WAIT), "a stash");
    assert_eq!(stash_count(&l), 1);
    assert_only_the_runs_of_a_load(&dir);
    std::fs::remove_file(dir.path().join("proxy").join("record.txt")).unwrap();
    let repo = Git::start(Some(&program)).unwrap().open(&root).unwrap();
    assert_eq!(read_stash_record(&repo).map(|r| r.len()).ok(), Some(1));
    for run in runs(&dir) {
        assert!(
            matches!(kind(&run), "version" | "open"),
            "a run for the record: {run:?}"
        );
    }
}

/// Rule 5: a pipe, a link or a reftable folder cause no run before the history either.
#[cfg(unix)]
#[test]
fn a_reflog_file_that_cannot_be_read_causes_no_run_for_the_stashes() {
    let dir = TempDir::new("inv-no-fallback");
    let root = one_stash(&dir);
    let file = root.join(".git/logs/refs/stash");
    let elsewhere = dir.path().join("elsewhere");
    std::fs::rename(&file, &elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, &file).unwrap();
    let l = load_bounded(
        &root,
        with_git(proxy(&dir, "record"), LONG_WAIT),
        "recorded",
    );
    assert_eq!(stash_count(&l), 0);
    assert_only_the_runs_of_a_load(&dir);
}

// ---- reftable twins ----------------------------------------------------------------------------

/// Whether this Git can move a repository to the reftable format (`git refs migrate`, Git 2.46
/// and newer). Where it cannot, the reftable twins fail, unless `GITMEDUSSA_TEST_NO_REFTABLE=1`
/// says that is expected on this machine: then they print why they are skipped.
fn reftable_or_skip(what: &str) -> bool {
    let dir = TempDir::new("inv-reftable-probe");
    let root = one_commit_repo(&dir);
    if migrate_to_reftable(&root) {
        return true;
    }
    assert!(
        std::env::var_os("GITMEDUSSA_TEST_NO_REFTABLE").is_some_and(|v| v == "1"),
        "{what}: this Git cannot move a repository to the reftable format; set \
         GITMEDUSSA_TEST_NO_REFTABLE=1 to skip the reftable tests on this machine"
    );
    eprintln!("skipped: {what}: this Git cannot move a repository to the reftable format");
    false
}

/// Each fixture made with real stashes, moved to the reftable format: the invariant holds there
/// too, against a copy whose stashes Git deleted, and the load shows exactly the rows, parents,
/// order and stashes of the same repository in the files format, also with small batches.
#[test]
fn the_reftable_twins_keep_the_invariant_and_show_what_the_files_format_shows() {
    if !reftable_or_skip("the reftable twins") {
        return;
    }
    type Fixture = fn(&TempDir) -> PathBuf;
    let fixtures: [(&str, Fixture); 16] = [
        ("one stash", one_stash),
        ("helpers", stashes_with_helpers),
        ("a hundred stashes", hundred_with_untracked),
        ("a lost base", stash_on_a_lost_commit),
        ("refs on helpers", refs_on_helpers),
        ("a commit on a helper", commit_on_a_helper),
        ("a stash on a helper", stash_on_a_helper),
        ("a detached head on a helper", detached_head_on_a_helper),
        ("a branch on the stash commit", branch_on_the_stash_commit),
        ("a tag of a tag on a helper", tag_of_a_tag_on_a_helper),
        ("many", many),
        ("tagged", tagged),
        ("same second", same_second),
        ("an ordinary merge in the record", hide),
        ("a merge whose branch was deleted", hide2),
        ("a long way to the helpers", long_way_to_the_helpers),
    ];
    for (what, make) in fixtures {
        let dir = TempDir::new("inv-reftable-twin");
        let root = make(&dir);
        let (files, _) = check(what, &root);
        assert!(migrate_to_reftable(&root), "{what}: migrated");
        let twin = format!("{what}, reftable");
        let (reftable, without) = check(&twin, &root);
        assert_eq!(rows(&reftable), rows(&files), "{twin}: the rows");
        assert_eq!(reftable.stashes(), files.stashes(), "{twin}: the stashes");
        assert_eq!(stash_count(&without), 0, "{twin}: the copy has no stashes");
        // The waiting history with small batches, as a refresh's comparison load cuts them:
        // the same rows, order and stashes.
        let small = LoadOptions {
            first_batch: 5,
            batch: 7,
            ..patient()
        };
        let cut = load_bounded(&root, small, &twin);
        assert_eq!(rows(&cut), rows(&files), "{twin}, small batches: the rows");
        assert_eq!(cut.stashes(), files.stashes(), "{twin}, small batches");
        assert_eq!(
            cut.stashes_unresolved(),
            Some(false),
            "{twin}, small batches"
        );
    }
}

/// What kind of run a reftable load made: the runs of a load, the format and the stash list.
fn reftable_kind(run: &[String]) -> &'static str {
    let has = |word: &str| run.iter().any(|a| a == word);
    if has("-g") {
        "listing"
    } else {
        kind(run)
    }
}

/// Rules 4 and 5 for the reftable format: the runs are those of a load, one format run and one
/// stash list, and the history starts before both (`history-first` holds them until it has).
#[test]
fn a_reftable_load_lists_the_stashes_once_after_the_history_starts() {
    if !reftable_or_skip("the runs of a reftable load") {
        return;
    }
    let dir = TempDir::new("inv-reftable-runs");
    let root = stashes_with_helpers(&dir);
    assert!(migrate_to_reftable(&root));
    let l = load_bounded(
        &root,
        with_git(proxy(&dir, "record\nhistory-first"), LONG_WAIT),
        "recorded",
    );
    assert_eq!(stash_count(&l), 2);
    let all: Vec<&str> = runs(&dir).iter().map(|run| reftable_kind(run)).collect();
    assert!(!all.contains(&"other"), "{all:?}");
    for what in ["history", "refs", "format", "listing"] {
        assert_eq!(
            all.iter().filter(|k| **k == what).count(),
            1,
            "one {what}: {all:?}"
        );
    }
    let at = |what: &str| all.iter().position(|k| *k == what).unwrap();
    assert!(
        at("history") < at("format") && at("format") < at("listing"),
        "{all:?}"
    );
    for run in &all[..at("history")] {
        assert!(matches!(*run, "open" | "version" | "refs"), "{all:?}");
    }
}

/// What a stash announced by the loader says, against what `git stash list` and the object
/// store say: the id, the number, the message, the time and the three parents.
#[test]
fn the_announced_stashes_are_what_git_stash_list_says() {
    let dir = TempDir::new("inv-oracle");
    let root = stashes_with_helpers(&dir);
    let l = check("the oracle", &root).0;
    let announced = l.stashes().unwrap();
    let git = Git::at(system_git()).unwrap();
    let listed = list_stashes(&git.open(&root).unwrap()).unwrap();
    assert_eq!(announced, &listed);
}

/// A reflog entry made by hand: a commit with `parents` on the tree of `HEAD`, the only entry of
/// the stash reflog. Git never checks that the reflog holds stashes.
fn by_hand(root: &Path, parents: &[&str]) -> ObjectId {
    let mut args = vec!["commit-tree".to_string(), "HEAD^{tree}".to_string()];
    for parent in parents {
        args.push("-p".into());
        args.push((*parent).to_string());
    }
    args.extend(["-m".into(), "made by hand".into()]);
    let commit = rev(root, &git(root, args));
    plant_stash(root, commit, "WIP on main: by hand");
    commit
}

/// A stash has the stash shape: its index commit has the stash's base as its only parent, and its
/// untracked commit has no parent. Anything else in the reflog is not a stash, whatever it hides.
#[test]
fn an_entry_whose_helpers_do_not_have_the_stash_shape_is_no_stash() {
    let dir = TempDir::new("inv-shape");
    let root = base_repo(&dir);
    let (head, first) = (hex(rev(&root, "HEAD")), hex(rev(&root, "HEAD~1")));
    let wrong_index = git(
        &root,
        ["commit-tree", "HEAD^{tree}", "-p", &first, "-m", "index"],
    );
    let index = git(
        &root,
        ["commit-tree", "HEAD^{tree}", "-p", &head, "-m", "index"],
    );
    let untracked = git(&root, ["commit-tree", "HEAD^{tree}", "-m", "untracked"]);
    // Each variant is a repository of its own, loaded as the others are.
    let variants: [(&str, Vec<&str>, usize); 4] = [
        (
            "the index commit sits on another commit",
            vec![&head, &wrong_index],
            0,
        ),
        (
            "the index commit is the base's parent",
            vec![&head, &first],
            0,
        ),
        (
            "the untracked commit has a parent",
            vec![&head, &index, &wrong_index],
            0,
        ),
        ("the right shape", vec![&head, &index, &untracked], 1),
    ];
    for (what, parents, stashes) in variants {
        let copy = TempDir::new("inv-shape-copy");
        copy_without_the_stash(&root, &copy.path().join("repo"));
        let root = copy.path().join("repo");
        by_hand(&root, &parents);
        let (with, _) = assert_invariant(what, &root, patient());
        assert_eq!(stash_count(&with), stashes, "{what}");
    }
}

// ---- the history run with start ids: what `--ignore-missing --stdin` does and does not do ------

/// The option comes after `--branches --remotes --tags` in the run, and Git reads those first: a
/// ref that names a missing object still fails the load, exactly as it does without any stash
/// (the start ids add nothing to that, and the error is the one Git gives).
#[test]
fn a_ref_naming_a_missing_object_fails_the_load_with_or_without_stashes() {
    let dir = TempDir::new("inv-brokenref");
    let root = one_stash(&dir);
    std::fs::write(
        root.join(".git/refs/heads/broken"),
        format!("{}\n", "1".repeat(40)),
    )
    .unwrap();
    let with = load_bounded(&root, patient(), "broken ref with stashes");
    let scratch = TempDir::new("inv-brokenref-copy");
    let copy = scratch.path().join("copy");
    copy_without_the_stash(&root, &copy);
    let without = load_bounded(&copy, LoadOptions::default(), "broken ref without stashes");
    assert!(
        without.failure().is_some(),
        "Git fails on that ref by itself"
    );
    assert!(with.failure().is_some(), "{:?}", with.shape());
    assert_eq!(stash_count(&with), 0);
}

/// An unborn `HEAD` (a new orphan branch) with stashes on other branches: the start ids make the
/// run skip `HEAD` instead of failing on it, and the stash is a row.
#[test]
fn an_unborn_head_with_stashes_loads_and_shows_them() {
    let dir = TempDir::new("inv-unborn");
    let root = one_stash(&dir);
    git(&root, ["checkout", "-q", "--orphan", "fresh"]);
    let (with, _) = check("unborn head", &root);
    assert_eq!(stash_count(&with), 1);
}

// ---- the end event's flag ------------------------------------------------------------------------

/// A repository without stashes never says "unresolved", even when the refs are late or cannot
/// be resolved: nothing waited for them.
fn no_stashes_with(directives: &str) {
    let dir = TempDir::new("inv-flag-none");
    let root = base_repo(&dir);
    let options = with_git(
        proxy(&dir, directives),
        std::time::Duration::from_millis(150),
    );
    let l = load_bounded(&root, options, "no stashes");
    assert_eq!(
        l.stashes_unresolved(),
        Some(false),
        "{directives:?}: {:?} {:?}",
        l.shape(),
        l.failure()
    );
}

#[test]
fn a_repository_without_stashes_is_never_unresolved() {
    no_stashes_with("");
    let dir = TempDir::new("inv-flag-none-plain");
    let root = base_repo(&dir);
    let l = load_bounded(&root, patient(), "no stashes, the real git");
    assert_eq!(l.stashes_unresolved(), Some(false));
}

#[test]
fn a_repository_without_stashes_is_not_unresolved_when_its_refs_are_late() {
    no_stashes_with("delay-refs 4000");
}

#[test]
fn a_repository_without_stashes_is_not_unresolved_when_its_refs_cannot_be_resolved() {
    no_stashes_with("refs-unresolved");
}

/// Late refs with stashes that would have needed them: unresolved. Late refs when every entry
/// is no stash by its shape (an ordinary merge): the answer does not depend on the refs, so no.
#[test]
fn late_refs_only_matter_when_a_stash_needed_them() {
    let dir = TempDir::new("inv-flag-needed");
    let root = hide(&dir);
    let options = with_git(
        proxy(&dir, "delay-refs 4000"),
        std::time::Duration::from_millis(150),
    );
    let l = load_bounded(&root, options, "late refs, no shape");
    assert_eq!(l.stashes_unresolved(), Some(false), "{:?}", l.shape());
}

/// The log run again without the stashes (Git refused the starts) is a load that left them
/// unresolved.
#[test]
fn a_log_run_again_without_the_stashes_is_unresolved() {
    let dir = TempDir::new("inv-flag-retry");
    let root = one_stash(&dir);
    let options = with_git(proxy(&dir, "refuse-stdin"), LONG_WAIT);
    let l = load_bounded(&root, options, "refused starts");
    assert!(l.failure().is_none(), "{:?}", l.failure());
    assert_eq!(l.stashes_unresolved(), Some(true));
}

/// Two loads of an unchanged repository give the same rows, in the same order, when the flag is
/// false: nothing in a load depends on the timing of its threads or on batch sizes.
#[test]
fn two_loads_of_an_unchanged_repository_give_the_same_rows() {
    for (what, make) in [
        ("stashes", stashes_with_helpers as fn(&TempDir) -> PathBuf),
        ("tagged", tagged),
        ("refs on helpers", refs_on_helpers),
        ("same second", same_second),
        ("hundred", hundred_with_untracked),
    ] {
        let dir = TempDir::new("inv-determinism");
        let root = make(&dir);
        let first = load_bounded(&root, patient(), what);
        assert_eq!(first.stashes_unresolved(), Some(false), "{what}");
        for _ in 0..4 {
            let again = load_bounded(&root, patient(), what);
            assert_eq!(again.stashes_unresolved(), Some(false), "{what}");
            assert_eq!(rows(&again), rows(&first), "{what}");
            assert_eq!(again.stashes(), first.stashes(), "{what}");
        }
    }
}

// ---- the reviewer's attacks, rebuilt (r1 to r7) and the remote HEAD --------------------------------

/// r1: a stash dated before its base. Git puts the unrelated tip before the base, because the base
/// must wait for its new child; the filter moves nothing of what Git did, hides nothing.
#[test]
fn a_stash_dated_before_its_base_changes_only_what_git_changes() {
    let dir = TempDir::new("inv-skew");
    let root = skew(&dir);
    let (with, without) = check("skew", &root);
    // Nothing is hidden: the two loads have the same rows, plus the stash row.
    assert!(with.total() > without.total(), "{:?}", with.shape());
    assert_eq!(stash_count(&with), 1);
}

/// r2: `HEAD` at a tag object that names a helper. The head run says the tag object's id, the log
/// walks the commit: the load must not hide the helper on the strength of an id it cannot see.
#[test]
fn a_head_at_a_tag_object_of_a_helper_keeps_the_helper_as_a_row() {
    let dir = TempDir::new("inv-head-tag");
    let root = head_at_a_tag_object(&dir);
    let helper = rev(&root, "stash@{0}^2");
    let (with, _) = assert_invariant("head at a tag object", &root, patient());
    assert!(is_row(&with, helper), "{:?}", with.shape());
    // The label of `HEAD` is on the commit the log walks, not on the tag object.
    let on_the_helper = with
        .refs()
        .iter()
        .flat_map(|refs| refs.iter())
        .any(|r| r.kind == RefKind::Head && r.target == helper);
    assert!(on_the_helper, "{:?}", with.refs());
}

/// r3: a planted start whose parent object is missing, in a repository with a commit-graph.
#[test]
fn a_planted_start_with_a_missing_parent_and_a_commit_graph_breaks_nothing() {
    let dir = TempDir::new("inv-broken-graph");
    let root = broken_start(&dir, true);
    assert_invariant("broken start, commit-graph", &root, patient());
}

/// r4: the same without a commit-graph.
#[test]
fn a_planted_start_with_a_missing_parent_breaks_nothing() {
    let dir = TempDir::new("inv-broken");
    let root = broken_start(&dir, false);
    assert_invariant("broken start", &root, patient());
}

/// r5: a branch that points at a tag object of a helper.
#[test]
fn a_branch_at_a_tag_object_of_a_helper_keeps_the_helper_as_a_row() {
    let dir = TempDir::new("inv-branch-tag");
    let root = branch_at_a_tag_object(&dir);
    let helper = rev(&root, "stash@{0}^2");
    let (with, _) = assert_invariant("branch at a tag object", &root, patient());
    assert!(is_row(&with, helper), "{:?}", with.shape());
}

/// r6: `HEAD` symbolic to a tag of a helper.
#[test]
fn a_head_on_a_tag_of_a_helper_keeps_the_helper_as_a_row() {
    let dir = TempDir::new("inv-head-symtag");
    let root = head_on_a_tag(&dir);
    let helper = rev(&root, "stash@{0}^2");
    let (with, _) = assert_invariant("HEAD on a tag", &root, patient());
    assert!(is_row(&with, helper), "{:?}", with.shape());
}

/// r7: a remote-tracking branch on a child of a helper.
#[test]
fn a_remote_branch_on_a_child_of_a_helper_keeps_the_helper_as_a_row() {
    let dir = TempDir::new("inv-remote-child");
    let root = remote_child_of_a_helper(&dir);
    let helper = rev(&root, "stash@{0}^2");
    let (with, _) = check("remote child", &root);
    assert!(is_row(&with, helper), "{:?}", with.shape());
}

/// A remote's `HEAD` that is an ordinary ref on a helper: the log walks it (`--remotes`), so the
/// helper is a row. The listing leaves such a ref out of the labels, and must still count it.
#[test]
fn a_remote_head_that_is_not_symbolic_on_a_helper_keeps_the_helper_as_a_row() {
    let dir = TempDir::new("inv-remote-head");
    let root = remote_head_on_a_helper(&dir);
    let helper = rev(&root, "stash@{0}^2");
    let (with, _) = check("remote HEAD on a helper", &root);
    assert!(is_row(&with, helper), "{:?}", with.shape());
}

// ---- Git dying in a walk that began at the stashes --------------------------------------------

/// A walk from the stash commits that dies after rows were sent (Git 2.31 with a commit-graph and a
/// start whose parent is missing): the load goes on with the plain history, skipping the rows it
/// has sent, and says it left the stashes unresolved. Nothing is sent twice, nothing fails.
#[test]
fn a_walk_from_the_starts_that_dies_after_rows_goes_on_without_them() {
    let dir = TempDir::new("inv-dies");
    let root = one_stash(&dir);
    let options = with_git(proxy(&dir, "fail-starts-after-history"), LONG_WAIT);
    let l = load_bounded(&root, options, "a walk that dies");
    assert!(l.failure().is_none(), "{:?} {:?}", l.failure(), l.shape());
    assert_eq!(l.stashes_unresolved(), Some(true));
    let ids = l.row_ids();
    let unique: std::collections::HashSet<_> = ids.iter().collect();
    assert_eq!(unique.len(), ids.len(), "a row was sent twice");
    assert_closed(&l);
    // Every row of the plain history is there, and the stash row that was sent stays.
    let scratch = TempDir::new("inv-dies-copy");
    let copy = scratch.path().join("copy");
    copy_without_the_stash(&root, &copy);
    let plain = load_bounded(&copy, LoadOptions::default(), "plain");
    for (id, parents) in rows(&plain) {
        let mine = rows(&l).into_iter().find(|(other, _)| *other == id);
        assert_eq!(mine.map(|(_, p)| p), Some(parents), "{}", hex(id));
    }
    assert_eq!(stash_count(&l), 1, "the stash that was announced stays");
}

// ---- round 4: a start that is a real commit, and the seam of a walk that died -----------------

/// s3: main's tip M is a `--no-ff` merge of a one-commit branch X (deleted); the reflog names M
/// and X. X is a real commit of main's history: whatever the order of the record, it is a row,
/// and so is M with both parents.
#[test]
fn a_start_that_a_rejected_stash_has_as_a_parent_stays_a_row_in_either_order() {
    for x_first in [true, false] {
        let dir = TempDir::new("inv-second-parent");
        let root = merge_and_its_second_parent(&dir, x_first);
        let x = rev(&root, "HEAD^2");
        let (with, _) = check(&format!("s3, x first {x_first}"), &root);
        assert!(is_row(&with, x), "x first {x_first}: {:?}", with.shape());
    }
}

/// A walk from the stashes that dies after `records` records, then the run without them: the
/// load never fails, nothing is sent twice, and a row that is left with an open parent is not a
/// row of the load without the record.
fn the_walk_dies_after(records: usize, root: &Path, dir: &TempDir) -> (Load, Load) {
    let git = proxy(dir, &format!("cut-starts-after {records}"));
    let (with, without) = assert_invariant_with(
        &format!("cut after {records}"),
        root,
        with_git(git, LONG_WAIT),
        false,
    );
    let ids = with.row_ids();
    let unique: std::collections::HashSet<_> = ids.iter().collect();
    assert_eq!(unique.len(), ids.len(), "a row was sent twice");
    (with, without)
}

/// s1: a stash on a lost commit; the walk dies after the first, second, third, fourth record.
#[test]
fn a_walk_that_dies_at_any_record_leaves_every_real_row_and_no_open_parent_but_the_stash_ones() {
    for records in 1..=4 {
        let dir = TempDir::new("inv-seam-lost");
        let root = seam_lost(&dir);
        the_walk_dies_after(records, &root, &dir);
    }
}

/// s2: the same with `HEAD` unborn (`checkout --orphan`): the run without the starts must not
/// name `HEAD` either.
#[test]
fn a_walk_that_dies_with_an_unborn_head_goes_on_without_head() {
    let dir = TempDir::new("inv-seam-unborn");
    let root = seam_lost(&dir);
    git_at(&root, 6000, &["checkout", "-q", "--orphan", "fresh"]);
    let (with, _) = the_walk_dies_after(1, &root, &dir);
    assert!(with.failure().is_none(), "{:?}", with.failure());
}
