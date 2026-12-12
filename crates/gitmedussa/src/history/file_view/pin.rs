//! The pinned blame entry: which entry sticks to the top of the gutter, and where.
//!
//! A run of lines of one commit shows its entry on its first line only. When that line has
//! scrolled above the top of the viewport while the run still covers the line at the top, the
//! entry is shown at the top of the gutter, so the reader knows who wrote the lines there. The
//! run that follows pushes it up and out, as a sticky header is pushed (decision 9b).
//!
//! Pure arithmetic on the scroll position and one run: no allocation, no walk over the file.

use super::body::PAD_TOP;
use crate::diff::LINE_H;
use std::ops::Range;

/// The entry to show at the top of the gutter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pin {
    /// The first line of the run the entry belongs to.
    pub start: u32,
    /// The top of the entry in the body, in pixels: `0` while it stays, up to `-LINE_H` as the
    /// next run pushes it out.
    pub top: f32,
}

/// The line at the top of the viewport: the one that meets its top edge (the first built).
pub fn top_line(top: f64) -> u32 {
    (((top - PAD_TOP) / LINE_H).floor().max(0.)) as u32
}

/// The pinned entry for a viewport scrolled by `top` pixels over a file of `lines` lines;
/// `run_of` gives the run that holds a line, `None` for a line blame has not reached.
pub fn pin(top: f64, lines: u32, run_of: impl FnOnce(u32) -> Option<Range<u32>>) -> Option<Pin> {
    let first = top_line(top);
    if first >= lines {
        return None;
    }
    let run = run_of(first)?;
    // The entry is on the first line of the run: it sticks once that line is cut by the top edge.
    if PAD_TOP + f64::from(run.start) * LINE_H >= top {
        return None;
    }
    // The line after the run is `next` pixels below the top edge; it pushes the entry up once it
    // is closer than one line.
    let next = PAD_TOP + f64::from(run.end) * LINE_H - top;
    Some(Pin {
        start: run.start,
        top: (next - LINE_H).min(0.) as f32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs of 10 lines: 0..10, 10..20, 20..25 (the last), over 25 lines.
    fn run_of(line: u32) -> Option<Range<u32>> {
        match line {
            0..=9 => Some(0..10),
            10..=19 => Some(10..20),
            20..=24 => Some(20..25),
            _ => None,
        }
    }

    fn at(line: f64) -> f64 {
        PAD_TOP + line * LINE_H
    }

    #[test]
    fn nothing_is_pinned_at_the_start_of_the_file() {
        assert_eq!(pin(0., 25, run_of), None);
        assert_eq!(pin(PAD_TOP - 1., 25, run_of), None);
        assert_eq!(pin(PAD_TOP, 25, run_of), None);
    }

    #[test]
    fn the_first_line_of_a_run_partly_above_the_top_pins_its_own_run() {
        // Line 0 is cut by one pixel: its entry is cut, so it sticks.
        let p = pin(at(0.) + 1., 25, run_of).unwrap();
        assert_eq!((p.start, p.top), (0, 0.));
    }

    #[test]
    fn in_the_middle_of_a_run_the_entry_of_the_run_is_pinned_at_the_top() {
        let p = pin(at(14.) + 5., 25, run_of).unwrap();
        assert_eq!((p.start, p.top), (10, 0.));
        let p = pin(at(5.), 25, run_of).unwrap();
        assert_eq!((p.start, p.top), (0, 0.));
    }

    #[test]
    fn exactly_on_a_boundary_the_new_run_shows_its_own_entry_and_nothing_is_pinned() {
        assert_eq!(pin(at(10.), 25, run_of), None);
        assert_eq!(pin(at(20.), 25, run_of), None);
    }

    #[test]
    fn the_next_run_pushes_the_entry_up_and_out() {
        // Line 9 is the last of its run. With line 9 whole at the top the entry has not moved.
        let p = pin(at(9.), 25, run_of).unwrap();
        assert_eq!(p.top, 0.);
        // Line 9 half scrolled off: the entry is half out.
        let p = pin(at(9.) + LINE_H / 2., 25, run_of).unwrap();
        assert_eq!((p.start, p.top), (0, -(LINE_H as f32) / 2.));
        // One pixel before the next run reaches the top.
        let p = pin(at(10.) - 1., 25, run_of).unwrap();
        assert_eq!(p.top, -(LINE_H as f32) + 1.);
    }

    #[test]
    fn the_last_run_pins_and_is_pushed_out_by_the_end_of_the_file() {
        let p = pin(at(22.), 25, run_of).unwrap();
        assert_eq!((p.start, p.top), (20, 0.));
        let p = pin(at(24.) + 4., 25, run_of).unwrap();
        assert_eq!((p.start, p.top), (20, -4.));
    }

    #[test]
    fn a_one_line_run_pins_while_its_line_is_cut_and_is_pushed_out_at_once() {
        let one = |line: u32| match line {
            0..=4 => Some(0..5),
            5 => Some(5..6),
            6..=9 => Some(6..10),
            _ => None,
        };
        // Line 5 cut by 3 pixels: its run ends below it, pushed out by 3 pixels.
        let p = pin(at(5.) + 3., 10, one).unwrap();
        assert_eq!(p.start, 5);
        assert_eq!(p.top, -3.);
        assert_eq!(pin(at(5.), 10, one), None);
    }

    #[test]
    fn a_top_line_blame_has_not_reached_pins_nothing() {
        assert_eq!(pin(at(14.), 25, |_| None), None);
        // Past the end of the file (the bottom padding): nothing.
        assert_eq!(pin(at(30.), 25, run_of), None);
    }

    #[test]
    fn the_top_line_is_the_one_that_meets_the_top_edge() {
        assert_eq!(top_line(0.), 0);
        assert_eq!(top_line(PAD_TOP + LINE_H + 1.), 1);
        assert_eq!(top_line(PAD_TOP + 3. * LINE_H), 3);
    }
}
