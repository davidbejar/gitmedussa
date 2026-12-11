//! Times the commit search on a table of many commits, and on the plain way of doing it.
//!
//! ```text
//! cargo run --release -p gitmedussa-core --example search-timing -- \
//!     [rows | repository folder] [runs]
//! ```
//!
//! With a number (100,000 by default) it builds a synthetic table of that many commits, in
//! batches of 4,096 after a first one of 64, as the loader makes them: subjects of about 35 bytes,
//! a few hundred authors (some with non-ASCII names) and ids that look like hashes. With a folder
//! it loads that repository (for example the `synthetic-100k` one made by `gitmedussa-testrepo`)
//! and times the same queries there.
//!
//! For each query it prints the best and the median of `runs` (7 by default) whole searches,
//! first with the biggest slices, then in 512-row steps through `advance_within` as a view would
//! drive it, and then a naive per-row way (`commit(row)` and an ASCII windowed compare per field,
//! no folding of non-ASCII) on the same table. The test `contiguous_scan_against_a_commit_per_row`
//! in `store/search.rs` compares with the same matcher instead. After that it prints the time of
//! one slice (mean and worst) for several slice sizes, and the memory of the results. Run it alone on the machine: the figures are wall clock.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use gitmedussa_core::{
    start_load, CommitBatchBuilder, CommitRows, CommitSearch, CommitStore, CommitTable, CommitView,
    LoadEvent, LoadOptions, ObjectId,
};

const WORDS: [&str; 24] = [
    "Fix",
    "Add",
    "Update",
    "Remove",
    "Refactor",
    "Merge",
    "Bump",
    "Improve",
    "parser",
    "graph",
    "layout",
    "diff",
    "branch",
    "commit",
    "panel",
    "search",
    "cache",
    "loader",
    "view",
    "tests",
    "docs",
    "build",
    "crash",
    "regression",
];

const AUTHORS: [(&str, &str); 6] = [
    ("Ada Lovelace", "ada@example.com"),
    ("Zoë Müller", "zoe.mueller@example.org"),
    ("Иван Петров", "ivan@example.ru"),
    ("Grace Hopper", "grace@navy.example"),
    ("林 太郎", "taro@example.jp"),
    ("Linus T", "linus@example.net"),
];

fn synthetic(rows: u32) -> CommitTable {
    let mut table = CommitTable::new();
    let mut builder = CommitBatchBuilder::new();
    let mut x: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    let mut in_batch = 0;
    let mut size = 64;
    for i in 0..rows {
        let r = next();
        let mut id = [0u8; 20];
        id[..8].copy_from_slice(&next().to_be_bytes());
        id[8..16].copy_from_slice(&next().to_be_bytes());
        let (base, email) = AUTHORS[(r % 6) as usize];
        let name = format!("{base} {}", (r >> 8) % 60);
        let w = |k: u32| WORDS[((r >> k) % 24) as usize];
        let subject = if i % 1000 == 7 {
            format!("{} the {} rarezz {}", w(3), w(11), w(17))
        } else {
            format!("{} {} in the {} {}", w(3), w(11), w(17), w(23))
        };
        builder.push(CommitView {
            id: ObjectId::from_bytes(id),
            parents: &[],
            author_name: &name,
            author_email: email,
            author_time: 0,
            author_utc_offset_minutes: 0,
            subject: &subject,
        });
        in_batch += 1;
        if in_batch == size || i + 1 == rows {
            table.append(builder.take_batch());
            in_batch = 0;
            size = 4096;
        }
    }
    table
}

