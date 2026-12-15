//! The blame gutter's width: its divider's spec, the arithmetic, and what an entry shows at a
//! given width.
//!
//! The gutter sits at the left of the body, then the line numbers, then the code. The code keeps
//! [`CODE_MIN`] when the File view's width allows it.

use super::body::{NUM_W, TEXT_PAD_L};
use crate::shell::divider::{model, Limits, Pane, Spec};
use gitmedussa_core::settings::LayoutKey;

/// The gutter's divider: default 216 (the width it always had), between 140 and 400. Working
/// choices of fix round 0.5.1: 140 still shows an avatar, a few letters of the author and the
/// short hash; 400 shows the longest author names whole.
pub const BLAME_GUTTER: Spec = Spec {
    key: LayoutKey::BlameGutter,
    limits: Limits {
        default: 216.,
        min: 140.,
        max: 400.,
    },
};

/// What an entry is made of, left to right: the padding, the avatar, the author, the age, the
/// short hash, the padding and the band (pixels).
pub(super) const ENTRY_PAD_L: f32 = 10.;
pub(super) const AVATAR: f32 = 16.;
pub(super) const GAP: f32 = 6.;
pub(super) const ENTRY_PAD_R: f32 = 8.;
pub(super) const BAND_W: f32 = 3.;
/// The room the age is given in the sum, and the room of a short hash (seven digits).
pub(super) const AGE_W: f32 = 50.;
pub(super) const SHORT_W: f32 = 46.;
/// The least room the author keeps before the age gives way: a few letters and the ellipsis.
pub(super) const AUTHOR_MIN: f32 = 56.;
/// The width of the gutter from which the age is shown.
pub const AGE_FROM: f32 =
    ENTRY_PAD_L + AVATAR + GAP + AUTHOR_MIN + GAP + AGE_W + GAP + SHORT_W + ENTRY_PAD_R + BAND_W;

// The age shows at the default width and not at the narrowest one.
const _: () =
    assert!(AGE_FROM > BLAME_GUTTER.limits.min && AGE_FROM <= BLAME_GUTTER.limits.default);

/// What the code keeps of the File view's width, past the gutter and the numbers.
pub const CODE_MIN: f32 = 160.;

/// The gutter's width and what a drag may take.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GutterWidth {
    /// The width to draw.
    pub shown: f32,
    /// The most a drag may take; `None` while the File view's width is not known.
    pub room: Option<f32>,
}

/// The gutter's width for the saved `wanted` in a File view `width` wide.
pub fn gutter_width(wanted: f32, width: f32) -> GutterWidth {
    let limits = BLAME_GUTTER.limits;
    // A length that is not a number counts as not known.
    if width.is_nan() || width <= 0. {
        return GutterWidth {
            shown: limits.clamp(wanted),
            room: None,
        };
    }
    let [shown] = model::shown(
        &[Pane { limits, wanted }],
        width,
        NUM_W + TEXT_PAD_L + CODE_MIN,
    );
    GutterWidth {
        shown,
        room: Some(model::room(width, NUM_W + TEXT_PAD_L + CODE_MIN, 0.)),
    }
}

/// What an entry of the gutter shows at a width. The avatar and the short hash always show; the
/// author name is cut with an ellipsis when the room is short (it is the part that stretches);
/// the age goes first when the author would have less than a few letters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntryShape {
    /// The age ("5h ago") is shown.
    pub age: bool,
}

/// The shape of an entry in a gutter `width` wide.
pub fn entry_shape(width: f32) -> EntryShape {
    EntryShape {
        age: width >= AGE_FROM,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAST_GUTTER: f32 = NUM_W + TEXT_PAD_L + CODE_MIN;

    #[test]
    fn a_wide_view_shows_the_wanted_width_and_a_drag_may_take_what_the_code_can_spare() {
        let w = gutter_width(248., 900.);
        assert_eq!(w.shown, 248.);
        assert_eq!(w.room, Some(900. - PAST_GUTTER));
    }

    #[test]
    fn the_width_is_cut_to_the_limits() {
        assert_eq!(gutter_width(900., 3000.).shown, 400.);
        assert_eq!(gutter_width(5., 3000.).shown, 140.);
        assert_eq!(gutter_width(f32::NAN, 3000.).shown, 248.);
    }

    #[test]
    fn a_narrow_view_shows_less_down_to_the_minimum() {
        assert_eq!(gutter_width(300., 500.).shown, 500. - PAST_GUTTER);
        assert_eq!(gutter_width(400., 300.).shown, 140.);
        assert_eq!(gutter_width(400., 1.).shown, 140.);
    }

    #[test]
    fn a_view_whose_width_is_not_known_cuts_nothing() {
        let w = gutter_width(300., 0.);
        assert_eq!((w.shown, w.room), (300., None));
    }

    #[test]
    fn the_age_shows_from_the_width_that_leaves_the_author_a_few_letters() {
        assert!(entry_shape(AGE_FROM).age);
        assert!(!entry_shape(AGE_FROM - 0.5).age);
        assert!(!entry_shape(BLAME_GUTTER.limits.min).age);
        // The default width shows it, as it always did; so does the widest.
        assert!(entry_shape(BLAME_GUTTER.limits.default).age);
        assert!(entry_shape(BLAME_GUTTER.limits.max).age);
    }

    #[test]
    fn the_age_threshold_is_the_sum_of_what_an_entry_is_made_of() {
        assert_eq!(
            AGE_FROM,
            ENTRY_PAD_L
                + AVATAR
                + GAP
                + AUTHOR_MIN
                + GAP
                + AGE_W
                + GAP
                + SHORT_W
                + ENTRY_PAD_R
                + BAND_W
        );
    }
}
