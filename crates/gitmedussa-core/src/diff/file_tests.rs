use super::*;
use crate::diff::{LineEnding, MAX_SIDE_BYTES};

fn opts() -> DiffOptions {
    DiffOptions::default()
}

fn diff(old: &str, new: &str) -> FileDiff {
    FileDiff::compute(Some(old.as_bytes()), Some(new.as_bytes()), opts()).unwrap()
}

fn numbered(n: u32) -> String {
    (1..=n).map(|i| format!("line {i}\n")).collect()
}

/// The unified rows as the text of a unified diff body (header lines and `+`, `-`, ` ` rows).
fn unified(d: &FileDiff, old: &str, new: &str) -> Vec<String> {
    (0..d.unified_row_count())
        .map(|n| match d.unified_row(n).unwrap() {
            UnifiedRow::Header(h) => format!("{}", d.hunks()[h].header()),
            UnifiedRow::Context { new: i, .. } => {
                format!(" {}", text(d.new_line(new.as_bytes(), i).unwrap()))
            }
            UnifiedRow::Removed { old: i } => {
                format!("-{}", text(d.old_line(old.as_bytes(), i).unwrap()))
            }
            UnifiedRow::Added { new: i } => {
                format!("+{}", text(d.new_line(new.as_bytes(), i).unwrap()))
            }
        })
        .collect()
}

fn text(line: Line<'_>) -> String {
    String::from_utf8_lossy(line.text).into_owned()
}

#[test]
fn identical_files_have_no_hunks() {
    let d = diff("a\nb\nc\n", "a\nb\nc\n");
    assert!(d.is_unchanged());
    assert!(d.hunks().is_empty());
    assert_eq!(d.unified_row_count(), 0);
    assert_eq!(d.split_row_count(), 0);
    assert_eq!(d.stats(), DiffStats { added: 0, removed: 0 });
    assert_eq!(d.unified_row(0), None);
}

#[test]
fn two_empty_sides_have_no_hunks() {
    let d = diff("", "");
    assert!(d.hunks().is_empty());
    let d = FileDiff::compute(None, None, opts()).unwrap();
    assert!(d.hunks().is_empty());
}

#[test]
fn one_changed_line_gets_three_lines_of_context() {
    let old = numbered(10);
    let new = old.replace("line 5\n", "five\n");
    let d = diff(&old, &new);
    assert_eq!(
        unified(&d, &old, &new),
        [
            "@@ -2,7 +2,7 @@",
            " line 2",
            " line 3",
            " line 4",
            "-line 5",
            "+five",
            " line 6",
            " line 7",
            " line 8",
        ]
    );
    assert_eq!(d.stats(), DiffStats { added: 1, removed: 1 });
    assert!(!d.is_unchanged());
}

#[test]
fn a_change_at_the_start_has_context_only_after() {
    let old = numbered(8);
    let new = old.replacen("line 1\n", "one\n", 1);
    let d = diff(&old, &new);
    assert_eq!(d.hunks()[0].header().to_string(), "@@ -1,4 +1,4 @@");
    assert_eq!(d.hunks()[0].old_range(), 0..4);
    assert_eq!(d.hunks()[0].new_range(), 0..4);
}

#[test]
fn a_hunk_names_the_lines_it_covers_in_both_files() {
    let old = numbered(10);
    let new = old.replacen("line 5\n", "five\nand more\n", 1);
    let d = diff(&old, &new);
    let hunk = &d.hunks()[0];
    assert_eq!(hunk.old_range(), 1..8);
    assert_eq!(hunk.new_range(), 1..9);
    assert_eq!(hunk.header().to_string(), "@@ -2,7 +2,8 @@");
}

#[test]
fn context_lines_option_sets_the_context() {
    let old = numbered(10);
    let new = old.replace("line 5\n", "five\n");
    let one = FileDiff::compute(
        Some(old.as_bytes()),
        Some(new.as_bytes()),
        DiffOptions {
            context: Context::Lines(1),
            ..opts()
        },
    )
    .unwrap();
    assert_eq!(one.hunks()[0].header().to_string(), "@@ -4,3 +4,3 @@");
    let none = FileDiff::compute(
        Some(old.as_bytes()),
        Some(new.as_bytes()),
        DiffOptions {
            context: Context::Lines(0),
            ..opts()
        },
    )
    .unwrap();
    assert_eq!(none.hunks()[0].header().to_string(), "@@ -5,1 +5,1 @@");
    assert_eq!(none.unified_row_count(), 3);
}

