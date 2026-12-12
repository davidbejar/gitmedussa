//! The width of the list of commits: its divider's spec and the arithmetic of the screen's row.
//!
//! The screen is a row: the list of commits, then the Diff / File view. The list is `flex_none`
//! at the width [`list_shown`] gives; the view takes the rest and keeps at least [`VIEW_MIN`]
//! when the row allows it. The row's length is the centre's width, which the main window hands
//! to the screen every frame ([`super::HistoryView::expect_width`]); `0` means no frame has told
//! it yet (a screen drawn outside a window of ours), and nothing is cut then.

use crate::shell::divider::{model, Limits, Pane, Spec};
use gitmedussa_core::settings::LayoutKey;

/// The list's divider: default 304 (the width the list always had), between 220 and 560. Working
/// choices of fix round 0.5.1: 220 still shows a subject and the age, 560 leaves a laptop window
/// a view to the right of it.
pub const HISTORY_LIST: Spec = Spec {
    key: LayoutKey::HistoryList,
    limits: Limits {
        default: 304.,
        min: 220.,
        max: 560.,
    },
};

/// What the Diff / File view keeps when the row allows it (a working choice: the diff's header
/// and the blame bar still fit in 320).
pub const VIEW_MIN: f32 = 320.;

/// The list's width and what a drag may take, in a row `centre` long.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListWidth {
    /// The width to draw.
    pub shown: f32,
    /// The most a drag may take; `None` while the row's length is not known.
    pub room: Option<f32>,
}

/// The list's width for the saved `wanted` in a row `centre` long.
pub fn list_width(wanted: f32, centre: f32) -> ListWidth {
    let limits = HISTORY_LIST.limits;
    // A length that is not a number counts as not known.
    if centre.is_nan() || centre <= 0. {
        return ListWidth {
            shown: limits.clamp(wanted),
            room: None,
        };
    }
    let [shown] = model::shown(&[Pane { limits, wanted }], centre, VIEW_MIN);
    ListWidth {
        shown,
        // The view's room, as the left panel's divider has it: nothing else in the row.
        room: Some(model::room(centre, VIEW_MIN, 0.)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_row_shows_the_wanted_width_and_a_drag_may_take_what_the_view_can_spare() {
        let w = list_width(304., 1000.);
        assert_eq!(w.shown, 304.);
        assert_eq!(w.room, Some(1000. - VIEW_MIN));
    }

    #[test]
    fn the_width_is_cut_to_the_limits() {
        assert_eq!(list_width(700., 2000.).shown, 560.);
        assert_eq!(list_width(10., 2000.).shown, 220.);
        assert_eq!(list_width(f32::NAN, 2000.).shown, 304.);
    }

    #[test]
    fn a_short_row_shows_less_down_to_the_minimum_and_never_changes_the_wanted_width() {
        // 400 + 320 does not fit in 600: the list gives 120.
        assert_eq!(list_width(400., 600.).shown, 280.);
        assert_eq!(list_width(400., 300.).shown, 220.);
        assert_eq!(list_width(400., 1.).shown, 220.);
        // The room can be under the minimum in a short row; a drag then gives the minimum.
        assert!(list_width(400., 300.).room.unwrap() < 220.);
    }

    #[test]
    fn a_row_whose_length_is_not_known_cuts_nothing_and_has_no_room_limit() {
        let w = list_width(400., 0.);
        assert_eq!((w.shown, w.room), (400., None));
        assert_eq!(list_width(9999., 0.).shown, 560.);
    }
}
