//! The text of one source line as the diff view shows it: lossy UTF-8, tabs at a fixed width,
//! control characters made visible, and a cap on the bytes that ever reach the text system.
//!
//! Pure: no GPUI. The line comes from the engine without its terminator (a CRLF file shows no
//! stray `\r`; see [`gitmedussa_core::diff::Line`]); a lone `\r` inside a line is a control
//! character like any other and is made visible here.

use super::format::group_digits;
use std::ops::Range;

/// The most source bytes of one line that are shaped and drawn. A longer line (a minified file)
/// shows its first `MAX_LINE_BYTES` bytes and a truncation marker, so a 1 MB line never reaches the
/// text system whole.
pub const MAX_LINE_BYTES: usize = 4096;

/// The width of a tab stop, in columns.
pub const TAB_WIDTH: usize = 4;

/// The replacement for bytes that are not UTF-8.
const REPLACEMENT: char = '\u{FFFD}';

/// One line ready to be shaped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayLine {
    /// The text to draw: no tab, no control character, no newline. At most [`MAX_LINE_BYTES`]
    /// source bytes' worth, but tabs may widen it.
    pub text: String,
    /// How many source bytes after the cut were left out; 0 when the whole line is shown.
    pub omitted: usize,
}

/// Makes `raw` (one line without its terminator) ready to draw.
pub fn display_line(raw: &[u8]) -> DisplayLine {
    display_ranges(raw, &[]).0
}

/// Makes `raw` ready to draw, and moves `spans` (byte ranges of `raw`, in any order) to the
/// display text, in one pass whatever the number of spans: a boundary goes to where the first
/// character that starts at or after it is drawn, so a span covers exactly the characters that
/// start inside it (a tab is its spaces, a character the engine shows as an escape is the whole
/// escape). A span past the cut at [`MAX_LINE_BYTES`] ends at the end of the shown text, and one
/// that starts there is empty: the result has one range for each span, in the same order, and an
/// empty range is not to be drawn.
pub fn display_ranges(raw: &[u8], spans: &[Range<usize>]) -> (DisplayLine, Vec<Range<usize>>) {
    let cut = cut_point(raw, MAX_LINE_BYTES);
    let mut bounds: Vec<usize> = spans.iter().flat_map(|s| [s.start, s.end]).collect();
    bounds.sort_unstable();
    bounds.dedup();
    let mut text = String::with_capacity(cut + 16);
    let mapped = render(&raw[..cut], &bounds, &mut text);
    // Every span edge is in `bounds`: its place there is the one that was mapped.
    let at = |offset: usize| mapped[bounds.partition_point(|&b| b < offset)];
    let ranges = spans.iter().map(|s| at(s.start)..at(s.end)).collect();
    (
        DisplayLine {
            text,
            omitted: raw.len() - cut,
        },
        ranges,
    )
}

/// One piece of a line made of pieces of two lines (the inline layout): its raw bytes and what
/// the piece is, for the spans [`compose`] reports.
pub struct Piece<'a, K> {
    /// The bytes.
    pub raw: &'a [u8],
    /// What the piece is.
    pub kind: K,
}

