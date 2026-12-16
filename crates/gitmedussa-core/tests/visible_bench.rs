//! The index of shown rows on the benchmark's synthetic history (100,000 commits, about 400
//! branches alive at once). Ignored by default; run it in release mode on a quiet machine:
//!
//! ```sh
//! cargo test -p gitmedussa-core --release --test visible_bench -- --ignored --nocapture
//! ```
//!
//! For several shares of hidden branches it prints the time to make the index (the best of
//! seven), the time to lay out the shown rows again, and the memory both hold. It asserts nothing
//! about time.
mod common;

use std::time::{Duration, Instant};

use common::hidden::{hide_some, table_of, tip_refs};
use common::{generate, Rng, Shape};
use gitmedussa_core::{
    CommitRows, CommitStore, GraphLayout, HiddenRefs, LaneLayout, ShownRows, VisibleRows,
};

fn best<T>(runs: usize, mut f: impl FnMut() -> T) -> (Duration, T) {
    let mut best = Duration::MAX;
    let mut out = None;
    for _ in 0..runs {
        let start = Instant::now();
        let value = f();
        best = best.min(start.elapsed());
        out = Some(value);
    }
    (best, out.expect("one run"))
}

#[test]
#[ignore = "a benchmark: run in release with --ignored --nocapture"]
fn the_index_at_100_000_commits() {
    let history = generate(42, Shape::large());
    let mut rng = Rng::new(42);
    let refs = tip_refs(&history, 200, &mut rng);
    let mut table = table_of(&history, 4096);
    table.set_refs(refs.clone());
    let branches = refs.iter().filter(|r| HiddenRefs::can_hide(r)).count();
    println!(
        "{} commits, {} refs ({branches} branches), table {} KB",
        table.row_count(),
        refs.len(),
        table.heap_bytes() / 1024
    );
    let mut solo = HiddenRefs::new();
    solo.solo(&refs, &refs[0]);
    let cases = [
        ("one branch", {
            let mut h = HiddenRefs::new();
            h.insert(&refs[1]);
            h
        }),
        ("10 % of branches", hide_some(&refs, 100, &mut rng)),
        ("50 % of branches", hide_some(&refs, 500, &mut rng)),
        ("90 % of branches", hide_some(&refs, 900, &mut rng)),
        ("solo the checked-out branch", solo),
    ];
    for (name, hidden) in cases {
        let (made, index) = best(7, || VisibleRows::build(&table, &hidden));
        let rows = ShownRows::new(&table, Some(&index));
        let (laid, layout) = best(7, || {
            let mut layout = LaneLayout::new();
            for k in 0..rows.row_count() {
                if let Some(c) = rows.commit(k) {
                    layout.push_commit(c.id, c.parents);
                }
            }
            layout
        });
        let memory = layout.memory();
        println!(
            "{name:28} hidden {:4}: shown {:6} rows; index {:5.2} ms, {:4} KB; layout of the shown rows {:5.2} ms, {:4} KB, {} lanes",
            hidden.len(),
            index.len(),
            made.as_secs_f64() * 1e3,
            index.heap_bytes() / 1024,
            laid.as_secs_f64() * 1e3,
            (memory.persistent + memory.working) / 1024,
            layout.max_width(),
        );
    }
}
