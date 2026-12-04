//! The widths of the columns and which branch and tag labels fit in the first one.

use super::geometry::natural_width;

/// The width of the branch and tag column.
pub const LABEL_W: f32 = 184.;
/// The narrowest the graph column may be dragged to.
pub const GRAPH_MIN: f32 = 72.;
/// The widest the graph column grows by itself (a wider history is clipped, or dragged wider).
pub const GRAPH_AUTO_MAX: f32 = 240.;
/// The widest the graph column may be dragged to.
pub const GRAPH_MAX: f32 = 720.;
/// The width of the author column.
pub const AUTHOR_W: f32 = 132.;
/// The width of the date column.
pub const DATE_W: f32 = 104.;
/// The width of the SHA column.
pub const SHA_W: f32 = 68.;
/// The least the message column keeps, in both layouts.
pub const MESSAGE_MIN: f32 = 160.;
/// Space kept at the right of every row: the scrollbar lives in it (4 px inset and 10 px wide).
pub const RIGHT_PAD: f32 = 14.;
/// The width of the single author/date column of the compact layout (the mockup's 108 px).
pub const META_W: f32 = 108.;
/// The least the branch and tag column shrinks to, before the graph column gives anything up:
/// part of one chip stays visible.
pub const LABEL_MIN: f32 = 40.;
/// The least the graph column shrinks to when the centre is short of room: one lane.
pub const GRAPH_FLOOR: f32 = 36.;

/// The two ways the centre is laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// A header row and six columns: branch/tag, graph, message, author, date and SHA.
    Wide,
    /// The mockup's default: no header, and author, date and SHA collapse into one
    /// [`META_W`] column that shows the relative date.
    Compact,
}

/// How the centre's width is shared out. The message column takes what the others leave, so
/// `labels + graph + message + meta + RIGHT_PAD` is the centre's width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Budget {
    /// The layout.
    pub mode: Mode,
    /// The branch and tag column.
    pub labels: f32,
    /// The graph column.
    pub graph: f32,
    /// The message column.
    pub message: f32,
    /// The columns after the message: author, date and SHA together in wide, [`META_W`] in
    /// compact.
    pub meta: f32,
}

/// Shares out a centre `centre` wide, for a history `lanes` lanes wide, when the user has not
/// (`None`) or has (`Some`) dragged the graph column.
pub fn budget(centre: f32, lanes: u32, chosen_graph: Option<f32>) -> Budget {
    let wanted = match chosen_graph {
        Some(width) => width.clamp(GRAPH_MIN, GRAPH_MAX),
        None => auto_graph_width(lanes),
    };
    let wide_meta = AUTHOR_W + DATE_W + SHA_W;
    if centre >= LABEL_W + GRAPH_MIN + MESSAGE_MIN + wide_meta + RIGHT_PAD {
        let room = centre - LABEL_W - MESSAGE_MIN - wide_meta - RIGHT_PAD;
        let graph = wanted.min(room).max(GRAPH_MIN);
        return Budget {
            mode: Mode::Wide,
            labels: LABEL_W,
            graph,
            message: centre - RIGHT_PAD - wide_meta - LABEL_W - graph,
            meta: wide_meta,
        };
    }
    // Compact. What the message and the date column keep is taken first; the labels shrink to
    // their minimum before the graph gives anything up, and the graph never goes below one lane.
    let room = centre - RIGHT_PAD - META_W - MESSAGE_MIN;
    let (mut labels, mut graph) = (LABEL_W, wanted);
    if labels + graph > room {
        labels = (room - graph).max(LABEL_MIN);
    }
    if labels + graph > room {
        graph = (room - labels).max(GRAPH_FLOOR);
    }
    Budget {
        mode: Mode::Compact,
        labels,
        graph,
        message: (centre - RIGHT_PAD - META_W - labels - graph).max(0.),
        meta: META_W,
    }
}

