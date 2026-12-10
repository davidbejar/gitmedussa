//! Counting in batches: the branches left to count go to Git a batch at a time, up to
//! [`BATCH_PROCESSES`] batches at once, the checked-out branch first, then the branches the panel
//! shows, then the rest. Each batch's counts are handed on as soon as they are in.
//!
//! A batch is picked when a process place is free, from what is still waiting, so a change of
//! the branches shown reorders what has not started and never starts again what has.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::sync::{mpsc, Mutex, PoisonError};
use std::time::Duration;

use super::cache::PairCache;
use super::listing::Pending;
use super::session::{Slots, TrackingSession};
use super::{parse_track, Track, TrackingStop, UpstreamState, BATCH_BRANCHES, BATCH_PROCESSES};
use crate::error::{Error, Result};
use crate::git::{RefName, Repository, Run, BATCH_BYTES, BATCH_REFS};
use crate::oid::ObjectId;

const COMMAND: &str = "git for-each-ref";

/// The branches still waiting, in the order of the listing.
#[derive(Debug)]
pub(crate) struct Queue {
    waiting: Vec<Option<Pending>>,
    at: HashMap<String, usize>,
    checked_out: Option<String>,
    /// Everything before this index has been taken.
    next: usize,
}

impl Queue {
    pub(crate) fn new(pending: Vec<Pending>, checked_out: Option<&str>) -> Queue {
        let at = pending
            .iter()
            .enumerate()
            .map(|(ix, p)| (p.branch.clone(), ix))
            .collect();
        Queue {
            waiting: pending.into_iter().map(Some).collect(),
            at,
            checked_out: checked_out.map(str::to_string),
            next: 0,
        }
    }

    /// Takes the next batch: the checked-out branch, then the branches of `focus` in its order,
    /// then the rest in listing order, up to [`BATCH_BRANCHES`] branches whose names fit in one
    /// run. Empty when nothing waits.
    pub(crate) fn take(&mut self, focus: &[String]) -> Vec<Pending> {
        let mut batch = Batch::default();
        let first = self.checked_out.iter().chain(focus);
        let wanted: Vec<usize> = first.filter_map(|b| self.at.get(b).copied()).collect();
        for ix in wanted {
            if !self.add(ix, &mut batch) {
                return batch.items;
            }
        }
        while self.next < self.waiting.len() {
            if self.waiting[self.next].is_some() && !self.add(self.next, &mut batch) {
                return batch.items;
            }
            self.next += 1;
        }
        batch.items
    }

    /// Moves the branch at `ix` into `batch` when it still waits and fits. False when the batch
    /// is full.
    fn add(&mut self, ix: usize, batch: &mut Batch) -> bool {
        let Some(item) = &self.waiting[ix] else {
            return true;
        };
        let fits = batch.items.len() < BATCH_BRANCHES
            && batch.names + item.names() <= BATCH_REFS
            && batch.bytes + item.bytes() <= BATCH_BYTES;
        if !fits {
            return false;
        }
        batch.names += item.names();
        batch.bytes += item.bytes();
        if let Some(item) = self.waiting[ix].take() {
            self.at.remove(&item.branch);
            batch.items.push(item);
        }
        true
    }

    /// True when a branch still waits.
    pub(crate) fn left(&self) -> bool {
        self.waiting.iter().any(Option::is_some)
    }

    /// Drops everything still waiting.
    pub(crate) fn clear(&mut self) {
        self.waiting.clear();
        self.at.clear();
        self.next = 0;
    }
}

#[derive(Default)]
struct Batch {
    items: Vec<Pending>,
    names: usize,
    bytes: usize,
}

/// The ref names of a batch for the run: each branch, then its upstream unless already named.
pub(crate) fn batch_names(batch: &[Pending]) -> Vec<RefName> {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut names = Vec::with_capacity(batch.len() * 2);
    for item in batch {
        for name in std::iter::once(&item.name).chain(&item.upstream) {
            if seen.insert(name.as_str()) {
                names.push(name.clone());
            }
        }
    }
    names
}

