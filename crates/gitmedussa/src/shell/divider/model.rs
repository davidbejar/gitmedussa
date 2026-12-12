//! The arithmetic of a row of panes with draggable dividers: pure numbers, no window.
//!
//! A row has some panes with a size the user wants, and one flexible pane that takes what is
//! left. Every size is in logical pixels (`f32`).
//!
//! - [`Limits`] are the default, the minimum and the maximum of one divider.
//! - The *wanted* size is what the user chose, or the default. It is never changed by the window
//!   being small: [`shown`] works out what is drawn from it, and a wide window gives the wanted
//!   size back.
//! - [`shown`] cuts the wanted sizes when the row is too short. The panes are given in the order
//!   in which they give way: the first gives way first, each down to its minimum, and only then
//!   the next. (A working choice of fix round 0.5.1: for two panels on each side of the flexible
//!   pane the right one gives way first, as before; for a chain of columns the one farthest from
//!   the flexible pane is put last.)
//! - [`room`] and [`dragged`] are the drag: the new wanted size follows the pointer, between the
//!   limits, and never takes so much that the flexible pane is left under its minimum.

/// The default, the minimum and the maximum of one divider.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// The size when the user has not chosen one, and what a double-click goes back to.
    pub default: f32,
    /// The smallest size a drag or a saved size gives.
    pub min: f32,
    /// The largest size a drag or a saved size gives.
    pub max: f32,
}

impl Limits {
    /// Whether the limits make sense: all three are finite numbers and `min <= default <= max`.
    /// A divider with limits that do not is a mistake of the program, not of the user.
    pub fn is_valid(self) -> bool {
        self.default.is_finite()
            && self.min.is_finite()
            && self.max.is_finite()
            && self.min <= self.default
            && self.default <= self.max
    }

    /// The wanted size cut to `min..=max`; a size that is not a number (`NaN`) is the default
    /// (cut too). Infinity is cut to the limit on its side.
    /// A maximum under the minimum is read as the minimum.
    pub fn clamp(self, wanted: f32) -> f32 {
        let wanted = if wanted.is_nan() {
            self.default
        } else {
            wanted
        };
        // Not `f32::clamp`: that panics on limits that are not numbers.
        wanted.max(self.min).min(self.max.max(self.min))
    }
}

/// One pane of a row: the limits of its divider and the size the user wants.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pane {
    /// The limits.
    pub limits: Limits,
    /// The size wanted (not cut yet).
    pub wanted: f32,
}

/// The sizes drawn for `panes` in a row `available` long, whose flexible pane keeps at least
/// `flexible_min` when the row allows it. The panes are in the order they give way (see the module
/// documentation). Each size is the wanted size cut to its limits, then cut further, but never
/// under its minimum, when the row is too short. A row shorter than all the minimums and the
/// flexible minimum together gives the minimums. An `available` that is not a number or is
/// negative counts as zero.
pub fn shown<const N: usize>(panes: &[Pane; N], available: f32, flexible_min: f32) -> [f32; N] {
    let mut sizes = panes.map(|pane| pane.limits.clamp(pane.wanted));
    let available = if available >= 0. { available } else { 0. };
    let mut excess = sizes.iter().sum::<f32>() + flexible_min - available;
    for (size, pane) in sizes.iter_mut().zip(panes) {
        if excess.is_nan() || excess <= 0. {
            break;
        }
        let take = excess.min(*size - pane.limits.clamp(pane.limits.min));
        if take > 0. {
            *size -= take;
            excess -= take;
        }
    }
    sizes
}

/// What the flexible pane gets: the row less the `shown` sizes, never under zero.
pub fn flexible(available: f32, shown: &[f32]) -> f32 {
    let rest = available - shown.iter().sum::<f32>();
    if rest > 0. {
        rest
    } else {
        0.
    }
}

/// The most one pane may take in a drag: the row less the flexible minimum less what the other
/// panes take (`others`, their sum). Give the sizes the other panes are *wanted* at (the sizes
/// they have in a row that is long enough): then a drag never makes another pane shrink, which is
/// how the left panel's edge has always worked. (Working choice. The alternatives are the sizes
/// *shown* now, which let a pane take the room that a short row has already taken from its
/// neighbour but make it impossible to go back, and the neighbours' minimums, which let a drag
/// squeeze them.) It can be under the pane's own minimum in a short row: [`dragged`] then gives
/// the minimum.
pub fn room(available: f32, flexible_min: f32, others: f32) -> f32 {
    available - flexible_min - others
}

