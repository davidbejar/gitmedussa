//! The lines of the file shown: where each starts, and how wide the widest is. Built once, off
//! the main thread, when the text arrives; the view then reads lines by number and does no work
//! that grows with the file.
//!
//! The lines are the core's ([`LineIndex`]), which is the diff's and the blame's: a line ends
//! after `\n`, a `\r` before it belongs to the end, a lone `\r` stays in the text, a last line
//! without an end counts, an empty file has none. The blame model of the file is made with the
//! same number, so a line of the blame is a line shown.

use crate::diff::{truncation_marker, MAX_LINE_BYTES, TAB_WIDTH};
use gitmedussa_core::diff::LineIndex;

/// The lines of one file text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Indexed {
    index: LineIndex,
    widest: u32,
}

impl Indexed {
    /// Indexes `data`. `None` when it is longer than the core's line tables can address (1 GiB),
    /// which the text of a file never is: the size limits come first.
    pub fn build(data: &[u8]) -> Option<Indexed> {
        let index = LineIndex::new(data).ok()?;
        let widest = (0..index.line_count())
            .filter_map(|n| index.line(data, n))
            .map(|line| columns(line.text))
            .max()
            .unwrap_or(0);
        Some(Indexed { index, widest })
    }

    /// The number of lines.
    pub fn lines(&self) -> u32 {
        self.index.line_count()
    }

    /// The width of the widest line in columns, over-counted rather than under-counted: a tab is
    /// [`TAB_WIDTH`] columns, a line is cut at [`MAX_LINE_BYTES`] as it is when shown.
    pub fn widest(&self) -> u32 {
        self.widest
    }

    /// Line `n` (from 0) of `data` without its end; empty past the last line.
    pub fn line<'a>(&self, data: &'a [u8], n: u32) -> &'a [u8] {
        self.index.line(data, n).map_or(&[], |line| line.text)
    }

    /// The bytes the index holds on the heap: four for each line.
    pub fn heap_bytes(&self) -> usize {
        (self.index.line_count() as usize + 1) * std::mem::size_of::<u32>()
    }
}

/// The columns a line takes at most when shown: its bytes up to the cap, each tab as a full
/// stop, and, for a line cut at the cap, the space and the marker that say how much was left out
/// (so that the marker can be scrolled into view).
fn columns(line: &[u8]) -> u32 {
    let shown = &line[..line.len().min(MAX_LINE_BYTES)];
    let tabs = shown.iter().filter(|&&b| b == b'\t').count();
    let marker = if line.len() > MAX_LINE_BYTES {
        1 + truncation_marker(line.len() - MAX_LINE_BYTES)
            .chars()
            .count()
    } else {
        0
    };
    (shown.len() + tabs * (TAB_WIDTH - 1) + marker) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitmedussa_core::diff::count_lines;

    fn texts() -> Vec<&'static [u8]> {
        vec![
            b"",
            b"a",
            b"a\n",
            b"a\nb",
            b"a\r\nb\r\n",
            b"\n",
            b"\n\n\n",
            b"\r",
            b"a\rb\nc",
            b"no end \xff\xfe",
            b"tab\tseparated\tcolumns\n",
        ]
    }

    #[test]
    fn a_line_past_the_cap_counts_its_marker_so_that_it_can_be_scrolled_into_view() {
        let data = vec![b'z'; 10_000];
        let indexed = Indexed::build(&data).unwrap();
        let marker = crate::diff::truncation_marker(10_000 - MAX_LINE_BYTES);
        let shown = MAX_LINE_BYTES + 1 + marker.chars().count();
        assert_eq!(indexed.widest() as usize, shown);
        // A line at the cap has no marker.
        let at_cap = vec![b'z'; MAX_LINE_BYTES];
        assert_eq!(
            Indexed::build(&at_cap).unwrap().widest() as usize,
            MAX_LINE_BYTES
        );
    }

    #[test]
    fn the_lines_are_the_number_the_core_counts_for_the_blame() {
        for data in texts() {
            let indexed = Indexed::build(data).unwrap();
            assert_eq!(u64::from(indexed.lines()), count_lines(data), "{data:?}");
        }
    }

    #[test]
    fn a_line_is_given_without_its_end() {
        let data = b"one\r\ntwo\nthree\rstill three\nlast";
        let indexed = Indexed::build(data).unwrap();
        assert_eq!(indexed.lines(), 4);
        assert_eq!(indexed.line(data, 0), b"one");
        assert_eq!(indexed.line(data, 1), b"two");
        assert_eq!(indexed.line(data, 2), b"three\rstill three");
        assert_eq!(indexed.line(data, 3), b"last");
        assert_eq!(indexed.line(data, 4), b"");
        assert_eq!(indexed.line(data, u32::MAX), b"");
    }

    #[test]
    fn an_empty_line_between_lines_is_empty() {
        let data = b"a\n\nb\n";
        let indexed = Indexed::build(data).unwrap();
        assert_eq!(indexed.lines(), 3);
        assert_eq!(indexed.line(data, 1), b"");
    }

    #[test]
    fn the_widest_line_counts_tabs_as_stops_and_stops_at_the_cap_and_its_marker() {
        let indexed = Indexed::build(b"abc\n\t\tx\nhi\n").unwrap();
        assert_eq!(indexed.widest(), 2 * TAB_WIDTH as u32 + 1);
        let long = vec![b'x'; 1_000_000];
        let indexed = Indexed::build(&long).unwrap();
        let marker = crate::diff::truncation_marker(1_000_000 - MAX_LINE_BYTES);
        assert_eq!(
            indexed.widest() as usize,
            MAX_LINE_BYTES + 1 + marker.chars().count()
        );
        assert_eq!(Indexed::build(b"").unwrap().widest(), 0);
    }

    #[test]
    fn a_crlf_end_is_not_part_of_the_width() {
        let indexed = Indexed::build(b"abcd\r\n").unwrap();
        assert_eq!(indexed.widest(), 4);
    }

    #[test]
    fn the_index_costs_four_bytes_a_line() {
        let data = "line\n".repeat(1000);
        let indexed = Indexed::build(data.as_bytes()).unwrap();
        assert_eq!(indexed.heap_bytes(), 1001 * 4);
    }
}