/// The width of the graph column before the user drags it: the width the lanes loaded so far
/// need, between [`GRAPH_MIN`] and [`GRAPH_AUTO_MAX`].
pub fn auto_graph_width(lanes: u32) -> f32 {
    natural_width(lanes).clamp(GRAPH_MIN, GRAPH_AUTO_MAX)
}

/// The graph column width for a drag that asks for `desired`, in a centre `centre_width` wide:
/// between [`GRAPH_MIN`] and [`GRAPH_MAX`], and leaving the message column [`MESSAGE_MIN`]. The
/// minimum wins when the centre is too narrow for all of it.
pub fn clamp_graph_width(desired: f32, centre_width: f32) -> f32 {
    let room = centre_width - LABEL_W - MESSAGE_MIN - AUTHOR_W - DATE_W - SHA_W - RIGHT_PAD;
    desired.min(GRAPH_MAX).min(room).max(GRAPH_MIN)
}

/// The widest a label chip is.
pub const CHIP_MAX: f32 = 168.;
/// The space between two chips.
pub const CHIP_GAP: f32 = 4.;
/// The width reserved for the "+N" chip.
pub const MORE_W: f32 = 30.;

/// The average width of a character of a chip's text (11.5 px type), estimated.
const CHAR_W: f32 = 6.4;
/// A chip's padding and border.
const CHIP_CHROME: f32 = 18.;
/// A drawn label is never narrower than this: something of it stays visible.
const CHIP_MIN: f32 = 20.;

/// The width a chip for `name` takes: a text width estimated from the number of characters (no
/// text is shaped for this) plus its padding, at most [`CHIP_MAX`].
pub fn label_width(name: &str) -> f32 {
    (name.chars().count() as f32 * CHAR_W + CHIP_CHROME).min(CHIP_MAX)
}

/// Which of a row's labels are drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LabelFit {
    /// How many labels are drawn, from the first.
    pub shown: usize,
    /// How many are left out and counted in a "+N" chip.
    pub hidden: usize,
    /// The widest the last drawn label may be: the room left in the column.
    pub last_max: f32,
}

