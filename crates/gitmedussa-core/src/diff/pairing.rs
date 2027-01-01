//! Which removed line of a change block is compared with which added line. See [`LinePair`].

use super::file::{ChangeBlock, FileDiff};
use super::tokens::is_space;
use super::words::{MAX_WORD_LINE_BYTES, WordDiff, is_word, tokenize, word_diff};

/// The most removed lines, and the most added lines, of a block that are paired: a larger block
/// gets no pairs (every line is wholly removed or wholly added).
pub const MAX_PAIRING_BLOCK_LINES: usize = 64;

/// How many added lines past the last pair are tried for one removed line.
pub const PAIRING_WINDOW: usize = 16;

/// Two lines are paired when their similarity, in per mille, is strictly above this (400 is 40%).
pub const MIN_PAIR_SIMILARITY_PERMILLE: u32 = 400;

/// A removed line and the added line it is compared with: indices in the old and new file
/// (0-based). A good key for a cache of [`WordDiff`]s.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LinePair {
    /// Index in the old file.
    pub old: u32,
    /// Index in the new file.
    pub new: u32,
}

/// The pairs of one change block, in order: both indices grow from pair to pair, and no line is
/// in two pairs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BlockPairs {
    pairs: Vec<LinePair>,
}

impl BlockPairs {
    /// The pairs, in order.
    pub fn pairs(&self) -> &[LinePair] {
        &self.pairs
    }

    /// The added line paired with removed line `old` (an index in the old file).
    pub fn partner_of_old(&self, old: u32) -> Option<u32> {
        let at = self.pairs.binary_search_by_key(&old, |p| p.old).ok()?;
        Some(self.pairs[at].new)
    }

    /// The removed line paired with added line `new` (an index in the new file).
    pub fn partner_of_new(&self, new: u32) -> Option<u32> {
        let at = self.pairs.binary_search_by_key(&new, |p| p.new).ok()?;
        Some(self.pairs[at].old)
    }
}

/// One step through a change block, for the layouts that put a pair on one row.
pub(super) enum Step {
    /// Removed lines and added lines between two pairs (or before the first, or after the last);
    /// either range may be empty, not both.
    Gap {
        old: std::ops::Range<u32>,
        new: std::ops::Range<u32>,
    },
    /// A pair.
    Pair(LinePair),
}

/// Walks a block (its removed and added line ranges) pair by pair, as the design mockup lays it
/// out: the unpaired lines before a pair, then the pair; after the last pair the rest.
pub(super) fn steps(
    removed: std::ops::Range<u32>,
    added: std::ops::Range<u32>,
    pairs: &BlockPairs,
    mut emit: impl FnMut(Step),
) {
    let (mut old_at, mut new_at) = (removed.start, added.start);
    for pair in pairs.pairs() {
        if pair.old > old_at || pair.new > new_at {
            emit(Step::Gap {
                old: old_at..pair.old,
                new: new_at..pair.new,
            });
        }
        emit(Step::Pair(*pair));
        (old_at, new_at) = (pair.old + 1, pair.new + 1);
    }
    if removed.end > old_at || added.end > new_at {
        emit(Step::Gap {
            old: old_at..removed.end,
            new: new_at..added.end,
        });
    }
}