#[test]
fn an_added_file_is_one_hunk_from_zero() {
    let d = FileDiff::compute(None, Some(b"a\nb\nc\n"), opts()).unwrap();
    assert_eq!(d.status(), FileStatus::Added);
    assert_eq!(d.hunks().len(), 1);
    assert_eq!(d.hunks()[0].header().to_string(), "@@ -0,0 +1,3 @@");
    assert_eq!(d.stats(), DiffStats { added: 3, removed: 0 });
    assert_eq!(d.unified_row_count(), 4);
    // An empty old file gives the same rows as an absent one.
    let e = diff("", "a\nb\nc\n");
    assert_eq!(e.status(), FileStatus::Modified);
    assert_eq!(e.hunks()[0].header().to_string(), "@@ -0,0 +1,3 @@");
}

#[test]
fn a_deleted_file_is_one_hunk_to_zero() {
    let d = FileDiff::compute(Some(b"a\nb\n"), None, opts()).unwrap();
    assert_eq!(d.status(), FileStatus::Deleted);
    assert_eq!(d.hunks()[0].header().to_string(), "@@ -1,2 +0,0 @@");
    assert_eq!(d.stats(), DiffStats { added: 0, removed: 2 });
}

#[test]
fn changes_with_exactly_twice_the_context_between_share_a_hunk() {
    // Context 3: a gap of 6 unchanged lines merges, a gap of 7 does not (as in Git).
    for (gap, hunks) in [(6u32, 1usize), (7, 2)] {
        let old = numbered(20 + gap);
        let mut new = old.replacen("line 5\n", "A\n", 1);
        let second = 5 + gap + 1;
        new = new.replacen(&format!("line {second}\n"), "B\n", 1);
        let d = diff(&old, &new);
        assert_eq!(d.hunks().len(), hunks, "gap {gap}");
        assert_eq!(d.change_blocks().len(), 2);
    }
}

#[test]
fn whole_file_is_one_hunk_with_all_lines() {
    let old = numbered(30);
    let new = old.replacen("line 3\n", "x\n", 1).replacen("line 28\n", "y\n", 1);
    let d = FileDiff::compute(
        Some(old.as_bytes()),
        Some(new.as_bytes()),
        DiffOptions {
            context: Context::WholeFile,
            ..opts()
        },
    )
    .unwrap();
    assert_eq!(d.hunks().len(), 1);
    assert_eq!(d.hunks()[0].header().to_string(), "@@ -1,30 +1,30 @@");
    assert_eq!(d.unified_row_count(), 1 + 30 + 2);
    assert_eq!(d.hunk_blocks(&d.hunks()[0]).len(), 2);
}

#[test]
fn whole_file_of_identical_files_is_all_context() {
    let d = FileDiff::compute(
        Some(b"a\nb\n"),
        Some(b"a\nb\n"),
        DiffOptions {
            context: Context::WholeFile,
            ..opts()
        },
    )
    .unwrap();
    assert!(d.is_unchanged());
    assert_eq!(d.unified_row_count(), 3);
    assert_eq!(
        d.unified_row(2),
        Some(UnifiedRow::Context { old: 1, new: 1 })
    );
}

#[test]
fn unified_rows_list_removals_before_additions_in_a_block() {
    let d = diff("a\nb\nc\nd\n", "a\nX\nY\nZ\nd\n");
    assert_eq!(
        unified(&d, "a\nb\nc\nd\n", "a\nX\nY\nZ\nd\n"),
        ["@@ -1,4 +1,5 @@", " a", "-b", "-c", "+X", "+Y", "+Z", " d"]
    );
}

#[test]
fn split_rows_pair_removed_with_added_and_pad_the_shorter_side() {
    let d = diff("a\nb\nc\nd\n", "a\nX\nY\nZ\nd\n");
    assert_eq!(d.split_row_count(), 1 + 1 + 3 + 1);
    assert_eq!(d.split_row(0), Some(SplitRow::Header(0)));
    assert_eq!(d.split_row(1), Some(SplitRow::Context { old: 0, new: 0 }));
    assert_eq!(
        d.split_row(2),
        Some(SplitRow::Change {
            old: Some(1),
            new: Some(1)
        })
    );
    assert_eq!(
        d.split_row(3),
        Some(SplitRow::Change {
            old: Some(2),
            new: Some(2)
        })
    );
    assert_eq!(
        d.split_row(4),
        Some(SplitRow::Change {
            old: None,
            new: Some(3)
        })
    );
    assert_eq!(d.split_row(5), Some(SplitRow::Context { old: 3, new: 4 }));
    assert_eq!(d.split_row(6), None);
}

