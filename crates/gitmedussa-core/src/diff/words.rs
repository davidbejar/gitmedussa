//! Word-level changes inside one changed line. See [`word_diff`].
//!
//! # Tokens
//!
//! A line is cut into tokens that cover it without gaps, by bytes:
//!
//! - a **word**: a run of ASCII letters, digits and `_`, and of multi-byte letters and digits
//!   (any code point for which [`char::is_alphanumeric`] holds), so `caf\u{e9}` and `foo_bar2`
//!   are one token each;
//! - a **space**: a run of ` `, tab, `\n` and `\r` (the whitespace of Git's `-w`; vertical tab
//!   and form feed are not whitespace);
//! - anything else is a token **alone**: one ASCII punctuation byte, one whole multi-byte code
//!   point that is not a letter or digit (a symbol, an emoji, a combining mark), or one byte that
//!   is not valid UTF-8.
//!
//! A token boundary is always a code point boundary of valid UTF-8, so a mark never splits a
//! character. Nothing assumes UTF-8: invalid bytes are tokens of their own and nothing panics.
//! Camel-case words are not split, and strings and comments are not special: the rule is the same
//! for every language.
//!
//! # How the pair is compared
//!
//! The common start and end of the two token lists are cut off, and the middle is compared with
//! the Myers algorithm of `gix-imara-diff` (with its bound on the work). Changes closer together
//! than one non-blank byte are joined into one mark (`foo(a, b)` to `foo(x, y)` is one change
//! each side, as in the design mockup), so a line is not a confetti of marks. With ignore
//! whitespace, whitespace tokens are equal whatever their width and a change that is the same
//! after removing whitespace (`a b` to `ab`) is not a change.

use std::ops::Range;

use gix_imara_diff::{Algorithm, Diff, InternedInput};

use super::tokens::{LineKey, Tokens, is_space};

/// The longest line, in bytes, that [`word_diff`] looks at, on either side: a longer line gets
/// no word marks. Minified code and generated data are one line of megabytes; no one can read
/// word marks in them, and the work must not grow with them.
pub const MAX_WORD_LINE_BYTES: usize = 4096;

/// The most tokens [`word_diff`] compares on either side of a pair; a pair with more gets no
/// word marks.
pub const MAX_WORD_TOKENS: usize = 1024;

/// What one [`WordSegment`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SegmentKind {
    /// Text in both lines: the same bytes (under ignore-whitespace, the same non-whitespace
    /// bytes).
    Unchanged,
    /// Text only in the old line.
    Removed,
    /// Text only in the new line.
    Added,
}

/// A stretch of a pair of lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordSegment {
    /// What the stretch is.
    pub kind: SegmentKind,
    /// Its bytes in the old line; empty for [`SegmentKind::Added`] (positioned where the text
    /// would be).
    pub old: Range<u32>,
    /// Its bytes in the new line; empty for [`SegmentKind::Removed`].
    pub new: Range<u32>,
}

/// The word-level changes of a pair of lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordDiff {
    segments: Vec<WordSegment>,
}

impl WordDiff {
    /// The segments in order.
    pub fn segments(&self) -> &[WordSegment] {
        &self.segments
    }

    /// Whether any word is marked.
    pub fn has_changes(&self) -> bool {
        self.segments
            .iter()
            .any(|s| s.kind != SegmentKind::Unchanged)
    }

    /// The marked byte ranges of the old line.
    pub fn removed_spans(&self) -> impl Iterator<Item = Range<u32>> + '_ {
        self.segments
            .iter()
            .filter(|s| s.kind == SegmentKind::Removed)
            .map(|s| s.old.clone())
    }

    /// The marked byte ranges of the new line.
    pub fn added_spans(&self) -> impl Iterator<Item = Range<u32>> + '_ {
        self.segments
            .iter()
            .filter(|s| s.kind == SegmentKind::Added)
            .map(|s| s.new.clone())
    }
}

