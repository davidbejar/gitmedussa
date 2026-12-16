//! Ref labels per row.
//!
//! The refs are kept sorted by the commit they point at (and, within one commit, in display
//! order), so the labels of a row are one slice. Only the ref targets are hashed (hundreds of
//! them): a row is looked up as it arrives, or once for every loaded row when the refs change.
//! There is no map from every commit to its row.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::mem::size_of;

use crate::commit::RowIndex;
use crate::oid::ObjectId;
use crate::refs::GitRef;

/// An object id is already a hash: use its first eight bytes.
#[derive(Default)]
pub struct IdHasher(u64);

impl Hasher for IdHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        let mut head = [0u8; 8];
        for (to, from) in head.iter_mut().zip(bytes) {
            *to = *from;
        }
        self.0 = u64::from_le_bytes(head);
    }
    fn write_usize(&mut self, _: usize) {
        // The length prefix of the id's byte array: not part of the hash.
    }
}

/// A set of commit ids that hashes by the id's own bytes: a scan of 100,000 rows does not hash
/// 20 bytes per row.
pub type IdSet = std::collections::HashSet<ObjectId, BuildHasherDefault<IdHasher>>;

/// Where the labels of one commit are in `Labels::refs`.
#[derive(Clone, Copy, Debug)]
struct Span {
    start: u32,
    len: u32,
}

/// What [`Labels::row_of_target`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LabelRow {
    /// A ref points at the commit and its row is loaded.
    Row(RowIndex),
    /// A ref points at the commit but its row has not arrived yet.
    TargetNotLoaded,
    /// No ref points at the commit: the labels cannot say.
    NotATarget,
}

/// The refs and the rows they were resolved to.
#[derive(Debug, Default)]
pub(super) struct Labels {
    /// All refs, sorted by target, then checked-out first, kind and name.
    refs: Vec<GitRef>,
    /// Each distinct target and its refs.
    targets: HashMap<ObjectId, Span, BuildHasherDefault<IdHasher>>,
    /// The loaded rows that have labels, ascending: row, and the span of its refs.
    rows: Vec<(RowIndex, Span)>,
}

impl Labels {
    /// Replaces the refs. The rows are not resolved: call [`Labels::resolve`] for every batch.
    pub(super) fn set(&mut self, mut refs: Vec<GitRef>) {
        refs.sort_by(|a, b| {
            (a.target, !a.is_checked_out, a.kind, &a.name).cmp(&(
                b.target,
                !b.is_checked_out,
                b.kind,
                &b.name,
            ))
        });
        self.targets.clear();
        self.rows.clear();
        let mut start = 0;
        while let Some(first) = refs.get(start) {
            let len = refs
                .get(start..)
                .unwrap_or_default()
                .iter()
                .take_while(|r| r.target == first.target)
                .count();
            self.targets.insert(
                first.target,
                Span {
                    start: u32::try_from(start).unwrap_or(u32::MAX),
                    len: u32::try_from(len).unwrap_or(u32::MAX),
                },
            );
            start += len;
        }
        self.refs = refs;
    }

    /// Resolves the labels of the rows `first_row..` whose ids are `ids`. Rows must be given in
    /// order, each once.
    pub(super) fn resolve(&mut self, first_row: RowIndex, ids: &[ObjectId]) {
        if self.targets.is_empty() {
            return;
        }
        for (row, id) in (first_row..).zip(ids) {
            if let Some(span) = self.targets.get(id) {
                self.rows.push((row, *span));
            }
        }
    }

    /// All refs, sorted by target.
    pub(super) fn refs(&self) -> &[GitRef] {
        &self.refs
    }

    /// The row of the commit `id` when a ref points at it (a scan of the labelled rows, which
    /// are as many as the refs).
    pub(super) fn row_of_target(&self, id: &ObjectId) -> LabelRow {
        let Some(span) = self.targets.get(id) else {
            return LabelRow::NotATarget;
        };
        self.rows
            .iter()
            .find(|(_, s)| s.start == span.start)
            .map_or(LabelRow::TargetNotLoaded, |(row, _)| LabelRow::Row(*row))
    }

    /// The labels of `row`, in display order.
    pub(super) fn get(&self, row: RowIndex) -> &[GitRef] {
        let Ok(i) = self.rows.binary_search_by_key(&row, |(r, _)| *r) else {
            return &[];
        };
        let Some((_, span)) = self.rows.get(i) else {
            return &[];
        };
        let start = span.start as usize;
        self.refs
            .get(start..start + span.len as usize)
            .unwrap_or_default()
    }

    /// The `i`th loaded row with labels (rows ascending), and its labels in display order.
    pub(super) fn labelled_row(&self, i: usize) -> Option<(RowIndex, &[GitRef])> {
        let (row, span) = self.rows.get(i)?;
        let start = span.start as usize;
        Some((
            *row,
            self.refs
                .get(start..start + span.len as usize)
                .unwrap_or_default(),
        ))
    }

    /// The heap bytes held.
    pub(super) fn heap_bytes(&self) -> usize {
        self.refs.capacity() * size_of::<GitRef>()
            + self.refs.iter().map(|r| r.name.capacity()).sum::<usize>()
            + self.targets.capacity() * (size_of::<ObjectId>() + size_of::<Span>() + 1)
            + self.rows.capacity() * size_of::<(RowIndex, Span)>()
    }
}
