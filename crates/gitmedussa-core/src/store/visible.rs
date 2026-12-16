//! Hidden branches: which rows of a [`CommitTable`] the graph shows when some branches are hidden.
//!
//! # The rule
//!
//! Hiding a branch removes only the commits that nothing else shown reaches. A row is hidden when
//! a hidden branch reaches it and no shown row, no other branch, no tag, no stash and not `HEAD`
//! reaches it. Everything else is shown: a commit no ref reaches at all (it is not "removed by
//! hiding") is shown, and so are its ancestors. So the rows shown are closed under parents: every
//! parent of a shown row is shown, and a lane layout of the shown rows alone has no line that
//! leads nowhere.
//!
//! Only local and remote-tracking branches can be hidden ([`HiddenRefs::can_hide`]). Tags,
//! stashes and a detached `HEAD` always keep their commits. The checked-out branch can be hidden:
//! its label is then not drawn, but `HEAD`'s commit (the branch's tip) and its history stay.
//!
//! # The pass
//!
//! The table is in display order (`git log --date-order`): every child comes before its parents.
//! So one pass from the top decides every row, and a row is final when the pass reaches it. The
//! pass keeps the ids it waits for (the ref targets, then the parents of the rows passed) with two
//! bits: "a shown row or ref leads here" and "a hidden branch or hidden row leads here". A row is
//! hidden when only the second bit is set. A row taken from the set is removed from it, so the set
//! holds the lines still open (hundreds of ids), never the history. The pass keeps that set, so
//! rows appended later (a load still running) are decided where it stopped.
//!
//! # Memory
//!
//! [`VisibleRows`] keeps the shown table rows in order (4 bytes a row: 400 KB at 100,000 commits),
//! one bit a table row (12.5 KB), the labels of the shown refs on shown rows, and the open set. It
//! exists only while something is hidden: with nothing hidden the graph reads the table as it is.

use std::collections::HashMap;
use std::hash::BuildHasherDefault;
use std::mem::size_of;
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::commit::{CommitRows, CommitView, RowIndex};
use crate::oid::ObjectId;
use crate::refs::{GitRef, RefKind};
use crate::store::labels::IdHasher;
use crate::store::table::CommitTable;

/// The branches a graph hides, each by its kind and its name (`main`, `origin/main`). Not by the
/// commit it points at: a branch that moves stays hidden, and a branch hidden on a commit that
/// another branch shares leaves the other one shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HiddenRefs {
    /// Sorted by kind, then name; no duplicates.
    names: Vec<(RefKind, String)>,
}

impl HiddenRefs {
    /// Nothing hidden.
    pub fn new() -> HiddenRefs {
        HiddenRefs::default()
    }

    /// True for the refs that can be hidden: local and remote-tracking branches.
    pub fn can_hide(r: &GitRef) -> bool {
        matches!(r.kind, RefKind::LocalBranch | RefKind::RemoteBranch)
    }

    /// Where `r` is, or would go, in `names`.
    fn find(&self, r: &GitRef) -> Result<usize, usize> {
        self.names
            .binary_search_by(|(kind, name)| (*kind, name.as_str()).cmp(&(r.kind, r.name.as_str())))
    }

    /// True when `r` is hidden.
    pub fn contains(&self, r: &GitRef) -> bool {
        !self.names.is_empty() && HiddenRefs::can_hide(r) && self.find(r).is_ok()
    }

    /// Hides `r`. False, and nothing changes, when it was hidden already or cannot be hidden.
    pub fn insert(&mut self, r: &GitRef) -> bool {
        if !HiddenRefs::can_hide(r) {
            return false;
        }
        match self.find(r) {
            Ok(_) => false,
            Err(at) => {
                self.names.insert(at, (r.kind, r.name.clone()));
                true
            }
        }
    }

    /// Shows `r` again. False when it was not hidden.
    pub fn remove(&mut self, r: &GitRef) -> bool {
        match self.find(r) {
            Ok(at) => {
                self.names.remove(at);
                true
            }
            Err(_) => false,
        }
    }

    /// Shows everything. False when nothing was hidden.
    pub fn clear(&mut self) -> bool {
        let had = !self.names.is_empty();
        self.names.clear();
        had
    }

    /// Hides every branch of `refs` but `keep`, and shows `keep`. A branch made later is not
    /// among them: it is shown. True when the set changed. False, and nothing changes, when
    /// `keep` is not a branch ([`HiddenRefs::can_hide`]).
    pub fn solo(&mut self, refs: &[GitRef], keep: &GitRef) -> bool {
        if !HiddenRefs::can_hide(keep) {
            return false;
        }
        let mut names: Vec<(RefKind, String)> = refs
            .iter()
            .filter(|r| HiddenRefs::can_hide(r) && !(r.kind == keep.kind && r.name == keep.name))
            .map(|r| (r.kind, r.name.clone()))
            .collect();
        names.sort_unstable();
        names.dedup();
        let changed = names != self.names;
        self.names = names;
        changed
    }