/// The word-level changes of the pair of lines `old` and `new`: line text, without the
/// terminator. The result says which byte ranges of each line to mark; see the module
/// documentation for the token rule.
///
/// `None` when a line is longer than [`MAX_WORD_LINE_BYTES`] or has more than
/// [`MAX_WORD_TOKENS`] tokens: such a pair gets no marks, and the work never grows with the line
/// (lines over the byte cap are refused before they are read). The caller pairs lines (see
/// [`FileDiff::pair_block`](super::FileDiff::pair_block)); `word_diff` marks whatever it is
/// given, so two unrelated lines get many marks.
///
/// With `ignore_whitespace`, whitespace differences are not changes.
pub fn word_diff(old: &[u8], new: &[u8], ignore_whitespace: bool) -> Option<WordDiff> {
    if old.len() > MAX_WORD_LINE_BYTES || new.len() > MAX_WORD_LINE_BYTES {
        return None;
    }
    if ignore_whitespace {
        compare::<true>(old, new)
    } else {
        compare::<false>(old, new)
    }
}

/// Whether a token (as [`tokenize`] cuts them) is a word.
pub(super) fn is_word(token: &[u8]) -> bool {
    char_class(token).0 == Class::Word
}

/// The length in bytes of the token at the start of `rest` (not empty).
fn token_len(rest: &[u8]) -> usize {
    let first = rest[0];
    if is_space(first) {
        return rest.iter().take_while(|&&b| is_space(b)).count();
    }
    let mut len = 0;
    while len < rest.len() {
        match char_class(&rest[len..]) {
            (Class::Word, n) => len += n,
            (_, n) => return if len == 0 { n } else { len },
        }
    }
    len
}

#[derive(PartialEq)]
enum Class {
    Word,
    Other,
}

/// The class and byte length of the character at the start of `rest`; invalid bytes are
/// [`Class::Other`], one byte at a time.
fn char_class(rest: &[u8]) -> (Class, usize) {
    let b = rest[0];
    if b < 0x80 {
        return if b.is_ascii_alphanumeric() || b == b'_' {
            (Class::Word, 1)
        } else {
            (Class::Other, 1)
        };
    }
    let len = match b {
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return (Class::Other, 1),
    };
    match rest
        .get(..len)
        .and_then(|bytes| std::str::from_utf8(bytes).ok())
        .and_then(|s| s.chars().next())
    {
        Some(c) if c.is_alphanumeric() => (Class::Word, len),
        Some(_) => (Class::Other, len),
        None => (Class::Other, 1),
    }
}

/// Cuts `line` into tokens: `starts` gets the offset of each token and then the length of the
/// line. `false` when there are more than [`MAX_WORD_TOKENS`] tokens.
pub(super) fn tokenize(line: &[u8], starts: &mut Vec<u32>) -> bool {
    let mut at = 0;
    while at < line.len() {
        if starts.len() >= MAX_WORD_TOKENS {
            return false;
        }
        starts.push(at as u32);
        at += token_len(&line[at..]);
    }
    starts.push(line.len() as u32);
    true
}

/// A change: the old and the new tokens that replace each other (either side may be empty).
type Group = (Range<u32>, Range<u32>);