/// The new wanted size of a pane when the pointer asks for `asked`: cut to the limits and to
/// `room`, the minimum winning over the room. An `asked` that is not a number keeps `current`.
pub fn dragged(limits: Limits, asked: f32, room: f32, current: f32) -> f32 {
    if asked.is_nan() {
        return current;
    }
    // The room can only lower the maximum, and the minimum wins over it.
    let top = limits.max.min(room).max(limits.min);
    asked.max(limits.min).min(top.max(limits.min))
}

#[cfg(test)]
mod tests {
    #[test]
    fn limits_are_valid_when_finite_and_in_order() {
        let limits = |default, min, max| Limits { default, min, max };
        assert!(limits(240., 180., 480.).is_valid());
        assert!(limits(100., 100., 100.).is_valid());
        assert!(!limits(240., 180., 180.).is_valid(), "default over max");
        assert!(!limits(100., 180., 480.).is_valid(), "default under min");
        assert!(!limits(240., 480., 180.).is_valid(), "max under min");
        assert!(!limits(f32::NAN, 180., 480.).is_valid());
        assert!(!limits(240., f32::NEG_INFINITY, 480.).is_valid());
        assert!(!limits(240., 180., f32::INFINITY).is_valid());
    }

    use super::*;

    const LEFT: Limits = Limits {
        default: 240.,
        min: 180.,
        max: 480.,
    };
    const RIGHT: Limits = Limits {
        default: 380.,
        min: 280.,
        max: 640.,
    };
    const CENTRE: f32 = 360.;

    fn pane(limits: Limits, wanted: f32) -> Pane {
        Pane { limits, wanted }
    }

    #[test]
    fn a_size_inside_the_limits_is_kept_and_outside_it_is_cut() {
        assert_eq!(LEFT.clamp(300.), 300.);
        assert_eq!(LEFT.clamp(180.), 180.);
        assert_eq!(LEFT.clamp(480.), 480.);
        assert_eq!(LEFT.clamp(10.), 180.);
        assert_eq!(LEFT.clamp(-50.), 180.);
        assert_eq!(LEFT.clamp(5000.), 480.);
        assert_eq!(LEFT.clamp(f32::MAX), 480.);
        assert_eq!(LEFT.clamp(f32::INFINITY), 480.);
        assert_eq!(LEFT.clamp(f32::NEG_INFINITY), 180.);
    }

    #[test]
    fn a_size_that_is_not_a_number_is_the_default() {
        assert_eq!(LEFT.clamp(f32::NAN), 240.);
        let odd = Limits {
            default: 9999.,
            min: 100.,
            max: 200.,
        };
        assert_eq!(odd.clamp(f32::NAN), 200., "the default is cut too");
    }

    #[test]
    fn a_maximum_under_the_minimum_is_read_as_the_minimum() {
        let odd = Limits {
            default: 50.,
            min: 100.,
            max: 20.,
        };
        assert_eq!(odd.clamp(500.), 100.);
        assert_eq!(odd.clamp(0.), 100.);
        assert_eq!(dragged(odd, 500., 1000., 100.), 100.);
    }

    #[test]
    fn a_wide_row_shows_the_wanted_sizes() {
        let panes = [pane(RIGHT, 380.), pane(LEFT, 240.)];
        assert_eq!(shown(&panes, 1280., CENTRE), [380., 240.]);
        assert_eq!(shown(&panes, 980., CENTRE), [380., 240.]);
    }

    #[test]
    fn a_short_row_cuts_the_first_pane_first() {
        let panes = [pane(RIGHT, 380.), pane(LEFT, 240.)];
        // 240 + 380 + 360 = 980; in 900 there are 80 to take.
        assert_eq!(shown(&panes, 900., CENTRE), [300., 240.]);
        assert_eq!(shown(&panes, 880., CENTRE), [280., 240.]);
        // In 840 the first gives its 100 and the second the other 40.
        assert_eq!(shown(&panes, 840., CENTRE), [280., 200.]);
    }

