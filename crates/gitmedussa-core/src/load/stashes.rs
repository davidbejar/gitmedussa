//! The stashes in a load: where the log's start ids come from, what the load knows while the log
//! is read, and how the log's records are changed for them.
//!
//! # The invariant
//!
//! Everything a load without stashes shows is shown by the load with them: the same rows, in the
//! same relative order, with the same parents. A commit is *in the set* when a ref or `HEAD`
//! names it, or a row already read has it as a parent (the log lists every child before its
//! parents). Hiding a commit and changing a row's parents happen only to a commit that is not in
//! the set, and only when the refs are known to be the tips the log walks.
//!
//! # Where the stashes come from
//!
//! A stash commit has the commit it was made on as its first parent, then a helper commit for
//! the index and, when untracked files were saved, a second one for them. The stash commit is
//! one row, drawn with the commit it was made on as its only parent. The helpers are not rows.
//! No stash is reachable from a branch, so the log is started from the stash commits too.
//!
//! The ids, the numbers (`stash@{n}`) and the messages come from the reflog file of `refs/stash`
//! ([`reflog_entries`]): one line per entry, the second id the stash commit, the text after the
//! tab its message, its position from the end its number. The date, the base and the helpers
//! come from the log's own records. No `git` run is made for any of it in a repository of the
//! files format, before the history or beside it. A file that is not a plain file in plain
//! folders (a link, a pipe, a device, a folder, or one that is too large) has no stashes in the
//! load, and is never handed to Git. A line Git cannot read is skipped and not counted, as Git
//! skips it, so the numbers are the ones `git stash list` shows.
//!
//! A repository in the reftable format has no such file. Where the common dir holds an entry
//! named `reftable` ([`may_be_reftable`]), Git says whether it is that format, and then lists
//! the stashes itself ([`listing_entries`]), after the history run has started. Either way the
//! list only names extra starts: it takes no part in deciding what is hidden.
//!
//! # Which entry is a stash
//!
//! Decided as the records come ([`StashFilter`]), and only once the refs are known ([`Facts`]):
//!
//! 1. A start whose own commit is in the set (a ref names it, or a row has it as a parent) is no
//!    stash: it is an ordinary row with all its parents, and nothing is hidden for it.
//! 2. A start with two or three parents is a stash when the record of its second parent has the
//!    first parent as its only parent, and the record of its third parent, if there is one, has
//!    no parent.
//! 3. A helper is hidden only if its stash is accepted, the helper is not in the set, and no row
//!    but its stash has it as a parent.
//! 4. The refs must be the tips the log walks. When they come after the wait, fail, or hold an
//!    entry that is no commit (a tag of a tag on Git 2.31), nothing is hidden or rewritten, and
//!    that is final for the load: no entry is accepted later.
//!
//! 5. A start that is no stash is an ordinary row with all its parents, whatever names it. The
//!    only commits a load leaves out are the helpers of accepted stashes (and, when a log run
//!    died after rows were sent, the rows the next run does not send again because they were
//!    sent). So a planted or damaged record line can show history that no ref reaches, and a
//!    parent of such a row that is missing stays an open line (see below).
//!
//! The rows are never moved by the filter: they come in the order of a `git log --date-order`
//! started from the same starts and left out some. That order is not the order of a load without
//! the stashes: a stash dated before its base (a clock that was ahead) makes Git itself put
//! unrelated commits in another order, because the base must wait for its new child.

use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{BuildHasherDefault, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use super::record::RawCommit;
use crate::oid::ObjectId;
use crate::stash::{Stash, branch_of, stash_number};
use crate::work_tree::disk::{Bounded, open_regular, read_bounded};

/// One entry of the stash reflog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Entry {
    /// The stash commit.
    pub(super) id: ObjectId,
    /// The `n` of `stash@{n}`: 0 is the last line of the file.
    pub(super) number: usize,
    /// The reflog message (the text after the tab), as `git stash list` shows it.
    pub(super) message: Box<[u8]>,
}

/// The most that is read of the reflog file. A stash entry takes about 200 bytes, so this is
/// room for about 80,000 stashes; a larger file has no stashes in the load.
pub(super) const REFLOG_CAP: u64 = 16 * 1024 * 1024;

/// The entries of `logs/refs/stash` in the shared git dir, oldest first. Empty when there are
/// none, and when they cannot be read plainly (see the module documentation). One `stat` per
/// folder on the way for a repository without stashes.
pub(super) fn reflog_entries(common_dir: &Path) -> Vec<Entry> {
    let Some(path) = plain_reflog(common_dir) else {
        return Vec::new();
    };
    let Ok(file) = open_regular(&path) else {
        return Vec::new();
    };
    match read_bounded(file, REFLOG_CAP) {
        Ok(Bounded::Data(bytes)) => parse_entries(&bytes),
        _ => Vec::new(),
    }
}

/// Whether the repository may be in the reftable format, which keeps its reflogs in its own
/// tables, not in files: its common dir holds an entry named `reftable`. Only Git can say
/// whether it is (`Run::RefFormat`); the repository controls this name.
pub(super) fn may_be_reftable(common_dir: &Path) -> bool {
    std::fs::symlink_metadata(common_dir.join("reftable")).is_ok()
}

/// Whether the answer of `Run::RefFormat` is the reftable format. Git before 2.45 prints the
/// option back, and it can only open repositories of the files format.
pub(super) fn says_reftable(out: &[u8]) -> bool {
    out.trim_ascii() == b"reftable"
}

/// The path of the reflog file, when it and every folder on the way are what they should be:
/// plain folders (not links) and a plain file (not a link, a pipe or a folder).
fn plain_reflog(common_dir: &Path) -> Option<PathBuf> {
    let mut path = common_dir.to_path_buf();
    for folder in ["logs", "refs"] {
        path.push(folder);
        // `symlink_metadata` does not follow a link, so a link is no folder here.
        if !std::fs::symlink_metadata(&path).ok()?.file_type().is_dir() {
            return None;
        }
    }
    path.push("stash");
    std::fs::symlink_metadata(&path)
        .ok()?
        .file_type()
        .is_file()
        .then_some(path)
}