/// Decides how many of the labels with these `widths` are drawn in `available` pixels. The first
/// label is always drawn (cut short if it must be). A later one is drawn only whole, and only if
/// the "+N" chip still fits after it when labels remain.
pub fn fit_labels(widths: &[f32], available: f32) -> LabelFit {
    let Some(&first) = widths.first() else {
        return LabelFit {
            shown: 0,
            hidden: 0,
            last_max: available,
        };
    };
    let more = CHIP_GAP + MORE_W;
    let mut used = first;
    let mut shown = 1;
    for (i, &width) in widths.iter().enumerate().skip(1) {
        let needed = used + CHIP_GAP + width;
        let reserve = if i + 1 < widths.len() { more } else { 0. };
        if needed + reserve > available {
            break;
        }
        used = needed;
        shown += 1;
    }
    let hidden = widths.len() - shown;
    let before: f32 = widths[..shown - 1].iter().sum::<f32>() + CHIP_GAP * (shown - 1) as f32;
    let reserve = if hidden > 0 { more } else { 0. };
    LabelFit {
        shown,
        hidden,
        last_max: (available - reserve - before).max(CHIP_MIN),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_graph_column_grows_with_the_lanes_up_to_its_cap() {
        assert_eq!(
            auto_graph_width(1),
            GRAPH_MIN,
            "one lane is narrower than the minimum"
        );
        assert_eq!(auto_graph_width(5), 2. * 6. + 5. * 30.);
        assert_eq!(auto_graph_width(85), GRAPH_AUTO_MAX);
        assert_eq!(auto_graph_width(u32::MAX), GRAPH_AUTO_MAX);
        assert_eq!(auto_graph_width(0), GRAPH_MIN);
    }

    #[test]
    fn a_dragged_width_stays_between_the_limits() {
        assert_eq!(clamp_graph_width(300., 1200.), 300.);
        assert_eq!(clamp_graph_width(10., 1200.), GRAPH_MIN);
        assert_eq!(clamp_graph_width(-50., 1200.), GRAPH_MIN);
        assert_eq!(clamp_graph_width(5000., 3000.), GRAPH_MAX);
    }

    #[test]
    fn a_wide_graph_leaves_the_message_column_its_minimum() {
        let centre = 1000.;
        let room = centre - LABEL_W - MESSAGE_MIN - AUTHOR_W - DATE_W - SHA_W - RIGHT_PAD;
        assert_eq!(clamp_graph_width(5000., centre), room);
        assert_eq!(
            clamp_graph_width(5000., 300.),
            GRAPH_MIN,
            "the minimum wins in a narrow centre"
        );
    }

    #[test]
    fn a_chip_is_wider_for_a_longer_name_and_never_wider_than_the_cap() {
        assert!(label_width("main") < label_width("feature/offline-sync"));
        assert!(label_width("main") > 20.);
        assert_eq!(label_width(&"x".repeat(500)), CHIP_MAX);
        assert!(label_width("") > 0.);
    }

    #[test]
    fn a_chip_width_counts_characters_not_bytes() {
        assert_eq!(label_width("ééééé"), label_width("eeeee"));
    }

    #[test]
    fn no_labels_show_nothing() {
        assert_eq!(
            fit_labels(&[], 168.),
            LabelFit {
                shown: 0,
                hidden: 0,
                last_max: 168.
            }
        );
    }

    #[test]
    fn labels_that_all_fit_are_all_drawn() {
        let fit = fit_labels(&[50., 60.], 168.);
        assert_eq!((fit.shown, fit.hidden), (2, 0));
    }

    #[test]
    fn a_label_that_does_not_fit_is_counted_not_cut() {
        // Two chips of 60 and the "+N" chip fit in the column, so the third is what is left out.
        const { assert!(60. + CHIP_GAP + 60. + CHIP_GAP + MORE_W <= 168.) };
        // 60 + 4 + 60 = 124; a third of 60 would need 188 and the "+N" chip must fit too.
        let fit = fit_labels(&[60., 60., 60.], 168.);
        assert_eq!((fit.shown, fit.hidden), (2, 1));
    }

    #[test]
    fn the_more_chip_has_room_reserved_when_labels_are_left_out() {
        // Two chips fit exactly (80 + 4 + 80 = 164) but with a third label the "+1" must fit
        // as well: only the first is drawn.
        let fit = fit_labels(&[80., 80., 80.], 168.);
        assert_eq!((fit.shown, fit.hidden), (1, 2));
        // Without a third label the second chip needs no "+N".
        let fit = fit_labels(&[80., 80.], 168.);
        assert_eq!((fit.shown, fit.hidden), (2, 0));
    }

    #[test]
    fn the_first_label_is_always_drawn_and_cut_to_the_room() {
        let fit = fit_labels(&[168.], 100.);
        assert_eq!((fit.shown, fit.hidden), (1, 0));
        assert_eq!(fit.last_max, 100.);
        let fit = fit_labels(&[168., 40.], 100.);
        assert_eq!((fit.shown, fit.hidden), (1, 1));
        assert_eq!(fit.last_max, 100. - CHIP_GAP - MORE_W);
    }

    #[test]
    fn a_tiny_room_still_draws_the_first_label_with_some_width() {
        let fit = fit_labels(&[100., 40.], 10.);
        assert_eq!(fit.shown, 1);
        assert!(fit.last_max >= 0.);
    }

    #[test]
    fn an_unlimited_room_draws_everything() {
        let widths = [40.; 50];
        let fit = fit_labels(&widths, 100_000.);
        assert_eq!((fit.shown, fit.hidden), (50, 0));
    }

    fn sum(b: &Budget) -> f32 {
        b.labels + b.graph + b.message + b.meta + RIGHT_PAD
    }

    #[test]
    fn six_columns_when_they_all_fit_with_the_message_at_its_minimum() {
        // 184 + 72 + 160 + 132 + 104 + 68 + 14 = 734.
        let b = budget(734., 1, None);
        assert_eq!(b.mode, Mode::Wide);
        assert_eq!(
            (b.labels, b.graph, b.message, b.meta),
            (184., 72., 160., 304.)
        );
        assert_eq!(budget(733.5, 1, None).mode, Mode::Compact);
    }

    #[test]
    fn a_wide_centre_gives_the_rest_to_the_message() {
        let b = budget(1180., 1, None);
        assert_eq!(b.mode, Mode::Wide);
        assert_eq!(b.graph, 72.);
        assert_eq!(b.message, 1180. - 14. - 304. - 184. - 72.);
        assert_eq!(sum(&b), 1180.);
    }

    #[test]
    fn the_default_window_is_compact_with_the_full_label_column() {
        let b = budget(660., 1, None);
        assert_eq!(b.mode, Mode::Compact);
        assert_eq!(b.meta, META_W);
        assert_eq!((b.labels, b.graph), (184., 72.));
        assert_eq!(b.message, 660. - 14. - 108. - 184. - 72.);
    }

    #[test]
    fn a_wide_history_takes_room_from_the_labels_before_the_graph() {
        // 85 lanes want 240; labels 184 + 240 do not fit next to 160 + 108 + 14 in 660.
        let b = budget(660., 85, None);
        assert_eq!(b.mode, Mode::Compact);
        assert_eq!(b.graph, 240.);
        assert_eq!(b.labels, 660. - 14. - 108. - 160. - 240.);
        assert_eq!(b.message, 160.);
    }

    #[test]
    fn when_the_labels_are_at_their_minimum_the_graph_gives_way() {
        let b = budget(380., 85, None);
        assert_eq!(b.labels, LABEL_MIN);
        assert_eq!(b.graph, 380. - 14. - 108. - 160. - LABEL_MIN);
        assert_eq!(b.message, 160.);
        let b = budget(360., 85, None);
        assert_eq!((b.labels, b.graph, b.message), (40., 38., 160.));
    }

    #[test]
    fn nothing_is_ever_laid_out_past_the_centre_and_the_message_keeps_its_minimum() {
        for centre in (358..2400).step_by(7) {
            for lanes in [0, 1, 2, 7, 40, 85, 5000] {
                for chosen in [None, Some(10.), Some(300.), Some(9000.)] {
                    let b = budget(centre as f32, lanes, chosen);
                    let why = format!("{centre} {lanes} {chosen:?} {b:?}");
                    assert!((sum(&b) - centre as f32).abs() < 0.01, "{why}");
                    assert!(b.message >= MESSAGE_MIN, "{why}");
                    assert!(b.labels >= LABEL_MIN && b.labels <= LABEL_W, "{why}");
                    assert!(b.graph >= GRAPH_FLOOR && b.graph <= GRAPH_MAX, "{why}");
                    if b.mode == Mode::Wide {
                        assert!(b.graph >= GRAPH_MIN && b.labels == LABEL_W, "{why}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_chosen_graph_width_is_kept_when_there_is_room_and_cut_when_there_is_not() {
        assert_eq!(budget(1800., 1, Some(300.)).graph, 300.);
        assert_eq!(budget(1800., 1, Some(9000.)).graph, GRAPH_MAX);
        // 1000 wide: 1000 - 14 - 304 - 160 - 184 = 338 is all the graph may take.
        assert_eq!(budget(1000., 1, Some(600.)).graph, 338.);
        assert_eq!(budget(1800., 1, Some(10.)).graph, GRAPH_MIN);
    }

    #[test]
    fn a_dragged_graph_width_leaves_the_message_its_minimum_in_a_wide_centre() {
        assert_eq!(clamp_graph_width(5000., 1000.), 338.);
        assert_eq!(clamp_graph_width(5000., 3000.), GRAPH_MAX);
    }
}
