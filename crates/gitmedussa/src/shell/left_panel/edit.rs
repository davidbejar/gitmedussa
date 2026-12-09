//! The text of the filter box and its editing, without any drawing: a single line, a cursor and a
//! selection, all as byte offsets on character boundaries. The input view in [`super::input`]
//! turns key presses and the platform's text input into calls on this.

use std::ops::Range;

/// The most characters the line holds. A ref name is far shorter, and a huge paste would be
/// shaped as one line and copied in every frame.
pub const MAX_CHARS: usize = 256;

/// A single line of text with a cursor and an optional selection, plus the range an input
/// method has marked (composition text), if any.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LineEdit {
    text: String,
    /// Where the selection started; equal to `cursor` when nothing is selected.
    anchor: usize,
    /// The end of the selection that moves: the caret.
    cursor: usize,
    marked: Option<Range<usize>>,
}

impl LineEdit {
    /// An empty line.
    pub fn new() -> LineEdit {
        LineEdit::default()
    }

    /// The text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// True when there is no text.
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// The caret, as a byte offset.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// The selected bytes, in order (empty when nothing is selected).
    pub fn selection(&self) -> Range<usize> {
        self.anchor.min(self.cursor)..self.anchor.max(self.cursor)
    }

    /// True when the caret is at the start of the selection (it was made leftwards).
    pub fn is_reversed(&self) -> bool {
        self.cursor < self.anchor
    }

    /// The selected text.
    pub fn selected_text(&self) -> &str {
        &self.text[self.selection()]
    }

    /// The marked (composition) range, if any.
    pub fn marked(&self) -> Option<Range<usize>> {
        self.marked.clone()
    }

    /// Replaces the selection with `text` (line breaks are dropped) and puts the caret after it.
    /// Returns whether the text changed.
    pub fn insert(&mut self, text: &str) -> bool {
        let range = self.selection();
        self.replace_bytes(range, text)
    }

    /// Deletes the selection, or the character before the caret. Returns whether text changed.
    pub fn backspace(&mut self) -> bool {
        if self.anchor == self.cursor {
            let before = self.previous_boundary(self.cursor);
            self.anchor = before;
        }
        let range = self.selection();
        self.replace_bytes(range, "")
    }

    /// Deletes the selection, or the character after the caret. Returns whether text changed.
    pub fn delete(&mut self) -> bool {
        if self.anchor == self.cursor {
            let after = self.next_boundary(self.cursor);
            self.anchor = after;
        }
        let range = self.selection();
        self.replace_bytes(range, "")
    }

    /// Moves the caret one character left; with a selection, to its start.
    pub fn left(&mut self) {
        let to = if self.anchor == self.cursor {
            self.previous_boundary(self.cursor)
        } else {
            self.selection().start
        };
        self.move_to(to, false);
    }

    /// Moves the caret one character right; with a selection, to its end.
    pub fn right(&mut self) {
        let to = if self.anchor == self.cursor {
            self.next_boundary(self.cursor)
        } else {
            self.selection().end
        };
        self.move_to(to, false);
    }

    /// Moves the caret to the start of the line.
    pub fn home(&mut self) {
        self.move_to(0, false);
    }

    /// Moves the caret to the end of the line.
    pub fn end(&mut self) {
        self.move_to(self.text.len(), false);
    }

    /// Extends the selection one character left.
    pub fn select_left(&mut self) {
        self.move_to(self.previous_boundary(self.cursor), true);
    }

    /// Extends the selection one character right.
    pub fn select_right(&mut self) {
        self.move_to(self.next_boundary(self.cursor), true);
    }

    /// Extends the selection to the start of the line.
    pub fn select_home(&mut self) {
        self.move_to(0, true);
    }

    /// Extends the selection to the end of the line.
    pub fn select_end(&mut self) {
        self.move_to(self.text.len(), true);
    }