fn load(folder: &Path) -> CommitTable {
    let (tx, rx) = mpsc::channel();
    let handle = start_load(folder, LoadOptions::default(), move |event| {
        tx.send(event).is_ok()
    })
    .expect("start the load");
    let mut table = CommitTable::new();
    while let Ok(event) = rx.recv() {
        match event {
            LoadEvent::Commits(batch) => {
                table.append(batch);
            }
            LoadEvent::RefsKnown(refs) => table.set_refs(refs),
            LoadEvent::Finished { .. } => break,
            LoadEvent::Failed(e) => panic!("load failed: {e}"),
            _ => {}
        }
    }
    handle.join();
    table
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn best_and_median(mut times: Vec<Duration>) -> (f64, f64) {
    times.sort();
    (ms(times[0]), ms(times[times.len() / 2]))
}

/// A naive way: one `commit(row)` per row and an ASCII case-insensitive test on each field.
fn plain(table: &CommitTable, query: &str) -> u32 {
    let q = query.to_ascii_lowercase();
    let q = q.as_bytes();
    let hex = (4..=40).contains(&q.len()) && q.iter().all(u8::is_ascii_hexdigit);
    let has = |s: &str| {
        s.len() >= q.len()
            && s.as_bytes()
                .windows(q.len())
                .any(|w| w.eq_ignore_ascii_case(q))
    };
    let mut n = 0;
    for row in 0..table.row_count() {
        let Some(c) = table.commit(row) else { continue };
        if has(c.subject)
            || has(c.author_name)
            || has(c.author_email)
            || (hex
                && c.id
                    .to_hex()
                    .as_str()
                    .starts_with(&query.to_ascii_lowercase()))
        {
            n += 1;
        }
    }
    n
}

fn main() {
    let mut args = std::env::args().skip(1);
    let source = args.next().unwrap_or_else(|| "100000".into());
    let runs: usize = args.next().and_then(|n| n.parse().ok()).unwrap_or(7);
    let table = match source.parse::<u32>() {
        Ok(rows) => synthetic(rows),
        Err(_) => load(&PathBuf::from(&source)),
    };
    let rows = table.row_count();
    println!(
        "{rows} rows, {} authors, store {:.1} MB",
        table.author_count(),
        table.heap_bytes() as f64 / 1e6
    );
    // A hash prefix of a real commit, 7 digits.
    let hash = table
        .commit(rows / 2)
        .map(|c| c.id.short_hex(7).as_str().to_string())
        .unwrap_or_default();
    let queries: [(&str, &str); 8] = [
        ("rare", "rarezz"),
        ("common", "e"),
        ("word", "parser"),
        ("author", "grace hopper"),
        ("no match", "qqqjjjxxx"),
        ("hash", &hash),
        ("non-ASCII rare", "zoë müller 7"),
        ("non-ASCII common", "ö"),
    ];
    println!(
        "\n{:<17} {:>9} | {:>16} | {:>16} | {:>16}",
        "query", "matches", "one slice ms", "512-row steps ms", "naive per-row ms"
    );
    println!(
        "{:<17} {:>9} | {:>7} {:>8} | {:>7} {:>8} | {:>7} {:>8}",
        "", "", "best", "median", "best", "median", "best", "median"
    );
    for (label, query) in queries {
        let mut whole = Vec::new();
        let mut stepped = Vec::new();
        let mut naive = Vec::new();
        let mut matches = 0;
        for _ in 0..runs {
            let mut search = CommitSearch::new();
            let started = Instant::now();
            search.set_query(query);
            search.advance(&table, usize::MAX);
            // `advance` stops at 32 KB of text a call: go on until caught up.
            while !search.is_caught_up(&table) {
                search.advance(&table, usize::MAX);
            }
            whole.push(started.elapsed());
            matches = search.match_count();
            let mut search = CommitSearch::new();
            let started = Instant::now();
            search.set_query(query);
            while !search.is_caught_up(&table) {
                search.advance_within(&table, Duration::ZERO);
            }
            stepped.push(started.elapsed());
            assert_eq!(search.match_count(), matches);
            let started = Instant::now();
            let n = plain(&table, query);
            naive.push(started.elapsed());
            // The plain way has no non-ASCII folding: only compare on ASCII queries.
            if query.is_ascii() {
                assert_eq!(n, matches, "{query}");
            }
        }
        let (a, b) = best_and_median(whole);
        let (c, d) = best_and_median(stepped);
        let (e, f) = best_and_median(naive);
        println!(
            "{label:<17} {matches:>9} | {a:>7.3} {b:>8.3} | {c:>7.3} {d:>8.3} | {e:>7.3} {f:>8.3}"
        );
    }
    println!(
        "\nOne call of `advance(table, n)`: mean and worst time over a whole search (microseconds)"
    );
    println!(
        "{:<17} {:>6} {:>10} {:>10} {:>9}",
        "query", "rows", "mean us", "worst us", "calls"
    );
    for (label, query) in queries {
        for n in [256usize, 512, 1024, 4096] {
            let mut worst = Duration::ZERO;
            let mut total = Duration::ZERO;
            let mut calls = 0u32;
            for _ in 0..3 {
                let mut search = CommitSearch::new();
                search.set_query(query);
                while !search.is_caught_up(&table) {
                    let started = Instant::now();
                    search.advance(&table, n);
                    let took = started.elapsed();
                    worst = worst.max(took);
                    total += took;
                    calls += 1;
                }
            }
            println!(
                "{label:<17} {n:>6} {:>10.1} {:>10.1} {:>9}",
                total.as_secs_f64() * 1e6 / f64::from(calls),
                worst.as_secs_f64() * 1e6,
                calls / 3
            );
        }
    }
    let mut search = CommitSearch::new();
    search.set_query("e");
    while !search.is_caught_up(&table) {
        search.advance_within(&table, Duration::from_millis(1));
    }
    println!(
        "\nresults for a query that matches {} of {rows} rows: {} bytes allocated",
        search.match_count(),
        search.heap_bytes()
    );
    let started = Instant::now();
    let mut sink = 0u64;
    for row in 0..rows {
        sink += u64::from(search.is_match(row));
    }
    println!(
        "is_match over every row: {:.3} ms ({sink} hits); next_match 10,000 steps: {:.3} ms",
        ms(started.elapsed()),
        {
            let started = Instant::now();
            let mut at = 0;
            for _ in 0..10_000 {
                at = search.next_match(at).unwrap_or(0);
            }
            std::hint::black_box(at);
            ms(started.elapsed())
        }
    );
}
