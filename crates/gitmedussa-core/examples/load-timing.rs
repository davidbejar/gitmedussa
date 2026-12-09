//! Times a load of one repository, the way the window will see it.
//!
//! ```text
//! cargo run --release -p gitmedussa-core --example load-timing -- <repository folder> [runs]
//! ```
//!
//! For each run it starts the loader and prints, in milliseconds since the call: the `Opened`
//! event, the first batch (and how many rows it held), `RefsKnown`, and `Finished`; then the
//! commit count, the store's bytes (allocated), bytes per commit and the number of batches. With
//! several runs it ends with the median of each column. The sink only timestamps and sends, as the
//! view's will, and the events are appended to a store on this thread.

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use gitmedussa_core::{start_load, CommitRows, CommitStore, CommitTable, LoadEvent, LoadOptions};

#[derive(Default, Clone)]
struct Run {
    opened: f64,
    first_batch: f64,
    first_rows: usize,
    refs: f64,
    finished: f64,
    commits: u32,
    batches: usize,
    store_bytes: usize,
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn one(folder: &PathBuf) -> Result<Run, String> {
    let (tx, rx) = mpsc::channel();
    let started = Instant::now();
    let handle = start_load(folder, LoadOptions::default(), move |event| {
        tx.send((started.elapsed(), event)).is_ok()
    })
    .map_err(|e| e.to_string())?;
    let mut run = Run::default();
    let mut store = CommitTable::new();
    loop {
        let (at, event) = rx
            .recv()
            .map_err(|_| "the loader ended without a last event")?;
        match event {
            LoadEvent::Opened(_) => run.opened = ms(at),
            LoadEvent::Commits(batch) => {
                if run.batches == 0 {
                    run.first_batch = ms(at);
                    run.first_rows = batch.len();
                }
                run.batches += 1;
                store.append(batch);
            }
            LoadEvent::RefsKnown(refs) => {
                run.refs = ms(at);
                store.set_refs(refs);
            }
            LoadEvent::StashesKnown(_) => {}
            LoadEvent::Finished { total, .. } => {
                run.finished = ms(at);
                run.commits = total;
                break;
            }
            LoadEvent::Failed(e) => return Err(e.to_string()),
        }
    }
    handle.join();
    run.store_bytes = store.heap_bytes();
    if store.row_count() != run.commits {
        return Err("the store and the total disagree".into());
    }
    Ok(run)
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values.get(values.len() / 2).copied().unwrap_or(0.0)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(folder) = args.next().map(PathBuf::from) else {
        eprintln!("usage: load-timing <repository folder> [runs]");
        std::process::exit(2);
    };
    let runs: usize = args.next().and_then(|n| n.parse().ok()).unwrap_or(1);
    println!(
        "{:>9} {:>11} {:>6} {:>9} {:>9} {:>8} {:>8} {:>11} {:>7}",
        "opened",
        "first_batch",
        "rows",
        "refs",
        "finished",
        "commits",
        "batches",
        "store_bytes",
        "B/commit"
    );
    let mut all = Vec::new();
    for _ in 0..runs {
        match one(&folder) {
            Ok(r) => {
                let per = r.store_bytes as f64 / f64::from(r.commits.max(1));
                println!(
                    "{:>9.1} {:>11.1} {:>6} {:>9.1} {:>9.1} {:>8} {:>8} {:>11} {:>7.1}",
                    r.opened,
                    r.first_batch,
                    r.first_rows,
                    r.refs,
                    r.finished,
                    r.commits,
                    r.batches,
                    r.store_bytes,
                    per
                );
                all.push(r);
            }
            Err(e) => {
                eprintln!("load failed: {e}");
                std::process::exit(1);
            }
        }
    }
    if all.len() > 1 {
        let col = |f: fn(&Run) -> f64| median(all.iter().map(f).collect());
        println!(
            "{:>9.1} {:>11.1} {:>6} {:>9.1} {:>9.1}   (median of {})",
            col(|r| r.opened),
            col(|r| r.first_batch),
            all[0].first_rows,
            col(|r| r.refs),
            col(|r| r.finished),
            all.len()
        );
    }
}
