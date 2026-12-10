//! The finder's state without any drawing: which entries match the query, how they are grouped
//! and counted, which row is selected, and where every line sits in the scrolled list. Pure
//! arithmetic, so every rule of the list is a plain test.

use super::source::Entry;
use gitmedussa_core::fuzzy::FuzzyMatcher;
use std::ops::Range;

/// The height of a group's title line, from the mockup.
pub const HEADER_H: f32 = 28.;
/// The height of a result row (the mockup's 44 px minimum plus the line gap).
pub const ROW_H: f32 = 45.;
/// The space under a group's last row.
pub const GROUP_GAP: f32 = 4.;
/// The padding around the list inside its box.
pub const LIST_PAD: f32 = 6.;
/// The most rows shown for one group; the group's title still counts all its matches.
pub const PER_GROUP_CAP: usize = 100;
/// How far from the top edge a selected row is kept, so that its group title shows (the mockup).
pub const KEEP_ABOVE: f32 = 30.;
/// How far from the bottom edge a selected row is kept (the mockup).
pub const KEEP_BELOW: f32 = 6.;

/// A group as shown: its title, how many entries match, and which rows are its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownGroup {
    /// The group's number.
    pub number: u8,
    /// The title.
    pub title: &'static str,
    /// All matches of the group (the count beside the title), also those not listed.
    pub total: usize,
    /// The rows listed under the title.
    pub rows: Range<usize>,
}

/// A result row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownRow {
    /// Which entry (an index into the list the model was made with).
    pub entry: usize,
    /// The matched stretches of the label, as byte ranges.
    pub ranges: Vec<Range<usize>>,
}

/// One line of the scrolled list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    /// The title of group number `.0` in [`Model::groups`].
    Header(usize),
    /// Row `row`; `last` when it is the last of its group (it carries the gap below).
    Row {
        /// The index into [`Model::rows`].
        row: usize,
        /// The last row of its group.
        last: bool,
    },
}

/// What the list says when it has no rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emptiness {
    /// There are rows.
    Rows,
    /// Nothing matches the query.
    NoMatch,
    /// There is nothing to search in.
    NoEntries,
}

/// The finder's list.
pub struct Model {
    entries: Vec<Entry>,
    matcher: FuzzyMatcher,
    query: String,
    groups: Vec<ShownGroup>,
    rows: Vec<ShownRow>,
    lines: Vec<Line>,
    tops: Vec<f32>,
    selected: Option<usize>,
}

impl Model {
    /// A list of `entries` for the empty query.
    pub fn new(entries: Vec<Entry>) -> Model {
        let _ = entries;
        todo!()
    }

    /// Ranks the entries for `query` and selects the best row.
    pub fn set_query(&mut self, query: &str) {
        let _ = query;
        todo!()
    }

    /// The query.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// The groups with a match, in their fixed order.
    pub fn groups(&self) -> &[ShownGroup] {
        &self.groups
    }

    /// The rows shown, group after group.
    pub fn rows(&self) -> &[ShownRow] {
        &self.rows
    }

    /// The entry of a row.
    pub fn entry(&self, row: usize) -> &Entry {
        &self.entries[self.rows[row].entry]
    }

    /// The selected row.
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// The selected row's entry.
    pub fn selected_entry(&self) -> Option<&Entry> {
        self.selected.map(|row| self.entry(row))
    }

    /// Selects a row (ignored when there is no such row).
    pub fn select(&mut self, row: usize) {
        let _ = row;
        todo!()
    }

    /// One row down (`1`) or up (`-1`), wrapping at the ends as in the mockup.
    pub fn step(&mut self, delta: isize) {
        let _ = delta;
        todo!()
    }

    /// `rows` rows down or up, stopping at the ends.
    pub fn page(&mut self, rows: isize) {
        let _ = rows;
        todo!()
    }

    /// How many entries match in all groups.
    pub fn total(&self) -> usize {
        self.groups.iter().map(|group| group.total).sum()
    }

    /// Why the list has no rows, if it has none.
    pub fn emptiness(&self) -> Emptiness {
        Emptiness::Rows
    }

    /// The line of the footer's right side: the count and what Enter does.
    pub fn status(&self) -> String {
        String::new()
    }

    /// The lines of the list, top to bottom.
    pub fn lines(&self) -> &[Line] {
        &self.lines
    }