    /// Forgets the hidden branches that are not among `refs` (deleted since). True when one was.
    pub fn retain_listed(&mut self, refs: &[GitRef]) -> bool {
        if self.names.is_empty() {
            return false;
        }
        let before = self.names.len();
        // Sorted once, then a lookup per hidden name: not a scan of the refs per name, which a
        // solo over thousands of branches makes quadratic.
        let mut listed: Vec<(RefKind, &str)> = refs
            .iter()
            .filter(|r| HiddenRefs::can_hide(r))
            .map(|r| (r.kind, r.name.as_str()))
            .collect();
        listed.sort_unstable();
        self.names
            .retain(|(kind, name)| listed.binary_search(&(*kind, name.as_str())).is_ok());
        self.names.len() != before
    }

    /// The hidden branches as kind and name, sorted by kind and then name.
    pub fn iter(&self) -> impl Iterator<Item = (RefKind, &str)> {
        self.names.iter().map(|(kind, name)| (*kind, name.as_str()))
    }

    /// How many branches are hidden.
    pub fn len(&self) -> usize {
        self.names.len()
    }

    /// True when nothing is hidden.
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
}

/// The ids the pass waits for are reached by a shown row or ref.
const BY_SHOWN: u8 = 1;
/// The ids the pass waits for are reached by a hidden branch or a hidden row.
const BY_HIDDEN: u8 = 2;

/// The identity the next index gets.
static NEXT_INDEX_ID: AtomicU64 = AtomicU64::new(1);

/// Which rows of one [`CommitTable`] are shown while some branches are hidden: the index of the
/// shown rows over the table, which stays whole. See the [module documentation](self).
///
/// A *shown row* is a position in the graph as drawn (row 0 at the top); a *table row* is the
/// position in the table. Both are [`RowIndex`].
#[derive(Debug)]
pub struct VisibleRows {
    /// Different for every index made in the process (never 0).
    id: u64,
    /// The shown table rows, ascending: shown row `k` is table row `rows[k]`.
    rows: Vec<RowIndex>,
    /// One bit a decided table row: set when it is shown.
    bits: Vec<u64>,
    /// Table rows `0..decided` are decided.
    decided: RowIndex,
    /// The ids the pass waits for, with who reaches them (`BY_SHOWN`, `BY_HIDDEN`).
    awaited: HashMap<ObjectId, u8, BuildHasherDefault<IdHasher>>,
    /// The hidden branches the index was made for.
    hidden: HiddenRefs,
    /// The labels shown, by shown row: the refs of the table's labels less the hidden ones.
    label_refs: Vec<GitRef>,
    /// Shown row, and where its labels are in `label_refs` (start, length); ascending.
    labels: Vec<(RowIndex, u32, u32)>,
    /// The table's labelled rows taken so far.
    labels_taken: usize,
}

impl VisibleRows {
    /// The index of `table` as it is now, with the branches of `hidden` hidden. The refs are the
    /// table's ([`CommitTable::refs`]). Rows appended later are decided by
    /// [`extend`](VisibleRows::extend).
    pub fn build(table: &CommitTable, hidden: &HiddenRefs) -> VisibleRows {
        let mut index = VisibleRows {
            id: NEXT_INDEX_ID.fetch_add(1, Ordering::Relaxed),
            rows: Vec::new(),
            bits: Vec::new(),
            decided: 0,
            awaited: HashMap::default(),
            hidden: hidden.clone(),
            label_refs: Vec::new(),
            labels: Vec::new(),
            labels_taken: 0,
        };
        index.extend(table);
        index
    }

    /// Decides the rows appended to `table` since the last call (or the build). Returns the
    /// shown rows they added, which start at the previous [`len`](VisibleRows::len).
    pub fn extend(&mut self, table: &CommitTable) -> Range<RowIndex> {
        let start = self.len();
        let end = table.row_count();
        if end <= self.decided {
            return start..start;
        }
        if self.decided == 0 {
            // The refs are where the pass starts: hidden branches lead to hidden rows, every
            // other ref (the checked-out branch even when hidden: it is HEAD) to shown rows.
            for r in table.refs() {
                let by = if self.hidden.contains(r) && !r.is_checked_out {
                    BY_HIDDEN
                } else {
                    BY_SHOWN
                };
                *self.awaited.entry(r.target).or_insert(0) |= by;
            }
            // The rows loaded now, at once: the rows of a finished load in one allocation.
            self.rows.reserve_exact(end as usize);
        }
        self.bits.resize((end as usize).div_ceil(64), 0);
        let from = self.decided;
        for (first, batch) in table.batches_from(from) {
            let skip = from.saturating_sub(first) as usize;
            for (i, id) in batch.ids.iter().enumerate().skip(skip) {
                let row = first + i as RowIndex;
                let by = self.awaited.remove(id).unwrap_or(0);
                let shown = by != BY_HIDDEN;
                if shown {
                    self.rows.push(row);
                    if let Some(word) = self.bits.get_mut((row / 64) as usize) {
                        *word |= 1 << (row % 64);
                    }
                }
                let pass = if shown { BY_SHOWN } else { BY_HIDDEN };
                for parent in batch.parents_of(i) {
                    *self.awaited.entry(*parent).or_insert(0) |= pass;
                }
            }
        }
        self.decided = end;
        self.take_labels(table);
        start..self.len()
    }