/// The entries of a reflog file, read as Git's files backend reads them (`show_one_reflog_ent`
/// in `refs/files-backend.c`, the same in Git 2.31.0 and 2.56.1): a line Git cannot read is
/// skipped and not counted, so the others keep the numbers `git stash list` gives them. A last
/// line without its line feed (a write cut short) is one of them.
fn parse_entries(bytes: &[u8]) -> Vec<Entry> {
    let read: Vec<(ObjectId, &[u8])> = bytes
        .split_inclusive(|&b| b == b'\n')
        .filter(|line| line.ends_with(b"\n"))
        .filter_map(read_line)
        .collect();
    let count = read.len();
    read.into_iter()
        .enumerate()
        .map(|(position, (id, message))| Entry {
            id,
            number: count - 1 - position,
            message: message.strip_suffix(b"\r").unwrap_or(message).into(),
        })
        .collect()
}

/// One line with its line feed, as Git reads it: `<old> SP <new> SP <who> <address>> SP <time>
/// SP <zone>`, then a tab and the message. The new id and the message, or `None` for a line Git
/// skips. Git works on a C string, so a NUL ends the line where it looks for the end of the
/// address and where it takes the message.
fn read_line(whole: &[u8]) -> Option<(ObjectId, &[u8])> {
    let line = &whole[..whole.len() - 1];
    ObjectId::from_hex_bytes(line.get(..40)?).ok()?;
    let new = ObjectId::from_hex_bytes(line.get(41..81)?).ok()?;
    if line[40] != b' ' || line.get(81) != Some(&b' ') {
        return None;
    }
    // The first `>` (`strchr`), followed by a space.
    let rest = &line[82..];
    let before_nul = rest.split(|&b| b == 0).next().unwrap_or(rest);
    let mut at = 82 + before_nul.iter().position(|&b| b == b'>')? + 1;
    if line.get(at) != Some(&b' ') {
        return None;
    }
    at += 1;
    // The time as `strtoumax` reads it: blanks, a sign, digits. No digit, or a value of zero,
    // is no time.
    while line
        .get(at)
        .is_some_and(|&b| matches!(b, b' ' | b'\t' | 0x0b | 0x0c | b'\r'))
    {
        at += 1;
    }
    if matches!(line.get(at), Some(b'+' | b'-')) {
        at += 1;
    }
    let digits = line[at..].iter().take_while(|b| b.is_ascii_digit()).count();
    if line[at..at + digits].iter().all(|&b| b == b'0') {
        return None;
    }
    at += digits;
    // A space, a sign and four digits.
    let zone = line.get(at..at + 6)?;
    if zone[0] != b' '
        || !matches!(zone[1], b'+' | b'-')
        || !zone[2..].iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    at += 6;
    // After a tab the message; without one, the rest of the line. Git keeps it up to a NUL, with
    // the line feed, and shows it without its last byte (`get_reflog_message` in
    // `reflog-walk.c`): the line feed, or the byte before a NUL.
    let message = match line.get(at) {
        Some(b'\t') => &whole[at + 1..],
        _ => &whole[at..],
    };
    let message = message.split(|&b| b == 0).next().unwrap_or(message);
    Some((new, &message[..message.len().saturating_sub(1)]))
}

/// The entries of Git's stash list (`Run::Stashes`, newest first), oldest first as the reflog
/// file has them: every entry, whatever its parents, its number from `%gd`, its message from
/// `%gs` without a CR at its end. `None` for output of another shape.
pub(super) fn listing_entries(out: &[u8]) -> Option<Vec<Entry>> {
    if out.is_empty() {
        return Some(Vec::new());
    }
    let fields: Vec<&[u8]> = out.split(|&b| b == 0).collect();
    // Each field ends with a NUL, so the last piece is empty.
    let (last, fields) = fields.split_last()?;
    if !last.is_empty() || fields.len() % 5 != 0 {
        return None;
    }
    let mut entries = Vec::with_capacity(fields.len() / 5);
    for entry in fields.as_chunks::<5>().0 {
        let message = entry[4];
        entries.push(Entry {
            id: ObjectId::from_hex_bytes(entry[0]).ok()?,
            number: stash_number(entry[3])?,
            message: message.strip_suffix(b"\r").unwrap_or(message).into(),
        });
    }
    entries.reverse();
    Some(entries)
}

/// The most that is read of Git's stash list (`Run::Stashes`): an entry takes about 250 bytes,
/// so this is room for about 60,000 stashes; a longer list has no stashes in the load.
pub(super) const LISTING_CAP: u64 = 16 * 1024 * 1024;

/// How the refs stand.
#[derive(Debug)]
enum Refs {
    Pending,
    /// They failed, came late, or are not all commits: nothing is hidden on their account, and
    /// that is final.
    Unusable,
    /// The commits they point at, sorted.
    Known(Vec<ObjectId>),
}

/// What the refs listing found out, and the log reader asks for when it needs it. Whether the
/// refs can be used is decided once: refs that come after the wait, fail, or leave an entry that
/// cannot be resolved to a commit make every decision of the load "nothing is hidden".
#[derive(Debug)]
pub(super) struct Facts {
    /// When the wait is over; `None` while it has not started (see [`Facts::waiting_later`]).
    deadline: Mutex<Option<Instant>>,
    state: Mutex<Refs>,
    ready: Condvar,
}

impl Facts {
    /// Facts that are given up on `wait` from now.
    pub(super) fn new(wait: Duration) -> Facts {
        Facts {
            deadline: Mutex::new(Some(Instant::now() + wait)),
            state: Mutex::new(Refs::Pending),
            ready: Condvar::new(),
        }
    }

    /// Facts whose wait starts later, with [`Facts::start_wait`]: refs that come before are in
    /// time. For a log that reads no row until its starts are known.
    pub(super) fn waiting_later() -> Facts {
        Facts {
            deadline: Mutex::new(None),
            state: Mutex::new(Refs::Pending),
            ready: Condvar::new(),
        }
    }