    /// The top of line `line`, from the top of the list's content.
    pub fn line_top(&self, line: usize) -> f32 {
        self.tops[line]
    }

    /// The line a row is drawn in.
    pub fn row_line(&self, row: usize) -> usize {
        let _ = row;
        todo!()
    }

    /// The height of all the content, padding included.
    pub fn content_height(&self) -> f32 {
        0.
    }

    /// The lines to draw when the list is scrolled `offset` down and `height` high, with
    /// `overscan` more above and below.
    pub fn visible_lines(&self, offset: f32, height: f32, overscan: f32) -> Range<usize> {
        let _ = (offset, height, overscan);
        0..0
    }

    /// The scroll offset that shows `row` in a box `height` high, starting from `offset`: it
    /// moves no more than needed, as the mockup's script does.
    pub fn scroll_to_row(&self, row: usize, offset: f32, height: f32) -> f32 {
        let _ = (row, offset, height);
        0.
    }
}

#[cfg(test)]
mod tests {
    use super::super::source::{Entry, Group};
    use super::*;
    use gitmedussa_core::fuzzy::MatchKind;

    const BRANCHES: Group = Group::new(0, "BRANCHES");
    const COMMANDS: Group = Group::new(1, "COMMANDS");
    const FILES: Group = Group::new(2, "FILES");

    fn branch(label: &str) -> Entry {
        Entry::new(label, label, BRANCHES).kind(MatchKind::Name)
    }

    fn command(label: &str) -> Entry {
        Entry::new(label, label, COMMANDS)
    }

    fn file(label: &str) -> Entry {
        Entry::new(label, label, FILES).kind(MatchKind::Path)
    }

    fn labels(model: &Model) -> Vec<&str> {
        (0..model.rows().len())
            .map(|row| model.entry(row).label.as_ref())
            .collect()
    }

    fn sample() -> Model {
        Model::new(vec![
            command("Refresh"),
            branch("main"),
            file("src/sync/socket.ts"),
            branch("feature/offline-sync"),
            command("Stash changes"),
        ])
    }

    #[test]
    fn an_empty_query_lists_every_entry_group_by_group_in_the_entries_order() {
        let model = sample();
        assert_eq!(
            labels(&model),
            [
                "main",
                "feature/offline-sync",
                "Refresh",
                "Stash changes",
                "src/sync/socket.ts"
            ]
        );
    }

    #[test]
    fn groups_come_in_their_number_order_with_title_and_count() {
        let model = sample();
        let groups: Vec<_> = model
            .groups()
            .iter()
            .map(|g| (g.number, g.title, g.total, g.rows.clone()))
            .collect();
        assert_eq!(
            groups,
            vec![
                (0, "BRANCHES", 2, 0..2),
                (1, "COMMANDS", 2, 2..4),
                (2, "FILES", 1, 4..5)
            ]
        );
    }

    #[test]
    fn a_query_keeps_only_matches_and_counts_them_per_group() {
        let mut model = sample();
        model.set_query("sync");
        assert_eq!(labels(&model), ["feature/offline-sync", "src/sync/socket.ts"]);
        let counts: Vec<_> = model.groups().iter().map(|g| (g.title, g.total)).collect();
        assert_eq!(counts, [("BRANCHES", 1), ("FILES", 1)]);
        assert_eq!(model.total(), 2);
    }

    #[test]
    fn the_matched_characters_are_byte_ranges_of_the_label() {
        let mut model = sample();
        model.set_query("sync");
        assert_eq!(model.rows()[0].ranges, vec![16..20]);
    }

    #[test]
    fn clearing_the_query_brings_everything_back() {
        let mut model = sample();
        model.set_query("zzz");
        assert!(model.rows().is_empty());
        model.set_query("");
        assert_eq!(model.rows().len(), 5);
        assert!(model.rows().iter().all(|row| row.ranges.is_empty()));
    }

    #[test]
    fn a_better_match_ranks_first_within_its_group() {
        let mut model = Model::new(vec![
            branch("feature/maintenance"),
            branch("main"),
            branch("domain"),
        ]);
        model.set_query("main");
        assert_eq!(labels(&model)[0], "main");
    }

    #[test]
    fn disabled_entries_rank_below_usable_ones_of_their_group() {
        let mut model = Model::new(vec![
            command("Discard all changes").disabled(),
            command("Open repository"),
            command("Discard nothing at all"),
        ]);
        assert_eq!(
            labels(&model),
            [
                "Open repository",
                "Discard nothing at all",
                "Discard all changes"
            ]
        );
        model.set_query("disc");
        assert_eq!(*labels(&model).last().unwrap(), "Discard all changes");
    }

