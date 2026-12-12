//! What the history list holds, as pure state: the rows that have arrived, which one is selected,
//! the "Show N later commits" line, the optional top row that is not a commit, and how the rows
//! are told apart from the list's items. No GPUI, no threads: the view feeds it and reads it.
//!
//! # Items and rows
//!
//! The list the user sees is a list of *items*. In order: the optional extra row (package 4 puts
//! "Uncommitted changes" there), the "Show N later commits" line while it is offered, then one
//! item per commit row, newest first. All items are one height, so the list is a uniform list.
//! A *row* is a commit of the file's history; its position among the rows (not the items) is its
//! row index.
//!
//! # Selection is by commit id
//!
//! The selection is a commit id (or the extra row). The row index of the selected commit is kept
//! only as a cache that is moved when rows are added above it; nothing else holds an index. The
//! commit the user came from is selected when the first row arrives; when it is not a row (a
//! merge that took the file unchanged, see the core's `file_log` documentation: the first entry
//! is the newest commit at or before the start that changed the file), the first row is selected.

use super::chunk::{Chunk, Row};
use gitmedussa_core::ObjectId;

/// What the list's rows hold: chunks, newest first, with where each ends.
#[derive(Debug, Default)]
pub struct Rows {
    chunks: Vec<Chunk>,
    /// The number of rows up to and including each chunk.
    ends: Vec<usize>,
}

impl Rows {
    /// The number of rows.
    pub fn len(&self) -> usize {
        self.ends.last().copied().unwrap_or(0)
    }

    /// True when there is no row.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Adds `chunk` after the rows that are here (older than them).
    pub fn push(&mut self, chunk: Chunk) {
        if chunk.is_empty() {
            return;
        }
        self.ends.push(self.len() + chunk.len());
        self.chunks.push(chunk);
    }

    /// The row at `index`.
    pub fn get(&self, index: usize) -> Option<Row<'_>> {
        let at = self.ends.partition_point(|&end| end <= index);
        let chunk = self.chunks.get(at)?;
        let base = if at == 0 { 0 } else { self.ends[at - 1] };
        chunk.get(index - base)
    }

    /// The index of the row of commit `id`, if it is here.
    pub fn position(&self, id: ObjectId) -> Option<usize> {
        let mut base = 0;
        for chunk in &self.chunks {
            if let Some(found) =
                (0..chunk.len()).find(|&i| chunk.get(i).is_some_and(|r| r.id() == id))
            {
                return Some(base + found);
            }
            base += chunk.len();
        }
        None
    }

    /// Puts `newer` before the rows that are here.
    pub fn prepend(&mut self, newer: Rows) {
        let mut chunks = newer.chunks;
        chunks.append(&mut self.chunks);
        self.chunks = chunks;
        let mut total = 0;
        self.ends.clear();
        for chunk in &self.chunks {
            total += chunk.len();
            self.ends.push(total);
        }
    }

    /// The bytes of heap memory the rows hold.
    pub fn retained_bytes(&self) -> usize {
        self.chunks.iter().map(Chunk::retained_bytes).sum()
    }
}

/// An item of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    /// The extra row above everything (package 4's "Uncommitted changes").
    Extra,
    /// The line "Show N later commits".
    LaterLine(usize),
    /// The commit row with this row index.
    Row(usize),
}

/// What is selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selected {
    /// The extra row.
    Extra,
    /// A commit of the history.
    Commit(ObjectId),
}

/// The extra row: a row of the list that is not a commit. The model holds only that it exists
/// and what to draw on it; the screen that fills it decides what selecting it shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Extra {
    /// The text of the row.
    pub label: String,
}

/// How the later run stands.
#[derive(Debug, Default)]
enum Later {
    /// Not asked, running, or ended with nothing to offer: no line.
    #[default]
    NoLine,
    /// The run is going; its commits are kept until it ends, so the line shows the final count.
    Running(Rows),
    /// The run ended with commits: the line is offered.
    Offered(Rows),
}

/// How the earlier run stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// Rows may still arrive.
    Loading,
    /// The run ended.
    Complete,
    /// The run failed; the rows that arrived stay.
    Failed(String),
}

/// What changed when a chunk was added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pushed {
    /// The chunk held the first rows of the list.
    pub first: bool,
    /// The selection moved (so the diff must follow).
    pub selection_changed: bool,
}