    /// Starts the wait, `wait` from now, unless it has started.
    pub(super) fn start_wait(&self, wait: Duration) {
        self.deadline_lock()
            .get_or_insert_with(|| Instant::now() + wait);
    }

    fn deadline_lock(&self) -> std::sync::MutexGuard<'_, Option<Instant>> {
        self.deadline.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Whether the wait is over at `now`.
    fn over(&self, now: Instant) -> bool {
        self.deadline_lock().is_some_and(|deadline| now >= deadline)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Refs> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The refs are known: `tips` are the commits the log walks from, and `complete` is false
    /// when some entry could not be resolved to a commit. Refs that come after the wait are
    /// unusable, whether or not anyone waited for them.
    pub(super) fn publish_refs(&self, mut tips: Vec<ObjectId>, complete: bool) {
        let mut state = self.lock();
        if matches!(*state, Refs::Pending) {
            *state = if complete && !self.over(Instant::now()) {
                tips.sort_unstable();
                tips.dedup();
                Refs::Known(tips)
            } else {
                Refs::Unusable
            };
            self.ready.notify_all();
        }
    }

    /// The refs will not come (a failure, or the load was stopped). Does nothing when they did.
    pub(super) fn refs_unknown(&self) {
        let mut state = self.lock();
        if matches!(*state, Refs::Pending) {
            *state = Refs::Unusable;
            self.ready.notify_all();
        }
    }

    /// Whether the refs can be used. Waits for them while they are not known, until the load
    /// stops or the wait is over; past it they are unusable for good.
    pub(super) fn usable(&self, stop: &dyn Fn() -> bool) -> bool {
        let mut state = self.lock();
        while matches!(*state, Refs::Pending) {
            let now = Instant::now();
            if stop() || self.over(now) {
                *state = Refs::Unusable;
                self.ready.notify_all();
                break;
            }
            let left = self.deadline_lock().map_or(Duration::MAX, |d| d - now);
            let step = left.min(Duration::from_millis(20));
            state = self
                .ready
                .wait_timeout(state, step)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
        matches!(*state, Refs::Known(_))
    }

    /// Whether a ref points at `id`; true when the refs cannot be used, so that nothing is hidden
    /// on a guess. Does not wait.
    pub(super) fn names(&self, id: &ObjectId) -> bool {
        match &*self.lock() {
            Refs::Known(tips) => tips.binary_search(id).is_ok(),
            _ => true,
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

/// A set of whole ids, hashed by their first bytes: what a load that has starts keeps of the rows
/// it sent, so that a run that goes on where another died sends none twice. Whole ids, not
/// prefixes: a collision there would hide a row.
pub(super) type Ids = HashSet<ObjectId, BuildHasherDefault<Identity>>;

#[derive(Default)]
pub(super) struct Identity(u64);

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
/// See the module documentation for the rules.
#[derive(Debug, Default)]
pub(super) struct StashFilter {
    entries: Vec<Entry>,
    starts: Vec<ObjectId>,
    by_id: HashMap<ObjectId, Vec<usize>>,
    /// The entries that proved to be stashes, newest first.
    stashes: Vec<Stash>,
    // The rest is the working state of the checks.
    unseen: HashSet<ObjectId>,
    queue: VecDeque<Held>,
    row_parents: Prefixes,
    helpers: HashMap<ObjectId, Vec<usize>>,
    candidates: Vec<Candidate>,
    /// A stash had the shape, and the refs that would say whether it is one could not be used.
    unresolved: bool,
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
    /// It has the shape of a stash; the refs have not been asked.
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
    pub(super) fn new(entries: Vec<Entry>) -> StashFilter {
        let mut filter = StashFilter::default();
        for (position, entry) in entries.iter().enumerate() {
            let owners = filter.by_id.entry(entry.id).or_default();
            if owners.is_empty() {
                filter.starts.push(entry.id);
            }
            owners.push(position);
        }
        filter.unseen = filter.starts.iter().copied().collect();
        filter.entries = entries;
        filter
    }

    /// What is left of the filter when the stashes are given up in a load that has sent rows: no
    /// entries, no checks, and the stashes that were accepted, whose rows were sent.
    pub(super) fn given_up(&self) -> StashFilter {
        StashFilter {
            stashes: self.stashes.clone(),
            unresolved: true,
            ..StashFilter::default()
        }
    }

    /// The same entries, checked again from the first record.
    pub(super) fn restarted(&self) -> StashFilter {
        StashFilter::new(self.entries.clone())
    }

    pub(super) fn is_empty(&self) -> bool {
        self.starts.is_empty()
    }

    /// The commits the log is started from.
    pub(super) fn starts(&self) -> &[ObjectId] {
        &self.starts
    }

    /// True when a decision was refused for want of usable refs: some entry had the shape of a
    /// stash, and nothing was hidden or rewritten for it because the refs were late, failed or
    /// could not be resolved. Everything else a filter decides depends on the repository alone.
    pub(super) fn unresolved(&self) -> bool {
        self.unresolved
    }

    /// How many entries proved to be stashes.
    pub(super) fn accepted_len(&self) -> usize {
        self.stashes.len()
    }

    /// The entries that proved to be stashes, newest first.
    pub(super) fn stashes(&self) -> Vec<Stash> {
        // Sorted when announced, not as each one is accepted: that would be a sort per stash.
        let mut stashes = self.stashes.clone();
        stashes.sort_by_key(|stash| stash.index);
        stashes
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
        // The record may be a helper of a stash that waits for it, and that stash may turn out to
        // be no stash: its helpers are then its parents, rows' parents, and in the set. So this
        // comes before the decision whether the record is a stash itself.
        self.check_helper(commit);
        let mut candidate = None;
        // A row has this commit as a parent: it is in the set, so it is no stash.
        if self.unseen.remove(&commit.id)
            && (2..=3).contains(&commit.parents.len())
            && !self.row_parents.contains(&prefix(&commit.id))
        {
            candidate = Some(self.add_candidate(commit));
        }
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

    /// The commit is a stash: one for each entry that names it.
    fn accept(&mut self, idx: usize, id: ObjectId, time: i64) {
        self.candidates[idx].verdict = Verdict::Accepted;
        let parents = &self.candidates[idx].parents;
        for &position in &self.by_id[&id] {
            let entry = &self.entries[position];
            self.stashes.push(Stash {
                id,
                index: entry.number,
                message: entry.message.clone(),
                time,
                branch: branch_of(&entry.message).map(Into::into),
                base: parents[0],
                index_commit: parents[1],
                untracked_commit: parents.get(2).copied(),
            });
        }
    }

    /// Lets out the held records from the front, up to a stash that is still waiting for its
    /// helpers. A stash that has the shape is accepted when the refs can be used and none names
    /// it.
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
                        let (id, time) = (front.id, front.time);
                        let usable = facts.usable(stop);
                        self.unresolved |= !usable;
                        if usable && !facts.names(&id) && !self.row_parents.contains(&prefix(&id)) {
                            self.accept(idx, id, time);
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
            self.let_out(&held, facts, emit);
        }
    }

    /// One held record becomes a row, or none.
    fn let_out(&self, held: &Held, facts: &Facts, emit: &mut dyn FnMut(&RawCommit<'_>)) {
        let mut parents = held.parents.as_slice();
        match held.candidate {
            // A stash is a row of the commit it was made on.
            Some(idx) if self.candidates[idx].verdict == Verdict::Accepted => {
                parents = &held.parents[..1];
            }
            // A helper of a stash is no row unless a ref or a row has it.
            _ if self.is_dropped_helper(&held.id, facts) => return,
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
    fn is_dropped_helper(&self, id: &ObjectId, facts: &Facts) -> bool {
        self.helpers.get(id).is_some_and(|owners| {
            owners
                .iter()
                .any(|&idx| self.candidates[idx].verdict == Verdict::Accepted)
        }) && !self.row_parents.contains(&prefix(id))
            && !facts.names(id)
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

    /// The reflog entry of stash commit `n`: the number `number`, the message "On main: x".
    fn entry(n: u8, number: usize) -> Entry {
        Entry {
            id: id(n),
            number,
            message: b"On main: x"[..].into(),
        }
    }

    /// Facts whose refs are known: `targets` are what they point at.
    fn known(targets: &[ObjectId]) -> Facts {
        let facts = Facts::new(LONG);
        facts.publish_refs(targets.to_vec(), true);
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

    fn raw(row: &Row, time: i64) -> RawCommit<'_> {
        RawCommit {
            id: row.id,
            parents: &row.parents,
            time,
            utc_offset_minutes: 0,
            name: b"",
            email: b"",
            subject: b"",
        }
    }

    /// Stash 2 on base 1, its index commit 12 (parent 1) and untracked commit 22 (none).
    fn the_real_stash() -> Vec<Row> {
        vec![
            record(2, &[id(1), id(12), id(22)]),
            record(12, &[id(1)]),
            record(22, &[]),
            record(1, &[]),
        ]
    }

    struct Outcome {
        rows: Vec<Row>,
        /// How many rows were out before the log ended.
        before_finish: usize,
        stashes: Vec<Stash>,
    }

    fn run_filter(entries: Vec<Entry>, facts: &Facts, input: &[Row]) -> Outcome {
        let mut filter = StashFilter::new(entries);
        let rows = std::cell::RefCell::new(Vec::new());
        let mut emit = |c: &RawCommit<'_>| {
            rows.borrow_mut().push(Row {
                id: c.id,
                parents: c.parents.to_vec(),
            })
        };
        for row in input {
            filter.feed(&raw(row, 7), facts, &|| false, &mut emit);
        }
        let before_finish = rows.borrow().len();
        filter.finish(facts, &|| false, &mut emit);
        Outcome {
            rows: rows.take(),
            before_finish,
            stashes: filter.stashes(),
        }
    }

    fn ids(rows: &[Row]) -> Vec<ObjectId> {
        rows.iter().map(|r| r.id).collect()
    }

    #[test]
    fn a_real_stash_is_one_row_of_its_base_and_its_helpers_are_not_rows() {
        let out = run_filter(vec![entry(2, 0)], &known(&[]), &the_real_stash());
        assert_eq!(out.rows, [record(2, &[id(1)]), record(1, &[])]);
        assert_eq!(out.stashes.len(), 1);
        let stash = &out.stashes[0];
        assert_eq!((stash.id, stash.index, stash.time), (id(2), 0, 7));
        assert_eq!(&*stash.message, b"On main: x");
        assert_eq!(stash.branch.as_deref(), Some(&b"main"[..]));
        assert_eq!(
            (stash.base, stash.index_commit, stash.untracked_commit),
            (id(1), id(12), Some(id(22)))
        );
    }

    #[test]
    fn a_stash_without_untracked_files_has_one_helper() {
        let input = [
            record(3, &[id(1), id(13)]),
            record(13, &[id(1)]),
            record(1, &[]),
        ];
        let out = run_filter(vec![entry(3, 0)], &known(&[]), &input);
        assert_eq!(out.rows, [record(3, &[id(1)]), record(1, &[])]);
        assert_eq!(out.stashes[0].untracked_commit, None);
    }

    #[test]
    fn the_rows_held_for_a_stash_come_out_after_it_in_the_order_they_came() {
        let input = [
            record(50, &[id(1)]),
            record(2, &[id(1), id(12), id(22)]),
            record(51, &[id(1)]),
            record(12, &[id(1)]),
            record(52, &[id(1)]),
            record(22, &[]),
            record(1, &[]),
        ];
        let out = run_filter(vec![entry(2, 0)], &known(&[]), &input);
        assert_eq!(ids(&out.rows), [id(50), id(2), id(51), id(52), id(1)]);
        assert_eq!(out.rows[1].parents, [id(1)]);
    }

    #[test]
    fn a_misshaped_index_commit_makes_the_entry_no_stash_and_hides_nothing() {
        let input = [
            record(2, &[id(1), id(12), id(22)]),
            record(12, &[id(9)]),
            record(22, &[]),
            record(1, &[]),
        ];
        let out = run_filter(vec![entry(2, 0)], &known(&[]), &input);
        assert_eq!(out.rows, input);
        assert!(out.stashes.is_empty());
    }

    #[test]
    fn an_untracked_commit_with_a_parent_makes_the_entry_no_stash() {
        let input = [
            record(2, &[id(1), id(12), id(22)]),
            record(12, &[id(1)]),
            record(22, &[id(1)]),
            record(1, &[]),
        ];
        let out = run_filter(vec![entry(2, 0)], &known(&[]), &input);
        assert_eq!(out.rows, input);
        assert!(out.stashes.is_empty());
    }

    /// A start that is no stash by its parents is an ordinary row, whatever names it: the only
    /// commits a load leaves out are the helpers of accepted stashes.
    #[test]
    fn a_start_with_other_than_two_or_three_parents_is_a_plain_commit() {
        for parents in [vec![], vec![id(1)], vec![id(1), id(12), id(22), id(30)]] {
            let input = [record(2, &parents), record(1, &[])];
            let out = run_filter(vec![entry(2, 0)], &known(&[]), &input);
            assert_eq!(out.rows, input);
            assert!(out.stashes.is_empty());
        }
    }

    #[test]
    fn a_helper_that_a_ref_names_is_still_a_row() {
        let out = run_filter(vec![entry(2, 0)], &known(&[id(12)]), &the_real_stash());
        assert_eq!(ids(&out.rows), [id(2), id(12), id(1)]);
        assert_eq!(out.rows[1].parents, [id(1)]);
        assert_eq!(out.stashes.len(), 1);
    }

    #[test]
    fn a_commit_built_on_a_helper_keeps_it_as_a_row_before_or_after_the_stash() {
        let mut before = the_real_stash();
        before.insert(0, record(60, &[id(22)]));
        let out = run_filter(vec![entry(2, 0)], &known(&[]), &before);
        assert_eq!(ids(&out.rows), [id(60), id(2), id(22), id(1)]);

        let after = [
            record(2, &[id(1), id(12), id(22)]),
            record(61, &[id(12)]),
            record(12, &[id(1)]),
            record(22, &[]),
            record(1, &[]),
        ];
        let out = run_filter(vec![entry(2, 0)], &known(&[]), &after);
        assert_eq!(ids(&out.rows), [id(2), id(61), id(12), id(1)]);
    }

    #[test]
    fn a_stash_made_on_a_helper_keeps_that_helper_as_the_stash_rows_parent() {
        // Stash 4 was made with the index commit 12 of stash 2 checked out.
        let input = [
            record(4, &[id(12), id(14)]),
            record(14, &[id(12)]),
            record(2, &[id(1), id(12), id(22)]),
            record(12, &[id(1)]),
            record(22, &[]),
            record(1, &[]),
        ];
        let out = run_filter(vec![entry(2, 1), entry(4, 0)], &known(&[]), &input);
        assert_eq!(
            out.rows,
            [
                record(4, &[id(12)]),
                record(2, &[id(1)]),
                record(12, &[id(1)]),
                record(1, &[]),
            ]
        );
        assert_eq!(out.stashes.len(), 2);
        assert_eq!(out.stashes[0].index, 0, "newest first");
    }

    #[test]
    fn a_detached_head_on_a_helper_keeps_it_as_a_row() {
        // HEAD is among the refs the facts know: it names the index commit.
        let input = [
            record(2, &[id(1), id(12)]),
            record(12, &[id(1)]),
            record(1, &[]),
        ];
        let out = run_filter(vec![entry(2, 0)], &known(&[id(12)]), &input);
        assert_eq!(out.rows.len(), 3);
        assert_eq!(out.rows[1], record(12, &[id(1)]));
    }

    #[test]
    fn two_stashes_whose_records_interleave_are_both_checked() {
        let input = [
            record(3, &[id(1), id(13)]),
            record(2, &[id(1), id(12), id(22)]),
            record(13, &[id(1)]),
            record(12, &[id(1)]),
            record(22, &[]),
            record(1, &[]),
        ];
        let out = run_filter(vec![entry(2, 1), entry(3, 0)], &known(&[]), &input);
        assert_eq!(
            out.rows,
            [record(3, &[id(1)]), record(2, &[id(1)]), record(1, &[])]
        );
        let numbers: Vec<usize> = out.stashes.iter().map(|s| s.index).collect();
        assert_eq!(numbers, [0, 1]);
    }

    #[test]
    fn a_stash_that_waits_too_long_for_its_helpers_is_given_up_before_the_log_ends() {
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
        let out = run_filter(vec![entry(2, 0)], &known(&[]), &input);
        assert_eq!(out.rows, input);
        assert!(out.stashes.is_empty());
        // The records came out because of the limit, not because the log ended.
        assert!(
            out.before_finish > HOLD_LIMIT / 2,
            "only {} rows were out before the end",
            out.before_finish
        );
    }

    #[test]
    fn a_stash_whose_helpers_never_come_is_given_up_when_the_log_ends() {
        let input = [record(2, &[id(1), id(12), id(22)]), record(1, &[])];
        let out = run_filter(vec![entry(2, 0)], &known(&[]), &input);
        assert_eq!(out.rows, input);
        assert!(out.stashes.is_empty());
        assert_eq!(out.before_finish, 0, "held until the end");
    }

    #[test]
    fn an_entry_that_a_ref_names_is_an_ordinary_row_with_all_its_parents() {
        // A merge on main named by main, and by the reflog: its merged commit is not hidden.
        let input = [
            record(2, &[id(1), id(12)]),
            record(12, &[id(1)]),
            record(1, &[]),
        ];
        let out = run_filter(vec![entry(2, 0)], &known(&[id(2)]), &input);
        assert_eq!(out.rows, input);
        assert!(out.stashes.is_empty());
    }

    #[test]
    fn an_entry_that_a_row_has_as_a_parent_is_an_ordinary_row_with_all_its_parents() {
        // The merge is below a later commit on main, and the branch it merged was deleted.
        let input = [
            record(70, &[id(2)]),
            record(2, &[id(1), id(12)]),
            record(12, &[id(1)]),
            record(1, &[]),
        ];
        let out = run_filter(vec![entry(2, 0)], &known(&[id(70)]), &input);
        assert_eq!(out.rows, input);
        assert!(out.stashes.is_empty());
    }

    #[test]
    fn refs_that_are_not_known_in_time_hide_and_rewrite_nothing() {
        // Taken before the facts, whose wait starts at once: a stall between the two would
        // otherwise make the wait look shorter than it was.
        let started = Instant::now();
        let facts = Facts::new(Duration::from_millis(60));
        let out = run_filter(vec![entry(2, 0)], &facts, &the_real_stash());
        assert!(started.elapsed() >= Duration::from_millis(50));
        assert!(started.elapsed() < Duration::from_secs(5));
        assert_eq!(out.rows, the_real_stash());
        assert!(out.stashes.is_empty());
    }

    #[test]
    fn refs_that_come_after_the_wait_are_not_used_for_a_later_entry() {
        let facts = Facts::new(Duration::from_millis(50));
        let mut filter = StashFilter::new(vec![entry(2, 1), entry(3, 0)]);
        let mut rows = Vec::new();
        let mut emit = |c: &RawCommit<'_>| rows.push(c.id);
        let first = [
            record(3, &[id(1), id(13)]),
            record(13, &[id(1)]),
            record(1, &[]),
        ];
        for row in &first[..2] {
            filter.feed(&raw(row, 1), &facts, &|| false, &mut emit);
        }
        // The first entry waited for the refs and gave up on them.
        assert_eq!(filter.accepted_len(), 0);
        facts.publish_refs(Vec::new(), true);
        let second = [
            record(2, &[id(1), id(12)]),
            record(12, &[id(1)]),
            record(1, &[]),
        ];
        for row in &second {
            filter.feed(&raw(row, 1), &facts, &|| false, &mut emit);
        }
        filter.finish(&facts, &|| false, &mut emit);
        assert_eq!(filter.accepted_len(), 0, "decided once for the whole load");
        assert!(rows.contains(&id(13)) && rows.contains(&id(12)));
    }

    #[test]
    fn refs_that_could_not_all_be_resolved_hide_and_rewrite_nothing() {
        let facts = Facts::new(LONG);
        facts.publish_refs(Vec::new(), false);
        let started = Instant::now();
        let out = run_filter(vec![entry(2, 0)], &facts, &the_real_stash());
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "no wait for them"
        );
        assert_eq!(out.rows, the_real_stash());
        assert!(out.stashes.is_empty());
    }

    #[test]
    fn refs_that_failed_hide_and_rewrite_nothing() {
        let facts = Facts::new(LONG);
        facts.refs_unknown();
        let out = run_filter(vec![entry(2, 0)], &facts, &the_real_stash());
        assert_eq!(out.rows, the_real_stash());
        assert!(out.stashes.is_empty());
    }

    #[test]
    fn nothing_is_tracked_once_every_start_is_decided() {
        let facts = known(&[]);
        let mut filter = StashFilter::new(vec![entry(2, 0)]);
        let mut count = 0;
        let mut emit = |_: &RawCommit<'_>| count += 1;
        filter.feed(&raw(&record(50, &[id(1)]), 1), &facts, &|| false, &mut emit);
        assert!(filter.tracked() > 0, "a start is still to come");
        for row in the_real_stash() {
            filter.feed(&raw(&row, 1), &facts, &|| false, &mut emit);
        }
        assert_eq!(filter.tracked(), 0, "every start is decided");
        filter.feed(&raw(&record(51, &[id(1)]), 1), &facts, &|| false, &mut emit);
        assert_eq!(filter.tracked(), 0);
        assert_eq!(count, 4);
    }

    #[test]
    fn a_filter_without_entries_lets_everything_through() {
        let input = the_real_stash();
        let out = run_filter(Vec::new(), &known(&[]), &input);
        assert_eq!(out.rows, input);
        assert!(StashFilter::new(Vec::new()).is_empty());
    }

    #[test]
    fn an_id_named_twice_is_one_start_and_two_stashes() {
        let mut second = entry(2, 3);
        second.message = b"WIP on dev: y"[..].into();
        let filter = StashFilter::new(vec![entry(2, 0), second.clone()]);
        assert_eq!(filter.starts(), [id(2)]);
        let out = run_filter(vec![entry(2, 0), second], &known(&[]), &the_real_stash());
        let numbers: Vec<usize> = out.stashes.iter().map(|s| s.index).collect();
        assert_eq!(numbers, [0, 3]);
        assert_eq!(out.rows.len(), 2);
    }

    // ---- the facts -------------------------------------------------------------------------

    #[test]
    fn a_ref_listing_is_asked_whether_it_names_a_commit() {
        let facts = known(&[id(5), id(3)]);
        assert!(facts.usable(&|| panic!("known: nobody waits")));
        assert!(facts.names(&id(3)));
        assert!(!facts.names(&id(4)));
    }

    #[test]
    fn refs_that_cannot_be_used_name_every_commit() {
        let facts = Facts::new(LONG);
        facts.refs_unknown();
        assert!(!facts.usable(&|| false));
        assert!(facts.names(&id(4)));
        // Once the refs are known, a late failure changes nothing.
        let facts = known(&[id(5)]);
        facts.refs_unknown();
        assert!(facts.usable(&|| false));
        assert!(!facts.names(&id(4)));
    }

    #[test]
    fn a_wait_for_the_refs_ends_when_they_come() {
        let facts = std::sync::Arc::new(Facts::new(LONG));
        let other = std::sync::Arc::clone(&facts);
        let thread = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            other.publish_refs(vec![id(7)], true);
        });
        assert!(facts.usable(&|| false));
        assert!(facts.names(&id(7)));
        assert!(!facts.names(&id(8)));
        thread.join().unwrap();
    }

    #[test]
    fn a_wait_for_the_refs_ends_when_the_load_stops_and_is_final() {
        let facts = Facts::new(LONG);
        let started = Instant::now();
        assert!(!facts.usable(&|| true));
        assert!(started.elapsed() < Duration::from_secs(5));
        facts.publish_refs(vec![id(7)], true);
        assert!(!facts.usable(&|| false), "the decision is final");
    }

    #[test]
    fn refs_that_come_after_the_deadline_are_late_even_if_nobody_waited() {
        let facts = Facts::new(Duration::from_millis(20));
        std::thread::sleep(Duration::from_millis(60));
        facts.publish_refs(vec![id(7)], true);
        assert!(!facts.usable(&|| false));
        assert!(facts.names(&id(9)));
    }

    // ---- the ref format ----------------------------------------------------------------------

    #[test]
    fn only_the_answer_reftable_is_the_reftable_format() {
        for yes in [&b"reftable\n"[..], b"reftable\r\n", b"reftable"] {
            assert!(says_reftable(yes), "{yes:?}");
        }
        for no in [
            &b"files\n"[..],
            b"--show-ref-format\n",
            b"",
            b"reftables\n",
            b"reftable\nfiles\n",
        ] {
            assert!(!says_reftable(no), "{no:?}");
        }
    }

    // ---- Git's stash list ------------------------------------------------------------------

    /// One entry of the list as `Run::Stashes` prints it.
    fn listed(id: &str, parents: &str, selector: &str, message: &str) -> String {
        format!(
            "{id}\0{parents}\0{}\0{selector}\0{message}\0",
            1_700_000_000
        )
    }

    #[test]
    fn the_list_gives_every_entry_oldest_first_with_git_numbers_and_messages() {
        let out = listed(C, &format!("{A} {B}"), "stash@{0}", "On main: newest\r")
            + &listed(B, A, "stash@{2}", "a merge? kept")
            + &listed(
                A,
                &format!("{A} {B} {C}"),
                "refs/stash@{3}",
                "WIP on dev: x",
            );
        let entries = listing_entries(out.as_bytes()).unwrap();
        let read: Vec<(ObjectId, usize, &[u8])> = entries
            .iter()
            .map(|e| (e.id, e.number, &*e.message))
            .collect();
        assert_eq!(
            read,
            [
                (oid(A), 3, &b"WIP on dev: x"[..]),
                (oid(B), 2, b"a merge? kept"),
                (oid(C), 0, b"On main: newest"),
            ]
        );
        assert_eq!(listing_entries(b""), Some(Vec::new()));
    }

    #[test]
    fn a_list_of_another_shape_is_none() {
        let good = listed(A, B, "stash@{0}", "m");
        for bad in [
            good[..good.len() - 1].to_string(),
            format!("{A}\0{B}\0"),
            listed(A, B, "HEAD@{0}", "m"),
            listed(A, B, "stash@{x}", "m"),
            listed("xyz", B, "stash@{0}", "m"),
        ] {
            assert_eq!(listing_entries(bad.as_bytes()), None, "{bad:?}");
        }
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

    fn done(dir: std::path::PathBuf) {
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_entries_have_the_commit_the_message_and_their_number_from_the_end() {
        let dir = temp("two");
        write(
            &dir,
            &(line(ZERO, A, "WIP on main: x") + &line(A, B, "On main: y")),
        );
        let a = ObjectId::from_hex(A).unwrap();
        let b = ObjectId::from_hex(B).unwrap();
        let entries = reflog_entries(&dir);
        assert_eq!(
            entries,
            [
                Entry {
                    id: a,
                    number: 1,
                    message: b"WIP on main: x"[..].into()
                },
                Entry {
                    id: b,
                    number: 0,
                    message: b"On main: y"[..].into()
                },
            ]
        );
        done(dir);
    }

    /// The ids and numbers of the entries read from `text`.
    fn read(label: &str, text: &str) -> Vec<(ObjectId, usize, String)> {
        let dir = temp(label);
        write(&dir, text);
        let entries = reflog_entries(&dir)
            .into_iter()
            .map(|e| {
                (
                    e.id,
                    e.number,
                    String::from_utf8_lossy(&e.message).into_owned(),
                )
            })
            .collect();
        done(dir);
        entries
    }

    fn oid(hex: &str) -> ObjectId {
        ObjectId::from_hex(hex).unwrap()
    }

    const C: &str = "cccccccccccccccccccccccccccccccccccccccc";

    /// Git skips a line it cannot read (`show_one_reflog_ent` in `refs/files-backend.c`, the same
    /// in 2.31.0 and 2.56.1) and does not count it: the others keep the numbers Git gives them.
    #[test]
    fn a_line_git_cannot_read_is_skipped_and_not_counted() {
        let good = |old, new, m| line(old, new, m);
        for bad in [
            "garbage\n".to_string(),
            format!("{ZERO} bbbb x\n"),
            "\n".to_string(),
            format!("{ZERO}{A} A <a@b> 1700000000 +0000\tm\n"),
            format!("{ZERO} {A}x A <a@b> 1700000000 +0000\tm\n"),
            format!("{} {A} A <a@b> 1700000000 +0000\tm\n", "g".repeat(40)),
            format!("{ZERO} {A} A a@b 1700000000 +0000\tm\n"),
            format!("{ZERO} {A} A <a@b>1700000000 +0000\tm\n"),
            format!("{ZERO} {A} A <a@b> 0 +0000\tm\n"),
            format!("{ZERO} {A} A <a@b> 000 +0000\tm\n"),
            format!("{ZERO} {A} A <a@b> x +0000\tm\n"),
            format!("{ZERO} {A} A <a@b> 1700000000\tm\n"),
            format!("{ZERO} {A} A <a@b> 1700000000 0000\tm\n"),
            format!("{ZERO} {A} A <a@b> 1700000000 +00a0\tm\n"),
            format!("{ZERO} {A} A <a@b> 1700000000 +000\n"),
            format!("{ZERO} {A} A <a@b> 1700000000  +0000\tm\n"),
            format!("{ZERO} {A} A <a\0@b> 1700000000 +0000\tm\n"),
            // The first `>` ends the address: the time is then `b>`.
            format!("{ZERO} {A} A <a> b> 1700000000 +0000\tm\n"),
        ] {
            let text = good(ZERO, B, "first") + &bad + &good(B, C, "last");
            assert_eq!(
                read("skip", &text),
                [
                    (oid(B), 1, "first".to_string()),
                    (oid(C), 0, "last".to_string())
                ],
                "{bad:?}"
            );
        }
    }

    /// A last line without its line feed (a write cut short) is skipped by Git.
    #[test]
    fn a_last_line_without_a_line_feed_is_skipped() {
        let mut text = line(ZERO, B, "first") + &line(B, C, "last");
        text.pop();
        assert_eq!(read("cut", &text), [(oid(B), 0, "first".to_string())]);
    }

    /// The time is read as C's `strtoumax` reads it: blanks and a sign before the digits, and
    /// any value but zero.
    #[test]
    fn the_time_is_read_as_git_reads_it() {
        for time in ["-5", "+7", " 12", "\t12", "99999999999999999999999", "007"] {
            let text = format!("{ZERO} {B} A <a@b> {time} +0130\tm\n");
            assert_eq!(
                read("time", &text),
                [(oid(B), 0, "m".to_string())],
                "{time:?}"
            );
        }
    }

    /// Upper-case ids are ids. The message is what follows the tab after the zone; without a
    /// tab, what follows the zone; it ends before the byte before a NUL; a CR before the line
    /// feed is not shown.
    #[test]
    fn the_message_and_the_ids_are_read_as_git_reads_them() {
        let upper = format!("{ZERO} {} A <a@b> 1 -0800\tUp\n", B.to_uppercase());
        assert_eq!(read("upper", &upper), [(oid(B), 0, "Up".to_string())]);
        for (tail, message) in [
            ("\tOn main: x", "On main: x"),
            ("", ""),
            (" junk", " junk"),
            // Git drops the last byte of what it keeps, which is the line feed unless a NUL
            // came first.
            ("\tbefore\0after", "befor"),
            ("\tcr\r", "cr"),
            ("\t\tdouble", "\tdouble"),
        ] {
            let text = format!("{ZERO} {B} A <a@b> 1700000000 +0000{tail}\n");
            assert_eq!(
                read("message", &text),
                [(oid(B), 0, message.to_string())],
                "{tail:?}"
            );
        }
    }

    #[test]
    fn an_entry_with_a_blob_or_missing_id_is_still_an_entry() {
        let dir = temp("ids");
        write(&dir, &(line(ZERO, A, "m") + &line(A, B, "last")));
        let numbers: Vec<usize> = reflog_entries(&dir).iter().map(|e| e.number).collect();
        assert_eq!(numbers, [1, 0]);
        done(dir);
    }

    #[test]
    fn no_file_and_an_empty_file_have_no_entries() {
        let dir = temp("none");
        assert!(reflog_entries(&dir).is_empty());
        write(&dir, "");
        assert!(reflog_entries(&dir).is_empty());
        done(dir);
    }

    /// Whether an entry named `reftable` means the reftable format is Git's to say (the loader
    /// asks it): the file is read as it is.
    #[test]
    fn an_entry_named_reftable_does_not_stop_the_file_from_being_read() {
        let dir = temp("reftable");
        std::fs::create_dir_all(dir.join("reftable")).unwrap();
        write(&dir, &line(ZERO, A, "m"));
        let ids: Vec<ObjectId> = reflog_entries(&dir).iter().map(|e| e.id).collect();
        assert_eq!(ids, [ObjectId::from_hex(A).unwrap()]);
        done(dir);
    }

    #[test]
    fn a_file_larger_than_the_cap_has_no_stashes() {
        let dir = temp("large");
        let one = line(ZERO, A, "m");
        write(&dir, &one.repeat(REFLOG_CAP as usize / one.len() + 2));
        assert!(reflog_entries(&dir).is_empty());
        done(dir);
    }

    #[test]
    fn a_folder_where_the_file_should_be_has_no_stashes() {
        let dir = temp("folder");
        std::fs::create_dir(dir.join("logs").join("refs").join("stash")).unwrap();
        assert!(reflog_entries(&dir).is_empty());
        done(dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_where_the_file_should_be_is_not_followed() {
        let dir = temp("link");
        let real = dir.join("elsewhere");
        std::fs::write(&real, line(ZERO, A, "m")).unwrap();
        std::os::unix::fs::symlink(&real, dir.join("logs").join("refs").join("stash")).unwrap();
        assert!(reflog_entries(&dir).is_empty());
        done(dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_for_a_folder_on_the_way_is_not_followed() {
        for which in ["logs", "refs"] {
            let dir = temp("linkdir");
            let outside = dir.join("outside");
            std::fs::create_dir_all(outside.join("refs")).unwrap();
            let target = if which == "logs" {
                outside.clone()
            } else {
                outside.join("refs")
            };
            std::fs::write(target.join("stash").as_path(), line(ZERO, A, "m")).ok();
            if which == "logs" {
                std::fs::write(outside.join("refs").join("stash"), line(ZERO, A, "m")).unwrap();
                std::fs::remove_dir_all(dir.join("logs")).unwrap();
                std::os::unix::fs::symlink(&outside, dir.join("logs")).unwrap();
            } else {
                std::fs::remove_dir_all(dir.join("logs").join("refs")).unwrap();
                std::os::unix::fs::symlink(&target, dir.join("logs").join("refs")).unwrap();
            }
            assert!(reflog_entries(&dir).is_empty(), "{which} is a link");
            done(dir);
        }
    }
}
