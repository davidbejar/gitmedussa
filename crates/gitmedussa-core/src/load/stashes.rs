//! The stashes in a load: where the log's start ids come from, what the load knows about them
//! while the log is read, and how the log's records are changed for them.
//!
//! A stash commit has the commit it was made on as its first parent, then a helper commit for
//! the index and, when untracked files were saved, a second one for them. The stash commit is
//! one row, drawn with the commit it was made on as its only parent. The helpers are not rows:
//! the log is started from the stash commits (so a stash made on a commit no branch reaches
//! still has its row and its base), Git walks the helpers too, and their records are dropped
//! here.
//!
//! No run is needed before the log starts: the start ids are read from the reflog file of
//! `refs/stash` ([`reflog_starts`]), and whether an entry is a stash is decided from the log's own
//! records ([`StashFilter`]). The listing (messages, dates, numbers) runs beside the log.

use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{BuildHasherDefault, Hasher};
use std::path::Path;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use super::record::RawCommit;
use crate::oid::ObjectId;
use crate::stash::Stash;
use crate::work_tree::disk::{open_regular, read_bounded, Bounded};

/// What the reflog file of `refs/stash` says.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Reflog {
    /// There is no such file and no other ref storage: the repository has no stashes.
    Absent,
    /// The stash commits the entries name, each once.
    Starts(Vec<ObjectId>),
    /// It cannot be told from the file (the newer ref storage, a file that is no plain file, too
    /// large or not in the usual shape): the listing run has to say.
    Unreadable,
}

/// The most that is read of the reflog file. A stash entry takes about 200 bytes, so this is
/// room for about 80,000 stashes; a larger file is left to the listing.
pub(super) const REFLOG_CAP: u64 = 16 * 1024 * 1024;

/// Reads the start ids from `logs/refs/stash` in the shared git dir: one `stat` for a repository
/// without stashes.
pub(super) fn reflog_starts(common_dir: &Path) -> Reflog {
    // The newer ref storage keeps its reflogs elsewhere.
    if common_dir.join("reftable").is_dir() {
        return Reflog::Unreadable;
    }
    let path = common_dir.join("logs").join("refs").join("stash");
    match std::fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Reflog::Absent,
        // A plain file only: a link, a folder or anything else is for the listing to say.
        Ok(meta) if meta.is_file() => read_starts(&path),
        _ => Reflog::Unreadable,
    }
}

/// The ids of the reflog file `path`: opened without following a link or blocking, read up to
/// [`REFLOG_CAP`] bytes, every line `<old> <new> <who>...` with two 40-digit ids.
fn read_starts(path: &Path) -> Reflog {
    let Ok(file) = open_regular(path) else {
        return Reflog::Unreadable;
    };
    let Ok(Bounded::Data(bytes)) = read_bounded(file, REFLOG_CAP) else {
        return Reflog::Unreadable;
    };
    let mut seen = HashSet::new();
    let mut starts = Vec::new();
    for line in bytes.split(|&b| b == b'\n').filter(|l| !l.is_empty()) {
        match new_id(line) {
            Some(id) => {
                if seen.insert(id) {
                    starts.push(id);
                }
            }
            None => return Reflog::Unreadable,
        }
    }
    Reflog::Starts(starts)
}

/// The id the reflog line moved the ref to.
fn new_id(line: &[u8]) -> Option<ObjectId> {
    let rest = line.get(41..)?;
    let old = line.get(..40)?;
    let new = rest.get(..40)?;
    if line[40] != b' ' || rest.get(40) != Some(&b' ') {
        return None;
    }
    ObjectId::from_hex_bytes(old).ok()?;
    ObjectId::from_hex_bytes(new).ok()
}

/// How the facts the load waits for stand.
#[derive(Debug)]
enum Slot<T> {
    Pending,
    /// It failed, or the wait for it ran out: it will not come.
    Unknown,
    Known(T),
}

/// The listing of the stashes, as the load keeps it.
#[derive(Debug)]
struct Listing {
    stashes: Vec<Stash>,
    ids: HashSet<ObjectId>,
}

#[derive(Debug)]
struct State {
    refs: Slot<Vec<ObjectId>>,
    listing: Slot<Listing>,
}

/// What the other threads of the load find out, and the log reader asks for when it needs it:
/// where the refs point, and which entries the stash listing confirms. A fact that is not known
/// within the wait, or cannot be known, never hides anything: a commit is then kept as it is.
#[derive(Debug)]
pub(super) struct Facts {
    deadline: Instant,
    state: Mutex<State>,
    ready: Condvar,
}