#[test]
fn a_block_gives_the_removed_and_added_lines_as_bytes() {
    let old = "a\r\nb\nc\n";
    let new = "a\r\nB1\nB2\nc\n";
    let d = diff(old, new);
    let block = &d.change_blocks()[0];
    let removed: Vec<_> = d.old_lines(old.as_bytes(), block.removed()).map(|l| l.text).collect();
    let added: Vec<_> = d.new_lines(new.as_bytes(), block.added()).map(|l| l.text).collect();
    assert_eq!(removed, [&b"b"[..]]);
    assert_eq!(added, [&b"B1"[..], b"B2"]);
    assert_eq!(d.hunk_blocks(&d.hunks()[0]), d.change_blocks());
}

#[test]
fn every_row_is_reached_by_index_and_none_past_the_end() {
    let old = numbered(50);
    let new = old.replacen("line 10\n", "", 1).replacen("line 40\n", "z\nzz\n", 1);
    let d = diff(&old, &new);
    let n = d.unified_row_count();
    assert!((0..n).all(|i| d.unified_row(i).is_some()));
    assert_eq!(d.unified_row(n), None);
    let n = d.split_row_count();
    assert!((0..n).all(|i| d.split_row(i).is_some()));
    assert_eq!(d.split_row(n), None);
    assert_eq!(d.unified_row(u32::MAX), None);
}

// ---- Whitespace -------------------------------------------------------------------------

#[test]
fn whitespace_changes_are_changes_unless_ignored() {
    let old = "a\n  b\nc\n";
    let new = "a\nb  \nc\n";
    assert_eq!(diff(old, new).stats(), DiffStats { added: 1, removed: 1 });
    let ignoring = FileDiff::compute(
        Some(old.as_bytes()),
        Some(new.as_bytes()),
        DiffOptions {
            ignore_whitespace: true,
            ..opts()
        },
    )
    .unwrap();
    assert!(ignoring.is_unchanged());
    assert!(ignoring.hunks().is_empty());
}

#[test]
fn ignoring_whitespace_ignores_it_inside_a_line_too() {
    let ws = DiffOptions {
        ignore_whitespace: true,
        ..opts()
    };
    let d = FileDiff::compute(Some(b"a b\nfoo(1)\n"), Some(b"ab\nfoo( 1 )\t\n"), ws).unwrap();
    assert!(d.is_unchanged());
    // But a different word is still a change.
    let d = FileDiff::compute(Some(b"a b\n"), Some(b"a c\n"), ws).unwrap();
    assert_eq!(d.stats(), DiffStats { added: 1, removed: 1 });
}

#[test]
fn context_rows_under_ignore_whitespace_keep_both_real_lines() {
    let ws = DiffOptions {
        ignore_whitespace: true,
        ..opts()
    };
    let old = "a\n x\nb\nc\nd\n";
    let new = "a\nx \nB\nc\nd\n";
    let d = FileDiff::compute(Some(old.as_bytes()), Some(new.as_bytes()), ws).unwrap();
    assert_eq!(d.stats(), DiffStats { added: 1, removed: 1 });
    // The context row for the whitespace-only line carries both indices; the bytes differ.
    let row = (0..d.unified_row_count())
        .map(|n| d.unified_row(n).unwrap())
        .find(|r| matches!(r, UnifiedRow::Context { old: 1, .. }))
        .unwrap();
    assert_eq!(row, UnifiedRow::Context { old: 1, new: 1 });
    assert_eq!(d.old_line(old.as_bytes(), 1).unwrap().text, b" x");
    assert_eq!(d.new_line(new.as_bytes(), 1).unwrap().text, b"x ");
}

// ---- Line endings, last line, bytes ------------------------------------------------------

#[test]
fn crlf_against_lf_is_a_change() {
    let d = diff("a\r\nb\r\n", "a\nb\n");
    assert_eq!(d.stats(), DiffStats { added: 2, removed: 2 });
}

#[test]
fn crlf_against_lf_is_equal_when_ignoring_whitespace() {
    let ws = DiffOptions {
        ignore_whitespace: true,
        ..opts()
    };
    let d = FileDiff::compute(Some(b"a\r\nb\r\n"), Some(b"a\nb\n"), ws).unwrap();
    assert!(d.is_unchanged());
}

