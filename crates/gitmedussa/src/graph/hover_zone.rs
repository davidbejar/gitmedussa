//! Where on a row the pointer rests, worked out from geometry alone: which list row the pointer
//! is on, and whether it is over the "+N" chip of the labels. The graph has one mouse-move
//! handler on its list; nothing here allocates, so a move that finds nothing costs nothing.

use super::columns::{fit_labels, CHIP_GAP, MORE_W};
use super::geometry::ROW_H;

/// The list index of the row under `y` (the distance from the top of the list) when the list is
/// scrolled by `scroll_top`, in the frame that drew `rows` rows `contents` high in all (what the
/// list measured, `None` before it has). A row is `contents / rows` high: at a fractional scale a
/// whole number of device pixels, not [`ROW_H`] (GPUI rules P10); [`ROW_H`] before the list has
/// measured. The count is the drawn frame's, not the list's now: rows that came since would make
/// the rows of the frame look lower. `None` above the list and below its last drawn row.
pub fn row_under(y: f32, scroll_top: f32, contents: Option<f32>, rows: usize) -> Option<usize> {
    if y.is_nan() || y < 0. || rows == 0 {
        return None;
    }
    let row_h = contents
        .filter(|&h| h > 0.)
        .map_or(ROW_H, |h| h / rows as f32);
    let index = ((y + scroll_top.max(0.)) / row_h) as usize;
    (index < rows).then_some(index)
}

/// The padding at both ends of the labels cell (see `labels_cell` in the graph view).
pub const LABELS_PAD: f32 = 8.;
/// The height of a chip, and of the "+N" chip.
pub const CHIP_H: f32 = 20.;

/// The list index of the row that `y` falls on, where `y` is the distance from the top of the
/// list and `scroll_top` how far the list is scrolled (zero or more). `None` above the list.
///
/// Returns the index and how far down that row the point is.
pub fn row_at(y: f32, scroll_top: f32) -> Option<(usize, f32)> {
    // Not a number is above the list too.
    if y.is_nan() || y < 0. {
        return None;
    }
    let content = y + scroll_top.max(0.);
    let index = (content / ROW_H) as usize;
    Some((index, content - index as f32 * ROW_H))
}

/// Where the "+N" chip sits in a labels cell `cell_w` wide that holds labels of these `widths`:
/// its left and right edge from the cell's left. `None` when every label is drawn, so there is
/// no chip.
pub fn more_chip_span(widths: &[f32], cell_w: f32) -> Option<(f32, f32)> {
    let fit = fit_labels(widths, cell_w - 2. * LABELS_PAD);
    if fit.hidden == 0 {
        return None;
    }
    let last = fit.shown - 1;
    let mut left = LABELS_PAD;
    for (i, &width) in widths[..fit.shown].iter().enumerate() {
        left += if i == last {
            width.min(fit.last_max)
        } else {
            width
        } + CHIP_GAP;
    }
    Some((left, left + MORE_W))
}

/// Whether `y`, from the top of a row, is on the chips (which are centred in the row).
pub fn on_chips(y: f32) -> bool {
    let top = (ROW_H - CHIP_H) / 2.;
    (top..top + CHIP_H).contains(&y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_under_the_pointer_is_found_with_the_height_the_list_measured() {
        // 100 rows of 34.4 points (43 device pixels at scale 1.25), scrolled to row 80.
        let contents = Some(3440.);
        assert_eq!(row_under(10., 80. * 34.4, contents, 100), Some(80));
        assert_eq!(row_under(34.4 * 19. + 1., 0., contents, 100), Some(19));
        assert_eq!(row_under(-1., 0., contents, 100), None, "above the list");
        assert_eq!(row_under(3440. - 1., 0., contents, 100), Some(99));
        assert_eq!(
            row_under(3440. + 1., 0., contents, 100),
            None,
            "below the last row"
        );
    }

    #[test]
    fn a_row_under_the_pointer_counts_the_rows_of_the_drawn_frame() {
        // The frame drew 100 rows of 34 points; rows that came after it change nothing.
        assert_eq!(row_under(10., 34. * 90., Some(3400.), 100), Some(90));
        assert_eq!(row_under(34. * 99. + 1., 0., Some(3400.), 100), Some(99));
    }

    #[test]
    fn before_the_list_has_measured_a_row_is_row_h_high() {
        assert_eq!(row_under(ROW_H * 3. + 1., 0., None, 10), Some(3));
        assert_eq!(row_under(1., 0., Some(0.), 0), None, "no rows");
    }

    #[test]
    fn a_row_is_found_from_the_distance_and_the_scroll() {
        assert_eq!(row_at(0., 0.), Some((0, 0.)));
        assert_eq!(row_at(40., 0.), Some((1, 6.)));
        assert_eq!(row_at(40., 68.), Some((3, 6.)));
        assert_eq!(row_at(33.9, 0.).map(|r| r.0), Some(0));
    }

    #[test]
    fn nothing_is_above_the_list() {
        assert_eq!(row_at(-1., 0.), None);
        assert_eq!(row_at(f32::NAN, 0.), None);
    }

    #[test]
    fn no_chip_when_every_label_is_drawn() {
        assert_eq!(more_chip_span(&[], 200.), None);
        assert_eq!(more_chip_span(&[60.], 200.), None);
        assert_eq!(more_chip_span(&[60., 60.], 300.), None);
    }

    #[test]
    fn the_chip_follows_the_labels_that_fit() {
        // Room for two of three: 8 pad, 60, gap, 60, gap, then the chip.
        let (left, right) = more_chip_span(&[60., 60., 60.], 168. + 2. * LABELS_PAD).unwrap();
        assert_eq!(left, LABELS_PAD + 60. + CHIP_GAP + 60. + CHIP_GAP);
        assert_eq!(right, left + MORE_W);
    }

    #[test]
    fn the_last_label_drawn_is_cut_to_leave_room() {
        // Only one fits, cut so that the chip stays: its width is what is left.
        let (left, _) = more_chip_span(&[100., 40.], 100. + 2. * LABELS_PAD).unwrap();
        assert_eq!(left, LABELS_PAD + (100. - CHIP_GAP - MORE_W) + CHIP_GAP);
    }

    #[test]
    fn the_chips_are_in_the_middle_of_the_row() {
        assert!(on_chips(ROW_H / 2.));
        assert!(!on_chips(1.));
        assert!(!on_chips(ROW_H - 1.));
    }
}