impl Facts {
    /// Facts that are given up on `wait` from now.
    pub(super) fn new(wait: Duration) -> Facts {
        Facts {
            deadline: Instant::now() + wait,
            state: Mutex::new(State {
                refs: Slot::Pending,
                listing: Slot::Pending,
            }),
            ready: Condvar::new(),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Waits while `pending` says a fact is not there, until the load stops or the wait is over.
    fn wait_while(
        &self,
        pending: fn(&State) -> bool,
        stop: &dyn Fn() -> bool,
    ) -> std::sync::MutexGuard<'_, State> {
        let mut state = self.lock();
        while pending(&state) {
            let now = Instant::now();
            if stop() || now >= self.deadline {
                break;
            }
            let step = (self.deadline - now).min(Duration::from_millis(20));
            state = self
                .ready
                .wait_timeout(state, step)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
        state
    }

    /// The refs are known: `targets` are the commits they point at.
    pub(super) fn publish_refs(&self, mut targets: Vec<ObjectId>) {
        targets.sort_unstable();
        targets.dedup();
        let mut state = self.lock();
        if matches!(state.refs, Slot::Pending) {
            state.refs = Slot::Known(targets);
            self.ready.notify_all();
        }
    }

    /// The refs will not come (a failure, or the load was stopped). Does nothing when they did.
    pub(super) fn refs_unknown(&self) {
        let mut state = self.lock();
        if matches!(state.refs, Slot::Pending) {
            state.refs = Slot::Unknown;
            self.ready.notify_all();
        }
    }

    /// The listing is known.
    pub(super) fn publish_listing(&self, stashes: Vec<Stash>) {
        let ids = stashes.iter().map(|s| s.id).collect();
        let mut state = self.lock();
        if matches!(state.listing, Slot::Pending) {
            state.listing = Slot::Known(Listing { stashes, ids });
            self.ready.notify_all();
        }
    }

    /// The listing will not come. Does nothing when it did.
    pub(super) fn listing_unknown(&self) {
        let mut state = self.lock();
        if matches!(state.listing, Slot::Pending) {
            state.listing = Slot::Unknown;
            self.ready.notify_all();
        }
    }

    /// Whether a ref points at `id`; true when that cannot be told, so that nothing is hidden on a
    /// guess. Waits for the refs while they are not known and `stop` says no.
    pub(super) fn names(&self, id: &ObjectId, stop: &dyn Fn() -> bool) -> bool {
        let state = self.wait_while(|s| matches!(s.refs, Slot::Pending), stop);
        match &state.refs {
            Slot::Known(targets) => targets.binary_search(id).is_ok(),
            _ => true,
        }
    }

    /// Whether the listing has `id`; false when that cannot be told. Waits for the listing while
    /// it is not known and `stop` says no.
    pub(super) fn confirms(&self, id: &ObjectId, stop: &dyn Fn() -> bool) -> bool {
        let state = self.wait_while(|s| matches!(s.listing, Slot::Pending), stop);
        match &state.listing {
            Slot::Known(listing) => listing.ids.contains(id),
            _ => false,
        }
    }

    /// The listing's entries whose commit is in `accepted`, in the listing's order.
    pub(super) fn accepted_list(&self, accepted: &HashSet<ObjectId>) -> Vec<Stash> {
        match &self.lock().listing {
            Slot::Known(listing) => listing
                .stashes
                .iter()
                .filter(|s| accepted.contains(&s.id))
                .cloned()
                .collect(),
            _ => Vec::new(),
        }
    }
}

/// How many records may wait for the helpers of a stash before the stash is given up as no
/// stash. Real helpers come with the stash's own date, so right after it.
pub(super) const HOLD_LIMIT: usize = 1024;

/// A set of ids kept by their first eight bytes (a commit id is already random, so the bytes
/// are the hash). Two ids with the same eight bytes are the same member: the set then says a
/// commit has a child when it does not, which only ever keeps a commit that could have been
/// dropped.
type Prefixes = HashSet<u64, BuildHasherDefault<Identity>>;

#[derive(Default)]
struct Identity(u64);

impl Hasher for Identity {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes.iter().take(8) {
            self.0 = (self.0 << 8) | u64::from(byte);
        }
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = n;
    }
}

/// What the log's records become for the stashes in a load: the stream is checked as it comes.
///
/// See the module documentation of the loader for the rules.
#[derive(Debug, Default)]
pub(super) struct StashFilter {
    starts: Vec<ObjectId>,
    accepted: HashSet<ObjectId>,
    // The rest is the working state of the checks, filled in by the real implementation.
    unseen: HashSet<ObjectId>,
    queue: VecDeque<Held>,
    row_parents: Prefixes,
    helpers: HashMap<ObjectId, Vec<usize>>,
    candidates: Vec<Candidate>,
}

/// A record kept back until the stashes before it are decided.
#[derive(Debug)]
struct Held {
    id: ObjectId,
    parents: Vec<ObjectId>,
    time: i64,
    utc_offset_minutes: i16,
    name: Box<[u8]>,
    email: Box<[u8]>,
    subject: Box<[u8]>,
    candidate: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    /// Its helpers' records have not all come.
    Waiting,
    /// It has the shape of a stash; the listing has not been asked.
    Shaped,
    Accepted,
    Rejected,
}

#[derive(Debug)]
struct Candidate {
    parents: Vec<ObjectId>,
    verdict: Verdict,
    /// Which helpers (the second parent, the third) have come and passed.
    passed: [bool; 2],
}

fn prefix(id: &ObjectId) -> u64 {
    let bytes = id.as_bytes();
    u64::from_le_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ])
}