/// One line of a batch run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BatchLine {
    pub(crate) id: ObjectId,
    pub(crate) upstream: Vec<u8>,
    pub(crate) track: Track,
}

/// Parses `refname NUL objectname NUL upstream NUL track` per line, by full ref name, for the
/// names `asked` only.
pub(crate) fn parse_batch(output: &[u8], asked: &[RefName]) -> Result<HashMap<Vec<u8>, BatchLine>> {
    let asked: HashSet<&[u8]> = asked.iter().map(|n| n.as_str().as_bytes()).collect();
    let mut lines = HashMap::with_capacity(asked.len());
    for line in output.split(|&b| b == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.is_empty() {
            continue;
        }
        // Git also lists the refs below each name asked for: they are skipped, not kept.
        let name_end = line.iter().position(|&b| b == 0).unwrap_or(line.len());
        if !asked.contains(&line[..name_end]) {
            continue;
        }
        let mut fields = line.split(|&b| b == 0);
        let (Some(name), Some(id), Some(upstream), Some(track), None) = (
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
        ) else {
            return Err(Error::malformed_output(
                COMMAND,
                "a line without its four fields",
            ));
        };
        let id = std::str::from_utf8(id)
            .ok()
            .and_then(|hex| ObjectId::from_hex(hex).ok())
            .ok_or_else(|| Error::malformed_output(COMMAND, "an object id that is not one"))?;
        let track = parse_track(&String::from_utf8_lossy(track))?;
        lines.insert(
            name.to_vec(),
            BatchLine {
                id,
                upstream: upstream.to_vec(),
                track,
            },
        );
    }
    Ok(lines)
}

/// Puts the counts of `batch` from `lines` into `states`, and into `cache` when the same run
/// showed both tips as the listing did.
///
/// Only the lines of the names asked for are read: Git also matches the refs below a name. A
/// branch with no line was deleted since the listing and stays not counted.
pub(crate) fn apply(
    batch: &[Pending],
    lines: &HashMap<Vec<u8>, BatchLine>,
    states: &mut HashMap<String, UpstreamState>,
    cache: &mut PairCache,
) {
    for item in batch {
        let Some(line) = lines.get(item.name.as_str().as_bytes()) else {
            continue;
        };
        if line.upstream.is_empty() {
            states.remove(&item.branch);
            continue;
        }
        let state = match line.track {
            Track::Gone => UpstreamState::Gone,
            Track::InSync => UpstreamState::Counts(super::AheadBehind {
                ahead: 0,
                behind: 0,
            }),
            Track::Counts(counts) => UpstreamState::Counts(counts),
        };
        states.insert(item.branch.clone(), state);
        let (Some((tip, upstream_tip)), Some(upstream), UpstreamState::Counts(counts)) =
            (item.pair, &item.upstream, state)
        else {
            continue;
        };
        let upstream = upstream.as_str().as_bytes();
        let shown = line.id == tip
            && line.upstream == upstream
            && lines.get(upstream).is_some_and(|u| u.id == upstream_tip);
        if shown {
            cache.insert((tip, upstream_tip), counts);
        }
    }
}

/// What a batched count came to.
#[derive(Debug)]
pub(crate) struct Counted {
    pub(crate) states: HashMap<String, UpstreamState>,
    /// The budget ran out before every batch was counted.
    pub(crate) halted: bool,
}