impl FileDiff {
    /// Pairs the removed lines of `block` (a block of this diff) with its added lines for word
    /// comparison, from the buffers that were diffed.
    ///
    /// # The rule
    ///
    /// Each line is reduced to the bag of its **words** (the word tokens of [`word_diff`]; if both
    /// lines have no word, the bag of their punctuation instead; if only one has none, they are
    /// not similar). The similarity of two lines is the Dice coefficient of their bags,
    /// `2 * shared / (words of one + words of the other)`, repeated words counted. Two lines are
    /// paired only when it is strictly above 40% ([`MIN_PAIR_SIMILARITY_PERMILLE`]): lines that
    /// share only `( ) ; .` are not.
    ///
    /// 1. When the block has as many removed lines as added ones and every i-th pair is similar,
    ///    line i is paired with line i.
    /// 2. Otherwise, going down the removed lines, each is paired with the most similar added
    ///    line (the first, on a tie) among the next [`PAIRING_WINDOW`] added lines after the
    ///    previous pair, if that is similar enough. So pairs never cross, a line is in at most one
    ///    pair, and the work per block is bounded.
    ///
    /// Lines without a pair are wholly removed or wholly added. A block with more than
    /// [`MAX_PAIRING_BLOCK_LINES`] lines on a side gets no pairs, and a line longer than
    /// [`MAX_WORD_LINE_BYTES`](super::MAX_WORD_LINE_BYTES) or with more than
    /// [`MAX_WORD_TOKENS`](super::MAX_WORD_TOKENS) tokens is never paired (its bytes are not
    /// read past the first cap).
    ///
    /// The rule is the one of the design mockup (greedy, in order, best above 0.4) with a cheaper
    /// similarity (shared words instead of an LCS of tokens), the window and rule 1. The cost is
    /// a few microseconds for a typical block; the view calls this per block when the block is
    /// laid out and keeps the result.
    pub fn pair_block(&self, old: &[u8], new: &[u8], block: &ChangeBlock) -> BlockPairs {
        let (removed, added) = (block.removed(), block.added());
        let (r, a) = (removed.len(), added.len());
        if r == 0 || a == 0 || r > MAX_PAIRING_BLOCK_LINES || a > MAX_PAIRING_BLOCK_LINES {
            return BlockPairs::default();
        }
        let mut bags = Bags::default();
        for i in removed.clone() {
            match self.old_line(old, i) {
                Some(line) => bags.push(line.text),
                None => return BlockPairs::default(),
            }
        }
        let split = bags.lines.len();
        for i in added.clone() {
            match self.new_line(new, i) {
                Some(line) => bags.push(line.text),
                None => return BlockPairs::default(),
            }
        }
        let similar = |i: usize, j: usize| bags.similarity(i, split + j);
        let mut pairs = Vec::new();
        if r == a && (0..r).all(|i| similar(i, i) > MIN_PAIR_SIMILARITY_PERMILLE) {
            pairs.extend((0..r).map(|i| (i, i)));
        } else {
            let mut from = 0;
            for i in 0..r {
                let mut best = None;
                let mut score = MIN_PAIR_SIMILARITY_PERMILLE;
                for j in from..a.min(from + PAIRING_WINDOW) {
                    let s = similar(i, j);
                    if s > score {
                        (best, score) = (Some(j), s);
                    }
                }
                if let Some(j) = best {
                    pairs.push((i, j));
                    from = j + 1;
                }
            }
        }
        BlockPairs {
            pairs: pairs
                .into_iter()
                .map(|(i, j)| LinePair {
                    old: removed.start + i as u32,
                    new: added.start + j as u32,
                })
                .collect(),
        }
    }

    /// The index in [`FileDiff::change_blocks`] of the block that removes line `line` of the old
    /// file, in time logarithmic in the number of blocks. `None` for a line that is not removed.
    pub fn block_index_of_old_line(&self, line: u32) -> Option<usize> {
        let blocks = self.change_blocks();
        let at = blocks.partition_point(|b| b.removed().end <= line);
        blocks.get(at).filter(|b| b.removed().contains(&line))?;
        Some(at)
    }

    /// The index in [`FileDiff::change_blocks`] of the block that adds line `line` of the new
    /// file. `None` for a line that is not added.
    pub fn block_index_of_new_line(&self, line: u32) -> Option<usize> {
        let blocks = self.change_blocks();
        let at = blocks.partition_point(|b| b.added().end <= line);
        blocks.get(at).filter(|b| b.added().contains(&line))?;
        Some(at)
    }

    /// The word-level changes of `pair`, from the buffers that were diffed, with the whitespace
    /// option the diff was computed with. `None` when a line is not in its buffer or a cap of
    /// [`word_diff`] is exceeded. Cache the result by `pair`.
    pub fn word_diff(&self, old: &[u8], new: &[u8], pair: LinePair) -> Option<WordDiff> {
        let (o, n) = (self.old_line(old, pair.old)?, self.new_line(new, pair.new)?);
        word_diff(o.text, n.text, self.ignore_whitespace())
    }
}

/// The bags of words of the lines of one block, in one buffer.
#[derive(Default)]
struct Bags {
    /// The sorted hashes of every line: its words, then its punctuation.
    hashes: Vec<u64>,
    lines: Vec<Bag>,
    starts: Vec<u32>,
}

#[derive(Clone, Copy)]
struct Bag {
    /// Where the line's words end in `hashes`; they start at `from`, its punctuation follows.
    from: u32,
    words_end: u32,
    end: u32,
    /// Over the caps: similar to nothing.
    unusable: bool,
}

