//! Lines of a byte buffer: where each starts, and what each looks like without its terminator.
//!
//! Content is bytes. A line ends after a `\n`; a `\r` directly before it belongs to the
//! terminator (CRLF), a lone `\r` stays in the text, as in Git. The final line may have no
//! terminator at all, which is what "No newline at end of file" reports.

use std::ops::Range;

use gix_imara_diff::sources::byte_lines;

use super::DiffError;

/// The longest side the line tables can address, in bytes (1 GiB). Line starts are stored as
/// `u32`; this limit also keeps the row numbers of a diff (at most about the lines of both sides
/// plus the hunk headers) inside a `u32`.
pub const MAX_SIDE_BYTES: usize = 1 << 30;

/// Checks a buffer length against [`MAX_SIDE_BYTES`].
pub(crate) fn check_buffer_len(bytes: usize) -> Result<(), DiffError> {
    if bytes > MAX_SIDE_BYTES {
        Err(DiffError::InputTooLarge { bytes })
    } else {
        Ok(())
    }
}

/// How a line ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineEnding {
    /// `\n`.
    Lf,
    /// `\r\n`.
    CrLf,
    /// No terminator: only the last line of a buffer can end this way ("No newline at end of
    /// file").
    None,
}

/// One line: its text without the terminator, and the terminator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line<'a> {
    /// The bytes of the line without `\n` or `\r\n`. Not necessarily UTF-8; the view converts
    /// lossily for display.
    pub text: &'a [u8],
    /// How the line ended in the buffer.
    pub ending: LineEnding,
}

impl<'a> Line<'a> {
    pub(crate) fn from_raw(raw: &'a [u8]) -> Line<'a> {
        match raw {
            [text @ .., b'\r', b'\n'] => Line {
                text,
                ending: LineEnding::CrLf,
            },
            [text @ .., b'\n'] => Line {
                text,
                ending: LineEnding::Lf,
            },
            text => Line {
                text,
                ending: LineEnding::None,
            },
        }
    }
}

/// The start offset of every line of one buffer: 4 bytes per line, no text copied.
///
/// The index does not hold the buffer; the methods that return bytes take it, and give `None` when
/// it is not the buffer the index was built from (shorter than the lines claim).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LineIndex {
    /// `line_count + 1` offsets; the last is the length of the buffer. Empty for a default index.
    starts: Vec<u32>,
    ends_without_newline: bool,
}

impl LineIndex {
    /// Indexes the lines of `data`. Fails only when `data` is longer than [`MAX_SIDE_BYTES`].
    pub fn new(data: &[u8]) -> Result<LineIndex, DiffError> {
        check_buffer_len(data.len())?;
        let mut starts = Vec::with_capacity(estimate_lines(data));
        let mut at = 0usize;
        for line in byte_lines(data) {
            starts.push(at as u32);
            at += line.len();
        }
        starts.push(at as u32);
        // The estimate above is a guess; do not keep the slack.
        starts.shrink_to_fit();
        Ok(LineIndex {
            starts,
            ends_without_newline: data.last().is_some_and(|&b| b != b'\n'),
        })
    }

    /// The number of lines (a final line without a terminator counts).
    pub fn line_count(&self) -> u32 {
        self.starts.len().saturating_sub(1) as u32
    }

    /// The length in bytes of the buffer that was indexed.
    pub fn byte_len(&self) -> usize {
        self.starts.last().map_or(0, |&n| n as usize)
    }

    /// Whether the last line has no terminator (false for an empty buffer).
    pub fn ends_without_newline(&self) -> bool {
        self.ends_without_newline
    }

    /// The bytes of line `index` (0-based) with its terminator.
    pub fn raw_line<'a>(&self, data: &'a [u8], index: u32) -> Option<&'a [u8]> {
        self.raw_range(data, index..index.checked_add(1)?)
            .filter(|_| index < self.line_count())
    }

    /// The bytes of the lines in `range`, terminators included, as one slice. `None` when the
    /// range is past the last line or `data` is not the indexed buffer.
    pub fn raw_range<'a>(&self, data: &'a [u8], range: Range<u32>) -> Option<&'a [u8]> {
        if range.start > range.end || range.end > self.line_count() {
            return None;
        }
        let start = *self.starts.get(range.start as usize)? as usize;
        let end = *self.starts.get(range.end as usize)? as usize;
        data.get(start..end)
    }

    /// Line `index` (0-based) split into text and terminator.
    pub fn line<'a>(&self, data: &'a [u8], index: u32) -> Option<Line<'a>> {
        self.raw_line(data, index).map(Line::from_raw)
    }

    /// The lines in `range`, in order; the iterator is empty when the range does not fit.
    pub fn lines<'a>(
        &'a self,
        data: &'a [u8],
        range: Range<u32>,
    ) -> impl Iterator<Item = Line<'a>> {
        let ok = range.start <= range.end && range.end <= self.line_count();
        let range = if ok { range } else { 0..0 };
        range.filter_map(move |i| self.line(data, i))
    }

    /// The raw line starts, for the diff's tokenizer.
    pub(crate) fn starts(&self) -> &[u32] {
        &self.starts
    }
}

