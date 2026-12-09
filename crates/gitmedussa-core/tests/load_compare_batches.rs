//! A load that is only compared with the rows shown (a refresh's history check) is cut into
//! smaller batches than one that fills a store, and shows the same rows.
mod load_support;
mod support;

use std::path::Path;
use std::sync::mpsc;

use gitmedussa_core::*;
use gitmedussa_testrepo::make_small_repo;
use load_support::*;
use support::*;

/// What a gated load sent: the batch sizes and the ids of the rows, top to bottom.
struct Seen {
    sizes: Vec<usize>,
    ids: Vec<ObjectId>,
}

/// Runs a load of `repo` with the loader held back after `Opened` until `before_reading` has run
/// on the handle, so the change it makes is in place before any history is read.
fn gated(repo: &Path, before_reading: impl FnOnce(&LoadHandle)) -> Seen {
    let (tx, rx) = mpsc::channel();
    let (go_tx, go_rx) = mpsc::channel::<()>();
    let handle = start_load(repo, LoadOptions::default(), move |event| {
        if matches!(event, LoadEvent::Opened(_)) {
            // On the loader's thread, before the history is read.
            let _ = go_rx.recv();
        }
        tx.send(event).is_ok()
    })
    .expect("start thread");
    before_reading(&handle);
    go_tx.send(()).expect("the loader waits");
    let mut table = CommitTable::new();
    let mut sizes = Vec::new();
    loop {
        match rx.recv_timeout(WAIT).expect("an event") {
            LoadEvent::Commits(batch) => {
                sizes.push(batch.len());
                table.append(batch);
            }
            LoadEvent::Finished { .. } => break,
            LoadEvent::Failed(error) => panic!("load failed: {error}"),
            _ => {}
        }
    }
    let ids = (0..table.row_count())
        .map(|row| table.commit(row).expect("a row").id)
        .collect();
    Seen { sizes, ids }
}

fn history(name: &str, commits: u32) -> (TempDir, std::path::PathBuf) {
    let dir = TempDir::new(name);
    let repo = dir.path().join("repo");
    make_small_repo(&repo, commits, 5).expect("a repository");
    (dir, repo)
}

#[test]
fn a_comparison_load_cuts_its_batches_small_and_shows_the_same_rows() {
    let (_dir, repo) = history("compare-batches", 2600);
    let full = gated(&repo, |_| {});
    let compare = gated(&repo, |handle| handle.set_compare_batches(true));
    assert_eq!(compare.ids, full.ids);
    assert_eq!(compare.ids.len(), 2600);
    assert!(
        compare.sizes.iter().all(|&n| n <= COMPARE_BATCH),
        "{:?}",
        compare.sizes
    );
    assert!(compare.sizes.len() >= 5, "{:?}", compare.sizes);
}

#[test]
fn the_batch_size_goes_back_to_the_one_the_load_started_with() {
    let (_dir, repo) = history("compare-back", 20);
    let (tx, _rx) = mpsc::channel();
    let handle = start_load(
        &repo,
        LoadOptions {
            batch: 4000,
            ..LoadOptions::default()
        },
        move |event| tx.send(event).is_ok(),
    )
    .expect("start thread");
    assert_eq!(handle.batch_limit(), 4000);
    handle.set_compare_batches(true);
    assert_eq!(handle.batch_limit(), COMPARE_BATCH);
    handle.set_compare_batches(false);
    assert_eq!(handle.batch_limit(), 4000);
}

#[test]
fn a_load_started_with_smaller_batches_is_never_made_bigger() {
    let (_dir, repo) = history("compare-never-bigger", 20);
    let (tx, _rx) = mpsc::channel();
    let handle = start_load(
        &repo,
        LoadOptions {
            batch: 50,
            ..LoadOptions::default()
        },
        move |event| tx.send(event).is_ok(),
    )
    .expect("start thread");
    handle.set_compare_batches(true);
    assert_eq!(handle.batch_limit(), 50);
    handle.set_compare_batches(false);
    assert_eq!(handle.batch_limit(), 50);
}