/// What changed when the later commits were added above.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shift {
    /// The commit rows added above.
    pub rows_added: usize,
    /// The number of items the first row moved down by: the rows added, less the line that went.
    pub items_down: isize,
}

/// The list of one file's history.
#[derive(Debug)]
pub struct Model {
    start: ObjectId,
    rows: Rows,
    later: Later,
    extra: Option<Extra>,
    selected: Option<Selected>,
    /// Where the selected commit is among the rows, when it is one; kept up to date.
    selected_row: Option<usize>,
    status: Status,
    /// True while the first selection is held back: the screen waits to learn whether the
    /// "Uncommitted changes" row exists, and selects it if it does.
    held: bool,
    /// Counts what changed the list, for tests of how often it is updated.
    revision: u64,
}

impl Model {
    /// A list for the history that starts at commit `start`.
    pub fn new(start: ObjectId) -> Model {
        Model {
            start,
            rows: Rows::default(),
            later: Later::NoLine,
            extra: None,
            selected: None,
            selected_row: None,
            status: Status::Loading,
            held: false,
            revision: 0,
        }
    }

    /// Holds back (or no longer holds back) the first selection: while held, the first rows
    /// select nothing.
    pub fn hold_selection(&mut self, held: bool) {
        self.held = held;
    }

    /// Whether the first selection is held back.
    pub fn is_held(&self) -> bool {
        self.held
    }

    /// Ends the hold. When nothing is selected and there are rows, the first row is selected as
    /// the rows would have done. True when the selection changed.
    pub fn release_selection(&mut self) -> bool {
        self.held = false;
        if self.selected.is_none() && !self.rows.is_empty() {
            return self.select_row(0);
        }
        false
    }

    /// The commit the user came from.
    pub fn start(&self) -> ObjectId {
        self.start
    }

