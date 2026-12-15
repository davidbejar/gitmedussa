//! The commit search of one graph view: what the rows show of it and what the toolbar says.
//!
//! The engine is [`gitmedussa_core::CommitSearch`]. This part keeps the text the box held, drives
//! the engine in slices (one per frame, only while it is behind), and answers the questions the
//! view asks while it plans a frame: how a row is marked, and what the count says.
//!
//! The view's rows are the rows shown ([`ShownRows`]); the engine searches only those and keeps
//! its results by table row, so a row is turned into a table row and back here.

use gitmedussa_core::{CommitSearch, RowIndex, ShownRows};
use gpui::SharedString;
use std::time::Duration;

/// How long one slice of the search may take: the engine looks at 512 rows at a time and checks the
/// clock between slices, so a frame spends about this much and never much more.
pub(crate) const SLICE: Duration = Duration::from_micros(500);

/// How a commit row is drawn while a search is active.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RowMark {
    /// Drawn as without a search: there is no query, or the row is not looked at yet.
    #[default]
    Plain,
    /// The row matches: highlighted.
    Match,
    /// The row was looked at and does not match: dimmed.
    Dim,
}

/// What the toolbar says about the search, from the numbers.
///
/// `ordinal` is the place of the selected commit among the matches, when it is one. `loading` is
/// true while the history is still loading. A search with no match yet says nothing while rows
/// may still come in (the search is behind, or the load goes on): the number simply appears.
/// `short` is the form for a narrow window: "k/n", and "0/n" when no match is selected.
pub(crate) fn count_text(
    matches: u32,
    ordinal: Option<u32>,
    caught_up: bool,
    loading: bool,
    short: bool,
) -> Option<String> {
    match (matches, ordinal) {
        (0, _) => (caught_up && !loading).then(|| "No matches".to_string()),
        (n, Some(k)) if short => Some(format!("{k}/{n}")),
        (n, None) if short => Some(format!("0/{n}")),
        (n, Some(k)) => Some(format!("{k} of {n}")),
        (1, None) => Some("1 match".to_string()),
        (n, None) => Some(format!("{n} matches")),
    }
}

/// What a count text was made from: the matches, the selected one's place, caught up, loading,
/// and whether it is the short form.
type CountKey = (u32, Option<u32>, bool, bool, bool);

/// The search of one graph view.
#[derive(Debug, Default)]
pub(crate) struct GraphSearch {
    engine: CommitSearch,
    /// The text of the box as the user typed it (the engine keeps it trimmed and cut).
    text: SharedString,
    /// The rows the engine last looked at (their identity): results about other rows are not read.
    table: (u64, u64),
    /// How many slices ran (a seam for tests and for the benchmark).
    advances: u32,
    /// A row budget for a slice instead of the time budget; tests only.
    slice_rows: Option<usize>,
    /// The count text last made, with what it was made from.
    shown: Option<(CountKey, SharedString)>,
}

impl GraphSearch {
    /// Sets the text of the box. True when the query the engine searches for changed.
    pub(crate) fn set_text(&mut self, text: &str) -> bool {
        if self.text != text {
            self.text = SharedString::from(text.to_string());
        }
        let changed = self.engine.set_query(text);
        if changed {
            self.shown = None;
        }
        changed
    }

    /// The text of the box as set.
    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    /// True when there is a query.
    pub(crate) fn is_active(&self) -> bool {
        self.engine.is_active()
    }