/// What the counting threads share.
struct Shared {
    states: HashMap<String, UpstreamState>,
    /// The first failure of a batch; the other batches still count.
    failed: Option<Error>,
    /// A batch that Git did not answer and that was stopped: nothing more starts.
    stopped: Option<Error>,
    /// A batch was cut by the end of the budget.
    cut: bool,
    /// How many snapshots of `states` were taken for `report`.
    taken: u64,
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Counts `pending` in batches, up to [`BATCH_PROCESSES`] runs at once, starting from `states`.
/// `report` gets the states after each batch, in order, one call at a time, and never under the
/// lock the counting threads share. With a `budget`, the runs still going when it is
/// over are stopped and nothing more starts. `Ok(None)` when `stop` was used.
///
/// A batch that fails leaves its branches not counted and the others go on; the first failure
/// is the result. A batch that Git did not answer, and that was stopped for it, ends the step:
/// the next batches would wait the same way.
#[allow(clippy::too_many_arguments)]
pub(crate) fn count(
    repo: &Repository,
    checked_out: Option<&str>,
    states: HashMap<String, UpstreamState>,
    pending: Vec<Pending>,
    session: &TrackingSession,
    stop: &TrackingStop,
    budget: Option<Duration>,
    report: &(dyn Fn(HashMap<String, UpstreamState>) + Sync),
) -> Result<Option<Counted>> {
    let workers = pending.len().div_ceil(BATCH_BRANCHES).min(BATCH_PROCESSES);
    let queue = Mutex::new(Queue::new(pending, checked_out));
    let shared = Mutex::new(Shared {
        states,
        failed: None,
        stopped: None,
        cut: false,
        taken: 0,
    });
    // The number of the last snapshot handed on: an older one that comes later is dropped.
    let reported = Mutex::new(0u64);
    let (ended, ending) = mpsc::channel::<()>();
    std::thread::scope(|scope| {
        if let Some(budget) = budget {
            scope.spawn(move || {
                if ending.recv_timeout(budget) == Err(mpsc::RecvTimeoutError::Timeout) {
                    stop.halt();
                }
            });
        }
        let threads: Vec<_> = (0..workers)
            .filter_map(|_| {
                std::thread::Builder::new()
                    .name("gitmedussa-tracking-batch".into())
                    .spawn_scoped(scope, || {
                        work(repo, &queue, &shared, &reported, session, stop, report);
                    })
                    .ok()
            })
            .collect();
        for thread in threads {
            let _ = thread.join();
        }
        drop(ended);
    });
    if stop.is_stopped() {
        return Ok(None);
    }
    let shared = shared.into_inner().unwrap_or_else(PoisonError::into_inner);
    if let Some(stopped) = shared.stopped {
        return Err(stopped);
    }
    if let Some(failed) = shared.failed {
        return Err(failed);
    }
    // A budget that ran out once every batch was in cut nothing.
    let left = lock(&queue).left();
    Ok(Some(Counted {
        states: shared.states,
        halted: stop.is_halted() && (shared.cut || left),
    }))
}

/// One counting thread: takes a batch, waits for a process place, counts, hands the states on,
/// until nothing waits or the step ends.
fn work(
    repo: &Repository,
    queue: &Mutex<Queue>,
    shared: &Mutex<Shared>,
    reported: &Mutex<u64>,
    session: &TrackingSession,
    stop: &TrackingStop,
    report: &(dyn Fn(HashMap<String, UpstreamState>) + Sync),
) {
    let ended = || stop.is_stopped() || stop.is_halted();
    loop {
        if ended() {
            return;
        }
        // The batch is picked once a place is free, so that it follows the latest focus.
        let Some(slot) = session.slots().take(ended) else {
            return;
        };
        let batch = {
            let mut queue = lock(queue);
            let focus = session.focus();
            queue.take(&focus)
        };
        if batch.is_empty() {
            return;
        }
        let names = batch_names(&batch);
        let ran = run_batch(repo, &names, stop, session.slots());
        drop(slot);
        let mut shared = lock(shared);
        match ran.and_then(|out| out.map(|out| parse_batch(&out, &names)).transpose()) {
            Ok(Some(lines)) => apply(&batch, &lines, &mut shared.states, &mut session.cache()),
            Ok(None) => shared.cut = true,
            Err(e @ Error::GitStopped { .. }) => {
                shared.stopped.get_or_insert(e);
                lock(queue).clear();
            }
            Err(_) if ended() => shared.cut = true,
            Err(e) => {
                shared.failed.get_or_insert(e);
            }
        }
        // One copy of the states per batch, taken under the lock so that it is whole; it is
        // handed on after the lock is let go.
        let snapshot = (!stop.is_stopped()).then(|| {
            shared.taken += 1;
            (shared.taken, shared.states.clone())
        });
        drop(shared);
        if let Some((number, states)) = snapshot {
            let mut last = lock(reported);
            if number > *last && !stop.is_stopped() {
                *last = number;
                report(states);
            }
        }
    }
}

/// Runs one batch to its end. `Ok(None)` when the step was stopped or halted before it ended
/// well. The process counts as alive from its start until it has been reaped.
fn run_batch(
    repo: &Repository,
    names: &[RefName],
    stop: &TrackingStop,
    slots: &Slots,
) -> Result<Option<Vec<u8>>> {
    let mut stream = repo.stream(Run::TrackingBatch(names))?;
    let alive = slots.alive();
    let run = stop.register(stream.canceller(), true);
    let mut out = Vec::new();
    let read = stream.read_to_end(&mut out);
    stop.unregister(run);
    let label = stream.label().to_string();
    let finished = stream.finish();
    drop(alive);
    match (read, finished) {
        (Ok(_), Ok(())) => Ok(Some(out)),
        _ if stop.is_stopped() || stop.is_halted() => Ok(None),
        (_, Err(e)) => Err(e),
        (Err(e), Ok(())) => Err(Error::git_io(label, &e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::AheadBehind;

    fn id(n: u8) -> ObjectId {
        ObjectId::from_hex(&format!("{n:02x}").repeat(20)).unwrap()
    }

    fn pending(branch: &str, upstream: Option<&str>) -> Pending {
        Pending {
            branch: branch.to_string(),
            name: RefName::branch(branch).unwrap(),
            upstream: upstream.map(|u| RefName::new(u).unwrap()),
            pair: Some((id(1), id(2))),
        }
    }

    fn many(n: usize) -> Vec<Pending> {
        (0..n)
            .map(|i| {
                let b = format!("b{i:03}");
                let u = format!("refs/remotes/origin/{b}");
                pending(&b, Some(&u))
            })
            .collect()
    }

    fn branches(batch: &[Pending]) -> Vec<&str> {
        batch.iter().map(|p| p.branch.as_str()).collect()
    }

    #[test]
    fn the_checked_out_branch_comes_first_then_the_branches_shown_then_the_rest() {
        let mut queue = Queue::new(many(60), Some("b040"));
        let focus = vec!["b050".to_string(), "nope".to_string(), "b010".to_string()];
        let first = queue.take(&focus);
        assert_eq!(first.len(), BATCH_BRANCHES);
        assert_eq!(
            branches(&first)[..5],
            ["b040", "b050", "b010", "b000", "b001"]
        );
        // Nothing is taken twice, and the rest follows in listing order.
        let second = queue.take(&focus);
        assert_eq!(second.len(), BATCH_BRANCHES);
        let third = queue.take(&[]);
        assert_eq!(first.len() + second.len() + third.len(), 60);
        let mut all: Vec<&str> = [&first[..], &second[..], &third[..]]
            .iter()
            .flat_map(|b| branches(b))
            .collect();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), 60);
        assert!(queue.take(&focus).is_empty());
    }

    #[test]
    fn a_new_focus_reorders_only_what_still_waits() {
        let mut queue = Queue::new(many(60), None);
        let first = queue.take(&["b001".to_string()]);
        assert_eq!(branches(&first)[..2], ["b001", "b000"]);
        // Scrolled: b001 was counted already and is not taken again.
        let second = queue.take(&["b059".to_string(), "b001".to_string()]);
        assert_eq!(branches(&second)[0], "b059");
        assert!(!branches(&second).contains(&"b001"));
    }

    #[test]
    fn a_batch_never_holds_more_names_or_bytes_than_one_run_takes() {
        // Long names: the bytes, not the branch count, end each batch.
        let long: Vec<Pending> = (0..40)
            .map(|i| {
                let b = format!("{i:02}{}", "n".repeat(600));
                let u = format!("refs/remotes/origin/{b}");
                pending(&b, Some(&u))
            })
            .collect();
        let mut queue = Queue::new(long, None);
        let mut seen = 0;
        loop {
            let batch = queue.take(&[]);
            if batch.is_empty() {
                break;
            }
            let names = batch_names(&batch);
            assert!(names.len() <= BATCH_REFS);
            let bytes: usize = names.iter().map(|n| n.as_str().len()).sum();
            assert!(bytes <= BATCH_BYTES, "{bytes} bytes");
            assert!(batch.len() < BATCH_BRANCHES);
            seen += batch.len();
        }
        assert_eq!(seen, 40);
    }

    #[test]
    fn a_batch_names_each_branch_and_each_upstream_once() {
        let batch = vec![
            pending("a", Some("refs/remotes/origin/main")),
            pending("b", Some("refs/remotes/origin/main")),
            pending("c", Some("refs/heads/a")),
            pending("d", None),
        ];
        let names: Vec<String> = batch_names(&batch)
            .iter()
            .map(|n| n.as_str().to_string())
            .collect();
        assert_eq!(
            names,
            [
                "refs/heads/a",
                "refs/remotes/origin/main",
                "refs/heads/b",
                "refs/heads/c",
                "refs/heads/d",
            ]
        );
    }

    fn hex(n: u8) -> String {
        format!("{n:02x}").repeat(20)
    }

    fn out(lines: &[(&str, u8, &str, &str)]) -> Vec<u8> {
        lines
            .iter()
            .map(|(name, n, up, track)| format!("{name}\0{}\0{up}\0{track}\n", hex(*n)))
            .collect::<String>()
            .into_bytes()
    }

    fn names(names: &[&str]) -> Vec<RefName> {
        names.iter().map(|n| RefName::new(n).unwrap()).collect()
    }

    #[test]
    fn the_batch_output_is_read_by_full_ref_name() {
        let asked = names(&["refs/heads/a", "refs/remotes/origin/a"]);
        let lines = parse_batch(
            &out(&[
                (
                    "refs/heads/a",
                    1,
                    "refs/remotes/origin/a",
                    "[ahead 1, behind 2]",
                ),
                ("refs/remotes/origin/a", 2, "", ""),
            ]),
            &asked,
        )
        .unwrap();
        assert_eq!(lines.len(), 2);
        let a = &lines[&b"refs/heads/a".to_vec()];
        assert_eq!(a.id, id(1));
        assert_eq!(a.upstream, b"refs/remotes/origin/a");
        assert_eq!(
            a.track,
            Track::Counts(AheadBehind {
                ahead: 1,
                behind: 2
            })
        );
        for bad in [&b"refs/heads/a\0x\0\n"[..], b"refs/heads/a\0zz\0\0\n"] {
            assert!(matches!(
                parse_batch(bad, &asked),
                Err(Error::MalformedOutput { .. })
            ));
        }
    }

    fn counts(ahead: u32, behind: u32) -> UpstreamState {
        UpstreamState::Counts(AheadBehind { ahead, behind })
    }

    #[test]
    fn counts_are_kept_only_for_the_tips_the_run_itself_showed() {
        let p = |b: &str, tip: u8, up_tip: u8| Pending {
            pair: Some((id(tip), id(up_tip))),
            ..pending(b, Some(&format!("refs/remotes/origin/{b}")))
        };
        let batch = vec![p("same", 1, 2), p("moved", 3, 4), p("up-moved", 5, 6)];
        let asked = batch_names(&batch);
        let lines = parse_batch(
            &out(&[
                (
                    "refs/heads/same",
                    1,
                    "refs/remotes/origin/same",
                    "[ahead 1]",
                ),
                ("refs/remotes/origin/same", 2, "", ""),
                // The branch moved since the listing: shown, not kept.
                (
                    "refs/heads/moved",
                    9,
                    "refs/remotes/origin/moved",
                    "[behind 1]",
                ),
                ("refs/remotes/origin/moved", 4, "", ""),
                // Its upstream moved.
                ("refs/heads/up-moved", 5, "refs/remotes/origin/up-moved", ""),
                ("refs/remotes/origin/up-moved", 9, "", ""),
            ]),
            &asked,
        )
        .unwrap();
        let mut states = HashMap::new();
        let mut cache = PairCache::default();
        apply(&batch, &lines, &mut states, &mut cache);
        assert_eq!(states.get("same"), Some(&counts(1, 0)));
        assert_eq!(states.get("moved"), Some(&counts(0, 1)));
        assert_eq!(states.get("up-moved"), Some(&counts(0, 0)));
        assert_eq!(
            cache.get(&(id(1), id(2))),
            Some(AheadBehind {
                ahead: 1,
                behind: 0
            })
        );
        assert_eq!(cache.len(), 1);
    }

    /// Git also lists the refs below a name asked for (prefix matching): they are not kept, so
    /// the parsed output holds no more lines than names asked.
    #[test]
    fn the_refs_below_a_name_asked_for_are_not_kept() {
        let asked = names(&["refs/heads/a", "refs/remotes/origin/a"]);
        let mut lines = vec![
            ("refs/heads/a", 1, "refs/remotes/origin/a", "[ahead 1]"),
            ("refs/remotes/origin/a", 2, "", ""),
        ];
        let below: Vec<String> = (0..200).map(|i| format!("refs/heads/a/{i}")).collect();
        lines.extend(below.iter().map(|n| (n.as_str(), 3, "", "")));
        let parsed = parse_batch(&out(&lines), &asked).unwrap();
        assert_eq!(parsed.len(), 2);
        assert!(!parsed.contains_key(b"refs/heads/a/0".as_slice()));
    }

    /// A repository with `n` branches `b000`.., each one commit ahead of its upstream, opened
    /// with the real Git, and the plan of its listing.
    fn tracking_repo(label: &str, n: usize) -> (std::path::PathBuf, Repository) {
        use crate::test_support::{git, make_repo};
        let dir =
            std::env::temp_dir().join(format!("gitmedussa-batch-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        make_repo(&dir, 2);
        let old = git(&dir, ["rev-parse", "HEAD~1"]);
        let new = git(&dir, ["rev-parse", "HEAD"]);
        let mut updates = String::new();
        let mut config = std::fs::read_to_string(dir.join(".git/config")).unwrap();
        config += "[remote \"origin\"]\n\turl = https://example.invalid/x.git\n";
        config += "\tfetch = +refs/heads/*:refs/remotes/origin/*\n";
        for b in 0..n {
            updates += &format!("update refs/heads/b{b:03} {new}\n");
            updates += &format!("update refs/remotes/origin/b{b:03} {old}\n");
            config += &format!("[branch \"b{b:03}\"]\n\tremote = origin\n");
            config += &format!("\tmerge = refs/heads/b{b:03}\n");
        }
        std::fs::write(dir.join(".git/config"), config).unwrap();
        std::fs::write(dir.join("updates"), updates).unwrap();
        let status = std::process::Command::new(crate::test_support::system_git())
            .current_dir(&dir)
            .args(["update-ref", "--stdin"])
            .stdin(std::fs::File::open(dir.join("updates")).unwrap())
            .status()
            .unwrap();
        assert!(status.success());
        let repo = crate::Git::start(None).unwrap().open(&dir).unwrap();
        (dir, repo)
    }

    fn planned(repo: &Repository) -> super::super::listing::Planned {
        use super::super::listing::{parse_listing, plan};
        let mut out = Vec::new();
        let mut stream = repo.stream(Run::Upstreams).unwrap();
        stream.read_to_end(&mut out).unwrap();
        stream.finish().unwrap();
        plan(&parse_listing(&out).unwrap(), &PairCache::default())
    }

    /// Added after the code it checks (the halt fix of 2fbc615): a budget that runs out once
    /// the last batch is in cut nothing, so the step is no fallback.
    #[test]
    fn a_halt_after_the_last_batch_is_in_is_no_fallback() {
        let (dir, repo) = tracking_repo("halt", 1);
        let planned = planned(&repo);
        assert_eq!(planned.pending.len(), 1);
        let session = TrackingSession::new();
        let stop = TrackingStop::new();
        // The halt lands in the report of the last batch: after it is in, before the step ends.
        let report = |_: HashMap<String, UpstreamState>| stop.halt();
        let counted = count(
            &repo,
            None,
            planned.states,
            planned.pending,
            &session,
            &stop,
            None,
            &report,
        )
        .unwrap()
        .unwrap();
        assert!(stop.is_halted());
        assert!(!counted.halted, "every batch was in");
        assert_eq!(counted.states.get("b000"), Some(&counts(1, 0)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Added after the code it checks (the order of 2fbc615): a batch is picked once its process
    /// place is free, so a focus set while every place is taken decides the first batch.
    #[test]
    fn a_batch_is_picked_when_its_place_is_free_and_follows_the_focus_of_then() {
        let (dir, repo) = tracking_repo("focus", 30);
        let planned = planned(&repo);
        assert_eq!(planned.pending.len(), 30);
        let session = TrackingSession::new();
        let stop = TrackingStop::new();
        let slots = std::sync::Arc::clone(session.slots());
        let mut held: Vec<_> = (0..BATCH_PROCESSES)
            .map(|_| slots.take(|| false).unwrap())
            .collect();
        let (first_tx, first_rx) = mpsc::channel::<HashMap<String, UpstreamState>>();
        let first_tx = Mutex::new(Some(first_tx));
        let report = |states: HashMap<String, UpstreamState>| {
            if let Some(tx) = first_tx.lock().unwrap().take() {
                tx.send(states).ok();
            }
        };
        std::thread::scope(|scope| {
            let counting = scope.spawn(|| {
                count(
                    &repo,
                    None,
                    planned.states,
                    planned.pending,
                    &session,
                    &stop,
                    None,
                    &report,
                )
            });
            // Let the counting threads reach their wait for a place.
            std::thread::sleep(Duration::from_millis(300));
            session.set_focus(vec!["b029".to_string()]);
            held.pop();
            let first = first_rx.recv_timeout(Duration::from_secs(20)).unwrap();
            held.clear();
            assert_eq!(first.get("b029"), Some(&counts(1, 0)), "the focus of then");
            assert_eq!(first.get("b028"), Some(&UpstreamState::NotCounted));
            counting.join().unwrap().unwrap().unwrap();
        });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_the_names_asked_for_are_read_and_a_missing_one_stays_not_counted() {
        let batch = vec![
            pending("feat", Some("refs/remotes/origin/feat")),
            pending("gone-now", Some("refs/remotes/origin/x")),
            pending("lost", Some("refs/remotes/origin/lost")),
            pending("far", Some("refs/remotes/origin/far")),
        ];
        // `feat` was deleted and `feat/x` made: Git matches it below the name asked for.
        let asked = batch_names(&batch);
        let lines = parse_batch(
            &out(&[
                (
                    "refs/heads/feat/x",
                    1,
                    "refs/remotes/origin/feat",
                    "[ahead 9]",
                ),
                ("refs/heads/lost", 1, "", ""),
                ("refs/heads/far", 1, "refs/remotes/origin/far", "[gone]"),
            ]),
            &asked,
        )
        .unwrap();
        let mut states: HashMap<String, UpstreamState> = ["feat", "gone-now", "lost", "far"]
            .iter()
            .map(|b| (b.to_string(), UpstreamState::NotCounted))
            .collect();
        apply(&batch, &lines, &mut states, &mut PairCache::default());
        assert_eq!(states.get("feat"), Some(&UpstreamState::NotCounted));
        assert_eq!(states.get("feat/x"), None);
        assert_eq!(states.get("gone-now"), Some(&UpstreamState::NotCounted));
        // It lost its upstream since the listing.
        assert_eq!(states.get("lost"), None);
        assert_eq!(states.get("far"), Some(&UpstreamState::Gone));
    }
}
