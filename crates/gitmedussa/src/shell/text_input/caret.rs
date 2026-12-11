//! Where the caret and the text sit inside the box, as plain numbers.
//!
//! The text, and the placeholder shown while the box is empty, start `TEXT_INSET` to the right of
//! the box's left edge. In an empty box the caret is drawn in that inset, one caret wide and with
//! a small gap before the first letter of the placeholder, so it does not cover it. The first
//! typed letter starts at the same x as the placeholder did, so nothing jumps sideways when the
//! first character is typed. Painting is not tested; these numbers are.

/// The width of the caret.
pub const CARET_W: f32 = 1.;
/// The gap between the caret of an empty box and the first letter of its placeholder.
pub const CARET_GAP: f32 = 2.;
/// How far from the box's left edge the text and the placeholder start.
pub const TEXT_INSET: f32 = CARET_W + CARET_GAP;

/// The left padding of the box, less the inset, so that the text stays where it was drawn before
/// the inset existed. A padding smaller than the inset (a bare box) is left alone.
pub fn padding_left(base: f32) -> f32 {
    if base >= TEXT_INSET {
        base - TEXT_INSET
    } else {
        base
    }
}

/// The x of the caret, from the left edge of the box before scrolling: in an empty box it sits in
/// the inset; otherwise it sits at `text_x` (the x of the caret inside the text, from the text's
/// own start), moved by the inset and the scroll.
pub fn caret_x(empty: bool, text_x: f32, scroll: f32) -> f32 {
    if empty {
        0.
    } else {
        text_start(scroll) + text_x
    }
}

/// The x where the text, or the placeholder, starts, from the left edge of the box.
pub fn text_start(scroll: f32) -> f32 {
    TEXT_INSET - scroll
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_empty_caret_ends_before_the_placeholder_starts_with_a_gap() {
        let caret_end = caret_x(true, 0., 0.) + CARET_W;
        assert_eq!(caret_x(true, 0., 0.), 0.);
        assert_eq!(text_start(0.) - caret_end, CARET_GAP);
    }

    #[test]
    fn the_first_typed_letter_starts_where_the_placeholder_started() {
        // Both are the text start with no scroll; the box scrolls only for a longer text.
        assert_eq!(text_start(0.), TEXT_INSET);
    }

    #[test]
    fn a_caret_in_typed_text_sits_on_the_letter_edge_after_the_inset() {
        assert_eq!(caret_x(false, 0., 0.), TEXT_INSET);
        assert_eq!(caret_x(false, 12.5, 0.), TEXT_INSET + 12.5);
    }

    #[test]
    fn scrolling_moves_the_text_and_the_caret_together() {
        assert_eq!(text_start(20.), TEXT_INSET - 20.);
        assert_eq!(caret_x(false, 30., 20.) - text_start(20.), 30.);
    }

    #[test]
    fn the_numbers_are_a_one_pixel_caret_and_a_two_pixel_gap() {
        assert_eq!(CARET_W, 1.);
        assert_eq!(CARET_GAP, 2.);
        assert_eq!(TEXT_INSET, 3.);
    }

    #[test]
    fn the_padding_gives_the_inset_back() {
        assert_eq!(padding_left(10.), 10. - TEXT_INSET);
        assert_eq!(padding_left(30.), 30. - TEXT_INSET);
        assert_eq!(padding_left(0.), 0.);
    }
}