impl Bags {
    fn push(&mut self, line: &[u8]) {
        let Bags {
            hashes,
            lines,
            starts,
        } = self;
        let from = hashes.len() as u32;
        starts.clear();
        if line.len() > MAX_WORD_LINE_BYTES || !tokenize(line, starts) {
            lines.push(Bag {
                from,
                words_end: from,
                end: from,
                unusable: true,
            });
            return;
        }
        let tokens = |wanted_word: bool| {
            starts.windows(2).filter_map(move |w| {
                let token = &line[w[0] as usize..w[1] as usize];
                (!is_space(token[0]) && is_word(token) == wanted_word).then(|| hash(token))
            })
        };
        hashes.extend(tokens(true));
        let words_end = hashes.len() as u32;
        hashes.extend(tokens(false));
        let end = hashes.len() as u32;
        hashes[from as usize..words_end as usize].sort_unstable();
        hashes[words_end as usize..end as usize].sort_unstable();
        lines.push(Bag {
            from,
            words_end,
            end,
            unusable: false,
        });
    }

    /// The similarity of lines `i` and `j`, in per mille.
    fn similarity(&self, i: usize, j: usize) -> u32 {
        let (a, b) = (self.lines[i], self.lines[j]);
        if a.unusable || b.unusable {
            return 0;
        }
        let (a_words, b_words) = (a.from..a.words_end, b.from..b.words_end);
        let (x, y) = if a_words.is_empty() && b_words.is_empty() {
            (
                &self.hashes[a.words_end as usize..a.end as usize],
                &self.hashes[b.words_end as usize..b.end as usize],
            )
        } else {
            (
                &self.hashes[a.from as usize..a.words_end as usize],
                &self.hashes[b.from as usize..b.words_end as usize],
            )
        };
        if x.is_empty() && y.is_empty() {
            // Two lines without a word or punctuation: both blank.
            return 1000;
        }
        let (mut p, mut q, mut shared) = (0, 0, 0u32);
        while p < x.len() && q < y.len() {
            match x[p].cmp(&y[q]) {
                std::cmp::Ordering::Less => p += 1,
                std::cmp::Ordering::Greater => q += 1,
                std::cmp::Ordering::Equal => {
                    shared += 1;
                    p += 1;
                    q += 1;
                }
            }
        }
        2000 * shared / (x.len() + y.len()) as u32
    }
}

