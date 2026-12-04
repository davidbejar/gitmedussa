//! The pattern the `scroll` scenario drives the commit list with: a pure function of the time since
//! the scroll began, so it is tested without GPUI and does not depend on the display's frame rate.
//!
//! Positive moves go down the history. See [`ScrollPattern::step`].

/// What to do to the list in one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Move {
    /// Nothing: a pause, or no rows to scroll.
    Rest,
    /// Scroll by this many pixels (positive is down, negative is up).
    By(f32),
    /// Jump so that this row is the first one shown.
    ToRow(u32),
}

/// The pattern. It remembers only how many jumps it has made.
#[derive(Debug, Default)]
pub struct ScrollPattern {
    jumps_done: u32,
}

impl ScrollPattern {
    pub fn new() -> ScrollPattern {
        ScrollPattern::default()
    }

    /// The move for the frame at `elapsed` seconds since the scroll began, `dt` seconds after the
    /// frame before. `rows` is the number of commits in the list.
    pub fn step(&mut self, elapsed: f64, dt: f64, rows: u32) -> Move {
        let _ = (elapsed, dt, rows);
        Move::Rest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROWS: u32 = 100_000;

    /// Every move of a run of `seconds` at `hz` frames per second.
    fn run(seconds: f64, hz: f64, rows: u32) -> Vec<(f64, Move)> {
        let mut pattern = ScrollPattern::new();
        let dt = 1.0 / hz;
        let frames = (seconds * hz) as usize;
        (0..frames)
            .map(|n| {
                let elapsed = n as f64 * dt;
                (elapsed, pattern.step(elapsed, dt, rows))
            })
            .collect()
    }

    fn pixels(moves: &[(f64, Move)]) -> Vec<f32> {
        moves
            .iter()
            .filter_map(|(_, m)| match m {
                Move::By(px) => Some(*px),
                _ => None,
            })
            .collect()
    }

    fn jumps(moves: &[(f64, Move)]) -> Vec<(f64, u32)> {
        moves
            .iter()
            .filter_map(|(t, m)| match m {
                Move::ToRow(row) => Some((*t, *row)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn it_scrolls_down_and_up_through_the_history() {
        let px = pixels(&run(300.0, 120.0, ROWS));
        assert!(px.iter().any(|p| *p > 0.0), "down");
        assert!(px.iter().any(|p| *p < 0.0), "up");
        let down: f32 = px.iter().filter(|p| **p > 0.0).sum();
        let up: f32 = -px.iter().filter(|p| **p < 0.0).sum::<f32>();
        assert!(down > 100_000.0 && up > 100_000.0, "{down} {up}");
    }

    #[test]
    fn it_has_steady_wheel_like_scrolling() {
        let px = pixels(&run(300.0, 120.0, ROWS));
        // A wheel or a trackpad drag: roughly 5 to 40 px per frame at 120 Hz.
        let steady = px.iter().filter(|p| (5.0..40.0).contains(&p.abs())).count();
        assert!(steady > 5_000, "{steady} steady frames");
    }

    #[test]
    fn it_has_fast_flings_that_slow_down() {
        let moves = run(300.0, 120.0, ROWS);
        let px = pixels(&moves);
        let fastest = px.iter().fold(0.0f32, |a, p| a.max(p.abs()));
        assert!(fastest >= 200.0, "fastest frame {fastest} px");
        // A fling decays: the frames after the fastest one are slower, for a while.
        let at = px.iter().position(|p| p.abs() == fastest).unwrap();
        assert!(px[at + 20].abs() < px[at].abs() / 2.0);
    }

    #[test]
    fn it_jumps_across_the_whole_history_a_few_times_with_valid_rows() {
        let found = jumps(&run(300.0, 120.0, ROWS));
        assert!(found.len() >= 6, "{} jumps", found.len());
        assert!(found.iter().all(|(_, row)| *row < ROWS));
        let lowest = found.iter().map(|(_, r)| *r).min().unwrap();
        let highest = found.iter().map(|(_, r)| *r).max().unwrap();
        assert!(
            lowest < ROWS / 20 && highest > ROWS / 10 * 9,
            "{lowest} {highest}"
        );
    }

    #[test]
    fn it_pauses_now_and_then() {
        let moves = run(300.0, 120.0, ROWS);
        let rests = moves.iter().filter(|(_, m)| *m == Move::Rest).count();
        // Jump frames and rests: more than a second in all, much less than a third of the run.
        assert!(rests > 120 && rests < moves.len() / 3, "{rests} rests");
    }

    #[test]
    fn the_same_run_makes_the_same_moves() {
        assert_eq!(run(120.0, 120.0, ROWS), run(120.0, 120.0, ROWS));
    }

    #[test]
    fn the_distance_covered_does_not_depend_on_the_frame_rate() {
        let total = |hz| -> f32 { pixels(&run(60.0, hz, ROWS)).iter().map(|p| p.abs()).sum() };
        let (a, b) = (total(120.0), total(60.0));
        assert!((a - b).abs() / a < 0.03, "{a} against {b}");
    }

    #[test]
    fn a_frame_that_skips_a_jump_still_makes_it_once() {
        let found = jumps(&run(300.0, 120.0, ROWS));
        let (at, row) = found[0];
        let mut pattern = ScrollPattern::new();
        pattern.step(at - 3.0, 0.008, ROWS);
        // One long frame over the whole of the jump's moment.
        assert_eq!(pattern.step(at + 0.4, 3.4, ROWS), Move::ToRow(row));
        assert_ne!(pattern.step(at + 0.41, 0.01, ROWS), Move::ToRow(row));
    }

    #[test]
    fn with_no_rows_there_is_nothing_to_do_and_with_one_row_a_jump_goes_to_it() {
        assert!(run(130.0, 120.0, 0).iter().all(|(_, m)| *m == Move::Rest));
        let found = jumps(&run(130.0, 120.0, 1));
        assert!(!found.is_empty() && found.iter().all(|(_, row)| *row == 0));
    }
}
