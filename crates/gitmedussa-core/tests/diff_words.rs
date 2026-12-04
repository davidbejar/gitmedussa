//! Word-level changes at scale and on awkward input, through the public API only: pairing,
//! `word_diff` and the inline layout on files of 20,000 lines and on a 1 MB single line. Bounds
//! are generous (CI builds in debug mode); they exist to catch quadratic behaviour.
//!
//! The test binary has a counting allocator; the test that reads the counter takes a lock that the
//! others take too, so that no other test allocates while it counts.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use gitmedussa_core::diff::{
    word_diff, AlignedSplitLayout, AlignedSplitRow, Context, DiffOptions, FileDiff, InlineLayout,
    InlineRow, LinePair,
};

struct Counting;

static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
/// Tests that count allocations or time something hold this, so that none runs beside another.
static ALONE: Mutex<()> = Mutex::new(());

// SAFETY: every call is forwarded unchanged to the system allocator, which upholds the
// `GlobalAlloc` contract; the counter has no effect on the memory handed out.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: same contract as the caller's.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` came from `System.alloc` above with this layout.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: `ptr` came from this allocator with `layout`; same contract as the caller's.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn alone() -> std::sync::MutexGuard<'static, ()> {
    ALONE.lock().unwrap_or_else(|e| e.into_inner())
}

/// `n` lines of code-like text; every 7th line is changed in one word, every 50th is rewritten.
fn files(n: u32) -> (String, String) {
    let (mut old, mut new) = (String::new(), String::new());
    for i in 0..n {
        let line = format!("    let value_{i} = compute(argument_{i}, \"text {i}\");\n");
        old.push_str(&line);
        if i % 50 == 3 {
            new.push_str(&format!("    // rewritten {i}\n    other.call({i} * 2);\n"));
        } else if i % 7 == 0 {
            new.push_str(&line.replace("compute", "calculate"));
        } else {
            new.push_str(&line);
        }
    }
    (old, new)
}

#[test]
fn the_inline_layout_of_a_20000_line_file_is_built_quickly() {
    let _alone = alone();
    let (old, new) = files(20_000);
    let diff = FileDiff::compute(
        Some(old.as_bytes()),
        Some(new.as_bytes()),
        DiffOptions {
            context: Context::WholeFileWithHeaders,
            ..DiffOptions::default()
        },
    )
    .unwrap();
    let start = Instant::now();
    let layout = InlineLayout::new(&diff, old.as_bytes(), new.as_bytes());
    let took = start.elapsed();
    eprintln!(
        "inline layout of {} blocks, {} rows: {took:?}",
        diff.change_blocks().len(),
        layout.row_count()
    );
    assert!(took < Duration::from_secs(10), "took {took:?}");
    // Paired lines share a row, so there are fewer rows than in the unified layout.
    assert!(layout.row_count() < diff.unified_row_count());
    let changed = (0..layout.row_count())
        .filter_map(|n| match layout.row(n) {
            Some(InlineRow::Changed { old, new }) => Some(LinePair { old, new }),
            _ => None,
        })
        .count();
    assert!(changed > 2000, "{changed} pairs");

    let start = Instant::now();
    let aligned = AlignedSplitLayout::new(&diff, old.as_bytes(), new.as_bytes());
    let took = start.elapsed();
    eprintln!(
        "aligned split layout, {} rows: {took:?}",
        aligned.row_count()
    );
    assert!(took < Duration::from_secs(10), "took {took:?}");
    let paired = (0..aligned.row_count())
        .filter(|&n| matches!(aligned.row(n), Some(AlignedSplitRow::Paired { .. })))
        .count();
    assert_eq!(paired, changed);
}