    /// How many times the list changed (a chunk, the later commits, the extra row, an end).
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The number of commit rows.
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// The commit row `row`.
    pub fn row(&self, row: usize) -> Option<Row<'_>> {
        self.rows.get(row)
    }

    fn extra_items(&self) -> usize {
        usize::from(self.extra.is_some())
    }

    fn line_items(&self) -> usize {
        usize::from(self.later_offered().is_some())
    }

    /// How many items come before the first commit row: the extra row and the later line.
    pub fn items_above_rows(&self) -> usize {
        self.extra_items() + self.line_items()
    }

    /// The number of items in the list.
    pub fn item_count(&self) -> usize {
        self.extra_items() + self.line_items() + self.rows.len()
    }

    /// The item at `index`.
    pub fn item(&self, index: usize) -> Option<Item> {
        let mut rest = index;
        if self.extra.is_some() {
            if rest == 0 {
                return Some(Item::Extra);
            }
            rest -= 1;
        }
        if let Some(count) = self.later_offered() {
            if rest == 0 {
                return Some(Item::LaterLine(count));
            }
            rest -= 1;
        }
        (rest < self.rows.len()).then_some(Item::Row(rest))
    }

    /// The index of the selected item.
    pub fn selected_item(&self) -> Option<usize> {
        match self.selected? {
            Selected::Extra => Some(0),
            Selected::Commit(_) => {
                Some(self.extra_items() + self.line_items() + self.selected_row?)
            }
        }
    }

    /// What is selected.
    pub fn selected(&self) -> Option<Selected> {
        self.selected
    }

    /// The selected commit's row, when a commit is selected.
    pub fn selected_row(&self) -> Option<Row<'_>> {
        self.rows.get(self.selected_row?)
    }

    /// How the earlier run stands.
    pub fn status(&self) -> &Status {
        &self.status
    }

    /// The count the line offers, once the later run ended with commits and they are not added.
    /// The line waits until the earlier run has delivered a row or ended: before that the list
    /// has nothing to put it above, and a click on it could not keep a place.
    pub fn later_offered(&self) -> Option<usize> {
        match &self.later {
            Later::Offered(rows) if self.line_may_show() => Some(rows.len()),
            _ => None,
        }
    }

    fn line_may_show(&self) -> bool {
        !self.rows.is_empty() || !matches!(self.status, Status::Loading)
    }

    /// The bytes of heap memory the rows hold (the later ones too).
    pub fn retained_bytes(&self) -> usize {
        let later = match &self.later {
            Later::NoLine => 0,
            Later::Running(rows) | Later::Offered(rows) => rows.retained_bytes(),
        };
        self.rows.retained_bytes() + later
    }

    /// The extra row, if there is one.
    pub fn extra(&self) -> Option<&Extra> {
        self.extra.as_ref()
    }

    fn select_row(&mut self, row: usize) -> bool {
        let Some(id) = self.rows.get(row).map(|r| r.id()) else {
            return false;
        };
        let changed = self.selected != Some(Selected::Commit(id));
        self.selected = Some(Selected::Commit(id));
        self.selected_row = Some(row);
        changed
    }

    /// Adds `chunk` below the rows that are here. The first rows select the start commit, or the
    /// first row when the start is not one.
    pub fn push(&mut self, chunk: Chunk) -> Pushed {
        let first = self.rows.is_empty() && !chunk.is_empty();
        self.rows.push(chunk);
        self.revision += 1;
        let mut selection_changed = false;
        if first && self.selected.is_none() && !self.held {
            // The start is the first entry or it is not a row at all: the newest entry is the
            // newest commit at or before the start that changed the file.
            selection_changed = self.select_row(0);
        }
        Pushed {
            first,
            selection_changed,
        }
    }

    /// The earlier run ended: `Ok`, or the message of its failure.
    pub fn ended(&mut self, result: Result<(), String>) {
        self.status = match result {
            Ok(()) => Status::Complete,
            Err(message) => Status::Failed(message),
        };
        self.revision += 1;
    }

    /// Commits of the later run arrive; they are kept, not shown, until the run ends.
    pub fn push_later(&mut self, chunk: Chunk) {
        match &mut self.later {
            Later::NoLine => {
                let mut rows = Rows::default();
                rows.push(chunk);
                self.later = Later::Running(rows);
            }
            Later::Running(rows) => rows.push(chunk),
            Later::Offered(_) => {}
        }
    }

    /// The later run ended without a failure. With commits the line is offered; with none, no
    /// line shows.
    pub fn later_ended(&mut self) {
        if let Later::Running(rows) = std::mem::take(&mut self.later) {
            if !rows.is_empty() {
                self.later = Later::Offered(rows);
                self.revision += 1;
            }
        }
    }

    /// The later run failed or was skipped: no line shows and what was kept is dropped.
    pub fn later_dropped(&mut self) {
        if !matches!(self.later, Later::NoLine) {
            self.later = Later::NoLine;
            self.revision += 1;
        }
    }

    /// The user clicked the line: the later commits are added above, the line goes. The selected
    /// commit stays selected. `None` when no line is offered.
    pub fn show_later(&mut self) -> Option<Shift> {
        self.later_offered()?;
        let Later::Offered(rows) = std::mem::take(&mut self.later) else {
            return None;
        };
        let added = rows.len();
        self.rows.prepend(rows);
        if let Some(row) = &mut self.selected_row {
            *row += added;
        }
        if self.selected.is_none() {
            // Nothing was selected (the earlier run ended with no row): the newest row is.
            self.select_row(0);
        }
        self.revision += 1;
        Some(Shift {
            rows_added: added,
            items_down: added as isize - 1,
        })
    }

    /// Sets the extra row (or takes it away: a selection of it moves to the first row).
    pub fn set_extra(&mut self, extra: Option<Extra>) -> bool {
        if self.extra == extra {
            return false;
        }
        self.extra = extra;
        if self.extra.is_none() && self.selected == Some(Selected::Extra) {
            self.selected = None;
            self.select_row(0);
        }
        self.revision += 1;
        true
    }

    /// Selects the item at `index` (a click). The line is not selectable. True when the selection
    /// changed.
    pub fn select_item(&mut self, index: usize) -> bool {
        match self.item(index) {
            Some(Item::Row(row)) => self.select_row(row),
            Some(Item::Extra) => {
                let changed = self.selected != Some(Selected::Extra);
                self.selected = Some(Selected::Extra);
                self.selected_row = None;
                changed
            }
            Some(Item::LaterLine(_)) | None => false,
        }
    }

    /// Where commit `id` is among the rows.
    pub fn position(&self, id: ObjectId) -> Option<usize> {
        self.rows.position(id)
    }

    /// Selects the extra row. True when the selection changed; false too when there is none.
    pub fn select_extra(&mut self) -> bool {
        if self.extra.is_none() {
            return false;
        }
        let changed = self.selected != Some(Selected::Extra);
        self.selected = Some(Selected::Extra);
        self.selected_row = None;
        changed
    }

    /// Selects commit `id` when it is a row. True when the selection changed.
    pub fn select_id(&mut self, id: ObjectId) -> bool {
        match self.rows.position(id) {
            Some(row) => self.select_row(row),
            None => false,
        }
    }

    /// Moves the selection `by` selectable items (the line is skipped), stopping at the ends.
    /// True when the selection changed.
    pub fn move_selection(&mut self, by: isize) -> bool {
        let extra = self.extra_items();
        let count = extra + self.rows.len();
        if count == 0 {
            return false;
        }
        let current = match self.selected {
            Some(Selected::Extra) => Some(0),
            Some(Selected::Commit(_)) => self.selected_row.map(|row| extra + row),
            None => None,
        };
        let target = match current {
            Some(at) => (at as isize + by).clamp(0, count as isize - 1) as usize,
            None => 0,
        };
        if current == Some(target) {
            return false;
        }
        if target < extra {
            self.selected = Some(Selected::Extra);
            self.selected_row = None;
            true
        } else {
            self.select_row(target - extra)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::chunk::NewRow;
    use gitmedussa_core::FileLogStatus;

    fn id(n: u32) -> ObjectId {
        let mut bytes = [0u8; 20];
        bytes[..4].copy_from_slice(&n.to_be_bytes());
        ObjectId::from_bytes(bytes)
    }

    /// A chunk of the commits `from` down to `from - count + 1`.
    fn chunk(from: u32, count: u32) -> Chunk {
        let mut chunk = Chunk::default();
        for n in 0..count {
            let commit = from - n;
            chunk.push(&NewRow {
                id: id(commit),
                parent: Some(id(commit - 1)),
                time: 1_700_000_000 + i64::from(commit),
                utc_offset_minutes: 0,
                author: b"Ada",
                subject: b"Change",
                status: FileLogStatus::Modified,
                path: b"a.rs",
                old_path: b"",
            });
        }
        chunk
    }

    fn selected_id(model: &Model) -> Option<ObjectId> {
        model.selected_row().map(|row| row.id())
    }

    #[test]
    fn rows_that_arrive_in_chunks_of_any_shape_are_one_list() {
        let mut model = Model::new(id(1000));
        model.push(chunk(1000, 1));
        model.push(chunk(999, 600));
        model.push(chunk(399, 2));
        assert_eq!(model.row_count(), 603);
        assert_eq!(model.item_count(), 603);
        assert_eq!(model.row(0).unwrap().id(), id(1000));
        assert_eq!(model.row(1).unwrap().id(), id(999));
        assert_eq!(model.row(600).unwrap().id(), id(400));
        assert_eq!(model.row(602).unwrap().id(), id(398));
        assert!(model.row(603).is_none());
        assert_eq!(model.item(5), Some(Item::Row(5)));
        assert_eq!(model.item(603), None);
    }

    #[test]
    fn a_held_selection_waits_and_is_released_to_the_first_row() {
        let mut model = Model::new(id(1000));
        model.hold_selection(true);
        let pushed = model.push(chunk(1000, 3));
        assert!(pushed.first && !pushed.selection_changed);
        assert_eq!(model.selected(), None);
        assert!(model.release_selection());
        assert_eq!(model.selected(), Some(Selected::Commit(id(1000))));
        assert!(!model.is_held());
    }

    #[test]
    fn rows_that_arrive_after_a_hold_ended_select_as_usual() {
        let mut model = Model::new(id(1000));
        model.hold_selection(true);
        assert!(!model.release_selection(), "no rows yet, nothing to select");
        assert!(model.push(chunk(1000, 2)).selection_changed);
        assert_eq!(model.selected(), Some(Selected::Commit(id(1000))));
    }

    #[test]
    fn the_commit_the_user_came_from_is_selected_when_it_arrives() {
        let mut model = Model::new(id(1000));
        assert_eq!(model.selected(), None);
        let pushed = model.push(chunk(1000, 3));
        assert!(pushed.first && pushed.selection_changed);
        assert_eq!(model.selected(), Some(Selected::Commit(id(1000))));
        assert_eq!(model.selected_item(), Some(0));
        let pushed = model.push(chunk(997, 3));
        assert!(!pushed.first && !pushed.selection_changed);
    }

    #[test]
    fn a_start_that_is_not_a_row_selects_the_first_row() {
        // A merge that took the file unchanged: the newest entry is an older commit.
        let mut model = Model::new(id(2000));
        model.push(chunk(1000, 3));
        assert_eq!(selected_id(&model), Some(id(1000)));
        assert_eq!(model.selected_item(), Some(0));
    }

    #[test]
    fn rows_that_arrive_later_do_not_move_the_selection() {
        let mut model = Model::new(id(1000));
        model.push(chunk(1000, 2));
        assert!(model.select_id(id(999)));
        model.push(chunk(998, 600));
        assert_eq!(selected_id(&model), Some(id(999)));
        assert_eq!(model.selected_item(), Some(1));
    }

    #[test]
    fn up_and_down_move_the_selection_and_stop_at_the_ends() {
        let mut model = Model::new(id(10));
        model.push(chunk(10, 3));
        assert!(!model.move_selection(-1), "already the first");
        assert!(model.move_selection(1));
        assert_eq!(selected_id(&model), Some(id(9)));
        assert!(model.move_selection(1));
        assert!(!model.move_selection(1), "already the last");
        assert_eq!(selected_id(&model), Some(id(8)));
        assert!(model.move_selection(-2));
        assert_eq!(selected_id(&model), Some(id(10)));
        assert!(model.move_selection(5), "a big step stops at the end");
        assert_eq!(selected_id(&model), Some(id(8)));
    }

    #[test]
    fn a_click_selects_an_item_and_a_click_on_nothing_changes_nothing() {
        let mut model = Model::new(id(10));
        model.push(chunk(10, 3));
        assert!(model.select_item(2));
        assert_eq!(selected_id(&model), Some(id(8)));
        assert!(!model.select_item(2), "the same row again");
        assert!(!model.select_item(99), "no such item");
        assert_eq!(selected_id(&model), Some(id(8)));
    }

    #[test]
    fn the_later_line_shows_only_when_the_run_ended_and_with_the_final_count() {
        let mut model = Model::new(id(10));
        model.push(chunk(10, 3));
        assert_eq!(model.later_offered(), None);
        model.push_later(chunk(14, 2));
        assert_eq!(model.later_offered(), None, "still running");
        assert_eq!(model.item_count(), 3);
        model.push_later(chunk(12, 2));
        model.later_ended();
        assert_eq!(model.later_offered(), Some(4));
        assert_eq!(model.item_count(), 4, "the line is an item");
        assert_eq!(model.item(0), Some(Item::LaterLine(4)));
        assert_eq!(model.item(1), Some(Item::Row(0)));
        assert_eq!(
            model.selected_item(),
            Some(1),
            "the selected row moved down"
        );
    }

    #[test]
    fn a_later_run_with_nothing_or_dropped_offers_no_line() {
        let mut model = Model::new(id(10));
        model.push(chunk(10, 3));
        model.later_ended();
        assert_eq!(model.later_offered(), None);
        assert_eq!(model.item_count(), 3);
        let mut model = Model::new(id(10));
        model.push(chunk(10, 3));
        model.push_later(chunk(12, 2));
        model.later_dropped();
        model.later_ended();
        assert_eq!(model.later_offered(), None);
    }

    #[test]
    fn showing_the_later_commits_adds_them_above_and_keeps_the_selection() {
        let mut model = Model::new(id(10));
        model.push(chunk(10, 5));
        assert!(model.select_id(id(8)));
        model.push_later(chunk(13, 3));
        model.later_ended();
        let shift = model.show_later().expect("the line was offered");
        assert_eq!(shift.rows_added, 3);
        assert_eq!(shift.items_down, 2, "three rows in, the line out");
        assert_eq!(model.later_offered(), None);
        assert_eq!(model.row_count(), 8);
        assert_eq!(model.row(0).unwrap().id(), id(13));
        assert_eq!(model.row(3).unwrap().id(), id(10));
        assert_eq!(selected_id(&model), Some(id(8)));
        assert_eq!(model.selected_item(), Some(5));
        assert!(model.show_later().is_none(), "the line is gone");
    }

    #[test]
    fn the_line_is_not_selectable_and_the_keys_step_over_it() {
        let mut model = Model::new(id(10));
        model.push(chunk(10, 2));
        model.push_later(chunk(11, 1));
        model.later_ended();
        assert!(!model.select_item(0), "the line is not a selection");
        assert_eq!(selected_id(&model), Some(id(10)));
        assert!(!model.move_selection(-1), "up from the first row stays");
        assert_eq!(selected_id(&model), Some(id(10)));
    }

    #[test]
    fn the_extra_row_is_the_first_item_and_can_be_selected() {
        let mut model = Model::new(id(10));
        model.push(chunk(10, 2));
        assert!(model.set_extra(Some(Extra {
            label: "Uncommitted changes".into()
        })));
        assert_eq!(model.item_count(), 3);
        assert_eq!(model.item(0), Some(Item::Extra));
        assert_eq!(model.item(1), Some(Item::Row(0)));
        assert_eq!(selected_id(&model), Some(id(10)));
        assert_eq!(
            model.selected_item(),
            Some(1),
            "the selected row moved down"
        );
        assert!(model.move_selection(-1));
        assert_eq!(model.selected(), Some(Selected::Extra));
        assert_eq!(model.selected_item(), Some(0));
        assert!(selected_id(&model).is_none());
        assert!(model.move_selection(1));
        assert_eq!(selected_id(&model), Some(id(10)));
        // The line sits below the extra row.
        model.push_later(chunk(11, 1));
        model.later_ended();
        assert_eq!(model.item(1), Some(Item::LaterLine(1)));
    }

    #[test]
    fn taking_the_extra_row_away_moves_its_selection_to_the_first_row() {
        let mut model = Model::new(id(10));
        model.push(chunk(10, 2));
        model.set_extra(Some(Extra { label: "x".into() }));
        model.select_item(0);
        assert_eq!(model.selected(), Some(Selected::Extra));
        assert!(model.set_extra(None));
        assert_eq!(selected_id(&model), Some(id(10)));
    }

    #[test]
    fn a_failure_keeps_the_rows_that_arrived() {
        let mut model = Model::new(id(10));
        model.push(chunk(10, 2));
        assert_eq!(model.status(), &Status::Loading);
        model.ended(Err("git failed".into()));
        assert_eq!(model.status(), &Status::Failed("git failed".into()));
        assert_eq!(model.row_count(), 2);
        let mut model = Model::new(id(10));
        model.ended(Ok(()));
        assert_eq!(model.status(), &Status::Complete);
        assert_eq!(model.row_count(), 0);
    }

    #[test]
    fn every_change_of_the_list_counts_once() {
        let mut model = Model::new(id(10_000));
        let before = model.revision();
        model.push(chunk(10_000, 1));
        model.push(chunk(9_999, 600));
        model.push(chunk(9_399, 2));
        assert_eq!(model.revision(), before + 3);
    }

    #[test]
    fn ten_thousand_realistic_rows_take_under_two_megabytes() {
        // Batches of 500 as the worker makes them, with a 72 character subject and a long path,
        // and no `shrink()` of the test's own: what the chunk builds is what is held.
        let mut model = Model::new(id(20_000));
        for from in (10_001..=20_000).rev().step_by(500) {
            let rows: Vec<_> = (0..500u32)
                .map(|n| NewRow {
                    id: id(from - n),
                    parent: Some(id(from - n - 1)),
                    time: 1_700_000_000 + i64::from(from - n),
                    utc_offset_minutes: 0,
                    author: b"Ada Lovelace-Byron",
                    subject:
                        b"Fix the way the socket is closed when the peer goes away quietly now",
                    status: FileLogStatus::Modified,
                    path: b"packages/application/src/synchronisation/socket-connection/reader.ts",
                    old_path: b"",
                })
                .collect();
            model.push(Chunk::from_rows(rows.into_iter()));
        }
        assert_eq!(model.row_count(), 10_000);
        let per_row = model.retained_bytes() / 10_000;
        assert!(per_row <= 180, "{per_row} bytes a row");
    }
}