    /// Whether `rows` has rows the search has not looked at (false with no query).
    pub(crate) fn is_behind<'a>(&self, rows: impl Into<ShownRows<'a>>) -> bool {
        !self.engine.is_caught_up(rows)
    }

    /// Looks at some more rows of `table`: one slice, which is what one frame spends. True when it
    /// is still behind, so that another frame is due. Does nothing, and counts nothing, when it
    /// has caught up or there is no query.
    pub(crate) fn advance<'a>(&mut self, rows: impl Into<ShownRows<'a>>) -> bool {
        let table = rows.into();
        if self.engine.is_caught_up(table) {
            return false;
        }
        self.advances += 1;
        match self.slice_rows {
            Some(rows) => self.engine.advance(table, rows),
            None => self.engine.advance_within(table, SLICE),
        };
        self.table = table.identity();
        !self.engine.is_caught_up(table)
    }

    /// How `row` of `rows` is marked. A row the search has not looked at, or any row of rows the
    /// search has not looked at yet, is plain.
    pub(crate) fn mark<'a>(&self, rows: impl Into<ShownRows<'a>>, row: RowIndex) -> RowMark {
        let rows = rows.into();
        let table_row = rows.table_row(row);
        if !self.engine.is_active()
            || self.table != rows.identity()
            || table_row.is_none_or(|row| row >= self.engine.scanned_rows())
        {
            RowMark::Plain
        } else if table_row.is_some_and(|row| self.engine.is_match(row)) {
            RowMark::Match
        } else {
            RowMark::Dim
        }
    }

    /// The matches so far.
    pub(crate) fn match_count(&self) -> u32 {
        self.engine.match_count()
    }

    /// The match to go to from `from` (the selected row, if any): the one after it, or before
    /// it when `back`, wrapping. With no row to start from: the first match, or the last when
    /// `back`.
    pub(crate) fn step(
        &self,
        rows: ShownRows<'_>,
        from: Option<RowIndex>,
        back: bool,
    ) -> Option<RowIndex> {
        let from = from.and_then(|row| rows.table_row(row));
        let found = match (from, back) {
            (Some(row), false) => self.engine.next_match(row),
            (Some(row), true) => self.engine.prev_match(row),
            (None, false) => self.engine.nth_match(0),
            (None, true) => self
                .engine
                .nth_match(self.engine.match_count().checked_sub(1)?),
        };
        rows.shown_row(found?)
    }

    /// The count the toolbar shows, remade only when what it says changes.
    pub(crate) fn count(
        &mut self,
        rows: ShownRows<'_>,
        selected: Option<RowIndex>,
        loading: bool,
        short: bool,
    ) -> Option<SharedString> {
        if !self.engine.is_active() {
            return None;
        }
        let ordinal = selected
            .and_then(|row| rows.table_row(row))
            .and_then(|row| self.engine.ordinal(row));
        let key = (
            self.engine.match_count(),
            ordinal,
            self.engine.is_caught_up(rows),
            loading,
            short,
        );
        if self.shown.as_ref().map(|(made, _)| *made) != Some(key) {
            let text = count_text(key.0, key.1, key.2, key.3, key.4)?;
            self.shown = Some((key, text.into()));
        }
        self.shown.as_ref().map(|(_, text)| text.clone())
    }

    /// Starts the results again with the same query (the view's table went away).
    pub(crate) fn restart(&mut self) {
        self.engine.restart();
        self.table = (0, 0);
        self.shown = None;
    }

    /// How many slices ran.
    pub(crate) fn advances(&self) -> u32 {
        self.advances
    }

    /// Gives a slice a number of rows instead of a time (tests); `None` for the time again.
    pub(crate) fn set_slice_rows(&mut self, rows: Option<usize>) {
        self.slice_rows = rows;
    }

    /// The heap bytes the engine holds.
    pub(crate) fn heap_bytes(&self) -> usize {
        self.engine.heap_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_selected_match_says_its_place_among_them() {
        assert_eq!(
            count_text(340, Some(12), true, false, false).as_deref(),
            Some("12 of 340")
        );
    }

    #[test]
    fn without_a_selected_match_the_count_is_all_it_says() {
        assert_eq!(
            count_text(340, None, true, false, false).as_deref(),
            Some("340 matches")
        );
        assert_eq!(
            count_text(1, None, true, false, false).as_deref(),
            Some("1 match")
        );
    }

    #[test]
    fn the_count_grows_while_the_search_or_the_load_is_still_going() {
        assert_eq!(
            count_text(7, None, false, true, false).as_deref(),
            Some("7 matches")
        );
        assert_eq!(
            count_text(7, Some(3), false, false, false).as_deref(),
            Some("3 of 7")
        );
    }

    #[test]
    fn no_match_is_said_only_when_nothing_more_can_come() {
        assert_eq!(
            count_text(0, None, true, false, false).as_deref(),
            Some("No matches")
        );
        assert_eq!(
            count_text(0, None, false, false, false),
            None,
            "still searching"
        );
        assert_eq!(
            count_text(0, None, true, true, false),
            None,
            "still loading"
        );
    }

    #[test]
    fn the_short_form_says_the_place_and_the_total_as_k_over_n() {
        assert_eq!(
            count_text(340, Some(12), true, false, true).as_deref(),
            Some("12/340")
        );
        assert_eq!(
            count_text(7, Some(3), false, false, true).as_deref(),
            Some("3/7")
        );
    }

    #[test]
    fn the_short_form_without_a_selected_match_says_zero_over_the_total() {
        assert_eq!(
            count_text(340, None, true, false, true).as_deref(),
            Some("0/340")
        );
        assert_eq!(
            count_text(1, None, true, false, true).as_deref(),
            Some("0/1")
        );
        assert_eq!(
            count_text(7, None, false, true, true).as_deref(),
            Some("0/7")
        );
    }

    #[test]
    fn no_matches_keeps_its_rules_in_the_short_form() {
        assert_eq!(
            count_text(0, None, true, false, true).as_deref(),
            Some("No matches")
        );
        assert_eq!(count_text(0, None, false, false, true), None);
        assert_eq!(count_text(0, None, true, true, true), None);
    }

    #[test]
    fn a_search_with_no_query_has_no_marks_and_no_engine_work() {
        let table = gitmedussa_core::CommitTable::new();
        let mut search = GraphSearch::default();
        assert!(!search.set_text("   "), "blank is no query");
        assert_eq!(search.mark(&table, 0), RowMark::Plain);
    }
}