/// Joins `pieces` into one line ready to draw, with the display range of each piece whose kind
/// satisfies `marked` (empty pieces, and pieces past the cut, have no range). The tab stops run
/// over the whole line, not over each piece.
pub fn compose<K: Copy>(
    pieces: &[Piece<'_, K>],
    marked: impl Fn(K) -> bool,
) -> (DisplayLine, Vec<(Range<usize>, K)>) {
    let mut raw = Vec::with_capacity(pieces.iter().map(|p| p.raw.len()).sum());
    let mut spans = Vec::new();
    let mut kinds = Vec::new();
    for piece in pieces {
        let start = raw.len();
        raw.extend_from_slice(piece.raw);
        if marked(piece.kind) && !piece.raw.is_empty() {
            spans.push(start..raw.len());
            kinds.push(piece.kind);
        }
    }
    let (line, ranges) = display_ranges(&raw, &spans);
    let marks = ranges
        .into_iter()
        .zip(kinds)
        .filter(|(range, _)| !range.is_empty())
        .collect();
    (line, marks)
}

/// The marker after a truncated line: how much was left out.
pub fn truncation_marker(omitted: usize) -> String {
    let n = omitted as u64;
    let unit = if n == 1 { "byte" } else { "bytes" };
    format!("\u{2026} {} more {unit} not shown", group_digits(n))
}

/// The byte index at which a line of `raw` is cut so that at most `max` bytes are kept and no
/// character is split.
fn cut_point(raw: &[u8], max: usize) -> usize {
    if raw.len() <= max {
        return raw.len();
    }
    let mut cut = max;
    // A continuation byte (10xxxxxx) belongs to the character before it.
    while cut > 0 && raw[cut] & 0xC0 == 0x80 {
        cut -= 1;
    }
    cut
}

/// Appends the display text of `raw` to `out`. A column count carries the tab stops; each bad
/// UTF-8 sequence becomes one replacement character, as `String::from_utf8_lossy` does. `bounds`
/// are sorted source offsets; the result has, for each, the length of `out` when the first
/// character that starts at or after it was about to be written (the final length for a boundary
/// at or past the end).
fn render(raw: &[u8], bounds: &[usize], out: &mut String) -> Vec<usize> {
    let mut mapped = vec![0; bounds.len()];
    let mut next = 0;
    let mut column = 0;
    let mut source = 0;
    let mut mark = |source: usize, out: &String, next: &mut usize| {
        while *next < bounds.len() && bounds[*next] <= source {
            mapped[*next] = out.len();
            *next += 1;
        }
    };
    for chunk in raw.utf8_chunks() {
        for ch in chunk.valid().chars() {
            mark(source, out, &mut next);
            push(ch, &mut column, out);
            source += ch.len_utf8();
        }
        if !chunk.invalid().is_empty() {
            mark(source, out, &mut next);
            push(REPLACEMENT, &mut column, out);
            source += chunk.invalid().len();
        }
    }
    while next < bounds.len() {
        mapped[next] = out.len();
        next += 1;
    }
    mapped
}

/// Characters that change the direction of the text around them (the Unicode bidirectional
/// controls). A file can use them to make its text read differently from how it is stored, so
/// they are shown as visible escapes like the other control characters.
fn is_bidi_control(ch: char) -> bool {
    matches!(ch, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// One character as it is shown: a tab becomes spaces up to the next tab stop, a control
/// character its picture (`\r` becomes the carriage-return picture), a bidirectional control
/// its code point in brackets (`<U+202E>`), anything else itself.
fn push(ch: char, column: &mut usize, out: &mut String) {
    match ch {
        '\t' => {
            let spaces = TAB_WIDTH - *column % TAB_WIDTH;
            out.extend(std::iter::repeat_n(' ', spaces));
            *column += spaces;
        }
        // The control pictures U+2400..U+241F stand for 0x00..0x1F, U+2421 for 0x7F.
        '\0'..='\u{1f}' => {
            out.push(char::from_u32(0x2400 + u32::from(ch)).unwrap_or(REPLACEMENT));
            *column += 1;
        }
        '\u{7f}' => {
            out.push('\u{2421}');
            *column += 1;
        }
        ch if is_bidi_control(ch) => {
            let escape = format!("<U+{:04X}>", u32::from(ch));
            *column += escape.len();
            out.push_str(&escape);
        }
        _ => {
            out.push(ch);
            *column += 1;
        }
    }
}

/// What follows the last line of a file that has no terminator.
pub const NO_NEWLINE_MARKER: &str = "\\ No newline at end of file";

#[cfg(test)]
mod tests {
    #![allow(clippy::single_range_in_vec_init, clippy::cloned_ref_to_slice_refs)]
    use super::*;

    fn shown(raw: &[u8]) -> String {
        display_line(raw).text
    }

    #[test]
    fn plain_text_is_shown_as_it_is() {
        let line = display_line(b"let x = 1;");
        assert_eq!(line.text, "let x = 1;");
        assert_eq!(line.omitted, 0);
    }

    #[test]
    fn tabs_stop_at_fixed_columns() {
        assert_eq!(shown(b"\tx"), "    x");
        assert_eq!(shown(b"a\tb"), "a   b");
        assert_eq!(shown(b"abcd\te"), "abcd    e");
        assert_eq!(shown(b"\t\t"), "        ");
    }

    #[test]
    fn a_tab_after_a_wide_character_counts_characters_not_bytes() {
        // Two characters, then a tab to column 4.
        assert_eq!(shown("é€\tx".as_bytes()), "é€  x");
    }

    #[test]
    fn invalid_utf8_shows_a_replacement_character_for_each_bad_sequence() {
        assert_eq!(shown(b"a\xffb"), "a\u{FFFD}b");
        assert_eq!(shown(b"\xff\xfe"), "\u{FFFD}\u{FFFD}");
        // A truncated multi-byte sequence at the end.
        assert_eq!(shown(b"ok\xe2\x82"), "ok\u{FFFD}");
    }

    #[test]
    fn control_characters_are_made_visible_and_none_is_a_newline() {
        assert_eq!(shown(b"a\rb"), "a\u{240D}b");
        assert_eq!(shown(b"\x00\x1b[0m"), "\u{2400}\u{241B}[0m");
        assert_eq!(shown(b"\x7f"), "\u{2421}");
        for byte in 0u8..=255 {
            let text = shown(&[b'a', byte, b'b']);
            assert!(!text.contains('\n') && !text.contains('\r'), "byte {byte}");
            assert!(!text.contains('\t'), "byte {byte}");
        }
    }

    #[test]
    fn a_long_line_is_cut_at_the_cap_and_says_how_much_is_missing() {
        let raw = vec![b'x'; 1_000_000];
        let line = display_line(&raw);
        assert_eq!(line.text.len(), MAX_LINE_BYTES);
        assert_eq!(line.omitted, 1_000_000 - MAX_LINE_BYTES);
    }

    #[test]
    fn a_line_of_exactly_the_cap_is_not_cut() {
        let raw = vec![b'x'; MAX_LINE_BYTES];
        let line = display_line(&raw);
        assert_eq!(line.text.len(), MAX_LINE_BYTES);
        assert_eq!(line.omitted, 0);
    }

    #[test]
    fn the_cut_never_splits_a_character() {
        // "é" is two bytes: the cap falls in the middle of the last one.
        let mut raw = vec![b'x'; MAX_LINE_BYTES - 1];
        raw.extend_from_slice("éé".as_bytes());
        let line = display_line(&raw);
        assert_eq!(line.text.len(), MAX_LINE_BYTES - 1);
        assert!(!line.text.contains('\u{FFFD}'));
        assert_eq!(line.omitted, 4);
    }

    #[test]
    fn a_long_line_of_tabs_is_bounded_by_the_cap_times_the_tab_width() {
        let raw = vec![b'\t'; 1_000_000];
        let line = display_line(&raw);
        assert!(line.text.len() <= MAX_LINE_BYTES * TAB_WIDTH);
        assert_eq!(line.omitted, 1_000_000 - MAX_LINE_BYTES);
    }

    fn mapped(raw: &[u8], spans: &[Range<usize>]) -> Vec<Range<usize>> {
        display_ranges(raw, spans).1
    }

    #[test]
    fn spans_follow_tabs_and_wide_characters() {
        let raw = "a\tb\u{20ac}c".as_bytes();
        // "a", tab (3 spaces), "b", the euro sign (3 bytes), "c".
        assert_eq!(
            mapped(raw, &[0..1, 1..2, 2..3, 3..6, 6..7, 0..7]),
            [0..1, 1..4, 4..5, 5..8, 8..9, 0..9]
        );
        // A boundary inside a character moves to the end of the character.
        assert_eq!(mapped(raw, &[4..7]), [8..9]);
    }

    #[test]
    fn many_spans_are_mapped_in_one_pass_and_in_any_order() {
        let raw = "ab\tcd\tef".as_bytes();
        let spans = [7..9, 0..2, 3..5, 2..3];
        assert_eq!(mapped(raw, &spans), [9..10, 0..2, 4..6, 2..4]);
        // The same spans one at a time.
        for span in spans {
            assert_eq!(mapped(raw, &[span.clone()]), mapped(raw, &[span]));
        }
        assert!(mapped(raw, &[]).is_empty());
    }

    #[test]
    fn a_span_in_invalid_bytes_covers_their_replacement_character() {
        let raw = b"a\xff\xfeb";
        // Two bad bytes make two replacement characters (three bytes each in the display text).
        assert_eq!(mapped(raw, &[1..3]), [1..7]);
        assert_eq!(mapped(raw, &[3..4]), [7..8]);
    }

    #[test]
    fn a_span_cut_by_the_cap_ends_with_the_shown_text_and_one_past_it_is_empty() {
        let raw = vec![b'x'; 10_000];
        let (line, ranges) = display_ranges(&raw, &[4000..4200, 4096..4300, 5000..6000, 0..10]);
        assert_eq!(line.text.len(), MAX_LINE_BYTES);
        assert_eq!(
            ranges,
            [
                4000..MAX_LINE_BYTES,
                MAX_LINE_BYTES..MAX_LINE_BYTES,
                MAX_LINE_BYTES..MAX_LINE_BYTES,
                0..10
            ]
        );
        // The cut never splits a character, and the span ends where the shown text ends.
        let mut raw = vec![b'x'; MAX_LINE_BYTES - 1];
        raw.extend_from_slice("\u{e9}\u{e9}".as_bytes());
        let (line, ranges) = display_ranges(&raw, &[MAX_LINE_BYTES - 1..MAX_LINE_BYTES + 3]);
        assert_eq!(line.text.len(), MAX_LINE_BYTES - 1);
        assert_eq!(ranges, [MAX_LINE_BYTES - 1..MAX_LINE_BYTES - 1]);
    }

    #[test]
    fn display_line_is_display_ranges_without_spans() {
        for raw in [&b"a\tb"[..], b"\xff\x00", "\u{e9}\u{20ac}".as_bytes()] {
            assert_eq!(display_line(raw), display_ranges(raw, &[]).0);
        }
    }

    #[test]
    fn a_line_made_of_pieces_has_its_tab_stops_over_the_whole_line() {
        #[derive(Clone, Copy, PartialEq, Debug)]
        enum K {
            Same,
            Gone,
            New,
        }
        let pieces = [
            Piece {
                raw: b"ab",
                kind: K::Same,
            },
            Piece {
                raw: b"\tx",
                kind: K::Gone,
            },
            Piece {
                raw: b"",
                kind: K::New,
            },
            Piece {
                raw: b"\ty",
                kind: K::New,
            },
        ];
        let (line, marks) = compose(&pieces, |k| k != K::Same);
        // "ab" then a tab to column 4 (2 spaces), "x" (col 5), a tab to column 8 (3 spaces), "y".
        assert_eq!(line.text, "ab  x   y");
        assert_eq!(marks, [(2..5, K::Gone), (5..9, K::New)]);
    }

    #[test]
    fn bidirectional_controls_are_shown_as_visible_escapes() {
        assert_eq!(shown("a\u{202e}b".as_bytes()), "a<U+202E>b");
        for ch in [
            '\u{61c}', '\u{200e}', '\u{200f}', '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}',
            '\u{202e}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}',
        ] {
            let text = shown(format!("x{ch}y").as_bytes());
            assert!(
                !text.contains(ch),
                "U+{:04X} is drawn as it is",
                u32::from(ch)
            );
            assert!(text.starts_with("x<U+") && text.ends_with(">y"), "{text}");
        }
        // The escape counts as its characters for the tab stops and for spans.
        assert_eq!(shown("\u{202e}\tx".as_bytes()), "<U+202E>    x");
        assert_eq!(mapped("a\u{202e}b".as_bytes(), &[1..4]), [1..9]);
        // Ordinary text outside the controls is untouched.
        assert_eq!(shown("a\u{200b}\u{2060}b".as_bytes()), "a\u{200b}\u{2060}b");
    }

    #[test]
    fn the_truncation_marker_names_the_missing_bytes() {
        assert_eq!(
            truncation_marker(995_904),
            "\u{2026} 995,904 more bytes not shown"
        );
        assert_eq!(truncation_marker(1), "\u{2026} 1 more byte not shown");
    }
}