#[test]
fn crlf_on_both_sides_compares_and_shows_without_the_cr() {
    let old = "a\r\nb\r\nc\r\n";
    let new = "a\r\nB\r\nc\r\n";
    let d = diff(old, new);
    assert_eq!(d.stats(), DiffStats { added: 1, removed: 1 });
    assert_eq!(unified(&d, old, new), ["@@ -1,3 +1,3 @@", " a", "-b", "+B", " c"]);
    assert_eq!(d.old_line(old.as_bytes(), 0).unwrap().ending, LineEnding::CrLf);
}

#[test]
fn a_missing_final_newline_is_a_change_and_is_reported() {
    let old = "a\nb";
    let new = "a\nb\n";
    let d = diff(old, new);
    assert_eq!(d.stats(), DiffStats { added: 1, removed: 1 });
    assert!(d.old_ends_without_newline());
    assert!(!d.new_ends_without_newline());
    assert_eq!(d.old_line(old.as_bytes(), 1).unwrap().ending, LineEnding::None);
    assert_eq!(d.new_line(new.as_bytes(), 1).unwrap().ending, LineEnding::Lf);
}

#[test]
fn a_missing_final_newline_is_ignored_when_ignoring_whitespace() {
    let ws = DiffOptions {
        ignore_whitespace: true,
        ..opts()
    };
    let d = FileDiff::compute(Some(b"a\nb"), Some(b"a\nb\n"), ws).unwrap();
    assert!(d.is_unchanged());
}

#[test]
fn bytes_that_are_not_utf8_are_diffed_and_returned_whole() {
    let old: &[u8] = b"ok\ncaf\xe9\n\xff\xfe\nend\n";
    let new: &[u8] = b"ok\ncaf\xc3\xa9\n\xff\xfe\nend\n";
    let d = FileDiff::compute(Some(old), Some(new), opts()).unwrap();
    assert_eq!(d.stats(), DiffStats { added: 1, removed: 1 });
    assert_eq!(d.old_line(old, 1).unwrap().text, b"caf\xe9");
    assert_eq!(d.new_line(new, 1).unwrap().text, "caf\u{e9}".as_bytes());
    assert_eq!(d.old_line(old, 2).unwrap().text, b"\xff\xfe");
}

#[test]
fn lines_are_slices_of_the_inputs_not_copies() {
    let old = numbered(5);
    let new = old.replace("line 3\n", "three\n");
    let d = diff(&old, &new);
    let range = old.as_bytes().as_ptr_range();
    let got = d.old_line(old.as_bytes(), 2).unwrap().text;
    assert!(range.contains(&got.as_ptr()));
    let range = new.as_bytes().as_ptr_range();
    let got = d.new_line(new.as_bytes(), 2).unwrap().text;
    assert!(range.contains(&got.as_ptr()));
}

#[test]
fn the_wrong_buffer_gives_none_not_a_panic() {
    let d = diff("a\nb\n", "a\nc\n");
    assert!(d.old_line(b"a", 1).is_none());
}

#[test]
fn a_side_over_the_limit_is_refused() {
    // Not a real buffer: the check is on the length alone, so test it directly.
    assert_eq!(
        FileDiff::check_sides(MAX_SIDE_BYTES + 1, 0),
        Err(DiffError::InputTooLarge {
            bytes: MAX_SIDE_BYTES + 1
        })
    );
}

// ---- Properties --------------------------------------------------------------------------

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as u32
    }
}

/// Rebuilds the new file from the old one and the unified rows, as a patch would: untouched lines
/// between hunks from the old file, context and added lines as the rows say.
fn apply(d: &FileDiff, old: &[u8], new: &[u8]) -> Vec<u8> {
    // Replay the rows: context (equal on both sides here) and added lines are kept, removed
    // dropped.
    let mut rebuilt = Vec::new();
    let mut cursor = 0u32;
    for n in 0..d.unified_row_count() {
        match d.unified_row(n).unwrap() {
            UnifiedRow::Header(h) => {
                let start = d.hunks()[h].old_range().start;
                rebuilt.extend_from_slice(d.old_raw(old, cursor..start).unwrap());
                cursor = start;
            }
            UnifiedRow::Context { old: i, .. } => {
                // Under no-whitespace-ignoring the old and new bytes of a context row are equal.
                rebuilt.extend_from_slice(d.old_raw(old, i..i + 1).unwrap());
                cursor = i + 1;
            }
            UnifiedRow::Removed { old: i } => cursor = i + 1,
            UnifiedRow::Added { new: i } => {
                rebuilt.extend_from_slice(d.new_raw(new, i..i + 1).unwrap())
            }
        }
    }
    rebuilt.extend_from_slice(d.old_raw(old, cursor..d.old_line_count()).unwrap());
    rebuilt
}

