//! The commit search of one graph view: what the rows show of it and what the toolbar says.
//!
//! The engine is [`gitmedussa_core::CommitSearch`]. This part keeps the text the box held, drives
//! the engine in slices (one per frame, only while it is behind), and answers the questions the
//! view asks while it plans a frame: how a row is marked, and what the count says.

use gitmedussa_core::{CommitSearch, CommitTable, RowIndex};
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
pub(crate) fn count_text(
    matches: u32,
    ordinal: Option<u32>,
    caught_up: bool,
    loading: bool,
) -> Option<String> {
    let _ = (matches, ordinal, caught_up, loading);
    todo!()
}

/// The search of one graph view.
#[derive(Debug, Default)]
pub(crate) struct GraphSearch {
    engine: CommitSearch,
}

impl GraphSearch {
    /// Sets the text of the box. True when the query the engine searches for changed.
    pub(crate) fn set_text(&mut self, text: &str) -> bool {
        let _ = text;
        todo!()
    }

    /// How `row` of `table` is marked.
    pub(crate) fn mark(&self, table: &CommitTable, row: RowIndex) -> RowMark {
        let _ = (table, row);
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_selected_match_says_its_place_among_them() {
        assert_eq!(
            count_text(340, Some(12), true, false).as_deref(),
            Some("12 of 340")
        );
    }

    #[test]
    fn without_a_selected_match_the_count_is_all_it_says() {
        assert_eq!(
            count_text(340, None, true, false).as_deref(),
            Some("340 matches")
        );
        assert_eq!(count_text(1, None, true, false).as_deref(), Some("1 match"));
    }

    #[test]
    fn the_count_grows_while_the_search_or_the_load_is_still_going() {
        assert_eq!(
            count_text(7, None, false, true).as_deref(),
            Some("7 matches")
        );
        assert_eq!(
            count_text(7, Some(3), false, false).as_deref(),
            Some("3 of 7")
        );
    }

    #[test]
    fn no_match_is_said_only_when_nothing_more_can_come() {
        assert_eq!(
            count_text(0, None, true, false).as_deref(),
            Some("No matches")
        );
        assert_eq!(count_text(0, None, false, false), None, "still searching");
        assert_eq!(count_text(0, None, true, true), None, "still loading");
    }

    #[test]
    fn a_search_with_no_query_has_no_marks_and_no_engine_work() {
        let table = CommitTable::new();
        let mut search = GraphSearch::default();
        assert!(!search.set_text("   "), "blank is no query");
        assert_eq!(search.mark(&table, 0), RowMark::Plain);
    }
}
