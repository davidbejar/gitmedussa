//! The stash record at rest: what a catch-up compares its own read of the record with.
//!
//! Reads of the record run in the background and may end in any order. Each one takes a number
//! when it starts; what it found is kept unless a read that started later was kept already.

use gitmedussa_core::ObjectId;

/// One stash record: each stash's commit and its number.
pub(super) type Record = Vec<(ObjectId, usize)>;

/// The record at rest, with the numbers of the reads.
#[derive(Debug, Default)]
pub(super) struct RecordAtRest {
    record: Option<Record>,
    /// The number of the last read started.
    started: u64,
    /// The number of the read whose record is kept (0: none).
    kept: u64,
}

impl RecordAtRest {
    /// A read of the record starts: its number, for [`Self::ended`].
    pub(super) fn start(&mut self) -> u64 {
        self.started += 1;
        self.started
    }

    /// The read numbered `read` found `record`.
    pub(super) fn ended(&mut self, read: u64, record: Record) {
        if read < self.kept {
            return; // older than what is kept
        }
        self.kept = read;
        self.record = Some(record);
    }

    /// The record at rest; `None` before any read ended.
    pub(super) fn record(&self) -> Option<&Record> {
        self.record.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u8) -> ObjectId {
        ObjectId::from_bytes([n; 20])
    }

    #[test]
    fn a_read_that_ended_is_the_record_at_rest() {
        let mut at_rest = RecordAtRest::default();
        assert_eq!(at_rest.record(), None);
        let read = at_rest.start();
        at_rest.ended(read, vec![(id(1), 0)]);
        assert_eq!(at_rest.record(), Some(&vec![(id(1), 0)]));
    }

    #[test]
    fn a_read_that_ends_after_a_newer_one_was_kept_is_not_kept() {
        let mut at_rest = RecordAtRest::default();
        // The at-rest read at the end of a refresh, then a catch-up's read; the catch-up's ends
        // first.
        let older = at_rest.start();
        let newer = at_rest.start();
        at_rest.ended(newer, Vec::new());
        at_rest.ended(older, vec![(id(1), 0)]);
        assert_eq!(at_rest.record(), Some(&Vec::new()));
        // A read that starts later is kept.
        let later = at_rest.start();
        at_rest.ended(later, vec![(id(2), 0)]);
        assert_eq!(at_rest.record(), Some(&vec![(id(2), 0)]));
    }
}