    #[test]
    fn the_second_gives_way_only_after_the_first_is_at_its_minimum() {
        let panes = [pane(RIGHT, 440.), pane(LEFT, 480.)];
        assert_eq!(shown(&panes, 1000., CENTRE), [280., 360.]);
    }

    #[test]
    fn a_row_shorter_than_all_the_minimums_gives_the_minimums() {
        let panes = [pane(RIGHT, 380.), pane(LEFT, 240.)];
        for available in [500., 100., 1., 0., -300., f32::NAN, f32::NEG_INFINITY] {
            let sizes = shown(&panes, available, CENTRE);
            assert_eq!(sizes, [280., 180.], "{available}");
            assert!(sizes.iter().all(|size| *size >= 0.));
            let left = if available > 460. {
                available - 460.
            } else {
                0.
            };
            assert_eq!(flexible(available, &sizes), left, "{available}");
        }
    }

    #[test]
    fn an_endless_row_shows_the_wanted_sizes() {
        let panes = [pane(RIGHT, 380.), pane(LEFT, 240.)];
        assert_eq!(shown(&panes, f32::INFINITY, CENTRE), [380., 240.]);
    }

    #[test]
    fn a_wanted_size_larger_than_the_maximum_is_shown_at_the_maximum_and_not_changed() {
        let panes = [pane(RIGHT, 9000.), pane(LEFT, 4000.)];
        assert_eq!(shown(&panes, 5000., CENTRE), [640., 480.]);
        assert_eq!(panes[0].wanted, 9000., "the pane is only read");
        let panes = [pane(RIGHT, f32::NAN), pane(LEFT, -3.)];
        assert_eq!(shown(&panes, 5000., CENTRE), [380., 180.]);
    }

    #[test]
    fn a_fixed_pane_never_gives_way() {
        let strip = Limits {
            default: 28.,
            min: 28.,
            max: 28.,
        };
        let panes = [pane(strip, 28.), pane(LEFT, 480.)];
        assert_eq!(shown(&panes, 800., CENTRE), [28., 412.]);
        assert_eq!(shown(&panes, 300., CENTRE), [28., 180.]);
    }

    #[test]
    fn no_panes_is_an_empty_row() {
        let none: [Pane; 0] = [];
        assert_eq!(shown(&none, 500., CENTRE), [0.; 0]);
        assert_eq!(flexible(500., &[]), 500.);
    }

    #[test]
    fn the_flexible_pane_gets_what_is_left_and_never_less_than_zero() {
        assert_eq!(flexible(1280., &[240., 380.]), 660.);
        assert_eq!(flexible(100., &[240., 380.]), 0.);
        assert_eq!(flexible(f32::NAN, &[240.]), 0.);
        assert_eq!(flexible(-5., &[]), 0.);
    }

    #[test]
    fn fractional_sizes_add_up() {
        // A window of 1279.6667 logical pixels (a 1.5 scale of 1919.5 device pixels) and a wanted
        // size that is not a whole number.
        let panes = [pane(RIGHT, 380.25), pane(LEFT, 240.4)];
        for available in [900.6667, 960.3333, 1279.6667, 1500.1] {
            let sizes = shown(&panes, available, CENTRE);
            let total: f32 = sizes.iter().sum();
            assert!(
                total + CENTRE <= available + 0.001 || sizes == [280., 180.],
                "{available}: {sizes:?}"
            );
            assert!(sizes[0] >= 280. && sizes[0] <= 380.25);
            assert!(sizes[1] >= 180. && sizes[1] <= 240.4);
            let rest = flexible(available, &sizes);
            assert!(rest >= CENTRE - 0.001, "{available}: {rest}");
        }
        let sizes = shown(&panes, 900.5, CENTRE);
        assert!(
            (sizes[0] + sizes[1] + CENTRE - 900.5).abs() < 0.001,
            "{sizes:?}"
        );
    }

    #[test]
    fn the_room_is_the_row_less_the_flexible_minimum_less_the_others() {
        assert_eq!(room(1280., CENTRE, 380.), 540.);
        assert_eq!(room(1000., CENTRE, 380.), 260.);
        assert_eq!(room(500., CENTRE, 380.), -240.);
    }

