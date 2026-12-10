//! The finder's state without any drawing: which entries match the query, how they are grouped
//! and counted, which row is selected, and where every line sits in the scrolled list. Pure
//! arithmetic, so every rule of the list is a plain test.

use super::source::Entry;
use gitmedussa_core::fuzzy::{byte_ranges, Candidate, FuzzyMatcher};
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
        let mut model = Model {
            entries,
            matcher: FuzzyMatcher::new(),
            query: String::new(),
            groups: Vec::new(),
            rows: Vec::new(),
            lines: Vec::new(),
            tops: Vec::new(),
            selected: None,
        };
        model.rank();
        model
    }

    /// Ranks the entries for `query` and selects the best row.
    pub fn set_query(&mut self, query: &str) {
        self.query.clear();
        self.query.push_str(query);
        self.rank();
    }

    /// Scores every entry against the query and rebuilds the groups, rows, lines and selection.
    ///
    /// The candidates borrow the labels, so they are made again for each query: one vector of
    /// small values (about 40 bytes each), the one allocation of a keystroke besides the hits.
    fn rank(&mut self) {
        self.matcher.set_query(&self.query);
        let candidates: Vec<Candidate<'_>> = self
            .entries
            .iter()
            .map(|entry| {
                Candidate::new(&entry.label, entry.kind)
                    .with_order(entry.order)
                    .with_tier(u8::from(!entry.enabled))
                    .with_group(entry.group.number)
            })
            .collect();
        let found = self.matcher.top_by_group(&candidates, PER_GROUP_CAP);
        self.groups.clear();
        self.rows.clear();
        for group in found {
            let Some(first) = group.hits.first() else {
                continue;
            };
            let start = self.rows.len();
            let title = self.entries[first.index].group.title;
            for hit in &group.hits {
                let label = &self.entries[hit.index].label;
                self.rows.push(ShownRow {
                    entry: hit.index,
                    ranges: byte_ranges(label, &hit.positions),
                });
            }
            self.groups.push(ShownGroup {
                number: group.group,
                title,
                total: group.total,
                rows: start..self.rows.len(),
            });
        }
        self.build_lines();
        self.selected = (0..self.rows.len())
            .find(|&row| {
                let entry = self.entry(row);
                entry.enabled && !entry.current
            })
            .or((!self.rows.is_empty()).then_some(0));
    }

    fn build_lines(&mut self) {
        self.lines.clear();
        self.tops.clear();
        let mut top = LIST_PAD;
        for (index, group) in self.groups.iter().enumerate() {
            self.lines.push(Line::Header(index));
            self.tops.push(top);
            top += HEADER_H;
            for row in group.rows.clone() {
                let last = row + 1 == group.rows.end;
                self.lines.push(Line::Row { row, last });
                self.tops.push(top);
                top += if last { ROW_H + GROUP_GAP } else { ROW_H };
            }
        }
        // One more top, the end of the last line, so that every line has a bottom.
        self.tops.push(top);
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
        if row < self.rows.len() {
            self.selected = Some(row);
        }
    }

    /// One row down (`1`) or up (`-1`), wrapping at the ends as in the mockup.
    pub fn step(&mut self, delta: isize) {
        let count = self.rows.len() as isize;
        if count == 0 {
            return;
        }
        let current = self.selected.unwrap_or(0) as isize;
        self.selected = Some((current + delta).rem_euclid(count) as usize);
    }

    /// `rows` rows down or up, stopping at the ends.
    pub fn page(&mut self, rows: isize) {
        if self.rows.is_empty() {
            return;
        }
        let last = self.rows.len() as isize - 1;
        let current = self.selected.unwrap_or(0) as isize;
        self.selected = Some((current + rows).clamp(0, last) as usize);
    }

    /// How many entries match in all groups.
    pub fn total(&self) -> usize {
        self.groups.iter().map(|group| group.total).sum()
    }

    /// Why the list has no rows, if it has none.
    pub fn emptiness(&self) -> Emptiness {
        if !self.rows.is_empty() {
            Emptiness::Rows
        } else if self.entries.is_empty() {
            Emptiness::NoEntries
        } else {
            Emptiness::NoMatch
        }
    }

    /// The line of the footer's right side: the count and what Enter does.
    pub fn status(&self) -> String {
        let count = self.total();
        let mut text = if count == 1 {
            "1 result".to_string()
        } else {
            format!("{count} results")
        };
        if let Some(entry) = self.selected_entry() {
            text.push_str(if !entry.enabled {
                ", not available yet"
            } else if entry.current {
                ", current"
            } else {
                ", Enter to run"
            });
        }
        text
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
        // A row follows its group's title and every line of the groups before: one title per
        // group up to and including its own.
        let group = self.groups.partition_point(|group| group.rows.end <= row);
        row + group + 1
    }

    /// The height of all the content, padding included.
    pub fn content_height(&self) -> f32 {
        self.tops.last().map_or(0., |end| end + LIST_PAD)
    }

    /// The lines to draw when the list is scrolled `offset` down and `height` high, with
    /// `overscan` more above and below.
    pub fn visible_lines(&self, offset: f32, height: f32, overscan: f32) -> Range<usize> {
        if self.lines.is_empty() {
            return 0..0;
        }
        let from = offset - overscan;
        let to = offset + height + overscan;
        // The first line that ends below `from`, and the first that starts at or below `to`.
        let start = self.tops[1..].partition_point(|&bottom| bottom <= from);
        let end = self.tops[..self.lines.len()].partition_point(|&top| top < to);
        start.min(self.lines.len())..end.max(start.min(self.lines.len()))
    }

    /// The scroll offset that shows `row` in a box `height` high, starting from `offset`: it
    /// moves no more than needed, as the mockup's script does.
    pub fn scroll_to_row(&self, row: usize, offset: f32, height: f32) -> f32 {
        let line = self.row_line(row);
        let top = self.tops[line];
        let bottom = top + ROW_H;
        let first_of_group = matches!(self.lines[line - 1], Line::Header(_));
        let mut wanted = offset;
        if top < offset + KEEP_ABOVE {
            // The first row of a group brings its title with it.
            wanted = if first_of_group {
                self.tops[line - 1] - LIST_PAD
            } else {
                top - KEEP_ABOVE
            };
        } else if bottom > offset + height {
            wanted = bottom - height + KEEP_BELOW;
        }
        wanted.clamp(0., (self.content_height() - height).max(0.))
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
        assert_eq!(
            labels(&model),
            ["feature/offline-sync", "src/sync/socket.ts"]
        );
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
                Row {
                    row: 0,
                    last: false
                },
                Row { row: 1, last: true },
                Header(1),
                Row {
                    row: 2,
                    last: false
                },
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
    fn the_first_row_of_a_later_group_brings_its_title_into_view() {
        let mut entries: Vec<Entry> = (0..20).map(|n| branch(&format!("b{n}"))).collect();
        entries.extend((0..20).map(|n| command(&format!("Command {n}"))));
        let model = Model::new(entries);
        let header = model.line_top(model.row_line(20) - 1);
        assert_eq!(model.scroll_to_row(20, 3000., 300.), header - LIST_PAD);
    }

    #[test]
    fn the_offset_never_passes_the_end_of_the_content() {
        let many: Vec<Entry> = (0..40).map(|n| command(&format!("Command {n}"))).collect();
        let model = Model::new(many);
        let last = model.rows().len() - 1;
        let end = model.content_height() - 470.;
        let offset = model.scroll_to_row(last, 0., 470.);
        assert!(offset <= end);
        // The last row is whole in view.
        let bottom = model.line_top(model.row_line(last)) + ROW_H;
        assert!(bottom <= offset + 470.);
        // A stale offset past the end comes back to the end.
        assert_eq!(model.scroll_to_row(last, end + 500., 470.), end);
    }

    #[test]
    fn a_short_list_never_scrolls() {
        let model = sample();
        for row in 0..5 {
            assert_eq!(model.scroll_to_row(row, 0., model.content_height()), 0.);
        }
    }

    /// A small generator with a fixed seed, so a failure repeats.
    struct Lcg(u64);

    impl Lcg {
        fn next(&mut self, below: u64) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (self.0 >> 33) % below
        }
    }

    #[test]
    fn scrolling_arithmetic_holds_for_random_lists_queries_offsets_and_heights() {
        let mut rng = Lcg(0x5eed_f1de);
        let words = [
            "sync",
            "d\u{e9}j\u{e0}",
            "\u{4e2d}\u{6587}",
            "main",
            "x",
            "feat",
            "a/b",
        ];
        for _ in 0..60 {
            let count = 1 + rng.next(320) as usize;
            let entries: Vec<Entry> = (0..count)
                .map(|n| {
                    let label = format!(
                        "{}{}-{n}",
                        words[rng.next(words.len() as u64) as usize],
                        words[rng.next(words.len() as u64) as usize]
                    );
                    let entry = match rng.next(3) {
                        0 => branch(&label),
                        1 => command(&label),
                        _ => file(&label),
                    };
                    if rng.next(7) == 0 {
                        entry.disabled()
                    } else {
                        entry
                    }
                })
                .collect();
            let mut model = Model::new(entries);
            for _ in 0..6 {
                let query = if rng.next(3) == 0 {
                    ""
                } else {
                    words[rng.next(words.len() as u64) as usize]
                };
                model.set_query(query);
                // Every range of the emphasis splits the label on character boundaries.
                for row in 0..model.rows().len() {
                    let label = model.entry(row).label.clone();
                    for range in &model.rows()[row].ranges {
                        assert!(label.is_char_boundary(range.start));
                        assert!(label.is_char_boundary(range.end));
                    }
                }
                let lines = model.lines().len();
                for line in 0..lines {
                    assert!(model.line_top(line) < model.line_top(line + 1));
                }
                assert_eq!(model.content_height(), model.line_top(lines) + LIST_PAD);
                if let Some(selected) = model.selected() {
                    assert!(selected < model.rows().len());
                }
                for _ in 0..12 {
                    let height = 90. + rng.next(500) as f32;
                    let max = (model.content_height() - height).max(0.);
                    let offset = max * (rng.next(1001) as f32 / 1000.);
                    let range = model.visible_lines(offset, height, 0.);
                    assert!(range.end <= lines);
                    // Every line that shows in the window is built; the spacers and the built
                    // lines add up to the whole content.
                    for line in 0..lines {
                        let (top, bottom) = (model.line_top(line), model.line_top(line + 1));
                        let shows = bottom > offset && top < offset + height;
                        if shows {
                            assert!(range.contains(&line), "line {line} shows but is not built");
                        }
                    }
                    let built: f32 = (range.start..range.end)
                        .map(|line| model.line_top(line + 1) - model.line_top(line))
                        .sum();
                    let above = model.line_top(range.start.min(lines));
                    let below = model.content_height() - model.line_top(range.end);
                    assert!((above + built + below - model.content_height()).abs() < 0.01);
                    if model.rows().is_empty() {
                        continue;
                    }
                    let row = rng.next(model.rows().len() as u64) as usize;
                    let moved = model.scroll_to_row(row, offset, height);
                    assert!((0. ..=max + 0.001).contains(&moved));
                    let top = model.line_top(model.row_line(row));
                    assert!(top >= moved - 0.001 && top + ROW_H <= moved + height + 0.001);
                    assert_eq!(model.scroll_to_row(row, moved, height), moved);
                }
            }
        }
    }
}