    /// Selects everything.
    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.cursor = self.text.len();
    }

    /// Puts the caret at byte offset `at` (cut to the nearest character boundary before it).
    pub fn set_cursor(&mut self, at: usize) {
        let at = self.floor_boundary(at);
        self.move_to(at, false);
    }

    /// Removes all text. Returns whether there was any.
    pub fn clear(&mut self) -> bool {
        let had = !self.text.is_empty();
        self.text.clear();
        self.anchor = 0;
        self.cursor = 0;
        self.marked = None;
        had
    }

    /// The UTF-16 offset of the byte offset `offset`.
    pub fn utf16_of_byte(&self, offset: usize) -> usize {
        let offset = self.floor_boundary(offset);
        self.text[..offset].chars().map(char::len_utf16).sum()
    }

    /// The byte offset of the UTF-16 offset `offset` (cut to a character boundary).
    pub fn byte_of_utf16(&self, offset: usize) -> usize {
        let mut units = 0;
        for (at, c) in self.text.char_indices() {
            if units >= offset {
                return at;
            }
            units += c.len_utf16();
        }
        self.text.len()
    }

    /// A UTF-16 range as a byte range.
    pub fn bytes_of_utf16_range(&self, range: &Range<usize>) -> Range<usize> {
        self.byte_of_utf16(range.start)..self.byte_of_utf16(range.end)
    }

    /// A byte range as a UTF-16 range.
    pub fn utf16_range_of(&self, range: &Range<usize>) -> Range<usize> {
        self.utf16_of_byte(range.start)..self.utf16_of_byte(range.end)
    }

    /// The platform replaces `range` (UTF-16; the marked range, else the selection, when
    /// `None`) with `text` and the composition ends. Returns whether the text changed.
    pub fn replace_utf16(&mut self, range: Option<Range<usize>>, text: &str) -> bool {
        let range = self.target_range(range);
        let changed = self.replace_bytes(range, text);
        self.marked = None;
        changed
    }

    /// The platform replaces `range` (as in [`LineEdit::replace_utf16`]) with `text` and marks
    /// the new text as composition; `selected` (UTF-16, relative to the new text) is the
    /// selection inside it. Returns whether the text changed.
    pub fn replace_and_mark_utf16(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
    ) -> bool {
        let range = self.target_range(range);
        let start = range.start;
        let changed = self.replace_bytes(range, text);
        let end = self.cursor;
        self.marked = (start != end).then_some(start..end);
        if let Some(selected) = selected {
            let inside = &self.text[start..end];
            let to_byte = |units: usize| {
                let mut seen = 0;
                for (at, c) in inside.char_indices() {
                    if seen >= units {
                        return start + at;
                    }
                    seen += c.len_utf16();
                }
                end
            };
            self.anchor = to_byte(selected.start);
            self.cursor = to_byte(selected.end);
        }
        changed
    }

    /// Ends the composition, keeping its text.
    pub fn unmark(&mut self) {
        self.marked = None;
    }

    /// The byte range a platform replacement applies to.
    fn target_range(&self, range: Option<Range<usize>>) -> Range<usize> {
        match range {
            Some(range) => self.bytes_of_utf16_range(&range),
            None => self.marked.clone().unwrap_or_else(|| self.selection()),
        }
    }

    /// Replaces the bytes `range` with `text`, stripped of line breaks and cut to what fits under
    /// [`MAX_CHARS`], puts the caret after the new text, and says whether the text changed.
    fn replace_bytes(&mut self, range: Range<usize>, text: &str) -> bool {
        let start = self.floor_boundary(range.start);
        let end = self.floor_boundary(range.end).max(start);
        // Room for what is left once the replaced bytes are gone.
        let kept = self.text[..start].chars().count() + self.text[end..].chars().count();
        let room = MAX_CHARS.saturating_sub(kept);
        let clean: String = text
            .chars()
            .filter(|c| !matches!(c, '\n' | '\r'))
            .take(room)
            .collect();
        let changed = self.text[start..end] != *clean;
        if changed {
            self.text.replace_range(start..end, &clean);
        }
        self.cursor = start + clean.len();
        self.anchor = self.cursor;
        self.marked = None;
        changed
    }

    fn move_to(&mut self, to: usize, extend: bool) {
        self.cursor = to;
        if !extend {
            self.anchor = to;
        }
    }

    /// The largest character boundary not after `at`.
    fn floor_boundary(&self, at: usize) -> usize {
        let mut at = at.min(self.text.len());
        while !self.text.is_char_boundary(at) {
            at -= 1;
        }
        at
    }

    fn previous_boundary(&self, at: usize) -> usize {
        self.text[..at]
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i)
    }

    fn next_boundary(&self, at: usize) -> usize {
        self.text[at..]
            .chars()
            .next()
            .map_or(at, |c| at + c.len_utf8())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(text: &str) -> LineEdit {
        let mut e = LineEdit::new();
        e.insert(text);
        e
    }

    #[test]
    fn typing_inserts_at_the_caret_and_moves_it() {
        let mut e = with("ac");
        e.left();
        assert!(e.insert("b"));
        assert_eq!(e.text(), "abc");
        assert_eq!(e.cursor(), 2);
    }

    #[test]
    fn line_breaks_are_dropped() {
        let mut e = LineEdit::new();
        e.insert("a\nb\r\nc");
        assert_eq!(e.text(), "abc");
        assert!(!e.insert("\n"));
    }

    #[test]
    fn backspace_and_delete_remove_one_character_or_the_selection() {
        let mut e = with("héllo");
        assert!(e.backspace());
        assert_eq!(e.text(), "héll");
        e.home();
        assert!(!e.backspace(), "nothing before the caret");
        assert!(e.delete());
        assert_eq!(e.text(), "éll");
        assert!(e.delete());
        assert_eq!(e.text(), "ll");
        e.select_all();
        assert!(e.backspace());
        assert!(e.is_empty());
        assert!(!e.delete());
    }

    #[test]
    fn delete_removes_a_multibyte_character_whole() {
        let mut e = with("a€b");
        e.home();
        e.right();
        assert!(e.delete());
        assert_eq!(e.text(), "ab");
    }

    #[test]
    fn left_and_right_move_one_character_and_stop_at_the_ends() {
        let mut e = with("a€");
        e.left();
        assert_eq!(e.cursor(), 1);
        e.left();
        e.left();
        assert_eq!(e.cursor(), 0);
        e.right();
        e.right();
        e.right();
        assert_eq!(e.cursor(), 4);
    }

    #[test]
    fn home_and_end_go_to_the_ends() {
        let mut e = with("abc");
        e.home();
        assert_eq!(e.cursor(), 0);
        e.end();
        assert_eq!(e.cursor(), 3);
    }

    #[test]
    fn shift_moves_extend_the_selection_in_both_directions() {
        let mut e = with("abcd");
        e.select_left();
        e.select_left();
        assert_eq!(e.selection(), 2..4);
        assert!(e.is_reversed());
        assert_eq!(e.selected_text(), "cd");
        e.select_right();
        assert_eq!(e.selection(), 3..4);
        e.select_home();
        assert_eq!(e.selection(), 0..4);
        e.select_end();
        assert_eq!(e.selection(), 4..4);
    }

    #[test]
    fn a_plain_move_collapses_the_selection_to_the_side_it_goes() {
        let mut e = with("abcd");
        e.select_all();
        e.left();
        assert_eq!(e.selection(), 0..0);
        e.select_all();
        e.right();
        assert_eq!(e.selection(), 4..4);
    }

    #[test]
    fn typing_over_a_selection_replaces_it() {
        let mut e = with("abcd");
        e.home();
        e.right();
        e.select_right();
        e.select_right();
        assert!(e.insert("X"));
        assert_eq!(e.text(), "aXd");
        assert_eq!(e.cursor(), 2);
    }

    #[test]
    fn clear_empties_the_line_and_says_whether_it_had_text() {
        let mut e = with("abc");
        assert!(e.clear());
        assert!(e.is_empty());
        assert_eq!(e.cursor(), 0);
        assert!(!e.clear());
    }

    #[test]
    fn set_cursor_cuts_to_a_character_boundary() {
        let mut e = with("a€b");
        e.set_cursor(2);
        assert_eq!(e.cursor(), 1);
        e.set_cursor(100);
        assert_eq!(e.cursor(), 5);
    }

    #[test]
    fn utf16_offsets_count_code_units() {
        let e = with("a€😀b");
        // a = 1 byte, € = 3 bytes (1 unit), 😀 = 4 bytes (2 units).
        assert_eq!(e.utf16_of_byte(0), 0);
        assert_eq!(e.utf16_of_byte(1), 1);
        assert_eq!(e.utf16_of_byte(4), 2);
        assert_eq!(e.utf16_of_byte(8), 4);
        assert_eq!(e.byte_of_utf16(2), 4);
        assert_eq!(e.byte_of_utf16(4), 8);
        assert_eq!(e.byte_of_utf16(99), 9);
        assert_eq!(e.bytes_of_utf16_range(&(1..4)), 1..8);
    }

    #[test]
    fn the_platform_can_replace_a_range() {
        let mut e = with("hello");
        assert!(e.replace_utf16(Some(1..3), "EY"));
        assert_eq!(e.text(), "hEYlo");
        assert_eq!(e.cursor(), 3);
        // No range: the selection, or the caret.
        e.home();
        assert!(e.replace_utf16(None, ">"));
        assert_eq!(e.text(), ">hEYlo");
    }

    #[test]
    fn composition_text_is_marked_and_replaced_by_the_next_composition() {
        let mut e = with("ab");
        assert!(e.replace_and_mark_utf16(None, "ka", Some(2..2)));
        assert_eq!(e.text(), "abka");
        assert_eq!(e.marked(), Some(2..4));
        assert_eq!(e.cursor(), 4);
        assert!(e.replace_and_mark_utf16(None, "か", None));
        assert_eq!(e.text(), "abか");
        assert_eq!(e.marked(), Some(2..5));
        e.unmark();
        assert_eq!(e.marked(), None);
        assert!(e.replace_utf16(None, "x"));
        assert_eq!(e.text(), "abかx");
    }

    #[test]
    fn replacing_without_marking_ends_a_composition() {
        let mut e = with("ab");
        e.replace_and_mark_utf16(None, "ka", None);
        e.replace_utf16(None, "か");
        assert_eq!(e.marked(), None);
        assert_eq!(e.text(), "abか");
    }

    #[test]
    fn a_paste_is_cut_at_the_limit_on_a_character_boundary() {
        let mut e = LineEdit::new();
        // Four bytes per character, so a cut by bytes would land inside one.
        assert!(e.insert(&"🚀".repeat(MAX_CHARS + 50)));
        assert_eq!(e.text().chars().count(), MAX_CHARS);
        assert_eq!(e.cursor(), e.text().len());
        assert!(e.text().chars().all(|c| c == '🚀'));
    }

    #[test]
    fn the_limit_counts_what_stays_and_a_full_line_takes_nothing_more() {
        let mut e = with(&"a".repeat(MAX_CHARS - 2));
        e.home();
        assert!(e.insert("xyz"));
        assert_eq!(e.text().chars().count(), MAX_CHARS);
        assert!(e.text().starts_with("xy"));
        assert!(!e.text().contains('z'));
        assert!(!e.insert("more"));
        assert_eq!(e.text().chars().count(), MAX_CHARS);
    }

    #[test]
    fn replacing_a_selection_in_a_full_line_has_room_for_what_it_replaces() {
        let mut e = with(&"a".repeat(MAX_CHARS));
        e.select_all();
        assert!(e.insert(&"b".repeat(MAX_CHARS + 10)));
        assert_eq!(e.text(), "b".repeat(MAX_CHARS));
    }

    #[test]
    fn composition_text_is_cut_at_the_limit_too() {
        let mut e = with(&"a".repeat(MAX_CHARS - 1));
        e.replace_and_mark_utf16(None, "かなか", None);
        assert_eq!(e.text().chars().count(), MAX_CHARS);
        assert_eq!(e.marked(), Some(MAX_CHARS - 1..MAX_CHARS + 2));
    }
}