fn estimate_lines(data: &[u8]) -> usize {
    // One more than the lines of a typical source file; the vector grows if it is wrong.
    data.len() / 40 + 2
}

/// Counts the lines of `data` (a final line without a terminator counts) without building an
/// index. Used for the size check before a diff.
pub fn count_lines(data: &[u8]) -> u64 {
    byte_lines(data).count() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(data: &[u8]) -> LineIndex {
        LineIndex::new(data).unwrap()
    }

    #[test]
    fn an_empty_buffer_has_no_lines() {
        let ix = index(b"");
        assert_eq!(ix.line_count(), 0);
        assert_eq!(ix.byte_len(), 0);
        assert!(!ix.ends_without_newline());
    }

    #[test]
    fn lines_end_after_each_newline() {
        let data = b"one\ntwo\n\nfour\n";
        let ix = index(data);
        assert_eq!(ix.line_count(), 4);
        assert_eq!(ix.raw_line(data, 0), Some(&b"one\n"[..]));
        assert_eq!(ix.raw_line(data, 2), Some(&b"\n"[..]));
        assert_eq!(ix.raw_line(data, 3), Some(&b"four\n"[..]));
        assert_eq!(ix.raw_line(data, 4), None);
        assert!(!ix.ends_without_newline());
    }

    #[test]
    fn a_last_line_without_a_newline_counts_as_a_line() {
        let data = b"one\ntwo";
        let ix = index(data);
        assert_eq!(ix.line_count(), 2);
        assert_eq!(ix.raw_line(data, 1), Some(&b"two"[..]));
        assert!(ix.ends_without_newline());
    }

    #[test]
    fn a_single_newline_is_one_empty_line() {
        let data = b"\n";
        let ix = index(data);
        assert_eq!(ix.line_count(), 1);
        let line = ix.line(data, 0).unwrap();
        assert_eq!(line.text, b"");
        assert_eq!(line.ending, LineEnding::Lf);
    }

    #[test]
    fn line_text_drops_the_terminator_and_names_it() {
        let data = b"lf\ncrlf\r\nbare cr\rno end";
        let ix = index(data);
        let lines: Vec<_> = (0..ix.line_count())
            .map(|i| ix.line(data, i).unwrap())
            .collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(
            (lines[0].text, lines[0].ending),
            (&b"lf"[..], LineEnding::Lf)
        );
        assert_eq!(
            (lines[1].text, lines[1].ending),
            (&b"crlf"[..], LineEnding::CrLf)
        );
        // A lone CR is not a line break (as in Git): it stays in the text.
        assert_eq!(
            (lines[2].text, lines[2].ending),
            (&b"bare cr\rno end"[..], LineEnding::None)
        );
    }

    #[test]
    fn a_crlf_pair_split_by_nothing_is_one_terminator() {
        let data = b"\r\n\r\n";
        let ix = index(data);
        assert_eq!(ix.line_count(), 2);
        assert_eq!(ix.line(data, 1).unwrap().ending, LineEnding::CrLf);
        assert_eq!(ix.line(data, 1).unwrap().text, b"");
    }

    #[test]
    fn bytes_that_are_not_utf8_are_kept_whole() {
        let data = b"caf\xe9\n\xff\xfe\x00\n";
        let ix = index(data);
        assert_eq!(ix.line_count(), 2);
        assert_eq!(ix.line(data, 0).unwrap().text, b"caf\xe9");
        assert_eq!(ix.line(data, 1).unwrap().text, b"\xff\xfe\x00");
    }

    #[test]
    fn a_range_of_lines_is_one_slice() {
        let data = b"a\nb\nc\nd\n";
        let ix = index(data);
        assert_eq!(ix.raw_range(data, 1..3), Some(&b"b\nc\n"[..]));
        assert_eq!(ix.raw_range(data, 3..5), None);
        // Not the buffer that was indexed: nothing, not a panic.
        assert_eq!(ix.raw_range(b"a\nb", 1..3), None);
        assert_eq!(ix.raw_range(data, 4..4), Some(&b""[..]));
    }

    #[test]
    fn lines_iterate_in_order() {
        let data = b"a\r\nb\nc";
        let ix = index(data);
        let got: Vec<_> = ix.lines(data, 0..3).map(|l| (l.text, l.ending)).collect();
        assert_eq!(
            got,
            vec![
                (&b"a"[..], LineEnding::CrLf),
                (&b"b"[..], LineEnding::Lf),
                (&b"c"[..], LineEnding::None)
            ]
        );
    }

    #[test]
    fn a_buffer_too_big_for_the_offsets_is_refused() {
        // Only the length is looked at, so no real buffer of that size is needed.
        assert_eq!(
            check_buffer_len(MAX_SIDE_BYTES + 1),
            Err(crate::diff::DiffError::InputTooLarge {
                bytes: MAX_SIDE_BYTES + 1
            })
        );
        assert_eq!(check_buffer_len(MAX_SIDE_BYTES), Ok(()));
    }

    #[test]
    fn count_lines_matches_the_index() {
        for data in [&b""[..], b"a", b"a\n", b"a\nb", b"\n\n", b"a\r\nb\r\n"] {
            assert_eq!(
                count_lines(data),
                u64::from(index(data).line_count()),
                "{data:?}"
            );
        }
    }
}