    #[test]
    fn the_owners_order_breaks_ties_in_the_empty_query() {
        let model = Model::new(vec![
            command("Beta").order(2),
            command("Alpha").order(1),
            command("Gamma").order(0),
        ]);
        assert_eq!(labels(&model), ["Gamma", "Alpha", "Beta"]);
    }

    #[test]
    fn the_first_usable_row_that_is_not_current_is_selected() {
        let model = Model::new(vec![
            branch("develop").current(),
            command("Discard").disabled(),
            branch("main"),
        ]);
        assert_eq!(model.selected_entry().unwrap().label, "main");
    }

    #[test]
    fn with_only_current_or_disabled_rows_the_first_row_is_selected() {
        let model = Model::new(vec![branch("develop").current(), command("X").disabled()]);
        assert_eq!(model.selected(), Some(0));
    }

    #[test]
    fn no_rows_means_no_selection() {
        let mut model = sample();
        model.set_query("zzz");
        assert_eq!(model.selected(), None);
        assert!(model.selected_entry().is_none());
    }

    #[test]
    fn typing_resets_the_selection_to_the_first_row() {
        let mut model = sample();
        model.step(1);
        model.step(1);
        assert_eq!(model.selected(), Some(2));
        model.set_query("s");
        assert_eq!(model.selected(), Some(0));
    }

    #[test]
    fn stepping_wraps_at_both_ends() {
        let mut model = sample();
        assert_eq!(model.selected(), Some(0));
        model.step(-1);
        assert_eq!(model.selected(), Some(4));
        model.step(1);
        assert_eq!(model.selected(), Some(0));
    }

    #[test]
    fn stepping_with_no_rows_does_nothing() {
        let mut model = sample();
        model.set_query("zzz");
        model.step(1);
        model.page(5);
        assert_eq!(model.selected(), None);
    }

    #[test]
    fn paging_stops_at_the_ends() {
        let mut model = sample();
        model.page(3);
        assert_eq!(model.selected(), Some(3));
        model.page(10);
        assert_eq!(model.selected(), Some(4));
        model.page(-10);
        assert_eq!(model.selected(), Some(0));
    }

    #[test]
    fn selecting_a_row_that_does_not_exist_changes_nothing() {
        let mut model = sample();
        model.select(3);
        model.select(99);
        assert_eq!(model.selected(), Some(3));
    }

    #[test]
    fn a_group_lists_at_most_the_cap_but_counts_all_its_matches() {
        let many: Vec<Entry> = (0..PER_GROUP_CAP + 50)
            .map(|n| file(&format!("src/file{n}.rs")))
            .collect();
        let model = Model::new(many);
        assert_eq!(model.rows().len(), PER_GROUP_CAP);
        assert_eq!(model.groups()[0].total, PER_GROUP_CAP + 50);
    }

    #[test]
    fn the_status_counts_the_results_and_says_what_enter_does() {
        let mut model = sample();
        assert_eq!(model.status(), "5 results, Enter to run");
        model.set_query("socket");
        assert_eq!(model.status(), "1 result, Enter to run");
    }

    #[test]
    fn the_status_of_a_current_or_disabled_row_says_so() {
        let model = Model::new(vec![branch("develop").current()]);
        assert_eq!(model.status(), "1 result, current");
        let model = Model::new(vec![command("Discard").disabled()]);
        assert_eq!(model.status(), "1 result, not available yet");
    }

    #[test]
    fn the_status_with_no_rows_is_zero_results() {
        let mut model = sample();
        model.set_query("zzz");
        assert_eq!(model.status(), "0 results");
    }

    #[test]
    fn the_list_says_why_it_is_empty() {
        let mut model = sample();
        assert_eq!(model.emptiness(), Emptiness::Rows);
        model.set_query("zzz");
        assert_eq!(model.emptiness(), Emptiness::NoMatch);
        assert_eq!(Model::new(Vec::new()).emptiness(), Emptiness::NoEntries);
    }

    #[test]
    fn a_title_line_is_followed_by_its_rows_and_the_last_row_carries_the_gap() {
        let model = sample();
        use Line::*;
        assert_eq!(
            model.lines(),
            [
                Header(0),
                Row { row: 0, last: false },
                Row { row: 1, last: true },
                Header(1),
                Row { row: 2, last: false },
                Row { row: 3, last: true },
                Header(2),
                Row { row: 4, last: true },
            ]
        );
    }

