//! The diff does not copy the text. The allocator (`counting/mod.rs`) counts per thread, so the
//! test harness and any other test cannot add to the count.

mod counting;

use gitmedussa_core::diff::{DiffOptions, FileDiff};

/// 100,000 lines of `width` padding bytes plus a numbered part, and the same with one line in 50
/// changed.
fn files(width: usize) -> (Vec<u8>, Vec<u8>) {
    files_of(100_000, width)
}

/// `lines` lines a side, as [`files`].
fn files_of(lines: u32, width: usize) -> (Vec<u8>, Vec<u8>) {
    let mut old = Vec::new();
    let mut new = Vec::new();
    let pad = "p".repeat(width);
    for i in 0..lines {
        let line = format!("    let value_{i} = compute(argument_{i}, \"{pad} {i}\");\n");
        old.extend_from_slice(line.as_bytes());
        if i % 50 == 25 {
            new.extend_from_slice(format!("    let changed_{i} = 0;\n").as_bytes());
        } else {
            new.extend_from_slice(line.as_bytes());
        }
    }
    (old, new)
}

/// Computes the diff and returns the extra bytes allocated at the peak and the bytes kept.
fn measure(old: &[u8], new: &[u8]) -> (usize, usize) {
    let input = old.len() + new.len();
    let before = counting::live();
    counting::reset_peak();
    let diff = FileDiff::compute(Some(old), Some(new), DiffOptions::default()).unwrap();
    let peak = (counting::peak() - before) as usize;
    let kept = (counting::live() - before) as usize;
    eprintln!(
        "input {input} bytes: peak extra {peak} bytes ({:.1}%), kept {kept} bytes ({:.1}%), \
         {} change blocks, {} unified rows",
        100.0 * peak as f64 / input as f64,
        100.0 * kept as f64 / input as f64,
        diff.change_blocks().len(),
        diff.unified_row_count()
    );
    assert_eq!(
        diff.change_blocks().len() as u32,
        diff.old_line_count() / 50
    );
    (peak, kept)
}

#[test]
fn memory_depends_on_the_number_of_lines_not_on_their_length() {
    let (old, new) = files(10);
    let (peak_short, kept_short) = measure(&old, &new);
    let input_short = old.len() + new.len();
    // Two line tables of 4 bytes per line plus the blocks, hunks and segments.
    assert!(
        kept_short * 10 < input_short,
        "kept {kept_short} of {input_short}"
    );
    drop((old, new));

    // Lines ten times longer: if the text were copied, the peak would grow with the input.
    let (old, new) = files(400);
    let (peak_long, kept_long) = measure(&old, &new);
    let input_long = old.len() + new.len();
    assert!(input_long > 4 * input_short);
    // 200,000 lines in all are above `HISTOGRAM_MAX_LINES`, so this is the Myers diff, whose
    // working memory is about 15 bytes per line more than histogram's (11.3 MB at the peak here
    // against 8.4 MB): 12.5% of this input. What matters is that it does not grow with the input
    // (the last two checks).
    assert!(
        peak_long * 7 < input_long,
        "peak {peak_long} of {input_long}"
    );
    assert!(
        kept_long * 40 < input_long,
        "kept {kept_long} of {input_long}"
    );
    assert!(
        peak_long < peak_short + peak_short / 4,
        "{peak_long} against {peak_short}"
    );
    assert!(
        kept_long < kept_short + kept_short / 4,
        "{kept_long} against {kept_short}"
    );
}

#[test]
fn at_the_histogram_threshold_the_peak_is_a_tenth_of_the_input() {
    // 50,000 lines a side, 100,000 in all: `HISTOGRAM_MAX_LINES`, the largest histogram diff.
    let lines = (gitmedussa_core::diff::HISTOGRAM_MAX_LINES / 2) as u32;
    let (old, new) = files_of(lines, 400);
    let (peak, kept) = measure(&old, &new);
    let input = old.len() + new.len();
    assert!(peak * 10 < input, "peak {peak} of {input}");
    assert!(kept * 40 < input, "kept {kept} of {input}");
}