fn random_text(rng: &mut Rng, lines: u32, alphabet: u32) -> Vec<u8> {
    let mut out = Vec::new();
    for _ in 0..lines {
        let word = rng.next() % alphabet;
        out.extend_from_slice(format!("w{word}").as_bytes());
        out.extend_from_slice(if rng.next().is_multiple_of(11) { b"\r\n" } else { b"\n" });
    }
    if rng.next().is_multiple_of(5) {
        out.pop();
    }
    out
}

#[test]
fn applying_the_hunks_to_the_old_file_gives_the_new_file() {
    let mut rng = Rng(12345);
    for case in 0..300 {
        let alphabet = [3, 8, 40][case % 3];
        let old_lines = rng.next() % 60;
        let new_lines = rng.next() % 60;
        let old = random_text(&mut rng, old_lines, alphabet);
        // Half of the cases are edits of the old file, half unrelated text.
        let new = if case % 2 == 0 {
            random_text(&mut rng, new_lines, alphabet)
        } else {
            let mut text = old.clone();
            for _ in 0..(rng.next() % 5) {
                let at = (rng.next() as usize) % (text.len() + 1);
                text.splice(at..at, b"x\n".iter().copied());
            }
            text
        };
        for context in [Context::Lines(0), Context::Lines(3), Context::WholeFile] {
            let d = FileDiff::compute(
                Some(&old),
                Some(&new),
                DiffOptions {
                    context,
                    ..opts()
                },
            )
            .unwrap();
            assert_eq!(apply(&d, &old, &new), new, "case {case} {context:?}");
            let removed: u32 = d.change_blocks().iter().map(|b| b.removed().len() as u32).sum();
            let added: u32 = d.change_blocks().iter().map(|b| b.added().len() as u32).sum();
            assert_eq!(d.stats(), DiffStats { added, removed });
            // Row counts agree with what the rows say.
            let split_rows = (0..d.split_row_count()).filter_map(|n| d.split_row(n)).count();
            assert_eq!(split_rows as u32, d.split_row_count());
        }
    }
}

// ---- Whole file with hunk headers, and re-layout ------------------------------------------

fn with_context(old: &str, new: &str, context: Context) -> FileDiff {
    FileDiff::compute(
        Some(old.as_bytes()),
        Some(new.as_bytes()),
        DiffOptions {
            context,
            ..opts()
        },
    )
    .unwrap()
}

/// Two changes 24 lines apart in a 30-line file: two default hunks with a gap between.
fn two_hunks() -> (String, String) {
    let old = numbered(30);
    let new = old.replacen("line 3\n", "x\n", 1).replacen("line 28\n", "y\n", 1);
    (old, new)
}

#[test]
fn whole_file_with_headers_keeps_the_default_hunks_and_fills_the_gaps() {
    let (old, new) = two_hunks();
    let d = with_context(&old, &new, Context::WholeFileWithHeaders);
    // The headers are those of the 3-line-context hunks.
    assert_eq!(d.hunks().len(), 2);
    assert_eq!(d.hunks()[0].header().to_string(), "@@ -1,6 +1,6 @@");
    assert_eq!(d.hunks()[1].header().to_string(), "@@ -25,6 +25,6 @@");
    // Every line of the file once, plus the two headers and the two extra rows of the changes.
    assert_eq!(d.unified_row_count(), 30 + 2 + 2);
    let rows = unified(&d, &old, &new);
    assert_eq!(rows[0], "@@ -1,6 +1,6 @@");
    assert_eq!(rows[1], " line 1");
    assert_eq!(rows[3], "-line 3");
    assert_eq!(rows[4], "+x");
    // The gap (lines 7 to 24) follows the first hunk and comes before the second header.
    assert_eq!(rows[8], " line 7");
    assert_eq!(rows[25], " line 24");
    assert_eq!(rows[26], "@@ -25,6 +25,6 @@");
    assert_eq!(rows[27], " line 25");
    assert_eq!(rows[33], " line 30");
    assert_eq!(rows.len(), 34);
    assert_eq!(d.split_row_count(), 30 + 2);
    assert_eq!(d.split_row(0), Some(SplitRow::Header(0)));
    assert_eq!(d.split_row(7), Some(SplitRow::Context { old: 6, new: 6 }));
    assert_eq!(d.split_row(25), Some(SplitRow::Header(1)));
}