impl StashFilter {
    pub(super) fn new(starts: &[ObjectId]) -> StashFilter {
        StashFilter {
            starts: starts.to_vec(),
            unseen: starts.iter().copied().collect(),
            ..StashFilter::default()
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.starts.is_empty()
    }

    /// The commits the log is started from.
    pub(super) fn starts(&self) -> &[ObjectId] {
        &self.starts
    }

    /// The stash commits that proved to be stashes: they have the shape, the listing has them,
    /// and their row was let out as a stash row.
    pub(super) fn accepted(&self) -> &HashSet<ObjectId> {
        &self.accepted
    }

    /// How many ids the checks keep for rows' parents now (zero once everything is decided).
    #[cfg(test)]
    pub(super) fn tracked(&self) -> usize {
        self.row_parents.len()
    }

    /// Takes the next record of the log; `emit` is called for each row that is ready, in the
    /// order of the log.
    pub(super) fn feed(
        &mut self,
        commit: &RawCommit<'_>,
        facts: &Facts,
        stop: &dyn Fn() -> bool,
        emit: &mut dyn FnMut(&RawCommit<'_>),
    ) {
        if self.unseen.is_empty() && self.queue.is_empty() {
            return emit(commit);
        }
        let mut candidate = None;
        if self.unseen.remove(&commit.id) && (2..=3).contains(&commit.parents.len()) {
            candidate = Some(self.add_candidate(commit));
        }
        self.check_helper(commit);
        // A stash commit counts for its first parent only (its row's only parent); the others
        // count if it turns out to be no stash (see `reject`).
        let counted = if candidate.is_some() {
            1
        } else {
            commit.parents.len()
        };
        for parent in &commit.parents[..counted] {
            self.row_parents.insert(prefix(parent));
        }
        if self.queue.is_empty() && candidate.is_none() {
            emit(commit);
        } else {
            self.queue.push_back(Held {
                id: commit.id,
                parents: commit.parents.to_vec(),
                time: commit.time,
                utc_offset_minutes: commit.utc_offset_minutes,
                name: commit.name.into(),
                email: commit.email.into(),
                subject: commit.subject.into(),
                candidate,
            });
            self.pump(facts, stop, emit);
            // A stash whose helpers do not come soon is given up, with what waited for it.
            while self.queue.len() > HOLD_LIMIT {
                match self.queue.front().and_then(|held| held.candidate) {
                    Some(idx) if self.candidates[idx].verdict == Verdict::Waiting => {
                        self.reject(idx);
                        self.pump(facts, stop, emit);
                    }
                    _ => break,
                }
            }
        }
        self.clean();
    }

    /// The log ended: what is held is decided and let out.
    pub(super) fn finish(
        &mut self,
        facts: &Facts,
        stop: &dyn Fn() -> bool,
        emit: &mut dyn FnMut(&RawCommit<'_>),
    ) {
        for idx in 0..self.candidates.len() {
            if self.candidates[idx].verdict == Verdict::Waiting {
                self.reject(idx);
            }
        }
        self.pump(facts, stop, emit);
        self.unseen.clear();
        self.clean();
    }

    fn add_candidate(&mut self, commit: &RawCommit<'_>) -> usize {
        let idx = self.candidates.len();
        self.candidates.push(Candidate {
            parents: commit.parents.to_vec(),
            verdict: Verdict::Waiting,
            passed: [false; 2],
        });
        for helper in &commit.parents[1..] {
            let owners = self.helpers.entry(*helper).or_default();
            if !owners.contains(&idx) {
                owners.push(idx);
            }
        }
        idx
    }

    /// The record is a helper of a stash that waits for it: does it have the helper's shape?
    fn check_helper(&mut self, commit: &RawCommit<'_>) {
        let Some(owners) = self.helpers.get(&commit.id) else {
            return;
        };
        for idx in owners.clone() {
            let candidate = &mut self.candidates[idx];
            if candidate.verdict != Verdict::Waiting {
                continue;
            }
            let mut failed = false;
            for slot in 0..candidate.parents.len() - 1 {
                if candidate.parents[slot + 1] != commit.id {
                    continue;
                }
                // The index commit's only parent is the base; the untracked commit has none.
                let shaped = if slot == 0 {
                    commit.parents == [candidate.parents[0]]
                } else {
                    commit.parents.is_empty()
                };
                if shaped {
                    candidate.passed[slot] = true;
                } else {
                    failed = true;
                }
            }
            if failed {
                self.reject(idx);
            } else if candidate.passed[0] && (candidate.parents.len() == 2 || candidate.passed[1]) {
                candidate.verdict = Verdict::Shaped;
            }
        }
    }

    /// The entry is no stash: its helpers are its parents, which are real commits now.
    fn reject(&mut self, idx: usize) {
        let candidate = &mut self.candidates[idx];
        candidate.verdict = Verdict::Rejected;
        for parent in &candidate.parents[1..] {
            self.row_parents.insert(prefix(parent));
        }
    }

    /// Lets out the held records from the front, up to a stash that is still waiting for its
    /// helpers. A stash that has the shape is accepted when the listing has it.
    fn pump(
        &mut self,
        facts: &Facts,
        stop: &dyn Fn() -> bool,
        emit: &mut dyn FnMut(&RawCommit<'_>),
    ) {
        while let Some(front) = self.queue.front() {
            if let Some(idx) = front.candidate {
                match self.candidates[idx].verdict {
                    Verdict::Waiting => break,
                    Verdict::Shaped => {
                        if facts.confirms(&front.id, stop) {
                            self.candidates[idx].verdict = Verdict::Accepted;
                            self.accepted.insert(front.id);
                        } else {
                            self.reject(idx);
                        }
                    }
                    Verdict::Accepted | Verdict::Rejected => {}
                }
            }
            let Some(held) = self.queue.pop_front() else {
                break;
            };
            self.let_out(&held, facts, stop, emit);
        }
    }

    /// One held record becomes a row, or none.
    fn let_out(
        &self,
        held: &Held,
        facts: &Facts,
        stop: &dyn Fn() -> bool,
        emit: &mut dyn FnMut(&RawCommit<'_>),
    ) {
        let mut parents = held.parents.as_slice();
        match held.candidate {
            // A stash is a row of the commit it was made on.
            Some(idx) if self.candidates[idx].verdict == Verdict::Accepted => {
                parents = &held.parents[..1];
            }
            // A helper of a stash is no row unless a ref or a row has it.
            _ if self.is_dropped_helper(&held.id, facts, stop) => return,
            _ => {}
        }
        emit(&RawCommit {
            id: held.id,
            parents,
            time: held.time,
            utc_offset_minutes: held.utc_offset_minutes,
            name: &held.name,
            email: &held.email,
            subject: &held.subject,
        });
    }

    /// Whether `id` is a helper of a stash that nothing in the history needs: no row has it as a
    /// parent and no ref points at it.
    fn is_dropped_helper(&self, id: &ObjectId, facts: &Facts, stop: &dyn Fn() -> bool) -> bool {
        self.helpers.get(id).is_some_and(|owners| {
            owners
                .iter()
                .any(|&idx| self.candidates[idx].verdict == Verdict::Accepted)
        }) && !self.row_parents.contains(&prefix(id))
            && !facts.names(id, stop)
    }

    /// Everything is decided: the working state is let go, and later records pass straight.
    fn clean(&mut self) {
        if self.unseen.is_empty() && self.queue.is_empty() {
            self.unseen = HashSet::new();
            self.row_parents = Prefixes::default();
            self.helpers = HashMap::new();
            self.candidates = Vec::new();
            self.queue = VecDeque::new();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: Duration = Duration::from_secs(30);

    fn id(n: u8) -> ObjectId {
        ObjectId::from_bytes([n; 20])
    }

    /// A stash 2 on base 1 with its index commit 12 (parent 1) and untracked commit 22 (none).
    fn stash(n: u8, untracked: bool) -> Stash {
        Stash {
            id: id(n),
            index: 0,
            message: b"On main: x"[..].into(),
            time: 1,
            branch: None,
            base: id(1),
            index_commit: id(n + 10),
            untracked_commit: untracked.then(|| id(n + 20)),
        }
    }

    /// Facts with the refs and the listing known.
    fn known(listing: &[Stash], refs: &[ObjectId]) -> Facts {
        let facts = Facts::new(LONG);
        facts.publish_refs(refs.to_vec());
        facts.publish_listing(listing.to_vec());
        facts
    }

    /// A row as the filter let it out: the id and the parents.
    #[derive(Debug, PartialEq, Eq, Clone)]
    struct Row {
        id: ObjectId,
        parents: Vec<ObjectId>,
    }

    fn record(n: u8, parents: &[ObjectId]) -> Row {
        Row {
            id: id(n),
            parents: parents.to_vec(),
        }
    }

    fn the_real_stash() -> Vec<Row> {
        vec![
            record(2, &[id(1), id(12), id(22)]),
            record(12, &[id(1)]),
            record(22, &[]),
            record(1, &[]),
        ]
    }

    fn run_filter(
        starts: &[ObjectId],
        facts: &Facts,
        input: &[Row],
    ) -> (Vec<Row>, HashSet<ObjectId>) {
        let mut filter = StashFilter::new(starts);
        let mut out = Vec::new();
        let mut emit = |c: &RawCommit<'_>| {
            out.push(Row {
                id: c.id,
                parents: c.parents.to_vec(),
            })
        };
        for row in input {
            let raw = RawCommit {
                id: row.id,
                parents: &row.parents,
                time: 0,
                utc_offset_minutes: 0,
                name: b"",
                email: b"",
                subject: b"",
            };
            filter.feed(&raw, facts, &|| false, &mut emit);
        }
        filter.finish(facts, &|| false, &mut emit);
        let accepted = filter.accepted().clone();
        (out, accepted)
    }

    #[test]
    fn a_real_stash_is_one_row_of_its_base_and_its_helpers_are_not_rows() {
        let stashes = [stash(2, true)];
        let (out, accepted) = run_filter(&[id(2)], &known(&stashes, &[]), &the_real_stash());
        assert_eq!(out, [record(2, &[id(1)]), record(1, &[])]);
        assert_eq!(accepted, HashSet::from([id(2)]));
    }

    #[test]
    fn a_stash_without_untracked_files_has_one_helper() {
        let stashes = [stash(3, false)];
        let input = [
            record(3, &[id(1), id(13)]),
            record(13, &[id(1)]),
            record(1, &[]),
        ];
        let (out, accepted) = run_filter(&[id(3)], &known(&stashes, &[]), &input);
        assert_eq!(out, [record(3, &[id(1)]), record(1, &[])]);
        assert_eq!(accepted, HashSet::from([id(3)]));
    }

    #[test]
    fn the_rows_held_for_a_stash_come_out_after_it_in_the_order_they_came() {
        let stashes = [stash(2, true)];
        let input = [
            record(50, &[id(1)]),
            record(2, &[id(1), id(12), id(22)]),
            record(51, &[id(1)]),
            record(12, &[id(1)]),
            record(52, &[id(1)]),
            record(22, &[]),
            record(1, &[]),
        ];
        let (out, _) = run_filter(&[id(2)], &known(&stashes, &[]), &input);
        let ids: Vec<ObjectId> = out.iter().map(|r| r.id).collect();
        assert_eq!(ids, [id(50), id(2), id(51), id(52), id(1)]);
        assert_eq!(out[1].parents, [id(1)]);
    }

    #[test]
    fn a_misshaped_index_commit_makes_the_entry_no_stash_and_hides_nothing() {
        let stashes = [stash(2, true)];
        let input = [
            record(2, &[id(1), id(12), id(22)]),
            record(12, &[id(9)]),
            record(22, &[]),
            record(1, &[]),
        ];
        let (out, accepted) = run_filter(&[id(2)], &known(&stashes, &[]), &input);
        assert_eq!(out, input);
        assert!(accepted.is_empty());
    }

    #[test]
    fn an_untracked_commit_with_a_parent_makes_the_entry_no_stash() {
        let stashes = [stash(2, true)];
        let input = [
            record(2, &[id(1), id(12), id(22)]),
            record(12, &[id(1)]),
            record(22, &[id(1)]),
            record(1, &[]),
        ];
        let (out, accepted) = run_filter(&[id(2)], &known(&stashes, &[]), &input);
        assert_eq!(out, input);
        assert!(accepted.is_empty());
    }

    #[test]
    fn a_start_with_other_than_two_or_three_parents_is_a_plain_commit() {
        let stashes = [stash(2, true)];
        for parents in [vec![], vec![id(1)], vec![id(1), id(12), id(22), id(30)]] {
            let input = [record(2, &parents), record(1, &[])];
            let (out, accepted) = run_filter(&[id(2)], &known(&stashes, &[]), &input);
            assert_eq!(out, input);
            assert!(accepted.is_empty());
        }
    }

    #[test]
    fn a_helper_that_a_ref_names_is_still_a_row() {
        let stashes = [stash(2, true)];
        let (out, _) = run_filter(&[id(2)], &known(&stashes, &[id(12)]), &the_real_stash());
        let ids: Vec<ObjectId> = out.iter().map(|r| r.id).collect();
        assert_eq!(ids, [id(2), id(12), id(1)]);
        assert_eq!(out[1].parents, [id(1)]);
    }

    #[test]
    fn a_commit_built_on_a_helper_keeps_it_as_a_row_even_before_the_stash_came() {
        let stashes = [stash(2, true)];
        let mut input = the_real_stash();
        input.insert(0, record(60, &[id(22)]));
        let (out, _) = run_filter(&[id(2)], &known(&stashes, &[]), &input);
        let ids: Vec<ObjectId> = out.iter().map(|r| r.id).collect();
        assert_eq!(ids, [id(60), id(2), id(22), id(1)]);
    }

    #[test]
    fn a_commit_built_on_a_helper_after_the_stash_keeps_it_as_a_row() {
        let stashes = [stash(2, true)];
        let input = [
            record(2, &[id(1), id(12), id(22)]),
            record(61, &[id(12)]),
            record(12, &[id(1)]),
            record(22, &[]),
            record(1, &[]),
        ];
        let (out, _) = run_filter(&[id(2)], &known(&stashes, &[]), &input);
        let ids: Vec<ObjectId> = out.iter().map(|r| r.id).collect();
        assert_eq!(ids, [id(2), id(61), id(12), id(1)]);
    }

    #[test]
    fn a_stash_made_on_a_helper_keeps_that_helper_as_the_stash_rows_parent() {
        // Stash 4 was made with the index commit 12 of stash 2 checked out.
        let mut on_helper = stash(4, false);
        on_helper.base = id(12);
        on_helper.index_commit = id(14);
        let stashes = [stash(2, true), on_helper];
        let input = [
            record(4, &[id(12), id(14)]),
            record(14, &[id(12)]),
            record(2, &[id(1), id(12), id(22)]),
            record(12, &[id(1)]),
            record(22, &[]),
            record(1, &[]),
        ];
        let (out, accepted) = run_filter(&[id(2), id(4)], &known(&stashes, &[]), &input);
        assert_eq!(
            out,
            [
                record(4, &[id(12)]),
                record(2, &[id(1)]),
                record(12, &[id(1)]),
                record(1, &[]),
            ]
        );
        assert_eq!(accepted, HashSet::from([id(2), id(4)]));
    }

    #[test]
    fn a_detached_head_on_a_helper_keeps_it_as_a_row() {
        // HEAD is among the refs the facts know: it names the index commit.
        let stashes = [stash(2, false)];
        let input = [
            record(2, &[id(1), id(12)]),
            record(12, &[id(1)]),
            record(1, &[]),
        ];
        let (out, _) = run_filter(&[id(2)], &known(&stashes, &[id(12)]), &input);
        assert_eq!(out.len(), 3);
        assert_eq!(out[1], record(12, &[id(1)]));
    }

    #[test]
    fn two_stashes_whose_records_interleave_are_both_checked() {
        let mut second = stash(3, false);
        second.index_commit = id(13);
        let stashes = [stash(2, true), second];
        let input = [
            record(3, &[id(1), id(13)]),
            record(2, &[id(1), id(12), id(22)]),
            record(13, &[id(1)]),
            record(12, &[id(1)]),
            record(22, &[]),
            record(1, &[]),
        ];
        let (out, accepted) = run_filter(&[id(2), id(3)], &known(&stashes, &[]), &input);
        assert_eq!(
            out,
            [record(3, &[id(1)]), record(2, &[id(1)]), record(1, &[])]
        );
        assert_eq!(accepted, HashSet::from([id(2), id(3)]));
    }

    #[test]
    fn a_stash_that_waits_too_long_for_its_helpers_is_given_up() {
        let stashes = [stash(2, true)];
        let mut input = vec![record(2, &[id(1), id(12), id(22)])];
        input.extend((0..HOLD_LIMIT as u32 + 500).map(|n| {
            let mut bytes = [200u8; 20];
            bytes[..4].copy_from_slice(&n.to_be_bytes());
            Row {
                id: ObjectId::from_bytes(bytes),
                parents: vec![],
            }
        }));
        input.push(record(12, &[id(1)]));
        let (out, accepted) = run_filter(&[id(2)], &known(&stashes, &[]), &input);
        assert_eq!(out, input);
        assert!(accepted.is_empty());
    }

    #[test]
    fn a_stash_whose_helpers_never_come_is_given_up_when_the_log_ends() {
        let stashes = [stash(2, true)];
        let input = [record(2, &[id(1), id(12), id(22)]), record(1, &[])];
        let (out, accepted) = run_filter(&[id(2)], &known(&stashes, &[]), &input);
        assert_eq!(out, input);
        assert!(accepted.is_empty());
    }

    #[test]
    fn an_entry_the_listing_does_not_have_is_no_stash_and_hides_nothing() {
        let (out, accepted) = run_filter(&[id(2)], &known(&[], &[]), &the_real_stash());
        assert_eq!(out, the_real_stash());
        assert!(accepted.is_empty());
    }

    #[test]
    fn a_listing_that_failed_makes_every_entry_no_stash() {
        let facts = Facts::new(LONG);
        facts.publish_refs(Vec::new());
        facts.listing_unknown();
        let (out, accepted) = run_filter(&[id(2)], &facts, &the_real_stash());
        assert_eq!(out, the_real_stash());
        assert!(accepted.is_empty());
    }

    #[test]
    fn refs_that_are_not_known_in_time_drop_no_helper() {
        let facts = Facts::new(Duration::from_millis(60));
        facts.publish_listing(vec![stash(2, true)]);
        let started = Instant::now();
        let (out, accepted) = run_filter(&[id(2)], &facts, &the_real_stash());
        assert!(started.elapsed() >= Duration::from_millis(50));
        assert!(started.elapsed() < Duration::from_secs(5));
        // The stash is a row of its base; its helpers are kept, as rows with their own parents.
        let ids: Vec<ObjectId> = out.iter().map(|r| r.id).collect();
        assert_eq!(ids, [id(2), id(12), id(22), id(1)]);
        assert_eq!(out[0].parents, [id(1)]);
        assert_eq!(accepted, HashSet::from([id(2)]));
    }

    #[test]
    fn the_wait_for_the_refs_is_one_bound_for_the_whole_load() {
        let facts = Facts::new(Duration::from_millis(80));
        facts.publish_listing(vec![stash(2, true), stash(3, true)]);
        let input = [
            record(2, &[id(1), id(12), id(22)]),
            record(12, &[id(1)]),
            record(22, &[]),
            record(3, &[id(1), id(13), id(23)]),
            record(13, &[id(1)]),
            record(23, &[]),
            record(1, &[]),
        ];
        let started = Instant::now();
        run_filter(&[id(2), id(3)], &facts, &input);
        assert!(started.elapsed() < Duration::from_millis(400));
    }

    #[test]
    fn nothing_is_tracked_once_every_start_is_decided() {
        let stashes = [stash(2, true)];
        let facts = known(&stashes, &[]);
        let mut filter = StashFilter::new(&[id(2)]);
        let mut count = 0;
        let mut emit = |_: &RawCommit<'_>| count += 1;
        let feed = |filter: &mut StashFilter, row: &Row, emit: &mut dyn FnMut(&RawCommit<'_>)| {
            let raw = RawCommit {
                id: row.id,
                parents: &row.parents,
                time: 0,
                utc_offset_minutes: 0,
                name: b"",
                email: b"",
                subject: b"",
            };
            filter.feed(&raw, &facts, &|| false, emit);
        };
        feed(&mut filter, &record(50, &[id(1)]), &mut emit);
        assert!(filter.tracked() > 0, "a start is still to come");
        for row in the_real_stash() {
            feed(&mut filter, &row, &mut emit);
        }
        assert_eq!(filter.tracked(), 0, "every start is decided");
        feed(&mut filter, &record(51, &[id(1)]), &mut emit);
        assert_eq!(filter.tracked(), 0);
        assert_eq!(count, 4);
    }

    #[test]
    fn a_filter_without_starts_lets_everything_through() {
        let input = the_real_stash();
        let (out, accepted) = run_filter(&[], &known(&[], &[]), &input);
        assert_eq!(out, input);
        assert!(accepted.is_empty());
        assert!(StashFilter::new(&[]).is_empty());
    }

    // ---- the facts -------------------------------------------------------------------------

    fn named(ids: &[ObjectId]) -> Facts {
        let facts = Facts::new(LONG);
        facts.publish_refs(ids.to_vec());
        facts
    }

    #[test]
    fn a_ref_listing_is_asked_whether_it_names_a_commit() {
        let facts = named(&[id(5), id(3)]);
        assert!(facts.names(&id(3), &|| panic!("known: nobody waits")));
        assert!(!facts.names(&id(4), &|| panic!("known: nobody waits")));
    }

    #[test]
    fn refs_that_cannot_be_known_name_every_commit() {
        let facts = Facts::new(LONG);
        facts.refs_unknown();
        assert!(facts.names(&id(4), &|| false));
        // Once the refs are known, a late failure changes nothing.
        let facts = named(&[id(5)]);
        facts.refs_unknown();
        assert!(!facts.names(&id(4), &|| false));
    }

    #[test]
    fn a_wait_for_the_refs_ends_when_they_come() {
        let facts = std::sync::Arc::new(Facts::new(LONG));
        let other = std::sync::Arc::clone(&facts);
        let thread = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            other.publish_refs(vec![id(7)]);
        });
        assert!(facts.names(&id(7), &|| false));
        assert!(!facts.names(&id(8), &|| false));
        thread.join().unwrap();
    }

    #[test]
    fn a_wait_for_the_refs_ends_when_the_load_stops() {
        let facts = Facts::new(LONG);
        let started = Instant::now();
        assert!(facts.names(&id(7), &|| true));
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn the_listing_confirms_only_its_own_entries() {
        let facts = known(&[stash(2, true)], &[]);
        assert!(facts.confirms(&id(2), &|| panic!("known")));
        assert!(!facts.confirms(&id(3), &|| panic!("known")));
        let list = facts.accepted_list(&HashSet::from([id(2), id(9)]));
        assert_eq!(list, [stash(2, true)]);
        assert!(facts.accepted_list(&HashSet::new()).is_empty());
    }

    #[test]
    fn a_listing_that_cannot_be_known_confirms_nothing() {
        let facts = Facts::new(Duration::from_millis(40));
        assert!(!facts.confirms(&id(2), &|| false), "ran out of time");
        let facts = Facts::new(LONG);
        facts.listing_unknown();
        assert!(!facts.confirms(&id(2), &|| false));
    }

    #[test]
    fn the_accepted_list_keeps_the_listings_order() {
        let mut second = stash(3, false);
        second.index = 1;
        let facts = known(&[stash(2, true), second.clone()], &[]);
        let list = facts.accepted_list(&HashSet::from([id(3), id(2)]));
        assert_eq!(list, [stash(2, true), second]);
    }

    // ---- the reflog file -------------------------------------------------------------------

    fn temp(label: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "gitmedussa-reflog-{}-{label}-{}",
            std::process::id(),
            std::thread::current()
                .name()
                .unwrap_or("t")
                .replace("::", "-")
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("logs").join("refs")).unwrap();
        dir
    }

    fn line(old: &str, new: &str, message: &str) -> String {
        format!("{old} {new} A <a@b> 1700000000 +0000\t{message}\n")
    }

    const ZERO: &str = "0000000000000000000000000000000000000000";
    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    fn write(dir: &Path, text: &str) {
        std::fs::write(dir.join("logs").join("refs").join("stash"), text).unwrap();
    }

    #[test]
    fn the_start_ids_are_the_second_field_of_each_reflog_line() {
        let dir = temp("two");
        write(
            &dir,
            &(line(ZERO, A, "WIP on main: x") + &line(A, B, "On main: y")),
        );
        let a = ObjectId::from_hex(A).unwrap();
        let b = ObjectId::from_hex(B).unwrap();
        assert_eq!(reflog_starts(&dir), Reflog::Starts(vec![a, b]));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_stash_named_twice_is_one_start() {
        let dir = temp("dup");
        write(
            &dir,
            &(line(ZERO, A, "m") + &line(A, B, "m") + &line(B, A, "m")),
        );
        let Reflog::Starts(starts) = reflog_starts(&dir) else {
            panic!("the file is readable")
        };
        assert_eq!(starts.len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn no_reflog_file_means_no_stashes_and_an_empty_file_no_starts() {
        let dir = temp("none");
        assert_eq!(reflog_starts(&dir), Reflog::Absent);
        write(&dir, "");
        assert_eq!(reflog_starts(&dir), Reflog::Starts(Vec::new()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_newer_ref_storage_is_left_to_the_listing_even_with_a_file() {
        let dir = temp("reftable");
        std::fs::create_dir_all(dir.join("reftable")).unwrap();
        assert_eq!(reflog_starts(&dir), Reflog::Unreadable);
        write(&dir, &line(ZERO, A, "m"));
        assert_eq!(reflog_starts(&dir), Reflog::Unreadable);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_line_that_is_not_in_the_usual_shape_leaves_it_to_the_listing() {
        for text in [
            "garbage\n".to_string(),
            line(ZERO, "bbbb", "m"),
            format!("{ZERO} {}\n", "a".repeat(64)),
            line(ZERO, &"g".repeat(40), "m"),
            line(ZERO, A, "m") + "x\n",
        ] {
            let dir = temp("shape");
            write(&dir, &text);
            assert_eq!(reflog_starts(&dir), Reflog::Unreadable, "{text:?}");
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn a_file_larger_than_the_cap_is_left_to_the_listing() {
        let dir = temp("large");
        let one = line(ZERO, A, "m");
        write(&dir, &one.repeat(REFLOG_CAP as usize / one.len() + 2));
        assert_eq!(reflog_starts(&dir), Reflog::Unreadable);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_folder_where_the_file_should_be_is_left_to_the_listing() {
        let dir = temp("folder");
        std::fs::create_dir(dir.join("logs").join("refs").join("stash")).unwrap();
        assert_eq!(reflog_starts(&dir), Reflog::Unreadable);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_where_the_file_should_be_is_not_followed() {
        let dir = temp("link");
        let real = dir.join("elsewhere");
        std::fs::write(&real, line(ZERO, A, "m")).unwrap();
        std::os::unix::fs::symlink(&real, dir.join("logs").join("refs").join("stash")).unwrap();
        assert_eq!(reflog_starts(&dir), Reflog::Unreadable);
        let _ = std::fs::remove_dir_all(dir);
    }
}