    /// Takes the labels of the table's labelled rows not taken yet: those of shown rows, without
    /// the hidden branches.
    fn take_labels(&mut self, table: &CommitTable) {
        while let Some((row, refs)) = table.labelled_row(self.labels_taken) {
            if row >= self.decided {
                break;
            }
            self.labels_taken += 1;
            let Some(shown) = self.shown_row(row) else {
                continue;
            };
            let start = self.label_refs.len();
            self.label_refs
                .extend(refs.iter().filter(|r| !self.hidden.contains(r)).cloned());
            let len = self.label_refs.len() - start;
            if len > 0 {
                self.labels.push((shown, start as u32, len as u32));
            }
        }
    }

    /// A number no other index of this process has (never 0).
    pub fn id(&self) -> u64 {
        self.id
    }

    /// The hidden branches the index was made for.
    pub fn hidden(&self) -> &HiddenRefs {
        &self.hidden
    }

    /// The number of shown rows.
    pub fn len(&self) -> RowIndex {
        self.rows.len() as RowIndex
    }

    /// True when no row is shown.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The table rows decided so far.
    pub fn decided(&self) -> RowIndex {
        self.decided
    }

    /// The table row of shown row `row`.
    pub fn table_row(&self, row: RowIndex) -> Option<RowIndex> {
        self.rows.get(row as usize).copied()
    }

    /// The shown row of table row `row`; `None` when it is hidden or not decided.
    pub fn shown_row(&self, row: RowIndex) -> Option<RowIndex> {
        self.rows.binary_search(&row).ok().map(|k| k as RowIndex)
    }

    /// The first shown row at or after table row `row` (its table row is `row` or later); the
    /// number of shown rows when there is none.
    pub fn shown_at_or_after(&self, row: RowIndex) -> RowIndex {
        self.rows.partition_point(|&r| r < row) as RowIndex
    }

    /// True when table row `row` is shown. A row not decided yet counts as shown.
    pub fn contains(&self, row: RowIndex) -> bool {
        row >= self.decided
            || self
                .bits
                .get((row / 64) as usize)
                .is_some_and(|w| w >> (row % 64) & 1 == 1)
    }

    /// The shown-bits of the table rows `64 * word .. 64 * word + 64` (bit `k` is row
    /// `64 * word + k`); all set for rows not decided.
    pub fn word(&self, word: usize) -> u64 {
        let first = word as u64 * 64;
        let decided = u64::from(self.decided);
        if first >= decided {
            return u64::MAX;
        }
        let bits = self.bits.get(word).copied().unwrap_or(0);
        match decided - first {
            n if n >= 64 => bits,
            n => bits | (u64::MAX << n),
        }
    }

    /// The labels of shown row `row`, the hidden branches left out, in display order.
    pub fn labels(&self, row: RowIndex) -> &[GitRef] {
        let Ok(i) = self.labels.binary_search_by_key(&row, |(r, _, _)| *r) else {
            return &[];
        };
        let Some(&(_, start, len)) = self.labels.get(i) else {
            return &[];
        };
        let start = start as usize;
        self.label_refs
            .get(start..start + len as usize)
            .unwrap_or_default()
    }

    /// Takes over `other`, an index of the same table built later (new refs), when it shows the
    /// same rows: its labels and its hidden set come over, and this index keeps its identity, so
    /// that what was worked out on its rows (the layout, the search) stays good. False, and
    /// nothing changed, when the rows differ.
    pub fn adopt(&mut self, other: VisibleRows) -> bool {
        if !self.shows_same_rows(&other) {
            return false;
        }
        let id = self.id;
        *self = other;
        self.id = id;
        true
    }

    /// True when `other` shows the same rows of the table as this index.
    pub fn shows_same_rows(&self, other: &VisibleRows) -> bool {
        self.decided == other.decided && self.rows == other.rows
    }

    /// The heap bytes held (allocated).
    pub fn heap_bytes(&self) -> usize {
        self.rows.capacity() * size_of::<RowIndex>()
            + self.bits.capacity() * size_of::<u64>()
            + self.awaited.capacity() * (size_of::<ObjectId>() + size_of::<u8>() + 1)
            + self.label_refs.capacity() * size_of::<GitRef>()
            + self
                .label_refs
                .iter()
                .map(|r| r.name.capacity())
                .sum::<usize>()
            + self.labels.capacity() * size_of::<(RowIndex, u32, u32)>()
    }
}

/// The rows the graph shows: the table's own when nothing is hidden, else the shown rows of a
/// [`VisibleRows`] over it. Reading a row costs one branch more than reading the table when
/// nothing is hidden, and one array read more when something is.
///
/// Its rows are shown rows; [`table`](ShownRows::table) gives the whole table.
#[derive(Clone, Copy, Debug)]
pub struct ShownRows<'a> {
    table: &'a CommitTable,
    visible: Option<&'a VisibleRows>,
}