#[test]
fn whole_file_with_headers_shows_a_gap_before_the_first_header_and_after_the_last() {
    let old = numbered(40);
    let new = old.replacen("line 20\n", "x\n", 1);
    let d = with_context(&old, &new, Context::WholeFileWithHeaders);
    assert_eq!(d.hunks().len(), 1);
    // 16 lines of gap, the header, the hunk (3 + 2 + 3), then 17 lines of gap.
    assert_eq!(d.unified_row(0), Some(UnifiedRow::Context { old: 0, new: 0 }));
    assert_eq!(d.unified_row(16), Some(UnifiedRow::Header(0)));
    assert_eq!(d.unified_row_count(), 40 + 1 + 1);
    assert_eq!(
        d.unified_row(d.unified_row_count() - 1),
        Some(UnifiedRow::Context { old: 39, new: 39 })
    );
}

#[test]
fn whole_file_with_headers_keeps_the_line_offset_after_changes_that_add_lines() {
    let old = numbered(30);
    let new = old.replacen("line 3\n", "x\nxx\nxxx\n", 1);
    let d = with_context(&old, &new, Context::WholeFileWithHeaders);
    let last = d.unified_row_count() - 1;
    assert_eq!(d.unified_row(last), Some(UnifiedRow::Context { old: 29, new: 31 }));
}

#[test]
fn whole_file_with_headers_of_identical_files_is_all_context_without_a_header() {
    let d = with_context("a\nb\n", "a\nb\n", Context::WholeFileWithHeaders);
    assert!(d.hunks().is_empty());
    assert_eq!(d.unified_row_count(), 2);
    assert_eq!(d.unified_row(1), Some(UnifiedRow::Context { old: 1, new: 1 }));
    let d = with_context("", "", Context::WholeFileWithHeaders);
    assert_eq!(d.unified_row_count(), 0);
}

#[test]
fn set_context_gives_the_rows_of_a_fresh_diff_without_recomputing() {
    let (old, new) = two_hunks();
    let contexts = [
        Context::Lines(3),
        Context::WholeFileWithHeaders,
        Context::WholeFile,
        Context::Lines(0),
        Context::Lines(3),
    ];
    let mut d = with_context(&old, &new, Context::Lines(3));
    for context in contexts {
        d.set_context(context);
        let fresh = with_context(&old, &new, context);
        assert_eq!(d.hunks(), fresh.hunks(), "{context:?}");
        assert_eq!(d.unified_row_count(), fresh.unified_row_count(), "{context:?}");
        assert_eq!(d.split_row_count(), fresh.split_row_count(), "{context:?}");
        for n in 0..fresh.unified_row_count() {
            assert_eq!(d.unified_row(n), fresh.unified_row(n), "{context:?} row {n}");
        }
        for n in 0..fresh.split_row_count() {
            assert_eq!(d.split_row(n), fresh.split_row(n), "{context:?} row {n}");
        }
        assert_eq!(d.stats(), fresh.stats());
    }
}

// ---- Both sides from the rows: unified and split, with and without ignoring whitespace ------

/// Lines of random words with random spaces and tabs around them and CRLF endings, so that
/// ignore-whitespace has lines that are equal only after removing whitespace.
fn spaced_text(rng: &mut Rng, lines: u32, alphabet: u32) -> Vec<u8> {
    let mut out = Vec::new();
    for _ in 0..lines {
        let words = 1 + rng.next() % 3;
        for w in 0..words {
            if w > 0 || rng.next().is_multiple_of(4) {
                out.extend_from_slice([&b" "[..], b"  ", b"\t"][(rng.next() % 3) as usize]);
            }
            out.extend_from_slice(format!("w{}", rng.next() % alphabet).as_bytes());
        }
        if rng.next().is_multiple_of(4) {
            out.push(b' ');
        }
        out.extend_from_slice(if rng.next().is_multiple_of(7) {
            b"\r\n"
        } else {
            b"\n"
        });
    }
    if rng.next().is_multiple_of(6) {
        out.pop();
    }
    out
}

/// What a viewer that shows only the rows (and, between hunks of a layout that has gaps, the
/// untouched lines the hunk headers skip) would show on each side.
#[derive(Default)]
struct Replay {
    old: Vec<u8>,
    new: Vec<u8>,
    old_at: u32,
    new_at: u32,
}

impl Replay {
    fn skip_to(&mut self, d: &FileDiff, old: &[u8], new: &[u8], old_to: u32, new_to: u32) {
        self.old.extend_from_slice(d.old_raw(old, self.old_at..old_to).unwrap());
        self.new.extend_from_slice(d.new_raw(new, self.new_at..new_to).unwrap());
        (self.old_at, self.new_at) = (old_to, new_to);
    }

