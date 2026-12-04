//! The lane layout allocates nothing per commit in the steady state and nothing per window once
//! warm. The allocator (`counting/mod.rs`) counts per thread, so the test harness and any other
//! test cannot add to the count.
mod common;

mod counting;

use common::{generate, push_all, Rng, Shape};
use counting::allocations;
use gitmedussa_core::{GraphLayout, LaneLayout, RowWindow};

#[test]
fn pushing_and_window_fills_do_not_allocate_per_commit_or_per_frame() {
    let history = generate(
        77,
        Shape {
            commits: 40_000,
            branches: 200,
            ..Shape::large()
        },
    );
    let (first, second) = history.split_at(20_000);
    let mut layout = LaneLayout::new();
    push_all(&mut layout, first);

    // Steady state: 20,000 more commits cost only the amortised growth of the row store, the
    // checkpoints and the id index (a few dozen reallocations), not one per commit.
    let before = allocations();
    push_all(&mut layout, second);
    let pushing = allocations() - before;
    eprintln!("allocations while pushing 20,000 commits: {pushing}");
    assert!(pushing < 100, "{pushing} allocations for 20,000 commits");

    // Warm up: every window once, so the scratch state and the window reach their full size.
    let rows = layout.row_count();
    let mut window = RowWindow::new();
    let mut start = 0;
    while start < rows {
        layout.fill_window(start..start + 60, &mut window);
        start += 60;
    }
    let mut rng = Rng::new(1);
    let positions: Vec<u32> = (0..2000).map(|_| rng.below(rows as usize) as u32).collect();
    let before = allocations();
    for &at in &positions {
        layout.fill_window(at..at + 60, &mut window);
    }
    for k in 0..1000 {
        layout.fill_window(k..k + 60, &mut window);
    }
    assert_eq!(allocations() - before, 0, "window fills allocated");
}
