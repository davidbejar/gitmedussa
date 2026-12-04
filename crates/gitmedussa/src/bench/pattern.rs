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

/// One stretch of the cycle.
#[derive(Debug, Clone, Copy)]
enum Segment {
    /// A steady scroll, like a wheel or a trackpad drag: pixels per second (negative is up).
    Steady(f64),
    /// A fling: it starts at `speed` pixels per second and slows down with time constant `tau`
    /// seconds.
    Fling { speed: f64, tau: f64 },
    /// A jump to another place in the history, made once, on entering the segment; the rest of the
    /// segment is a pause.
    Jump,
    /// A pause.
    Rest,
}

/// One cycle of the pattern: the length of each segment in seconds, and what it does. Over the
/// 300 s of the gate it runs five times and a bit.
const CYCLE: &[(f64, Segment)] = &[
    (18.0, Segment::Steady(2400.0)),
    (
        1.0,
        Segment::Fling {
            speed: 48_000.0,
            tau: 0.2,
        },
    ),
    (5.0, Segment::Steady(900.0)),
    (0.5, Segment::Jump),
    (18.0, Segment::Steady(-2400.0)),
    (
        1.0,
        Segment::Fling {
            speed: -48_000.0,
            tau: 0.2,
        },
    ),
    (7.0, Segment::Steady(900.0)),
    (0.5, Segment::Jump),
    (3.0, Segment::Rest),
    (
        1.0,
        Segment::Fling {
            speed: 36_000.0,
            tau: 0.2,
        },
    ),
    (3.0, Segment::Steady(1500.0)),
];

/// Where the jumps land, as a share of the history, in turn: the middle, near the end, the very
/// top, and so on, so that every part of the history is shown during a run.
const JUMP_TARGETS: [f64; 6] = [0.50, 0.97, 0.02, 0.73, 0.31, 0.88];

/// The pattern. It remembers only how many jumps it has made.
#[derive(Debug, Default)]
pub struct ScrollPattern {
    jumps_done: u64,
}

fn cycle_seconds() -> f64 {
    CYCLE.iter().map(|(length, _)| length).sum()
}

fn jumps_per_cycle() -> u64 {
    CYCLE
        .iter()
        .filter(|(_, segment)| matches!(segment, Segment::Jump))
        .count() as u64
}

/// The segment at `offset` seconds into a cycle, and how far into the segment that is.
fn segment_at(offset: f64) -> (Segment, f64) {
    let mut start = 0.0;
    for (length, segment) in CYCLE {
        if offset < start + length {
            return (*segment, offset - start);
        }
        start += length;
    }
    (Segment::Rest, 0.0)
}

/// How many jumps are due by `elapsed` seconds: the jumps of the whole cycles before, and the
/// jump segments that have started in this one.
fn jumps_due(elapsed: f64) -> u64 {
    let cycle = cycle_seconds();
    let whole = (elapsed / cycle).floor();
    let offset = elapsed - whole * cycle;
    let mut started = 0;
    let mut start = 0.0;
    for (length, segment) in CYCLE {
        if matches!(segment, Segment::Jump) && start <= offset {
            started += 1;
        }
        start += length;
    }
    whole as u64 * jumps_per_cycle() + started
}

impl ScrollPattern {
    pub fn new() -> ScrollPattern {
        ScrollPattern::default()
    }

    /// The move for the frame at `elapsed` seconds since the scroll began, `dt` seconds after the
    /// frame before. `rows` is the number of commits in the list.
    ///
    /// The distances follow `dt`, so a slow display or a long frame covers the same ground. A jump
    /// that fell inside a frame that was too long to see it is still made, once.
    pub fn step(&mut self, elapsed: f64, dt: f64, rows: u32) -> Move {
        if rows == 0 {
            return Move::Rest;
        }
        let elapsed = elapsed.max(0.0);
        let due = jumps_due(elapsed);
        if due > self.jumps_done {
            self.jumps_done = due;
            let target = JUMP_TARGETS[((due - 1) % JUMP_TARGETS.len() as u64) as usize];
            let row = (target * f64::from(rows - 1)) as u32;
            return Move::ToRow(row.min(rows - 1));
        }
        let cycle = cycle_seconds();
        let (segment, into) = segment_at(elapsed % cycle);
        match segment {
            Segment::Steady(speed) => Move::By((speed * dt) as f32),
            Segment::Fling { speed, tau } => {
                // The speed in the middle of the frame.
                Move::By((speed * (-(into + dt / 2.0) / tau).exp() * dt) as f32)
            }
            Segment::Jump | Segment::Rest => Move::Rest,
        }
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
