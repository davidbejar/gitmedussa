//! The text of one source line as the diff view shows it: lossy UTF-8, tabs at a fixed width,
//! control characters made visible, and a cap on the bytes that ever reach the text system.
//!
//! Pure: no GPUI. The line comes from the engine without its terminator (a CRLF file shows no
//! stray `\r`; see [`gitmedussa_core::diff::Line`]); a lone `\r` inside a line is a control
//! character like any other and is made visible here.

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
    let _ = raw;
    DisplayLine {
        text: String::new(),
        omitted: 0,
    }
}

/// Where the display text of source byte `source_offset` starts: the length in bytes of the text
/// [`display_line`] makes for the source before it. For a line cut at [`MAX_LINE_BYTES`] an offset
/// past the cut gives the length of the whole shown text. Step two (word-level marks) uses it to
/// move spans from source bytes to display bytes.
pub fn display_offset(raw: &[u8], source_offset: usize) -> usize {
    let _ = (raw, source_offset);
    usize::MAX
}

/// The display range of the source byte range `range`.
pub fn display_range(raw: &[u8], range: Range<usize>) -> Range<usize> {
    display_offset(raw, range.start)..display_offset(raw, range.end)
}

/// The marker after a truncated line: how much was left out.
pub fn truncation_marker(omitted: usize) -> String {
    let _ = omitted;
    String::new()
}

/// What follows the last line of a file that has no terminator.
pub const NO_NEWLINE_MARKER: &str = "\\ No newline at end of file";

#[cfg(test)]
mod tests {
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

    #[test]
    fn display_offsets_follow_tabs_and_wide_characters() {
        let raw = "a\tb€c".as_bytes();
        assert_eq!(display_offset(raw, 0), 0);
        assert_eq!(display_offset(raw, 1), 1);
        // After the tab (source byte 2): "a" plus three spaces.
        assert_eq!(display_offset(raw, 2), 4);
        assert_eq!(display_offset(raw, 3), 5);
        // After the euro sign (3 bytes) in the source and in the display alike.
        assert_eq!(display_offset(raw, 6), 8);
        assert_eq!(display_offset(raw, 7), 9);
        assert_eq!(display_range(raw, 2..4), 4..5);
    }

    #[test]
    fn an_offset_past_the_shown_part_is_the_end_of_the_shown_text() {
        let raw = vec![b'x'; 10_000];
        assert_eq!(display_offset(&raw, 9_000), MAX_LINE_BYTES);
        assert_eq!(display_offset(b"abc", 99), 3);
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