#[test]
fn a_megabyte_on_one_line_goes_through_every_step_quickly() {
    let _alone = alone();
    let big = "x ".repeat(512 * 1024);
    let old = format!("first\n{big}\nlast\n");
    let new = format!("first\n{big}changed\nlast\n");
    let start = Instant::now();
    let diff = FileDiff::compute(
        Some(old.as_bytes()),
        Some(new.as_bytes()),
        DiffOptions::default(),
    )
    .unwrap();
    let compute = start.elapsed();
    let start = Instant::now();
    let block = &diff.change_blocks()[0];
    let pairs = diff.pair_block(old.as_bytes(), new.as_bytes(), block);
    let layout = InlineLayout::new(&diff, old.as_bytes(), new.as_bytes());
    let aligned = AlignedSplitLayout::new(&diff, old.as_bytes(), new.as_bytes());
    let word = diff.word_diff(old.as_bytes(), new.as_bytes(), LinePair { old: 1, new: 1 });
    let after = start.elapsed();
    eprintln!("1 MB line: compute {compute:?}, pair + inline + word diff {after:?}");
    assert!(pairs.pairs().is_empty());
    assert!(word.is_none());
    assert_eq!(layout.row(2), Some(InlineRow::Removed { old: 1 }));
    assert_eq!(
        aligned.row(2),
        Some(AlignedSplitRow::Change {
            old: Some(1),
            new: Some(1)
        })
    );
    assert!(after < Duration::from_millis(500), "took {after:?}");
}

#[test]
fn pairs_at_the_caps_stay_fast_whatever_the_tokens() {
    let _alone = alone();
    // Lines of 4,000 bytes: nothing shared, one repeated token, alternating tokens.
    let unique = |tag: &str| (0..400).map(|i| format!("{tag}{i} ")).collect::<String>();
    let repeated = |n: usize| "x ".repeat(n);
    let alternating = |s: &str| s.repeat(500);
    let cases = [
        (unique("a"), unique("b")),
        (repeated(1000), repeated(990) + "y y y y y y y y y y "),
        (alternating("a("), alternating("(a")),
        (alternating("ab "), alternating("ba ")),
    ];
    let start = Instant::now();
    for (a, b) in &cases {
        for ws in [false, true] {
            // `None` is fine (over a cap); what matters is that it returns.
            let _ = word_diff(a.as_bytes(), b.as_bytes(), ws);
        }
    }
    // A block of 64 by 64 such lines.
    let old: String = (0..64).map(|_| format!("{}\n", cases[0].0)).collect();
    let new: String = (0..64).map(|_| format!("{}\n", cases[0].1)).collect();
    let diff = FileDiff::compute(
        Some(old.as_bytes()),
        Some(new.as_bytes()),
        DiffOptions::default(),
    )
    .unwrap();
    let pairs = diff.pair_block(old.as_bytes(), new.as_bytes(), &diff.change_blocks()[0]);
    assert!(pairs.pairs().is_empty(), "nothing is shared");
    let took = start.elapsed();
    eprintln!("worst cases at the caps: {took:?}");
    assert!(took < Duration::from_secs(5), "took {took:?}");
}

#[test]
fn a_typical_pair_allocates_a_handful_of_times() {
    let _alone = alone();
    let old = b"    let value = compute(argument, \"some text\");";
    let new = b"    let value = calculate(argument, \"other text\");";
    // Warm up, then count.
    let _ = word_diff(old, new, false);
    let before = ALLOCATIONS.load(Ordering::Relaxed);
    let diff = word_diff(old, new, false).unwrap();
    let used = ALLOCATIONS.load(Ordering::Relaxed) - before;
    eprintln!(
        "allocations for one typical pair: {used} ({} segments)",
        diff.segments().len()
    );
    assert!(diff.has_changes());
    // Measured: 26 (the result is one of them; the rest is the token tables and the diff's
    // scratch space). A guard against it growing with the line, not a target.
    assert!(used <= 40, "{used} allocations");
    // Identical lines: the result is the only allocation, and a tiny one.
    let before = ALLOCATIONS.load(Ordering::Relaxed);
    let same = word_diff(old, old, false).unwrap();
    assert_eq!(ALLOCATIONS.load(Ordering::Relaxed) - before, 1);
    drop(same);
}