fn compare<const W: bool>(old: &[u8], new: &[u8]) -> Option<WordDiff> {
    if old == new {
        let segments = if old.is_empty() {
            Vec::new()
        } else {
            vec![WordSegment {
                kind: SegmentKind::Unchanged,
                old: 0..old.len() as u32,
                new: 0..new.len() as u32,
            }]
        };
        return Some(WordDiff { segments });
    }
    let mut old_starts = Vec::with_capacity(old.len().min(MAX_WORD_TOKENS) / 2 + 2);
    let mut new_starts = Vec::with_capacity(new.len().min(MAX_WORD_TOKENS) / 2 + 2);
    if !tokenize(old, &mut old_starts) || !tokenize(new, &mut new_starts) {
        return None;
    }
    let (old_count, new_count) = (old_starts.len() - 1, new_starts.len() - 1);
    let same = |i: usize, j: usize| {
        let a = &old[old_starts[i] as usize..old_starts[i + 1] as usize];
        let b = &new[new_starts[j] as usize..new_starts[j + 1] as usize];
        LineKey::<W>::key(a) == LineKey::<W>::key(b)
    };
    // Cut off the common start and end; most pairs differ in the middle only.
    let mut head = 0;
    while head < old_count && head < new_count && same(head, head) {
        head += 1;
    }
    let mut tail = 0;
    while tail < old_count - head
        && tail < new_count - head
        && same(old_count - 1 - tail, new_count - 1 - tail)
    {
        tail += 1;
    }
    let (old_mid, new_mid) = (head..old_count - tail, head..new_count - tail);

    let mut groups: Vec<Group> = Vec::new();
    if old_mid.is_empty() && new_mid.is_empty() {
        // Equal under the whitespace rule (the byte test above missed it).
    } else if old_mid.is_empty() || new_mid.is_empty() {
        groups.push((
            old_mid.start as u32..old_mid.end as u32,
            new_mid.start as u32..new_mid.end as u32,
        ));
    } else {
        let input = InternedInput::new(
            Tokens::<W>::new(old, &old_starts[old_mid.start..=old_mid.end]),
            Tokens::<W>::new(new, &new_starts[new_mid.start..=new_mid.end]),
        );
        let diff = Diff::compute(Algorithm::Myers, &input);
        let (o, n) = (old_mid.start as u32, new_mid.start as u32);
        groups.extend(diff.hunks().map(|h| {
            (
                h.before.start + o..h.before.end + o,
                h.after.start + n..h.after.end + n,
            )
        }));
    }

    if W {
        // Whitespace tokens always compare equal, but a change can still carry whitespace: trim
        // it off the edges of each side (it is unchanged as far as ignore-whitespace goes), and
        // drop what is then the same text (`a b` to `ab`).
        let is_blank =
            |text: &[u8], starts: &[u32], i: u32| is_space(text[starts[i as usize] as usize]);
        groups.retain_mut(|(o, n)| {
            for (range, text, starts) in [(&mut *o, old, &old_starts), (&mut *n, new, &new_starts)]
            {
                while range.start < range.end && is_blank(text, starts, range.start) {
                    range.start += 1;
                }
                while range.start < range.end && is_blank(text, starts, range.end - 1) {
                    range.end -= 1;
                }
            }
            let a = old[old_starts[o.start as usize] as usize..old_starts[o.end as usize] as usize]
                .iter()
                .filter(|&&b| !is_space(b));
            let b = new[new_starts[n.start as usize] as usize..new_starts[n.end as usize] as usize]
                .iter()
                .filter(|&&b| !is_space(b));
            !a.eq(b)
        });
    }
    let groups = join_islands(old, &old_starts, groups);

    // Segments, from the byte positions of the tokens.
    let mut segments = Vec::with_capacity(groups.len() * 3 + 1);
    let (mut old_at, mut new_at) = (0u32, 0u32);
    for (o, n) in &groups {
        let (old_to, new_to) = (old_starts[o.start as usize], new_starts[n.start as usize]);
        if old_to > old_at || new_to > new_at {
            segments.push(WordSegment {
                kind: SegmentKind::Unchanged,
                old: old_at..old_to,
                new: new_at..new_to,
            });
        }
        let (old_end, new_end) = (old_starts[o.end as usize], new_starts[n.end as usize]);
        if old_end > old_to {
            segments.push(WordSegment {
                kind: SegmentKind::Removed,
                old: old_to..old_end,
                new: new_to..new_to,
            });
        }
        if new_end > new_to {
            segments.push(WordSegment {
                kind: SegmentKind::Added,
                old: old_end..old_end,
                new: new_to..new_end,
            });
        }
        (old_at, new_at) = (old_end, new_end);
    }
    if (old_at as usize) < old.len() || (new_at as usize) < new.len() {
        segments.push(WordSegment {
            kind: SegmentKind::Unchanged,
            old: old_at..old.len() as u32,
            new: new_at..new.len() as u32,
        });
    }
    Some(WordDiff { segments })
}