impl<'a> ShownRows<'a> {
    /// The rows of `table` that `visible` shows; all of them with `None`.
    pub fn new(table: &'a CommitTable, visible: Option<&'a VisibleRows>) -> ShownRows<'a> {
        ShownRows { table, visible }
    }

    /// The whole table.
    pub fn table(&self) -> &'a CommitTable {
        self.table
    }

    /// The index, when something is hidden.
    pub fn visible(&self) -> Option<&'a VisibleRows> {
        self.visible
    }

    /// The table row of shown row `row`; `None` past the shown rows.
    pub fn table_row(&self, row: RowIndex) -> Option<RowIndex> {
        match self.visible {
            None => (row < self.table.row_count()).then_some(row),
            Some(visible) => visible.table_row(row),
        }
    }

    /// The shown row of table row `row`; `None` when it is hidden or not loaded.
    pub fn shown_row(&self, row: RowIndex) -> Option<RowIndex> {
        match self.visible {
            None => (row < self.table.row_count()).then_some(row),
            Some(visible) => visible.shown_row(row),
        }
    }

    /// The shown rows of the commits in `wanted`, ascending, each with its id: one pass over the
    /// loaded ids (about 1 to 3 ms at 100,000 commits), not one scan per commit. A commit that is
    /// not loaded or is hidden is not in the answer. Meant to be asked when something changes,
    /// never per frame.
    pub fn rows_of_commits<S: std::hash::BuildHasher>(
        &self,
        wanted: &std::collections::HashSet<ObjectId, S>,
    ) -> Vec<(RowIndex, ObjectId)> {
        let mut found = Vec::with_capacity(wanted.len());
        if wanted.is_empty() {
            return found;
        }
        for (first, batch) in self.table.batches_from(0) {
            for (i, id) in batch.ids.iter().enumerate() {
                if !wanted.contains(id) {
                    continue;
                }
                let Some(row) = RowIndex::try_from(i)
                    .ok()
                    .and_then(|i| self.shown_row(first + i))
                else {
                    continue;
                };
                found.push((row, *id));
                if found.len() == wanted.len() {
                    return found;
                }
            }
        }
        found
    }

    /// The shown row of the commit `id`; `None` when it is not loaded or hidden. Costs what
    /// [`CommitTable::row_of_commit`] costs.
    pub fn row_of_commit(&self, id: &ObjectId) -> Option<RowIndex> {
        self.shown_row(self.table.row_of_commit(id)?)
    }

    /// Every ref of the load, hidden branches included.
    pub fn refs(&self) -> &'a [GitRef] {
        self.table.refs()
    }

    /// Tells these rows apart from the rows of another table or another index: the table's
    /// identity and the index's (0 with nothing hidden).
    pub fn identity(&self) -> (u64, u64) {
        (self.table.id(), self.visible.map_or(0, VisibleRows::id))
    }
}

impl<'a> From<&'a CommitTable> for ShownRows<'a> {
    fn from(table: &'a CommitTable) -> ShownRows<'a> {
        ShownRows::new(table, None)
    }
}