    fn old_line(&mut self, d: &FileDiff, old: &[u8], i: u32) {
        assert_eq!(i, self.old_at, "old lines must come in order, none twice or missed");
        self.old.extend_from_slice(d.old_raw(old, i..i + 1).unwrap());
        self.old_at += 1;
    }

    fn new_line(&mut self, d: &FileDiff, new: &[u8], i: u32) {
        assert_eq!(i, self.new_at, "new lines must come in order, none twice or missed");
        self.new.extend_from_slice(d.new_raw(new, i..i + 1).unwrap());
        self.new_at += 1;
    }

    fn finish(mut self, d: &FileDiff, old: &[u8], new: &[u8]) -> (Vec<u8>, Vec<u8>) {
        self.skip_to(d, old, new, d.old_line_count(), d.new_line_count());
        (self.old, self.new)
    }
}

fn replay_unified(d: &FileDiff, old: &[u8], new: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let mut r = Replay::default();
    for n in 0..d.unified_row_count() {
        match d.unified_row(n).unwrap() {
            UnifiedRow::Header(h) => {
                let hunk = &d.hunks()[h];
                r.skip_to(d, old, new, hunk.old_range().start, hunk.new_range().start);
            }
            UnifiedRow::Context { old: o, new: n } => {
                r.old_line(d, old, o);
                r.new_line(d, new, n);
            }
            UnifiedRow::Removed { old: o } => r.old_line(d, old, o),
            UnifiedRow::Added { new: n } => r.new_line(d, new, n),
        }
    }
    r.finish(d, old, new)
}

fn replay_split(d: &FileDiff, old: &[u8], new: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let mut r = Replay::default();
    for n in 0..d.split_row_count() {
        match d.split_row(n).unwrap() {
            SplitRow::Header(h) => {
                let hunk = &d.hunks()[h];
                r.skip_to(d, old, new, hunk.old_range().start, hunk.new_range().start);
            }
            SplitRow::Context { old: o, new: n } => {
                r.old_line(d, old, o);
                r.new_line(d, new, n);
            }
            SplitRow::Change { old: o, new: n } => {
                if let Some(o) = o {
                    r.old_line(d, old, o);
                }
                if let Some(n) = n {
                    r.new_line(d, new, n);
                }
            }
        }
    }
    r.finish(d, old, new)
}

#[test]
fn both_sides_are_rebuilt_from_the_unified_and_the_split_rows() {
    // The invariant, with or without ignoring whitespace: the left column of the rows (context
    // and removed lines) is the old file and the right column (context and added lines) is the
    // new file, each line once and in order, byte for byte. Under `-w` a context row's two lines
    // may differ in whitespace, which is why each side is rebuilt from its own line.
    let mut rng = Rng(777);
    for case in 0..300 {
        let alphabet = [2, 5, 30][case % 3];
        let (old_lines, new_lines) = (rng.next() % 40, rng.next() % 40);
        let old = spaced_text(&mut rng, old_lines, alphabet);
        let new = if case % 2 == 0 {
            spaced_text(&mut rng, new_lines, alphabet)
        } else {
            // An edit of the old text: change the spacing of some lines, replace a few.
            let text = String::from_utf8_lossy(&old).into_owned();
            let mut out = Vec::new();
            for line in text.split_inclusive('\n') {
                match rng.next() % 6 {
                    0 => out.extend_from_slice(format!("  {line}").as_bytes()),
                    1 => out.extend_from_slice(b"replaced\n"),
                    2 => {}
                    _ => out.extend_from_slice(line.as_bytes()),
                }
            }
            out
        };
        for ignore_whitespace in [false, true] {
            for context in [
                Context::Lines(0),
                Context::Lines(3),
                Context::WholeFile,
                Context::WholeFileWithHeaders,
            ] {
                let d = FileDiff::compute(
                    Some(&old),
                    Some(&new),
                    DiffOptions {
                        context,
                        ignore_whitespace,
                    },
                )
                .unwrap();
                let what = format!("case {case} ws {ignore_whitespace} {context:?}");
                assert!(replay_unified(&d, &old, &new) == (old.clone(), new.clone()), "unified {what}");
                assert!(replay_split(&d, &old, &new) == (old.clone(), new.clone()), "split {what}");
                if context == Context::WholeFileWithHeaders {
                    // No line is skipped: the gaps are rows.
                    let lines = d.unified_row_count() as usize - d.hunks().len();
                    let changed = (d.stats().added + d.stats().removed) as usize;
                    let context_rows = (0..d.unified_row_count())
                        .filter(|&n| matches!(d.unified_row(n), Some(UnifiedRow::Context { .. })))
                        .count();
                    assert_eq!(lines, context_rows + changed, "{what}");
                    assert_eq!(context_rows as u32 + d.stats().removed, d.old_line_count(), "{what}");
                    assert_eq!(context_rows as u32 + d.stats().added, d.new_line_count(), "{what}");
                }
            }
        }
    }
}