    #[test]
    fn an_endless_row_has_endless_room_and_holds_the_drag_to_the_limits_only() {
        assert_eq!(room(f32::INFINITY, CENTRE, 380.), f32::INFINITY);
        assert_eq!(dragged(LEFT, 5000., f32::INFINITY, 240.), 480.);
    }

    #[test]
    fn a_drag_follows_the_pointer_inside_the_limits() {
        assert_eq!(dragged(LEFT, 300., 540., 240.), 300.);
        assert_eq!(dragged(LEFT, 180., 540., 240.), 180.);
        assert_eq!(dragged(LEFT, 480., 540., 240.), 480.);
    }

    #[test]
    fn a_drag_past_a_limit_stops_at_it() {
        assert_eq!(dragged(LEFT, 10., 540., 240.), 180.);
        assert_eq!(dragged(LEFT, -900., 540., 240.), 180.);
        assert_eq!(dragged(LEFT, 5000., 540., 240.), 480.);
        assert_eq!(dragged(LEFT, f32::INFINITY, 540., 240.), 480.);
        assert_eq!(dragged(LEFT, f32::NEG_INFINITY, 540., 240.), 180.);
    }

    #[test]
    fn a_drag_cannot_take_the_room_of_the_flexible_pane() {
        assert_eq!(dragged(LEFT, 5000., 260., 240.), 260.);
        assert_eq!(dragged(LEFT, 5000., 400., 240.), 400.);
    }

    #[test]
    fn the_minimum_wins_when_there_is_no_room() {
        assert_eq!(dragged(LEFT, 5000., 100., 240.), 180.);
        assert_eq!(dragged(LEFT, 5000., -240., 240.), 180.);
        assert_eq!(dragged(LEFT, 5000., f32::NEG_INFINITY, 240.), 180.);
    }

    #[test]
    fn a_pointer_that_is_not_a_number_changes_nothing() {
        assert_eq!(dragged(LEFT, f32::NAN, 540., 300.), 300.);
        // And a room that is not a number is no limit.
        assert_eq!(dragged(LEFT, 5000., f32::NAN, 300.), 480.);
    }

    #[test]
    fn dragging_never_leaves_the_flexible_pane_under_its_minimum() {
        // The pane on the left and one on the right; whatever the pointer asks, whatever the row.
        let mut seed = 12345_u32;
        let mut next = move |scale: f32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / 16_777_216. * scale
        };
        for _ in 0..2000 {
            let available = 200. + next(2000.);
            let right = RIGHT.clamp(next(900.));
            let wanted_left = LEFT.clamp(next(900.));
            let panes = [pane(RIGHT, right), pane(LEFT, wanted_left)];
            let before = shown(&panes, available, CENTRE);
            let room = room(available, CENTRE, before[0]);
            let asked = next(1400.) - 200.;
            let left = dragged(LEFT, asked, room, wanted_left);
            assert!((LEFT.min..=LEFT.max).contains(&left), "{left}");
            // Drawn again with the new wanted size: the flexible pane has its minimum, unless the
            // row cannot give it even with every pane at its minimum.
            let after = shown(&[pane(RIGHT, right), pane(LEFT, left)], available, CENTRE);
            let rest = flexible(available, &after);
            let possible = available - CENTRE >= RIGHT.min + LEFT.min;
            assert!(
                !possible || rest >= CENTRE - 0.01,
                "{available} {asked} {after:?}"
            );
            assert!(
                after[0] >= before[0] - 0.01,
                "the other pane was not cut by the drag"
            );
        }
    }

    #[test]
    fn the_shown_sizes_are_never_negative_or_over_the_wanted_size_for_any_input() {
        let weird = [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            -1.,
            0.,
            1e-30,
            1e30,
            f32::MAX,
            f32::MIN,
        ];
        for available in weird {
            for wanted in weird {
                let panes = [pane(RIGHT, wanted), pane(LEFT, wanted)];
                let sizes = shown(&panes, available, CENTRE);
                for (size, pane) in sizes.iter().zip(panes) {
                    assert!(
                        *size >= pane.limits.min && *size <= pane.limits.max,
                        "{available} {wanted} {size}"
                    );
                }
                let rest = flexible(available, &sizes);
                assert!(rest >= 0. && !rest.is_nan(), "{available} {wanted} {rest}");
            }
        }
    }
}
