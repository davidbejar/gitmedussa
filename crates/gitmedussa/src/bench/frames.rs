//! The frame-time log of the `scroll` scenario. The whole array is made, and written to, before the
//! scroll starts, so recording a frame never allocates and the run's own bookkeeping adds no memory
//! growth to what the benchmark measures.

/// How many frames per second the log is sized for: more than any display of the target Macs and
/// Windows machines. A frame that does not fit is counted, not stored.
pub const MAX_FPS: u64 = 240;

/// The intervals between frames, in milliseconds, in order.
pub struct FrameLog {
    ms: Vec<f32>,
    len: usize,
    dropped: u64,
}

impl FrameLog {
    /// A log for a run of `seconds` seconds.
    pub fn for_seconds(seconds: u64) -> FrameLog {
        FrameLog::with_capacity((seconds.saturating_mul(MAX_FPS) as usize).max(16))
    }

    /// A log that holds `capacity` frames. Every page of it is touched now.
    pub fn with_capacity(capacity: usize) -> FrameLog {
        FrameLog {
            ms: vec![0.0; capacity],
            len: 0,
            dropped: 0,
        }
    }

    /// Stores the next interval, or counts it as dropped when the log is full.
    pub fn record(&mut self, interval_ms: f32) {
        match self.ms.get_mut(self.len) {
            Some(slot) => {
                *slot = interval_ms;
                self.len += 1;
            }
            None => self.dropped += 1,
        }
    }

    /// How many intervals are stored.
    pub fn len(&self) -> usize {
        self.len
    }

    /// How many intervals did not fit.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    /// The stored intervals, for the result file.
    pub fn to_ms(&self) -> Vec<f64> {
        self.ms[..self.len]
            .iter()
            .map(|ms| f64::from(*ms))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_are_kept_in_order() {
        let mut log = FrameLog::with_capacity(8);
        for ms in [8.0, 8.5, 16.5] {
            log.record(ms);
        }
        assert_eq!(log.len(), 3);
        assert_eq!(log.to_ms(), vec![8.0, 8.5, 16.5]);
        assert_eq!(log.dropped(), 0);
    }

    #[test]
    fn a_full_log_counts_what_does_not_fit_and_never_grows() {
        let mut log = FrameLog::with_capacity(4);
        let place = log.ms.as_ptr();
        for n in 0..10 {
            log.record(n as f32);
        }
        assert_eq!(log.len(), 4);
        assert_eq!(log.dropped(), 6);
        assert_eq!(log.to_ms(), vec![0.0, 1.0, 2.0, 3.0]);
        assert_eq!(log.ms.as_ptr(), place, "the array was never moved");
        assert_eq!(log.ms.capacity(), 4);
    }

    #[test]
    fn the_array_is_made_whole_before_the_first_frame() {
        let log = FrameLog::with_capacity(1000);
        assert_eq!(
            log.ms.len(),
            1000,
            "filled, so that its pages are already used"
        );
        assert_eq!(log.len(), 0);
    }

    #[test]
    fn a_run_of_five_minutes_has_room_for_every_frame_of_a_fast_display() {
        let log = FrameLog::for_seconds(300);
        assert!(log.ms.len() >= 300 * 120 * 2);
    }
}