/// FNV-1a of a token.
fn hash(token: &[u8]) -> u64 {
    token.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diff::DiffOptions;

    fn diff(old: &str, new: &str) -> FileDiff {
        FileDiff::compute(
            Some(old.as_bytes()),
            Some(new.as_bytes()),
            DiffOptions::default(),
        )
        .unwrap()
    }

    /// The pairs of the only block of the diff of two small files, as (removed text, added text).
    fn pairs_of<'a>(old: &'a str, new: &'a str) -> Vec<(&'a str, &'a str)> {
        let d = diff(old, new);
        assert_eq!(d.change_blocks().len(), 1, "one block expected");
        let pairs = d.pair_block(old.as_bytes(), new.as_bytes(), &d.change_blocks()[0]);
        pairs
            .pairs()
            .iter()
            .map(|p| {
                (
                    std::str::from_utf8(d.old_line(old.as_bytes(), p.old).unwrap().text).unwrap(),
                    std::str::from_utf8(d.new_line(new.as_bytes(), p.new).unwrap().text).unwrap(),
                )
            })
            .collect()
    }

    /// `a\n` + lines + `z\n` for both files, so that the lines are one block.
    fn block(old: &[&str], new: &[&str]) -> (String, String) {
        let wrap = |lines: &[&str]| {
            format!(
                "a\n{}z\n",
                lines.iter().map(|l| format!("{l}\n")).collect::<String>()
            )
        };
        (wrap(old), wrap(new))
    }

    #[test]
    fn the_design_mockups_pairs() {
        // The four blocks of the mockup's socket.ts diff, with the pairs its own rule gives
        // (run in a JavaScript engine): greedy, best match strictly above 0.4, in order.
        type Case<'a> = (&'a [&'a str], &'a [&'a str], &'a [(&'a str, &'a str)]);
        let cases: [Case; 4] = [
            (
                &["import { RECONNECT_DELAY_MS } from './constants';"],
                &[
                    "import { nextDelay } from './backoff';",
                    "import type { BackoffOptions } from './backoff';",
                ],
                &[(
                    "import { RECONNECT_DELAY_MS } from './constants';",
                    "import { nextDelay } from './backoff';",
                )],
            ),
            (
                &["  constructor(private readonly url: string) {"],
                &[
                    "  constructor(",
                    "    private readonly url: string,",
                    "    private readonly backoff: BackoffOptions = { baseMs: 500, maxMs: 30_000 },",
                    "  ) {",
                ],
                &[(
                    "  constructor(private readonly url: string) {",
                    "    private readonly url: string,",
                )],
            ),
            (
                &[
                    "    const delay = RECONNECT_DELAY_MS * (this.retries + 1);",
                    "    this.retries += 1;",
                ],
                &[
                    "    // Full jitter keeps a fleet of clients from reconnecting in lockstep.",
                    "    const delay = nextDelay(this.retries++, this.backoff);",
                ],
                &[(
                    "    const delay = RECONNECT_DELAY_MS * (this.retries + 1);",
                    "    const delay = nextDelay(this.retries++, this.backoff);",
                )],
            ),
            (
                &["    this.timer = setTimeout(() => this.open(), delay);"],
                &[
                    "    this.timer = setTimeout(() => {",
                    "      this.timer = null;",
                    "      this.open();",
                    "    }, delay);",
                ],
                &[(
                    "    this.timer = setTimeout(() => this.open(), delay);",
                    "    this.timer = setTimeout(() => {",
                )],
            ),
        ];
        for (removed, added, expected) in cases {
            let (old, new) = block(removed, added);
            assert_eq!(pairs_of(&old, &new), expected, "{removed:?}");
        }
    }

    #[test]
    fn unrelated_statements_that_share_only_punctuation_are_not_paired() {
        let (old, new) = block(&["foo.bar(a);"], &["baz.qux(b);"]);
        assert!(pairs_of(&old, &new).is_empty());
        let (old, new) = block(&["x = compute(a, b);"], &["return y.map(|z| z + 1);"]);
        assert!(pairs_of(&old, &new).is_empty());
    }

    #[test]
    fn a_line_changed_in_one_word_is_paired() {
        let (old, new) = block(&["return a;"], &["return b;"]);
        assert_eq!(pairs_of(&old, &new), [("return a;", "return b;")]);
        let (old, new) = block(&["    }"], &["    });"]);
        assert_eq!(pairs_of(&old, &new), [("    }", "    });")]);
    }

    #[test]
    fn blocks_with_the_same_count_pair_position_wise_when_every_pair_is_similar() {
        // Crosswise, the second removed line is closer to the first added one, but the rule is
        // predictable: line i with line i whenever all of them are similar.
        let (old, new) = block(
            &["let total = a + b;", "let total = a + b + c;"],
            &["let sum = a + b + c;", "let sum = a + b;"],
        );
        assert_eq!(
            pairs_of(&old, &new),
            [
                ("let total = a + b;", "let sum = a + b + c;"),
                ("let total = a + b + c;", "let sum = a + b;")
            ]
        );
    }

    #[test]
    fn a_pair_is_found_past_unrelated_added_lines() {
        let (old, new) = block(
            &["let total = a + b;"],
            &["// a comment", "// another one", "let sum = a + b;"],
        );
        assert_eq!(
            pairs_of(&old, &new),
            [("let total = a + b;", "let sum = a + b;")]
        );
    }

    #[test]
    fn pairs_keep_the_order_of_both_sides() {
        // The removed lines are `x1`, `x2`, `x3`; the added ones come in another order, so
        // pairs may not cross: later removed lines only pair with later added lines.
        let (old, new) = block(
            &["alpha beta gamma", "delta epsilon zeta"],
            &["delta epsilon zeta!", "alpha beta gamma!"],
        );
        let pairs = pairs_of(&old, &new);
        assert_eq!(pairs, [("alpha beta gamma", "alpha beta gamma!")]);
    }

    #[test]
    fn blank_lines_pair_with_blank_lines_only() {
        // A blank line changed only in its ending (CRLF to LF) is paired with its new self.
        let (old, new) = ("a\n\r\nz\n", "a\n\nz\n");
        assert_eq!(pairs_of(old, new), [("", "")]);
        let (old, new) = block(&[""], &["some words here"]);
        assert!(pairs_of(&old, &new).is_empty());
        let (old, new) = block(&[""], &["});"]);
        assert!(pairs_of(&old, &new).is_empty());
    }

    fn as_refs(v: &[String]) -> Vec<&str> {
        v.iter().map(String::as_str).collect()
    }

    #[test]
    fn a_block_over_the_cap_gets_no_pairs() {
        let lines = |n: usize, tag: &str| {
            (0..n)
                .map(|i| format!("let v{i} = {tag};"))
                .collect::<Vec<_>>()
        };
        let (o, n) = (
            lines(MAX_PAIRING_BLOCK_LINES, "1"),
            lines(MAX_PAIRING_BLOCK_LINES, "2"),
        );
        let (old, new) = block(&as_refs(&o), &as_refs(&n));
        assert_eq!(pairs_of(&old, &new).len(), MAX_PAIRING_BLOCK_LINES);
        let (o, n) = (
            lines(MAX_PAIRING_BLOCK_LINES + 1, "1"),
            lines(MAX_PAIRING_BLOCK_LINES + 1, "2"),
        );
        let (old, new) = block(&as_refs(&o), &as_refs(&n));
        assert!(pairs_of(&old, &new).is_empty());
        // One side over the cap is enough.
        let (old, new) = block(&as_refs(&o), &as_refs(&n)[..3]);
        assert!(pairs_of(&old, &new).is_empty());
    }

    #[test]
    fn only_a_window_of_added_lines_is_tried() {
        let filler: Vec<String> = (0..PAIRING_WINDOW)
            .map(|i| format!("// filler {i}"))
            .collect();
        let mut added: Vec<&str> = filler.iter().map(String::as_str).collect();
        added.push("let sum = a + b;");
        let (old, new) = block(&["let total = a + b;"], &added);
        assert!(
            pairs_of(&old, &new).is_empty(),
            "the match is the 17th added line"
        );
        added.remove(0);
        let (old, new) = block(&["let total = a + b;"], &added);
        assert_eq!(pairs_of(&old, &new).len(), 1);
    }

    #[test]
    fn on_a_tie_the_first_added_line_wins() {
        // Both added lines are as similar to the removed line (667 per mille); the earlier one
        // is taken, so the rule is predictable. Counts differ, so this is the greedy rule.
        let (old, new) = block(
            &["alpha beta zulu"],
            &["alpha beta yankee", "alpha beta xray"],
        );
        assert_eq!(
            pairs_of(&old, &new),
            [("alpha beta zulu", "alpha beta yankee")]
        );
    }

    #[test]
    fn a_similarity_of_exactly_400_per_mille_is_not_paired() {
        // Five words each, two shared: 2000 * 2 / 10 = 400, not strictly above the floor.
        assert_eq!(MIN_PAIR_SIMILARITY_PERMILLE, 400);
        // Rule 1 (as many lines as added lines, every pair similar).
        let (old, new) = block(&["one two aaa bbb ccc"], &["one two ddd eee fff"]);
        assert!(pairs_of(&old, &new).is_empty());
        // The greedy rule (the counts differ), for the first and for the second added line.
        let (old, new) = block(
            &["one two aaa bbb ccc"],
            &["one two ddd eee fff", "one two ggg hhh iii"],
        );
        assert!(pairs_of(&old, &new).is_empty());
        // Just above it (four and five words, two shared: 444) is paired, in both rules.
        let (old, new) = block(&["one two aaa bbb"], &["one two ddd eee fff"]);
        assert_eq!(pairs_of(&old, &new).len(), 1);
        let (old, new) = block(
            &["one two aaa bbb"],
            &["zzz yyy xxx", "one two ddd eee fff"],
        );
        assert_eq!(pairs_of(&old, &new).len(), 1);
    }

    #[test]
    fn lines_too_long_to_compare_are_not_paired() {
        let long = format!("let value = {};", "word ".repeat(2000));
        let (old, new) = block(&[&long], &[&format!("{long} // more")]);
        assert!(pairs_of(&old, &new).is_empty());
    }

    #[test]
    fn a_one_megabyte_line_is_not_read_into_the_comparison() {
        let big = "x".repeat(1 << 20);
        let (old, new) = block(&[&big], &[&format!("{big}y")]);
        let start = std::time::Instant::now();
        assert!(pairs_of(&old, &new).is_empty());
        assert!(start.elapsed() < std::time::Duration::from_millis(500));
    }

    #[test]
    fn pure_additions_and_removals_have_no_pairs() {
        let d = diff("a\nb\n", "a\nx\nb\n");
        let p = d.pair_block(b"a\nb\n", b"a\nx\nb\n", &d.change_blocks()[0]);
        assert!(p.pairs().is_empty());
    }

    #[test]
    fn a_pair_is_found_from_either_line_and_the_other_buffer_gives_none() {
        let (old, new) = block(&["return a;", "return b;"], &["return c;"]);
        let d = diff(&old, &new);
        let pairs = d.pair_block(old.as_bytes(), new.as_bytes(), &d.change_blocks()[0]);
        // Lines 1 and 2 of the old file, line 1 of the new file.
        assert_eq!(pairs.pairs(), [LinePair { old: 1, new: 1 }]);
        assert_eq!(pairs.partner_of_old(1), Some(1));
        assert_eq!(pairs.partner_of_old(2), None);
        assert_eq!(pairs.partner_of_new(1), Some(1));
        assert_eq!(pairs.partner_of_new(0), None);
        let none = d.pair_block(b"", b"", &d.change_blocks()[0]);
        assert!(none.pairs().is_empty());
    }

    #[test]
    fn the_block_of_a_line_is_found_by_binary_search() {
        let old = "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl\n";
        let new = "a\nB\nc\nd\ne\nf\ng\nh\ni\nj\nK\nK2\nl\n";
        let d = diff(old, new);
        assert_eq!(d.change_blocks().len(), 2);
        assert_eq!(d.block_index_of_old_line(0), None);
        assert_eq!(d.block_index_of_old_line(1), Some(0));
        assert_eq!(d.block_index_of_old_line(2), None);
        assert_eq!(d.block_index_of_old_line(10), Some(1));
        assert_eq!(d.block_index_of_old_line(11), None);
        assert_eq!(d.block_index_of_new_line(1), Some(0));
        assert_eq!(d.block_index_of_new_line(10), Some(1));
        assert_eq!(d.block_index_of_new_line(11), Some(1));
        assert_eq!(d.block_index_of_new_line(12), None);
        assert_eq!(d.block_index_of_new_line(99), None);
    }

    #[test]
    fn word_diff_of_a_pair_reads_the_lines_and_the_whitespace_option() {
        let old = "a\n  x  = 1;\nz\n";
        let new = "a\nx = 2;\nz\n";
        let d = diff(old, new);
        let pair = LinePair { old: 1, new: 1 };
        let w = d.word_diff(old.as_bytes(), new.as_bytes(), pair).unwrap();
        // Indentation and spacing differ, and so does the number.
        assert!(w.has_changes());
        let ws = FileDiff::compute(
            Some(old.as_bytes()),
            Some(new.as_bytes()),
            DiffOptions {
                ignore_whitespace: true,
                ..DiffOptions::default()
            },
        )
        .unwrap();
        let w = ws.word_diff(old.as_bytes(), new.as_bytes(), pair).unwrap();
        let removed: Vec<_> = w.removed_spans().collect();
        assert_eq!(removed.len(), 1);
        assert_eq!(
            &b"  x  = 1;"[removed[0].start as usize..removed[0].end as usize],
            b"1"
        );
        // A line that is not in the buffer gives nothing.
        assert!(d.word_diff(b"", b"", pair).is_none());
        assert!(
            d.word_diff(old.as_bytes(), new.as_bytes(), LinePair { old: 9, new: 1 })
                .is_none()
        );
    }

    #[test]
    fn random_blocks_pair_in_order_without_reusing_a_line() {
        let mut state = 99u64;
        let mut next = move || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 33) as u32
        };
        let words = ["let", "a", "b", "c", "(", ")", ";", "x1", "x2", "=", "+"];
        for _ in 0..300 {
            let (removed_count, added_count) = (next() % 12, next() % 12);
            let mut make = |count: u32| -> Vec<String> {
                (0..count)
                    .map(|_| {
                        (0..1 + next() % 6)
                            .map(|_| words[(next() % 11) as usize])
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .collect()
            };
            let removed = make(removed_count);
            let added = make(added_count);
            let r: Vec<&str> = removed.iter().map(String::as_str).collect();
            let a: Vec<&str> = added.iter().map(String::as_str).collect();
            let (old, new) = block(&r, &a);
            let d = diff(&old, &new);
            for b in d.change_blocks() {
                let p = d.pair_block(old.as_bytes(), new.as_bytes(), b);
                let mut last = (None, None);
                for pair in p.pairs() {
                    assert!(b.removed().contains(&pair.old) && b.added().contains(&pair.new));
                    assert!(
                        last.0 < Some(pair.old) && last.1 < Some(pair.new),
                        "{:?}",
                        p
                    );
                    last = (Some(pair.old), Some(pair.new));
                }
            }
        }
    }
}
