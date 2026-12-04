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
/// The least the message column keeps when the graph column is dragged wide.
pub const MESSAGE_MIN: f32 = 160.;
/// Space kept at the right of every row: the scrollbar lives in it.
pub const RIGHT_PAD: f32 = 18.;

/// The width of the graph column before the user drags it: the width the lanes loaded so far
/// need, between [`GRAPH_MIN`] and [`GRAPH_AUTO_MAX`].
pub fn auto_graph_width(lanes: u32) -> f32 {
    let _ = (lanes, natural_width(0));
    0.
}

/// The graph column width for a drag that asks for `desired`, in a centre `centre_width` wide:
/// between [`GRAPH_MIN`] and [`GRAPH_MAX`], and leaving the message column [`MESSAGE_MIN`]. The
/// minimum wins when the centre is too narrow for all of it.
pub fn clamp_graph_width(desired: f32, centre_width: f32) -> f32 {
    let _ = (desired, centre_width);
    0.
}

/// The widest a label chip is.
pub const CHIP_MAX: f32 = 168.;
/// The space between two chips.
pub const CHIP_GAP: f32 = 4.;
/// The width reserved for the "+N" chip.
pub const MORE_W: f32 = 30.;

/// The width a chip for `name` takes: a text width estimated from the number of characters (no
/// text is shaped for this) plus its padding, at most [`CHIP_MAX`].
pub fn label_width(name: &str) -> f32 {
    let _ = name;
    0.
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
    let _ = (widths, available);
    LabelFit { shown: 0, hidden: 0, last_max: 0. }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_graph_column_grows_with_the_lanes_up_to_its_cap() {
        assert_eq!(auto_graph_width(1), GRAPH_MIN, "one lane is narrower than the minimum");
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
        assert_eq!(clamp_graph_width(5000., 300.), GRAPH_MIN, "the minimum wins in a narrow centre");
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
        assert_eq!(fit_labels(&[], 168.), LabelFit { shown: 0, hidden: 0, last_max: 168. });
    }

    #[test]
    fn labels_that_all_fit_are_all_drawn() {
        let fit = fit_labels(&[50., 60.], 168.);
        assert_eq!((fit.shown, fit.hidden), (2, 0));
    }

    #[test]
    fn a_label_that_does_not_fit_is_counted_not_cut() {
        // 60 + 4 + 60 = 124; a third of 60 would need 188 and the "+N" chip must fit too.
        let fit = fit_labels(&[60., 60., 60.], 168.);
        assert_eq!((fit.shown, fit.hidden), (2, 1));
        assert!(60. + CHIP_GAP + 60. + CHIP_GAP + MORE_W <= 168.);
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
}