impl CommitRows for ShownRows<'_> {
    fn row_count(&self) -> RowIndex {
        match self.visible {
            None => self.table.row_count(),
            Some(visible) => visible.len(),
        }
    }

    fn commit(&self, row: RowIndex) -> Option<CommitView<'_>> {
        match self.visible {
            None => self.table.commit(row),
            Some(visible) => self.table.commit(visible.table_row(row)?),
        }
    }

    fn labels(&self, row: RowIndex) -> &[GitRef] {
        match self.visible {
            None => self.table.labels(row),
            Some(visible) => visible.labels(row),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commit::CommitStore;
    use crate::store::batch::CommitBatchBuilder;

    fn oid(n: u32) -> ObjectId {
        let mut a = [0u8; 20];
        a[..4].copy_from_slice(&n.wrapping_mul(2_654_435_761).to_be_bytes());
        a[19] = 1;
        ObjectId::from_bytes(a)
    }

    /// A table of the commits `history` (commit `n`, its parents), in that order, one batch per
    /// `cut` commits.
    /// Pushes the commits `part` (commit `n`, its parents) into `builder`.
    fn push(builder: &mut CommitBatchBuilder, part: &[(u32, &[u32])]) {
        for (n, parents) in part {
            let parents: Vec<ObjectId> = parents.iter().map(|&p| oid(p)).collect();
            let subject = format!("commit {n}");
            builder.push(CommitView {
                id: oid(*n),
                parents: &parents,
                author_name: "Ada",
                author_email: "ada@example.org",
                author_time: 1_700_000_000 - i64::from(*n),
                author_utc_offset_minutes: 0,
                subject: &subject,
            });
        }
    }

    /// A table of the commits `history`, in that order, in one batch, with `refs`.
    fn table(history: &[(u32, &[u32])], refs: Vec<GitRef>) -> CommitTable {
        let mut t = CommitTable::new();
        let mut builder = CommitBatchBuilder::new();
        push(&mut builder, history);
        t.append(builder.take_batch());
        t.set_refs(refs);
        t
    }

    fn git_ref(kind: RefKind, name: &str, target: u32, checked_out: bool) -> GitRef {
        GitRef {
            kind,
            name: name.into(),
            target: oid(target),
            is_checked_out: checked_out,
        }
    }

    fn local(name: &str, target: u32) -> GitRef {
        git_ref(RefKind::LocalBranch, name, target, false)
    }

    fn remote(name: &str, target: u32) -> GitRef {
        git_ref(RefKind::RemoteBranch, name, target, false)
    }

    fn checked_out(name: &str, target: u32) -> GitRef {
        git_ref(RefKind::LocalBranch, name, target, true)
    }

    fn tag(name: &str, target: u32) -> GitRef {
        git_ref(RefKind::Tag, name, target, false)
    }

    fn hiding(refs: &[&GitRef]) -> HiddenRefs {
        let mut hidden = HiddenRefs::new();
        for r in refs {
            hidden.insert(r);
        }
        hidden
    }

    /// The table rows shown.
    fn shown(index: &VisibleRows) -> Vec<RowIndex> {
        (0..index.len())
            .filter_map(|k| index.table_row(k))
            .collect()
    }

    fn names(labels: &[GitRef]) -> Vec<&str> {
        labels.iter().map(|r| r.name.as_str()).collect()
    }

    /// A feature branch not merged, beside main:
    ///
    /// ```text
    /// row 0  f2  feature
    /// row 1  m1  main
    /// row 2  f1
    /// row 3  b   base
    /// row 4  r   root
    /// ```
    const FORK: &[(u32, &[u32])] = &[(0, &[2]), (1, &[3]), (2, &[3]), (3, &[4]), (4, &[])];

    #[test]
    fn the_rows_of_many_commits_come_from_one_pass_and_skip_hidden_and_missing_ones() {
        let feature = local("feature", 0);
        let t = table(FORK, vec![feature.clone(), checked_out("main", 1)]);
        let wanted: std::collections::HashSet<ObjectId> =
            [oid(0), oid(1), oid(3), oid(77)].into_iter().collect();
        let all = ShownRows::from(&t).rows_of_commits(&wanted);
        assert_eq!(
            all,
            [(0, oid(0)), (1, oid(1)), (3, oid(3))],
            "77 is not loaded"
        );
        let index = VisibleRows::build(&t, &hiding(&[&feature]));
        let shown = ShownRows::new(&t, Some(&index));
        // Hidden: rows 0 (feature) and 2; the shown rows are commits 1, 3, 4.
        assert_eq!(shown.rows_of_commits(&wanted), [(0, oid(1)), (1, oid(3))]);
    }

    #[test]
    fn only_branches_can_be_hidden() {
        let mut hidden = HiddenRefs::new();
        assert!(HiddenRefs::can_hide(&local("main", 1)));
        assert!(HiddenRefs::can_hide(&remote("origin/main", 1)));
        for other in [
            tag("v1", 1),
            git_ref(RefKind::Head, "HEAD", 1, false),
            git_ref(RefKind::Stash, "stash@{0}", 1, false),
        ] {
            assert!(!HiddenRefs::can_hide(&other));
            assert!(!hidden.insert(&other), "{} was hidden", other.name);
        }
        assert!(hidden.is_empty());
    }

    #[test]
    fn a_branch_is_hidden_by_kind_and_name_once() {
        let mut hidden = HiddenRefs::new();
        assert!(hidden.insert(&local("main", 1)));
        assert!(!hidden.insert(&local("main", 7)), "the same branch, moved");
        assert!(
            hidden.insert(&remote("main", 1)),
            "a remote branch of that name is another"
        );
        assert_eq!(hidden.len(), 2);
        assert!(hidden.contains(&local("main", 3)));
        assert!(!hidden.contains(&local("other", 1)));
        assert!(hidden.remove(&local("main", 1)));
        assert!(!hidden.remove(&local("main", 1)));
        assert!(!hidden.contains(&local("main", 1)));
        assert!(hidden.contains(&remote("main", 1)));
        assert!(hidden.clear());
        assert!(!hidden.clear());
        assert!(hidden.is_empty());
    }

    #[test]
    fn solo_hides_every_other_branch_and_shows_the_one() {
        let refs = vec![
            checked_out("main", 0),
            local("feature", 1),
            remote("origin/main", 0),
            remote("origin/feature", 1),
            tag("v1", 2),
        ];
        let mut hidden = hiding(&[&refs[1]]);
        assert!(hidden.solo(&refs, &refs[1]));
        assert!(!hidden.contains(&refs[1]));
        for other in [&refs[0], &refs[2], &refs[3]] {
            assert!(hidden.contains(other), "{} is shown", other.name);
        }
        assert_eq!(hidden.len(), 3);
        assert!(!hidden.solo(&refs, &refs[1]), "solo again changes nothing");
        // A branch made later is shown.
        assert!(!hidden.contains(&local("later", 0)));
    }

    #[test]
    fn solo_of_a_tag_or_a_stash_is_refused_as_hiding_one_is() {
        let refs = vec![
            checked_out("main", 0),
            local("feature", 1),
            tag("v1", 2),
            git_ref(RefKind::Stash, "stash@{0}", 3, false),
            git_ref(RefKind::Head, "HEAD", 0, false),
        ];
        let mut hidden = hiding(&[&refs[1]]);
        let before = hidden.clone();
        for other in &refs[2..] {
            assert!(!hidden.solo(&refs, other), "solo of {}", other.name);
            assert_eq!(hidden, before, "solo of {} changed the set", other.name);
        }
    }

    #[test]
    fn a_hidden_branch_that_was_deleted_drops_out() {
        let mut hidden = hiding(&[&local("gone", 1), &local("kept", 2)]);
        assert!(hidden.retain_listed(&[local("kept", 5), tag("gone", 1)]));
        assert_eq!(hidden.len(), 1);
        assert!(hidden.contains(&local("kept", 5)));
        assert!(!hidden.retain_listed(&[local("kept", 5)]));
    }

    #[test]
    fn forgetting_deleted_branches_is_not_quadratic_in_the_refs() {
        // A solo in a repository of 20,000 branches, then the refs again: every name is looked
        // up among every ref. One pass over each list (sorted) takes milliseconds even in a
        // debug build; a scan of the refs per hidden name takes hundreds of millions of
        // comparisons, seconds.
        let refs: Vec<GitRef> = (0..20_000)
            .map(|k| local(&format!("branch-{k:05}"), k))
            .collect();
        let mut hidden = HiddenRefs::new();
        hidden.solo(&refs, &refs[0]);
        let started = std::time::Instant::now();
        assert!(!hidden.retain_listed(&refs));
        assert!(hidden.retain_listed(&refs[..10_000]));
        let took = started.elapsed();
        assert_eq!(hidden.len(), 9_999);
        assert!(took < std::time::Duration::from_secs(1), "took {took:?}");
    }

    #[test]
    fn hiding_a_branch_removes_only_the_commits_nothing_else_reaches() {
        let feature = local("feature", 0);
        let t = table(FORK, vec![feature.clone(), checked_out("main", 1)]);
        let index = VisibleRows::build(&t, &hiding(&[&feature]));
        assert_eq!(shown(&index), [1, 3, 4]);
        assert_eq!(index.len(), 3);
        assert_eq!(index.decided(), 5);
        assert!(!index.contains(0) && !index.contains(2));
        assert!(index.contains(1) && index.contains(3) && index.contains(4));
        assert_eq!(index.shown_row(3), Some(1));
        assert_eq!(index.shown_row(2), None);
        assert_eq!(index.shown_at_or_after(2), 1);
        assert_eq!(index.shown_at_or_after(5), 3);
    }

    #[test]
    fn a_merged_branch_hidden_keeps_its_commits_that_main_reaches() {
        // row 0  M  main, merges the feature
        // row 1  f1 feature
        // row 2  m1
        // row 3  root
        let history: &[(u32, &[u32])] = &[(0, &[2, 1]), (1, &[3]), (2, &[3]), (3, &[])];
        let feature = local("feature", 1);
        let t = table(history, vec![checked_out("main", 0), feature.clone()]);
        let index = VisibleRows::build(&t, &hiding(&[&feature]));
        assert_eq!(shown(&index), [0, 1, 2, 3]);
    }

    #[test]
    fn a_merge_on_a_hidden_branch_hides_the_side_that_only_it_reaches() {
        // row 0  M  topic, merges side
        // row 1  s1 side, no branch of its own any more
        // row 2  m1 main
        // row 3  root
        let history: &[(u32, &[u32])] = &[(0, &[2, 1]), (1, &[3]), (2, &[3]), (3, &[])];
        let topic = local("topic", 0);
        let t = table(history, vec![checked_out("main", 2), topic.clone()]);
        let index = VisibleRows::build(&t, &hiding(&[&topic]));
        assert_eq!(shown(&index), [2, 3]);
    }

    #[test]
    fn a_tag_keeps_its_commits_alive() {
        let feature = local("feature", 0);
        let t = table(
            FORK,
            vec![feature.clone(), checked_out("main", 1), tag("v1", 2)],
        );
        let index = VisibleRows::build(&t, &hiding(&[&feature]));
        assert_eq!(shown(&index), [1, 2, 3, 4]);
    }

    #[test]
    fn head_keeps_its_commits_alive() {
        // A detached HEAD on the feature's tip.
        let feature = local("feature", 0);
        let t = table(
            FORK,
            vec![
                feature.clone(),
                local("main", 1),
                git_ref(RefKind::Head, "HEAD", 0, false),
            ],
        );
        let index = VisibleRows::build(&t, &hiding(&[&feature]));
        assert_eq!(shown(&index), [0, 1, 2, 3, 4]);
    }

    #[test]
    fn hiding_the_checked_out_branch_keeps_heads_commit_and_drops_its_label() {
        let main = checked_out("main", 1);
        let t = table(FORK, vec![local("feature", 0), main.clone()]);
        let index = VisibleRows::build(&t, &hiding(&[&main]));
        assert_eq!(shown(&index), [0, 1, 2, 3, 4]);
        assert!(index.labels(1).is_empty(), "the hidden branch's label");
        assert_eq!(names(index.labels(0)), ["feature"]);
    }

    #[test]
    fn hiding_everything_leaves_head_and_the_tags() {
        let (feature, main, other) = (
            local("feature", 0),
            checked_out("main", 1),
            remote("o/x", 2),
        );
        let t = table(
            FORK,
            vec![feature.clone(), main.clone(), other.clone(), tag("v0", 3)],
        );
        let index = VisibleRows::build(&t, &hiding(&[&feature, &main, &other]));
        assert_eq!(shown(&index), [1, 3, 4]);
        // With no HEAD among the refs and nothing else, nothing is shown.
        let t = table(FORK, vec![local("feature", 0), local("main", 1)]);
        let index = VisibleRows::build(&t, &hiding(&[&local("feature", 0), &local("main", 1)]));
        assert!(index.is_empty());
        assert_eq!(index.table_row(0), None);
    }

    #[test]
    fn several_hidden_branches_that_share_history_hide_it_together() {
        // row 0  a2  a
        // row 1  b1  b
        // row 2  s   shared by a and b
        // row 3  m   main
        // row 4  root
        let history: &[(u32, &[u32])] = &[(0, &[2]), (1, &[2]), (2, &[3]), (3, &[4]), (4, &[])];
        let (a, b) = (local("a", 0), remote("origin/b", 1));
        let refs = vec![a.clone(), b.clone(), checked_out("main", 3)];
        let t = table(history, refs);
        assert_eq!(shown(&VisibleRows::build(&t, &hiding(&[&a, &b]))), [3, 4]);
        assert_eq!(shown(&VisibleRows::build(&t, &hiding(&[&a]))), [1, 2, 3, 4]);
        assert_eq!(shown(&VisibleRows::build(&t, &hiding(&[&b]))), [0, 2, 3, 4]);
    }

    #[test]
    fn a_branch_on_top_of_a_hidden_branch_keeps_it() {
        // row 0  c1 child, branched from the parent branch
        // row 1  p1 parent
        // row 2  root, main
        let history: &[(u32, &[u32])] = &[(0, &[1]), (1, &[2]), (2, &[])];
        let parent = local("parent", 1);
        let t = table(
            history,
            vec![local("child", 0), parent.clone(), checked_out("main", 2)],
        );
        assert_eq!(
            shown(&VisibleRows::build(&t, &hiding(&[&parent]))),
            [0, 1, 2]
        );
    }

    #[test]
    fn a_stash_keeps_its_commits_alive_and_its_label() {
        // row 0  the stash, made on f1 (its only parent as the store keeps it)
        let history: &[(u32, &[u32])] = &[(9, &[2]), (0, &[2]), (1, &[3]), (2, &[3]), (3, &[])];
        let feature = local("feature", 0);
        let t = table(
            history,
            vec![
                feature.clone(),
                checked_out("main", 1),
                git_ref(RefKind::Stash, "stash@{0}", 9, false),
            ],
        );
        let index = VisibleRows::build(&t, &hiding(&[&feature]));
        assert_eq!(shown(&index), [0, 2, 3, 4]);
        assert_eq!(names(index.labels(0)), ["stash@{0}"]);
    }

    #[test]
    fn a_commit_no_ref_reaches_is_shown_with_its_history() {
        // row 0 is reached by no ref; it reaches f1, which the hidden feature reaches too.
        let history: &[(u32, &[u32])] = &[(7, &[2]), (0, &[2]), (1, &[3]), (2, &[3]), (3, &[])];
        let feature = local("feature", 0);
        let t = table(history, vec![feature.clone(), checked_out("main", 1)]);
        let index = VisibleRows::build(&t, &hiding(&[&feature]));
        assert_eq!(shown(&index), [0, 2, 3, 4]);
    }

    #[test]
    fn labels_follow_the_shown_rows_without_the_hidden_branches() {
        let feature = local("feature", 0);
        let t = table(
            FORK,
            vec![
                feature.clone(),
                remote("origin/feature", 2),
                checked_out("main", 1),
                remote("origin/main", 1),
                tag("v1", 3),
                local("also-hidden", 3),
            ],
        );
        let index = VisibleRows::build(&t, &hiding(&[&feature, &local("also-hidden", 3)]));
        // Shown: f1 is kept by origin/feature.
        assert_eq!(shown(&index), [1, 2, 3, 4]);
        assert_eq!(names(index.labels(0)), ["main", "origin/main"]);
        assert_eq!(names(index.labels(1)), ["origin/feature"]);
        assert_eq!(names(index.labels(2)), ["v1"]);
        assert!(index.labels(3).is_empty());
        assert!(index.labels(4).is_empty());
    }

    #[test]
    fn rows_appended_later_are_decided_where_the_pass_stopped() {
        let feature = local("feature", 0);
        let refs = vec![feature.clone(), checked_out("main", 1), tag("v0", 4)];
        let hidden = hiding(&[&feature]);
        let whole = VisibleRows::build(&table(FORK, refs.clone()), &hidden);
        for cut in 1..FORK.len() {
            // The refs come first; the commits in batches of `cut`, the index made after the
            // first and extended after each of the others.
            let mut t = CommitTable::new();
            t.set_refs(refs.clone());
            let mut builder = CommitBatchBuilder::new();
            let mut index: Option<VisibleRows> = None;
            for part in FORK.chunks(cut) {
                push(&mut builder, part);
                t.append(builder.take_batch());
                match index.as_mut() {
                    None => index = Some(VisibleRows::build(&t, &hidden)),
                    Some(index) => {
                        let before = index.len();
                        let added = index.extend(&t);
                        assert_eq!(added.start, before, "cut {cut}");
                        assert_eq!(added.end, index.len(), "cut {cut}");
                    }
                }
            }
            let mut index = index.expect("built");
            assert_eq!(shown(&index), shown(&whole), "cut {cut}");
            for row in 0..index.len() {
                assert_eq!(
                    names(index.labels(row)),
                    names(whole.labels(row)),
                    "cut {cut}, row {row}"
                );
            }
            assert_eq!(index.extend(&t), index.len()..index.len(), "nothing new");
        }
    }

    #[test]
    fn shown_rows_read_the_table_through_the_index() {
        let feature = local("feature", 0);
        let t = table(FORK, vec![feature.clone(), checked_out("main", 1)]);
        let index = VisibleRows::build(&t, &hiding(&[&feature]));
        let rows = ShownRows::new(&t, Some(&index));
        assert_eq!(rows.row_count(), 3);
        assert_eq!(rows.commit(0).map(|c| c.id), Some(oid(1)));
        assert_eq!(rows.commit(1).map(|c| c.id), Some(oid(3)));
        assert_eq!(rows.commit(3), None);
        assert_eq!(names(rows.labels(0)), ["main"]);
        assert_eq!(rows.table_row(1), Some(3));
        assert_eq!(rows.table_row(3), None);
        assert_eq!(rows.shown_row(3), Some(1));
        assert_eq!(rows.shown_row(0), None);
        assert_eq!(rows.row_of_commit(&oid(4)), Some(2));
        assert_eq!(rows.row_of_commit(&oid(2)), None, "hidden");
        assert_eq!(rows.refs().len(), 2, "every ref, hidden ones too");
        assert_eq!(rows.identity(), (t.id(), index.id()));
    }

    #[test]
    fn with_nothing_hidden_the_shown_rows_are_the_table() {
        let t = table(FORK, vec![local("feature", 0), checked_out("main", 1)]);
        let rows = ShownRows::from(&t);
        assert_eq!(rows.row_count(), 5);
        assert_eq!(rows.commit(2).map(|c| c.id), Some(oid(2)));
        assert_eq!(rows.table_row(4), Some(4));
        assert_eq!(rows.table_row(5), None);
        assert_eq!(rows.shown_row(2), Some(2));
        assert_eq!(rows.row_of_commit(&oid(2)), Some(2));
        assert_eq!(names(rows.labels(0)), ["feature"]);
        assert_eq!(rows.identity(), (t.id(), 0));
    }

    #[test]
    fn the_shown_bits_come_a_word_at_a_time() {
        let feature = local("feature", 0);
        let t = table(FORK, vec![feature.clone(), checked_out("main", 1)]);
        let index = VisibleRows::build(&t, &hiding(&[&feature]));
        // Rows 1, 3, 4 shown; rows past the decided ones count as shown.
        assert_eq!(index.word(0) & 0b11111, 0b11010);
        assert_eq!(index.word(0) >> 5, u64::MAX >> 5);
        assert_eq!(index.word(1), u64::MAX);
    }

    #[test]
    fn a_search_of_the_shown_rows_finds_only_shown_commits() {
        use crate::store::search::CommitSearch;
        let feature = local("feature", 0);
        let t = table(FORK, vec![feature.clone(), checked_out("main", 1)]);
        let index = VisibleRows::build(&t, &hiding(&[&feature]));
        let rows = ShownRows::new(&t, Some(&index));
        let mut search = CommitSearch::new();
        search.set_query("commit");
        // First over the whole table: every row matches.
        while !search.is_caught_up(&t) {
            search.advance(&t, 2);
        }
        assert_eq!(search.match_count(), 5);
        // The shown rows are other rows: the search starts again on them, in table rows.
        assert!(!search.is_caught_up(rows));
        while !search.is_caught_up(rows) {
            search.advance(rows, 2);
        }
        assert_eq!(search.match_count(), 3);
        assert!(!search.is_match(0) && !search.is_match(2), "hidden rows");
        assert!(search.is_match(1) && search.is_match(3) && search.is_match(4));
        assert_eq!(search.next_match(1), Some(3));
        assert_eq!(
            search.prev_match(1),
            Some(4),
            "wrapping past the hidden rows"
        );
        assert_eq!(search.nth_match(1), Some(3));
        assert_eq!(search.ordinal(3), Some(2));
        assert_eq!(search.ordinal(2), None);
        // The time-budgeted slices take the shown rows too.
        let mut timed = CommitSearch::new();
        timed.set_query("commit 2");
        timed.advance_within(rows, std::time::Duration::from_millis(5));
        assert!(timed.is_caught_up(rows));
        assert_eq!(timed.match_count(), 0, "commit 2 is hidden");
    }

    #[test]
    fn an_index_of_the_same_rows_hands_over_its_labels_and_keeps_the_identity() {
        let feature = local("feature", 0);
        let hidden = hiding(&[&feature]);
        let before = table(FORK, vec![feature.clone(), checked_out("main", 1)]);
        let mut index = VisibleRows::build(&before, &hidden);
        let id = index.id();
        // A tag on a shown commit: the same rows, other labels.
        let after = table(
            FORK,
            vec![feature.clone(), checked_out("main", 1), tag("v1", 3)],
        );
        assert!(index.adopt(VisibleRows::build(&after, &hidden)));
        assert_eq!(index.id(), id);
        assert_eq!(shown(&index), [1, 3, 4]);
        assert_eq!(names(index.labels(1)), ["v1"]);
        // A tag on a hidden commit: other rows, nothing handed over.
        let other = table(
            FORK,
            vec![feature.clone(), checked_out("main", 1), tag("v1", 2)],
        );
        assert!(!index.adopt(VisibleRows::build(&other, &hidden)));
        assert_eq!(index.id(), id);
        assert_eq!(shown(&index), [1, 3, 4]);
    }

    #[test]
    fn indexes_tell_themselves_apart() {
        let t = table(FORK, vec![local("feature", 0)]);
        let hidden = hiding(&[&local("feature", 0)]);
        let (a, b) = (
            VisibleRows::build(&t, &hidden),
            VisibleRows::build(&t, &hidden),
        );
        assert!(a.id() != 0 && a.id() != b.id());
        assert_eq!(a.hidden(), &hidden);
    }
}