// ---- The algorithm above the threshold -----------------------------------------------------

/// `lines` unique lines on each side, every 40th changed: the input on which histogram is
/// quadratic (`tests/diff_scaling.rs`, case a).
fn evenly_changed(lines: u32) -> (Vec<u8>, Vec<u8>) {
    let (mut old, mut new) = (String::new(), String::new());
    for i in 0..lines {
        let line = format!("line {i}\n");
        old.push_str(&line);
        if i % 40 == 20 {
            new.push_str(&format!("changed {i}\n"));
        } else {
            new.push_str(&line);
        }
    }
    (old.into_bytes(), new.into_bytes())
}

#[test]
fn histogram_is_used_up_to_the_threshold_and_myers_above_it() {
    let half = (HISTOGRAM_MAX_LINES / 2) as u32;
    let (old, new) = evenly_changed(half);
    let at = FileDiff::compute(Some(&old), Some(&new), opts()).unwrap();
    assert_eq!(u64::from(at.old_line_count() + at.new_line_count()), HISTOGRAM_MAX_LINES);
    assert_eq!(at.algorithm(), DiffAlgorithm::Histogram);

    let mut longer = new.clone();
    longer.extend_from_slice(b"one more\n");
    let above = FileDiff::compute(Some(&old), Some(&longer), opts()).unwrap();
    assert_eq!(u64::from(above.old_line_count() + above.new_line_count()), HISTOGRAM_MAX_LINES + 1);
    assert_eq!(above.algorithm(), DiffAlgorithm::Myers);
    // The algorithm is chosen from the lines, not from what ignore-whitespace makes of them.
    let above_ws = FileDiff::compute(
        Some(&old),
        Some(&longer),
        DiffOptions { ignore_whitespace: true, ..opts() },
    )
    .unwrap();
    assert_eq!(above_ws.algorithm(), DiffAlgorithm::Myers);
}

#[test]
fn the_worst_histogram_input_above_the_threshold_finishes_in_bounded_time() {
    // 400,000 lines in all. Histogram takes about 0.75 s on it in release and many seconds in a
    // debug build; Myers a few milliseconds in release. The bound is wide for slow CI runners.
    let (old, new) = evenly_changed(200_000);
    let start = std::time::Instant::now();
    let d = FileDiff::compute(Some(&old), Some(&new), opts()).unwrap();
    let took = start.elapsed();
    assert_eq!(d.change_blocks().len(), 5_000);
    assert!(took < std::time::Duration::from_secs(3), "took {took:?}");
}

/// The change blocks of one algorithm, post-processed as `compute` does.
fn blocks_of(algorithm: Algorithm, old: &[u8], new: &[u8]) -> Vec<(Range<u32>, Range<u32>)> {
    let input = InternedInput::new(old, new);
    let mut diff = Diff::compute(algorithm, &input);
    diff.postprocess_lines(&input);
    diff.hunks().map(|h| (h.before, h.after)).collect()
}

#[test]
fn below_the_threshold_the_blocks_are_the_histogram_ones_where_myers_differs() {
    // Inputs on which the two algorithms disagree, found by a fixed search: below the threshold
    // `compute` must keep giving the histogram answer.
    let mut rng = Rng(777);
    let mut differing = 0;
    for _ in 0..400 {
        let old = random_text(&mut rng, 40, 4);
        let new = random_text(&mut rng, 40, 4);
        let histogram = blocks_of(Algorithm::Histogram, &old, &new);
        if histogram == blocks_of(Algorithm::Myers, &old, &new) {
            continue;
        }
        differing += 1;
        let d = FileDiff::compute(Some(&old), Some(&new), opts()).unwrap();
        let got: Vec<_> = d.change_blocks().iter().map(|b| (b.removed(), b.added())).collect();
        assert_eq!(got, histogram);
        assert_eq!(d.algorithm(), DiffAlgorithm::Histogram);
    }
    assert!(differing > 10, "the search found only {differing} differing inputs");
}