    #[test]
    fn lines_sit_one_under_the_other_starting_at_the_padding() {
        let model = sample();
        assert_eq!(model.line_top(0), LIST_PAD);
        assert_eq!(model.line_top(1), LIST_PAD + HEADER_H);
        assert_eq!(model.line_top(2), LIST_PAD + HEADER_H + ROW_H);
        // The second group starts after the first's last row and its gap.
        assert_eq!(
            model.line_top(3),
            LIST_PAD + HEADER_H + 2. * ROW_H + GROUP_GAP
        );
    }

    #[test]
    fn the_content_height_is_every_line_plus_the_padding_twice() {
        let model = sample();
        let expected = 2. * LIST_PAD + 3. * HEADER_H + 5. * ROW_H + 3. * GROUP_GAP;
        assert_eq!(model.content_height(), expected);
    }

    #[test]
    fn a_row_knows_its_line() {
        let model = sample();
        assert_eq!(model.row_line(0), 1);
        assert_eq!(model.row_line(2), 4);
        assert_eq!(model.row_line(4), 7);
    }

    #[test]
    fn only_the_lines_in_view_and_the_overscan_are_drawn() {
        let many: Vec<Entry> = (0..90).map(|n| command(&format!("Command {n}"))).collect();
        let model = Model::new(many);
        let range = model.visible_lines(0., 470., 0.);
        assert_eq!(range.start, 0);
        // 470 px: the title (28) and then 9 whole rows and a tenth that shows partly.
        assert_eq!(range.end, 11);
        let middle = model.visible_lines(2000., 470., 0.);
        assert!(middle.start > 40 && middle.end < 60, "{middle:?}");
        assert!(model.line_top(middle.start) <= 2000. + ROW_H);
        let padded = model.visible_lines(2000., 470., 100.);
        assert!(padded.start < middle.start && padded.end > middle.end);
    }

    #[test]
    fn an_empty_list_has_no_lines_to_draw() {
        let model = Model::new(Vec::new());
        assert_eq!(model.visible_lines(0., 470., 100.), 0..0);
    }

    #[test]
    fn a_row_in_view_does_not_scroll_the_list() {
        let many: Vec<Entry> = (0..40).map(|n| command(&format!("Command {n}"))).collect();
        let model = Model::new(many);
        assert_eq!(model.scroll_to_row(3, 0., 470.), 0.);
    }

    #[test]
    fn a_row_below_the_view_is_scrolled_to_the_bottom_edge_plus_a_margin() {
        let many: Vec<Entry> = (0..40).map(|n| command(&format!("Command {n}"))).collect();
        let model = Model::new(many);
        let line = model.row_line(20);
        let bottom = model.line_top(line) + ROW_H;
        let offset = model.scroll_to_row(20, 0., 470.);
        assert_eq!(offset, bottom - 470. + KEEP_BELOW);
    }

    #[test]
    fn a_row_above_the_view_is_scrolled_to_leave_room_for_what_is_above() {
        let many: Vec<Entry> = (0..40).map(|n| command(&format!("Command {n}"))).collect();
        let model = Model::new(many);
        let top = model.line_top(model.row_line(5));
        assert_eq!(model.scroll_to_row(5, 1000., 470.), top - KEEP_ABOVE);
    }

    #[test]
    fn the_first_row_scrolls_back_to_the_very_top_so_its_title_shows() {
        let many: Vec<Entry> = (0..40).map(|n| command(&format!("Command {n}"))).collect();
        let model = Model::new(many);
        assert_eq!(model.scroll_to_row(0, 300., 470.), 0.);
    }

    #[test]
    fn the_offset_never_passes_the_end_of_the_content() {
        let many: Vec<Entry> = (0..40).map(|n| command(&format!("Command {n}"))).collect();
        let model = Model::new(many);
        let last = model.rows().len() - 1;
        let end = model.content_height() - 470.;
        assert_eq!(model.scroll_to_row(last, 0., 470.), end);
    }

    #[test]
    fn a_short_list_never_scrolls() {
        let model = sample();
        for row in 0..5 {
            assert_eq!(model.scroll_to_row(row, 0., model.content_height()), 0.);
        }
    }
}
