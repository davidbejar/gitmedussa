//! The commit search as the graph view offers it: set a query, drive it a slice at a time, read
//! the count and the marks, step from match to match.
//!
//! The owner of the view calls [`GraphView::drive_search`] once in every frame, before the frame
//! reads the count and plans the rows. Nothing else runs the search: with no query, or with the
//! search caught up, a frame does nothing here.

use super::{GraphView, Selection};
use crate::graph::search::RowMark;
use gitmedussa_core::RowIndex;
use gpui::{Context, SharedString};

impl GraphView {
    /// Sets the query to the text of the search box, and starts the search again when that
    /// changes what is searched for. An empty (or blank) text ends the search and frees what it
    /// held. True when the query changed. The search itself runs in the frames that follow.
    pub fn set_search_query(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        let changed = self.search.set_text(text);
        if changed {
            self.marks.clear();
            cx.notify();
        }
        changed
    }

    /// The text of the search box as it was set, not trimmed or cut.
    pub fn search_query(&self) -> &str {
        self.search.text()
    }

    /// Ends the search.
    pub fn clear_search(&mut self, cx: &mut Context<Self>) {
        self.set_search_query("", cx);
    }

    /// True while there is a query.
    pub fn search_active(&self) -> bool {
        self.search.is_active()
    }

    /// Looks at some more rows for the search: one slice, about half a millisecond at most.
    /// True when the search is still behind, so that the owner asks for another frame. Does
    /// nothing, and costs nothing, with no query or with the search caught up, and while the
    /// rows shown are the frozen copy of a refresh: the search goes on on the new rows when the
    /// freeze ends.
    pub fn drive_search(&mut self) -> bool {
        if self.frozen.is_some() {
            return false;
        }
        match self.session.as_ref() {
            Some(session) => self.search.advance(session.rows()),
            None => false,
        }
    }

    /// True when every row loaded has been looked at (or there is no query): the benchmark's
    /// "the search is done".
    pub fn search_caught_up(&self) -> bool {
        self.frozen.is_none()
            && self
                .session
                .as_ref()
                .is_none_or(|session| !self.search.is_behind(session.rows()))
    }

    /// The matches found so far.
    pub fn search_match_count(&self) -> u32 {
        self.search.match_count()
    }

    /// What the toolbar says: "12 of 340" with a match selected, "340 matches", "No matches", or
    /// nothing (no query, or no match yet while rows may still come).
    pub fn search_count_text(&mut self) -> Option<SharedString> {
        self.search_count_for(false)
    }

    /// [`GraphView::search_count_text`], in the short form ("12/340", "0/340") when `short`: what
    /// the toolbar says in a narrow window.
    pub fn search_count_for(&mut self, short: bool) -> Option<SharedString> {
        let session = self.session.as_ref()?;
        let selected = match self.selected {
            Some(Selection::Commit(row)) if self.frozen.is_none() => Some(row),
            _ => None,
        };
        self.search
            .count(session.rows(), selected, session.is_open(), short)
    }

    /// Goes to the next match after the selected commit, or the previous one when `back`,
    /// wrapping; with no commit selected, the first match or the last. Selects the commit as a
    /// click does (the details, the scrolling) but leaves the keyboard where it is. Returns the
    /// row, or `None` when there is no query, no match, or the rows are frozen.
    pub fn step_search(&mut self, back: bool, cx: &mut Context<Self>) -> Option<RowIndex> {
        if self.frozen.is_some() || !self.search.is_active() {
            return None;
        }
        // Results about the table now shown, however the frames went.
        let rows = self.session.as_ref()?.rows();
        self.search.advance(rows);
        let from = match self.selected {
            Some(Selection::Commit(row)) => Some(row),
            _ => None,
        };
        let row = self.search.step(rows, from, back)?;
        self.select_commit_row_keeping_focus(row, cx);
        Some(row)
    }

    /// How the commit rows the last frame planned are marked by the search. Without a query
    /// every row is plain. Rows the search has not looked at yet are plain.
    pub fn search_marks(&self) -> Vec<(RowIndex, RowMark)> {
        if self.search.is_active() {
            return self.marks.clone();
        }
        let painted = self.painted.borrow();
        (painted.first..painted.first + painted.window.len() as RowIndex)
            .map(|row| (row, RowMark::Plain))
            .collect()
    }

    /// How many slices the search has run (a seam: tests and the benchmark count them).
    pub fn search_advances(&self) -> u32 {
        self.search.advances()
    }

    /// Gives a slice of the search a number of rows in place of its time budget, so that a test
    /// can watch a search of a short history go on over several frames. `None` restores the time.
    pub fn set_search_slice_rows(&mut self, rows: Option<usize>) {
        self.search.set_slice_rows(rows);
    }

    /// The heap the search holds: nothing without a query.
    pub fn search_heap_bytes(&self) -> usize {
        self.search.heap_bytes()
    }
}