/// Joins changes that have at most one non-blank byte between them (and so are not worth two
/// marks), as the design mockup does.
fn join_islands(old: &[u8], old_starts: &[u32], groups: Vec<Group>) -> Vec<Group> {
    let mut joined: Vec<Group> = Vec::with_capacity(groups.len());
    for (o, n) in groups {
        if let Some((po, pn)) = joined.last_mut() {
            let island =
                &old[old_starts[po.end as usize] as usize..old_starts[o.start as usize] as usize];
            if island.iter().filter(|&&b| !is_space(b)).take(2).count() <= 1 {
                po.end = o.end;
                pn.end = n.end;
                continue;
            }
        }
        joined.push((o, n));
    }
    joined
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text<'a>(line: &'a [u8], r: &Range<u32>) -> &'a str {
        std::str::from_utf8(&line[r.start as usize..r.end as usize]).unwrap()
    }

    fn marks<'a>(old: &'a str, new: &'a str, ws: bool) -> (Vec<&'a str>, Vec<&'a str>) {
        let d = word_diff(old.as_bytes(), new.as_bytes(), ws).expect("within the caps");
        (
            d.removed_spans()
                .map(|r| text(old.as_bytes(), &r))
                .collect(),
            d.added_spans().map(|r| text(new.as_bytes(), &r)).collect(),
        )
    }

    #[test]
    fn changed_words_are_marked_on_each_side() {
        // From the design mockup's first hunk.
        let (r, a) = marks(
            "import { RECONNECT_DELAY_MS } from './constants';",
            "import { nextDelay } from './backoff';",
            false,
        );
        assert_eq!(r, ["RECONNECT_DELAY_MS", "constants"]);
        assert_eq!(a, ["nextDelay", "backoff"]);
    }

    #[test]
    fn identical_lines_have_no_marks_and_one_unchanged_segment() {
        let d = word_diff(b"let x = 1;", b"let x = 1;", false).unwrap();
        assert!(!d.has_changes());
        assert_eq!(
            d.segments(),
            [WordSegment {
                kind: SegmentKind::Unchanged,
                old: 0..10,
                new: 0..10
            }]
        );
        let d = word_diff(b"", b"", false).unwrap();
        assert!(d.segments().is_empty());
    }

    #[test]
    fn a_pure_insertion_and_a_pure_deletion() {
        let (r, a) = marks("call(a)", "call(a, b)", false);
        assert_eq!((r, a), (vec![], vec![", b"]));
        let (r, a) = marks("call(a, b)", "call(a)", false);
        assert_eq!((r, a), (vec![", b"], vec![]));
    }

    #[test]
    fn an_empty_side_marks_the_whole_other_line() {
        let (r, a) = marks("", "new text", false);
        assert_eq!((r, a), (vec![], vec!["new text"]));
        let (r, a) = marks("old text", "", false);
        assert_eq!((r, a), (vec!["old text"], vec![]));
    }

    #[test]
    fn a_replacement_is_a_removed_segment_then_an_added_one_at_the_same_place() {
        let d = word_diff(b"let a = 1;", b"let b = 1;", false).unwrap();
        assert_eq!(
            d.segments(),
            [
                WordSegment {
                    kind: SegmentKind::Unchanged,
                    old: 0..4,
                    new: 0..4
                },
                WordSegment {
                    kind: SegmentKind::Removed,
                    old: 4..5,
                    new: 4..4
                },
                WordSegment {
                    kind: SegmentKind::Added,
                    old: 5..5,
                    new: 4..5
                },
                WordSegment {
                    kind: SegmentKind::Unchanged,
                    old: 5..10,
                    new: 5..10
                },
            ]
        );
    }

    #[test]
    fn a_one_byte_island_between_two_changes_is_absorbed() {
        // `, ` has one non-blank byte: one mark, not three.
        let (r, a) = marks("foo(a, b)", "foo(x, y)", false);
        assert_eq!((r, a), (vec!["a, b"], vec!["x, y"]));
        // A longer island stays unchanged.
        let (r, a) = marks("foo(a, bar, b)", "foo(x, bar, y)", false);
        assert_eq!((r, a), (vec!["a", "b"], vec!["x", "y"]));
    }

    #[test]
    fn whitespace_between_two_changed_words_joins_them() {
        let (r, a) = marks("if aa bb {", "if cc dd {", false);
        assert_eq!((r, a), (vec!["aa bb"], vec!["cc dd"]));
    }

    #[test]
    fn a_word_with_a_multibyte_letter_is_marked_whole() {
        let (r, a) = marks("un caf\u{e9} noir", "un caf\u{e8} noir", false);
        assert_eq!((r, a), (vec!["caf\u{e9}"], vec!["caf\u{e8}"]));
        let (r, a) = marks("na\u{ef}ve idea", "naive idea", false);
        assert_eq!((r, a), (vec!["na\u{ef}ve"], vec!["naive"]));
    }

    #[test]
    fn a_symbol_outside_the_basic_letters_is_one_token_never_split() {
        let (r, a) = marks("x \u{1f600} y", "x \u{1f389} y", false);
        assert_eq!((r, a), (vec!["\u{1f600}"], vec!["\u{1f389}"]));
    }

    #[test]
    fn text_that_is_not_utf8_does_not_panic_and_marks_the_bad_bytes() {
        let old: &[u8] = b"caf\xe9 au lait";
        let new: &[u8] = "caf\u{e9} au lait".as_bytes();
        let d = word_diff(old, new, false).unwrap();
        assert!(d.has_changes());
        // Truncated sequences and lone continuation bytes, on both sides.
        for (a, b) in [
            (&b"\xe2\x82"[..], &b"\x82\xe2"[..]),
            (b"\xff\xfe\xfd", b"\xfd"),
            (b"a\xc3", b"a\xc3\xa9"),
        ] {
            assert!(word_diff(a, b, false).is_some());
        }
    }

    #[test]
    fn whitespace_changes_are_marked_unless_ignored() {
        let (r, a) = marks("a  b", "a b", false);
        assert_eq!((r, a), (vec!["  "], vec![" "]));
        let d = word_diff(b"a  b", b"a b", true).unwrap();
        assert!(!d.has_changes());
        // Different widths of whitespace still pair up as unchanged text.
        assert_eq!(d.segments().len(), 1);
        assert_eq!(d.segments()[0].old, 0..4);
        assert_eq!(d.segments()[0].new, 0..3);
    }

    #[test]
    fn splitting_a_word_on_whitespace_is_not_marked_when_ignoring_whitespace() {
        assert!(!word_diff(b"a b", b"ab", true).unwrap().has_changes());
        assert!(word_diff(b"a b", b"ab", false).unwrap().has_changes());
        // The real change next to it is still marked.
        let (r, a) = marks("foo( x )", "foo(y)", true);
        assert_eq!((r, a), (vec!["x"], vec!["y"]));
    }

    #[test]
    fn an_indentation_change_is_a_mark_unless_ignoring_whitespace() {
        let (r, a) = marks("  call()", "    call()", false);
        assert_eq!((r, a), (vec!["  "], vec!["    "]));
        assert!(
            !word_diff(b"  call()", b"    call()", true)
                .unwrap()
                .has_changes()
        );
    }

    #[test]
    fn vertical_tab_and_form_feed_are_not_whitespace_when_ignoring_whitespace() {
        assert!(word_diff(b"a\x0bb", b"ab", true).unwrap().has_changes());
        assert!(word_diff(b"ab\x0c", b"ab", true).unwrap().has_changes());
    }

    #[test]
    fn lines_over_the_caps_get_no_marks() {
        let long = vec![b'a'; MAX_WORD_LINE_BYTES + 1];
        assert!(word_diff(&long, b"a", false).is_none());
        assert!(word_diff(b"a", &long, false).is_none());
        let at_cap = vec![b'a'; MAX_WORD_LINE_BYTES];
        assert!(word_diff(&at_cap, b"a", false).is_some());
        // Tokens: "a " is two tokens.
        let tokens = |n: usize| "a ".repeat(n / 2).into_bytes();
        assert!(word_diff(&tokens(MAX_WORD_TOKENS), b"a", false).is_some());
        assert!(word_diff(&tokens(MAX_WORD_TOKENS + 2), b"a", false).is_none());
        assert!(word_diff(b"a", &tokens(MAX_WORD_TOKENS + 2), false).is_none());
    }

    #[test]
    fn the_token_cap_is_exactly_1024_a_side() {
        // "a " is two tokens; one more byte makes an odd count.
        let tokens = |n: usize| -> Vec<u8> {
            let mut v = "a ".repeat(n / 2).into_bytes();
            if n % 2 == 1 {
                v.push(b'b');
            }
            v
        };
        assert_eq!(MAX_WORD_TOKENS, 1024);
        for (n, accepted) in [(1023, true), (1024, true), (1025, false), (1026, false)] {
            assert_eq!(
                word_diff(&tokens(n), b"c", false).is_some(),
                accepted,
                "{n} old"
            );
            assert_eq!(
                word_diff(b"c", &tokens(n), false).is_some(),
                accepted,
                "{n} new"
            );
        }
    }

    #[test]
    fn a_digit_outside_ascii_is_part_of_a_word() {
        // U+0663 and U+0664 are digits (numeric, not alphabetic): the word is marked whole.
        let (r, a) = marks("x\u{663}y z", "x\u{664}y z", false);
        assert_eq!((r, a), (vec!["x\u{663}y"], vec!["x\u{664}y"]));
        let (r, a) = marks("\u{663}\u{665}", "\u{664}\u{665}", false);
        assert_eq!((r, a), (vec!["\u{663}\u{665}"], vec!["\u{664}\u{665}"]));
    }

    fn span(start: u32, end: u32) -> Range<u32> {
        start..end
    }

    #[test]
    fn an_invalid_lead_byte_is_a_token_of_one_byte() {
        // `\xc3(` is the lead of a two-byte letter followed by `(`: two tokens, so only the
        // changed `(` is marked, not the lead byte with it.
        let marked = |a: &[u8], b: &[u8]| {
            let d = word_diff(a, b, false).unwrap();
            (
                d.removed_spans().collect::<Vec<_>>(),
                d.added_spans().collect::<Vec<_>>(),
            )
        };
        assert_eq!(
            marked(b"\xc3(", b"\xc3)"),
            (vec![span(1, 2)], vec![span(1, 2)])
        );
        // A truncated three-byte sequence: each of its bytes is a token.
        assert_eq!(
            marked(b"\xe2\x82(", b"\xe2\x82)"),
            (vec![span(2, 3)], vec![span(2, 3)])
        );
        // Bytes that can never start a sequence.
        assert_eq!(
            marked(b"\xff(", b"\xff)"),
            (vec![span(1, 2)], vec![span(1, 2)])
        );
        assert_eq!(
            marked(b"\xc0(", b"\xc0)"),
            (vec![span(1, 2)], vec![span(1, 2)])
        );
    }

    #[test]
    fn a_megabyte_on_one_line_is_refused_at_once() {
        let big = vec![b'x'; 1 << 20];
        let other = vec![b'y'; 1 << 20];
        let start = std::time::Instant::now();
        assert!(word_diff(&big, &other, false).is_none());
        assert!(start.elapsed() < std::time::Duration::from_millis(100));
    }

    #[test]
    fn worst_cases_at_the_caps_stay_fast() {
        // Nothing in common; everything the same token; alternating tokens.
        let word = |i: usize| format!("w{i} ");
        let a: String = (0..MAX_WORD_TOKENS / 2).map(word).collect();
        let b: String = (0..MAX_WORD_TOKENS / 2)
            .map(|i| word(i + 100_000))
            .collect();
        let same_a = "x ".repeat(MAX_WORD_TOKENS / 2);
        let same_b = "x x y ".repeat(MAX_WORD_TOKENS / 6);
        let alt_a = "a(".repeat(MAX_WORD_TOKENS / 2);
        let alt_b = "(a".repeat(MAX_WORD_TOKENS / 2);
        let start = std::time::Instant::now();
        for (x, y) in [(&a, &b), (&same_a, &same_b), (&alt_a, &alt_b)] {
            for ws in [false, true] {
                let d = word_diff(x.as_bytes(), y.as_bytes(), ws).expect("within the caps");
                let _ = d.has_changes();
            }
        }
        assert!(start.elapsed() < std::time::Duration::from_secs(2));
    }

    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u32 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 33) as u32
        }
    }

    /// A line of random pieces: words, spaces, punctuation, multi-byte letters, symbols and, if
    /// `raw`, stray bytes.
    fn random_line(rng: &mut Rng, raw: bool) -> Vec<u8> {
        const PIECES: [&str; 16] = [
            "foo",
            "bar",
            "x",
            "(",
            ")",
            ",",
            ".",
            " ",
            "  ",
            "\t",
            "caf\u{e9}",
            "\u{4e2d}\u{6587}",
            "\u{1f600}",
            "_id",
            "42",
            ";",
        ];
        let mut line = Vec::new();
        for _ in 0..rng.next() % 14 {
            if raw && rng.next().is_multiple_of(9) {
                line.push([0xe9u8, 0xff, 0x80, 0xc3, 0xe2][(rng.next() % 5) as usize]);
            } else {
                line.extend_from_slice(PIECES[(rng.next() % 16) as usize].as_bytes());
            }
        }
        line
    }

    fn non_ws(bytes: &[u8]) -> Vec<u8> {
        bytes
            .iter()
            .copied()
            .filter(|b| !matches!(b, b' ' | b'\t' | b'\n' | b'\r'))
            .collect()
    }

    /// The properties every result has, for any pair.
    fn check(old: &[u8], new: &[u8], ws: bool) {
        let d = word_diff(old, new, ws).expect("within the caps");
        let (mut o, mut n) = (0u32, 0u32);
        let mut changed: (Vec<u8>, Vec<u8>) = (vec![], vec![]);
        let flush = |changed: &mut (Vec<u8>, Vec<u8>)| {
            if ws && (!changed.0.is_empty() || !changed.1.is_empty()) {
                assert_ne!(
                    non_ws(&changed.0),
                    non_ws(&changed.1),
                    "a mark that is only whitespace: {old:?} {new:?}"
                );
            }
            *changed = (vec![], vec![]);
        };
        let mut previous = None;
        for s in d.segments() {
            // The segments of each side follow one another and cover the whole line.
            assert_eq!(s.old.start, o, "{old:?} {new:?} {:?}", d.segments());
            assert_eq!(s.new.start, n, "{old:?} {new:?} {:?}", d.segments());
            let (old_bytes, new_bytes) = (
                &old[s.old.start as usize..s.old.end as usize],
                &new[s.new.start as usize..s.new.end as usize],
            );
            match s.kind {
                SegmentKind::Unchanged => {
                    flush(&mut changed);
                    assert!(!old_bytes.is_empty() || !new_bytes.is_empty());
                    if ws {
                        assert_eq!(non_ws(old_bytes), non_ws(new_bytes));
                    } else {
                        assert_eq!(old_bytes, new_bytes);
                    }
                    assert_ne!(previous, Some(SegmentKind::Unchanged), "adjacent unchanged");
                }
                SegmentKind::Removed => {
                    assert!(!old_bytes.is_empty() && new_bytes.is_empty());
                    changed.0.extend_from_slice(old_bytes);
                }
                SegmentKind::Added => {
                    assert!(old_bytes.is_empty() && !new_bytes.is_empty());
                    changed.1.extend_from_slice(new_bytes);
                }
            }
            previous = Some(s.kind);
            (o, n) = (s.old.end, s.new.end);
        }
        flush(&mut changed);
        assert_eq!((o as usize, n as usize), (old.len(), new.len()), "coverage");
        // Valid UTF-8 stays valid: no mark starts or ends inside a code point.
        if let (Ok(a), Ok(b)) = (std::str::from_utf8(old), std::str::from_utf8(new)) {
            for s in d.segments() {
                assert!(
                    a.is_char_boundary(s.old.start as usize)
                        && a.is_char_boundary(s.old.end as usize)
                );
                assert!(
                    b.is_char_boundary(s.new.start as usize)
                        && b.is_char_boundary(s.new.end as usize)
                );
            }
        }
        // A text and itself never has marks.
        assert!(!word_diff(old, old, ws).unwrap().has_changes());
    }

    #[test]
    fn random_pairs_keep_the_invariants() {
        let mut rng = Rng(2024);
        for case in 0..3000 {
            let raw = case % 4 == 0;
            let old = random_line(&mut rng, raw);
            // Half of the pairs are edits of the old line, half unrelated.
            let new = if case % 2 == 0 {
                random_line(&mut rng, raw)
            } else {
                let mut v = old.clone();
                let piece = random_line(&mut rng, raw);
                let at = rng.next() as usize % (v.len() + 1);
                let cut = (at + (rng.next() % 4) as usize).min(v.len());
                v.splice(at..cut, piece);
                v
            };
            for ws in [false, true] {
                check(&old, &new, ws);
            }
        }
    }
}
