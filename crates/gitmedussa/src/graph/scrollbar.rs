//! The scrollbar's arithmetic: where the thumb sits, and which scroll offset a pointer asks for.
//! All lengths are logical pixels along the track, offsets are as GPUI keeps them (zero or
//! negative). Pure: the view reads GPUI's scroll state and draws what this returns.

/// The shortest the thumb gets, however long the content.
pub const MIN_THUMB: f32 = 28.;

/// The thumb: its distance from the top of the track and its length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thumb {
    /// Distance from the top of the track.
    pub top: f32,
    /// Length.
    pub len: f32,
}

/// The thumb for a track `track` long, a viewport `viewport` tall, content `max_offset` taller
/// than the viewport, scrolled to `offset` (zero or negative; a value out of range is clamped).
/// `None` when there is nothing to scroll or the thumb would not fit the track.
pub fn thumb(track: f32, viewport: f32, max_offset: f32, offset: f32) -> Option<Thumb> {
    if !(track.is_finite() && viewport.is_finite() && max_offset.is_finite() && offset.is_finite())
        || track <= 0.
        || viewport <= 0.
        || max_offset <= 0.
    {
        return None;
    }
    let len = (track * viewport / (viewport + max_offset)).max(MIN_THUMB);
    if len >= track {
        return None;
    }
    let scrolled = (-offset).clamp(0., max_offset);
    Some(Thumb {
        top: (track - len) * scrolled / max_offset,
        len,
    })
}

/// The scroll offset (zero or negative) for a pointer at `pointer` along the track (from its
/// top) while the thumb is held `grab` pixels from its own top. Out-of-range pointers give the
/// ends. A click on the track outside the thumb uses `grab = thumb.len / 2`: the thumb centres
/// on the pointer.
pub fn offset_for_pointer(
    pointer: f32,
    grab: f32,
    track: f32,
    thumb_len: f32,
    max_offset: f32,
) -> f32 {
    let range = track - thumb_len;
    if !(range > 0. && range.is_finite() && max_offset.is_finite() && pointer.is_finite()) {
        return 0.;
    }
    let top = (pointer - grab).clamp(0., range);
    -max_offset * top / range
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_to_scroll_shows_no_thumb() {
        assert_eq!(thumb(500., 500., 0., 0.), None);
        assert_eq!(thumb(500., 500., -3., 0.), None);
    }

    #[test]
    fn a_degenerate_track_shows_no_thumb() {
        assert_eq!(thumb(0., 500., 100., 0.), None);
        assert_eq!(thumb(10., 500., 100., 0.), None, "the thumb would not fit");
        assert_eq!(thumb(f32::NAN, 500., 100., 0.), None);
    }

    #[test]
    fn the_thumb_is_the_visible_share_of_the_track() {
        // Content twice the viewport: half the track.
        let t = thumb(400., 400., 400., 0.).unwrap();
        assert_eq!(t, Thumb { top: 0., len: 200. });
    }

    #[test]
    fn the_thumb_moves_from_the_top_to_the_bottom_with_the_offset() {
        let at_end = thumb(400., 400., 400., -400.).unwrap();
        assert_eq!(at_end.top, 400. - at_end.len);
        let middle = thumb(400., 400., 400., -200.).unwrap();
        assert_eq!(middle.top, (400. - 200.) / 2.);
    }

    #[test]
    fn an_offset_out_of_range_is_clamped() {
        let past_end = thumb(400., 400., 400., -9999.).unwrap();
        assert_eq!(past_end.top, 400. - past_end.len);
        let before_start = thumb(400., 400., 400., 25.).unwrap();
        assert_eq!(before_start.top, 0.);
    }

    #[test]
    fn a_very_long_list_has_a_thumb_of_the_minimum_length() {
        // 100,000 rows of 34 px against a 800 px viewport.
        let max = 100_000. * 34. - 800.;
        let t = thumb(780., 800., max, 0.).unwrap();
        assert_eq!(t.len, MIN_THUMB);
        let t = thumb(780., 800., max, -max).unwrap();
        assert_eq!(t.top, 780. - MIN_THUMB);
    }

    #[test]
    fn dragging_to_the_ends_of_the_track_gives_the_ends_of_the_content() {
        // Thumb 100 long on a 400 track, 1000 of scroll.
        assert_eq!(offset_for_pointer(0., 0., 400., 100., 1000.), 0.);
        assert_eq!(offset_for_pointer(300., 0., 400., 100., 1000.), -1000.);
        assert_eq!(offset_for_pointer(150., 0., 400., 100., 1000.), -500.);
    }

    #[test]
    fn the_grab_point_keeps_the_thumb_under_the_pointer() {
        // Held 40 px below the top of the thumb: the pointer at 190 puts the thumb top at 150.
        assert_eq!(offset_for_pointer(190., 40., 400., 100., 1000.), -500.);
    }

    #[test]
    fn a_pointer_beyond_the_track_is_held_at_the_ends() {
        assert_eq!(offset_for_pointer(-50., 0., 400., 100., 1000.), 0.);
        assert_eq!(offset_for_pointer(9999., 0., 400., 100., 1000.), -1000.);
    }

    #[test]
    fn a_thumb_as_long_as_the_track_never_divides_by_zero() {
        assert_eq!(offset_for_pointer(10., 0., 100., 100., 1000.), 0.);
        assert_eq!(offset_for_pointer(10., 0., 100., 120., 1000.), 0.);
    }

    #[test]
    fn a_click_on_the_track_centres_the_thumb_on_the_pointer() {
        // Track 400, thumb 100, click at 250: the thumb's top goes to 200.
        let offset = offset_for_pointer(250., 50., 400., 100., 1000.);
        assert_eq!(offset, -1000. * 200. / 300.);
    }
}
