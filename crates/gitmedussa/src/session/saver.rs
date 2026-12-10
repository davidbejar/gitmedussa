//! When a write of the settings starts.

/// What to do now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// Nothing.
    Nothing,
    /// Start the pause after which the write starts.
    Wait,
    /// Take the snapshot and write it.
    Write,
}

/// The coalescing of saves: a burst of changes arms one pause and makes one write, and a write in
/// flight is followed by at most one more. No retry loop: a write that failed is not repeated
/// until something changes again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Saver {
    phase: Phase,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Idle,
    /// The pause runs.
    Waiting,
    /// A write runs; `again` says something changed since it began.
    Writing { again: bool },
}

impl Saver {
    /// Something to save changed.
    pub fn changed(&mut self) -> Step {
        match &mut self.phase {
            Phase::Idle => {
                self.phase = Phase::Waiting;
                Step::Wait
            }
            Phase::Waiting => Step::Nothing,
            Phase::Writing { again } => {
                *again = true;
                Step::Nothing
            }
        }
    }

    /// The pause is over.
    pub fn pause_over(&mut self) -> Step {
        if self.phase == Phase::Waiting {
            self.phase = Phase::Writing { again: false };
            Step::Write
        } else {
            Step::Nothing
        }
    }

    /// Nothing was written after all (the snapshot equals what the disk has).
    pub fn nothing_to_write(&mut self) {
        if matches!(self.phase, Phase::Writing { .. }) {
            self.phase = Phase::Idle;
        }
    }

    /// The write ended, well or badly.
    pub fn write_done(&mut self) -> Step {
        match self.phase {
            Phase::Writing { again: true } => {
                self.phase = Phase::Waiting;
                Step::Wait
            }
            Phase::Writing { again: false } => {
                self.phase = Phase::Idle;
                Step::Nothing
            }
            _ => Step::Nothing,
        }
    }

    /// Whether no work is pending or running.
    #[cfg(test)]
    pub fn is_idle(&self) -> bool {
        self.phase == Phase::Idle
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_starts_a_pause_and_more_changes_join_it() {
        let mut saver = Saver::default();
        assert!(saver.is_idle());
        assert_eq!(saver.changed(), Step::Wait);
        for _ in 0..50 {
            assert_eq!(saver.changed(), Step::Nothing);
        }
        assert_eq!(saver.pause_over(), Step::Write);
    }

    #[test]
    fn a_change_during_a_write_makes_one_more_write_not_one_each() {
        let mut saver = Saver::default();
        saver.changed();
        assert_eq!(saver.pause_over(), Step::Write);
        for _ in 0..20 {
            assert_eq!(saver.changed(), Step::Nothing);
        }
        assert_eq!(
            saver.write_done(),
            Step::Wait,
            "the one more waits its pause too"
        );
        assert_eq!(saver.pause_over(), Step::Write);
        assert_eq!(saver.write_done(), Step::Nothing);
        assert!(saver.is_idle());
    }

    #[test]
    fn a_write_with_no_change_after_it_leaves_the_saver_idle() {
        let mut saver = Saver::default();
        saver.changed();
        saver.pause_over();
        assert_eq!(saver.write_done(), Step::Nothing);
        assert!(saver.is_idle());
        assert_eq!(saver.changed(), Step::Wait, "a later change starts again");
    }

    #[test]
    fn nothing_to_write_ends_the_round() {
        let mut saver = Saver::default();
        saver.changed();
        assert_eq!(saver.pause_over(), Step::Write);
        saver.nothing_to_write();
        assert!(saver.is_idle());
    }

    #[test]
    fn a_pause_that_ends_with_nothing_pending_does_nothing() {
        let mut saver = Saver::default();
        assert_eq!(saver.pause_over(), Step::Nothing);
        assert_eq!(saver.write_done(), Step::Nothing);
        assert!(saver.is_idle());
    }

    #[test]
    fn the_saver_is_busy_while_it_waits() {
        let mut saver = Saver::default();
        saver.changed();
        assert!(!saver.is_idle());
    }
}
