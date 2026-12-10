//! Ahead and behind: how far each local branch is from its upstream.
//!
//! # What it costs
//!
//! `git for-each-ref --format='%(upstream)'` is as cheap as a plain ref listing. Only
//! `%(upstream:track)`, which counts the commits, is expensive, and its cost follows the
//! distance between each branch and its upstream, not the number of branches. So the work is a
//! step of its own, started after the panel is drawn ([`start_tracking`]); it never delays the
//! first ref listing and it never touches the commit load: a failure is delivered to the caller
//! and nothing else stops.
//!
//! # The paths
//!
//! Each step but [`TrackingPolicy::All`] starts with the cheap listing, which also gives every
//! tip: a branch whose tip is its upstream's is 0 and 0, a pair of tips counted before comes from
//! the [`TrackingSession`]'s cache, and an upstream that is missing is gone. Then:
//!
//! - [`TrackingPolicy::Auto`] (the default): what is left is counted in batches of
//!   [`BATCH_BRANCHES`], up to [`BATCH_PROCESSES`] runs at once, the checked-out branch first,
//!   then the branches the panel shows, then the rest; each batch's counts are handed on as they
//!   arrive. A refresh with nothing moved starts the listing only. When the budget runs out first,
//!   the batches stop and the checked-out branch is counted alone
//!   ([`TrackingMode::CheckedOutOnly`]).
//! - [`TrackingPolicy::CheckedOutOnly`]: only the checked-out branch is counted.
//! - [`TrackingPolicy::All`]: one `for-each-ref` over `refs/heads` counts every branch, with no
//!   listing and no cache (measurements and tests).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::error::{Error, Result};
use crate::git::{GitCancel, RefName, Repository, Run};

mod batch;
mod cache;
mod listing;
mod session;

pub use session::TrackingSession;

const COMMAND: &str = "git for-each-ref";
const HEADS: &str = "refs/heads/";

/// The most branches one counting run counts. Measured on the 400 tracking branches of the
/// `synthetic-100k-refs` data set (290 of them away from their upstream): batches of 25 bring the
/// first counts in about 0.1 s and all of them in about 0.4 s with four runs at once; batches of
/// 10 or 15 are slower to finish (0.5 to 0.6 s), batches of 40 or 75 bring the first counts
/// later (0.2 to 0.3 s).
pub const BATCH_BRANCHES: usize = 25;

/// The most counting runs alive at once for one repository.
pub const BATCH_PROCESSES: usize = 4;

/// Commits ahead of and behind the upstream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AheadBehind {
    /// Commits on the branch that the upstream does not have.
    pub ahead: u32,
    /// Commits on the upstream that the branch does not have.
    pub behind: u32,
}

/// What is known about the upstream of one local branch. A branch with no upstream has no state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpstreamState {
    /// The branch has an upstream and the counts are known (both zero when in sync).
    Counts(AheadBehind),
    /// The branch has an upstream but its counts were not computed (see
    /// [`TrackingMode::CheckedOutOnly`]).
    NotCounted,
    /// The branch names an upstream that no longer exists.
    Gone,
}

/// Which branches got counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackingMode {
    /// Every local branch that has an upstream.
    All,
    /// Only the checked-out branch.
    CheckedOutOnly,
}

/// How to compute the counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackingPolicy {
    /// Always count every branch.
    All,
    /// Only the checked-out branch gets counts.
    CheckedOutOnly,
    /// Count every branch in batches (see the module documentation), but if that takes longer
    /// than `budget`, stop the batches and count only the checked-out branch.
    Auto {
        /// The longest the batches may take, from the start of the step.
        budget: Duration,
    },
}

impl TrackingPolicy {
    /// The safety net of the batched count: 3 s.
    ///
    /// The maintainer's decisions of 2026-12-10: "Batches, parallel, cache" replaced the one full
    /// count, and "3 second safety net" replaced its 500 ms budget with this one, over the whole
    /// batched count. It is a safety net for repositories whose branches are far from their
    /// upstreams. On
    /// the 100,000-commit data set with 400 tracking branches (a loaded Mac, release build), one
    /// full count took about 1.1 s and the batches about 0.43 s, 2.7 times faster; one full count
    /// of 500 branches far from their upstreams took about 2.7 s, so at that ratio the batches
    /// would take about 1 s (an estimate, not measured), and 3 s is reached only by far larger
    /// or slower cases. Past it the counting stops, which caps the background work at four
    /// processes for 3 s.
    pub const BUDGET: Duration = Duration::from_secs(3);

    /// The default: every branch gets counts in batches, unless that passes
    /// [`TrackingPolicy::BUDGET`], in which case the counts already in stay and only the
    /// checked-out branch is counted on.
    ///
    /// A step that fell back (see [`Tracking::mode`]) is not remembered: the next refresh uses
    /// this policy again (the maintainer's decision of 2026-12-10, "Retry on the next
    /// refresh"). The counts the [`TrackingSession`] kept from the finished batches are not
    /// counted again, so each try goes further.
    pub const DEFAULT: TrackingPolicy = TrackingPolicy::Auto {
        budget: TrackingPolicy::BUDGET,
    };
}

/// The result of a tracking step, keyed by local branch name (`feature/x`, as in
/// [`PanelEntry::full_name`](super::PanelEntry::full_name)). Apply it only to the model it was
/// computed for: a name that is no longer in the model is simply never looked up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tracking {
    mode: TrackingMode,
    elapsed: Duration,
    states: HashMap<String, UpstreamState>,
    complete: bool,
}

impl Tracking {
    /// No tracking information yet (the panel is drawn without counts). It counts as complete:
    /// nothing more will come for it.
    pub fn empty() -> Tracking {
        Tracking {
            mode: TrackingMode::CheckedOutOnly,
            elapsed: Duration::ZERO,
            states: HashMap::new(),
            complete: true,
        }
    }

    /// A result made of `states` (for stand-ins of the step). `complete` says whether more
    /// counts will follow.
    pub fn from_states(
        mode: TrackingMode,
        states: HashMap<String, UpstreamState>,
        complete: bool,
    ) -> Tracking {
        Tracking {
            mode,
            elapsed: Duration::ZERO,
            states,
            complete,
        }
    }

    /// True for the step's last result; false while batches are still being counted (the
    /// branches they hold are [`UpstreamState::NotCounted`] until then).
    pub fn is_complete(&self) -> bool {
        self.complete
    }

    #[cfg(test)]
    pub(crate) fn insert_for_test(&mut self, branch: &str, state: UpstreamState) {
        self.states.insert(branch.to_string(), state);
    }

    /// What is known about `branch`, or `None` when it has no upstream (or nothing is known).
    pub fn state(&self, branch: &str) -> Option<UpstreamState> {
        self.states.get(branch).copied()
    }

    /// Which path produced this result.
    pub fn mode(&self) -> TrackingMode {
        self.mode
    }

    /// How long the step took, including a full count that was given up under
    /// [`TrackingPolicy::Auto`].
    pub fn elapsed(&self) -> Duration {
        self.elapsed
    }

    /// How many branches have an upstream.
    pub fn len(&self) -> usize {
        self.states.len()
    }

    /// True when no branch has an upstream.
    pub fn is_empty(&self) -> bool {
        self.states.is_empty()
    }
}

/// What `%(upstream:track)` printed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Track {
    /// Empty: in sync (or no upstream; the caller knows from `%(upstream)`).
    InSync,
    /// `[gone]`.
    Gone,
    /// `[ahead 1, behind 2]` and the shorter forms.
    Counts(AheadBehind),
}

/// Parses the text of `%(upstream:track)`.
pub(crate) fn parse_track(text: &str) -> Result<Track> {
    let bad = || Error::malformed_output(COMMAND, format!("unreadable tracking text {text:?}"));
    let text = text.trim();
    if text.is_empty() {
        return Ok(Track::InSync);
    }
    let inner = text
        .strip_prefix('[')
        .and_then(|t| t.strip_suffix(']'))
        .ok_or_else(bad)?;
    if inner == "gone" {
        return Ok(Track::Gone);
    }
    let (mut ahead, mut behind) = (None, None);
    for part in inner.split(", ") {
        let (slot, number) = if let Some(n) = part.strip_prefix("ahead ") {
            (&mut ahead, n)
        } else if let Some(n) = part.strip_prefix("behind ") {
            (&mut behind, n)
        } else {
            return Err(bad());
        };
        let number: u32 = number.parse().map_err(|_| bad())?;
        if slot.replace(number).is_some() {
            return Err(bad());
        }
    }
    Ok(Track::Counts(AheadBehind {
        ahead: ahead.unwrap_or(0),
        behind: behind.unwrap_or(0),
    }))
}

/// One line of the counting run: the branch, its upstream, and the track text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TrackedLine {
    /// The local branch name, without `refs/heads/`.
    pub(crate) branch: String,
    /// The full upstream name, or empty when there is none.
    pub(crate) upstream: String,
    /// The counts or `gone`.
    pub(crate) track: Track,
}

/// Parses the output of the counting run: `refname NUL upstream NUL track` per line.
pub(crate) fn parse_tracked(output: &[u8]) -> Result<Vec<TrackedLine>> {
    let mut lines = Vec::new();
    for line in output.split(|&b| b == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.is_empty() {
            continue;
        }
        let mut fields = line.split(|&b| b == 0);
        let (Some(name), Some(upstream), Some(track), None) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            return Err(Error::malformed_output(
                COMMAND,
                "a line without its three fields",
            ));
        };
        let name = String::from_utf8_lossy(name);
        let Some(branch) = name.strip_prefix(HEADS) else {
            return Err(Error::malformed_output(
                COMMAND,
                "a ref that is not a local branch",
            ));
        };
        lines.push(TrackedLine {
            branch: branch.to_string(),
            upstream: String::from_utf8_lossy(upstream).into_owned(),
            track: parse_track(&String::from_utf8_lossy(track))?,
        });
    }
    Ok(lines)
}

/// Stops a tracking step from any thread. Cheap to clone. It serves one step.
#[derive(Clone, Debug, Default)]
pub struct TrackingStop {
    inner: Arc<StopInner>,
}

#[derive(Debug, Default)]
struct StopInner {
    stopped: AtomicBool,
    /// Set when the budget ran out: the runs are stopped, but the step still ends with a result.
    halted: AtomicBool,
    runs: Mutex<Runs>,
    /// The process places the step may wait for, woken by a stop.
    slots: Mutex<Option<Arc<session::Slots>>>,
}

#[derive(Debug, Default)]
struct Runs {
    next: u64,
    /// Each run, and whether the end of the budget kills it.
    live: Vec<(u64, GitCancel, bool)>,
}

impl TrackingStop {
    /// A stop that has not been used.
    pub fn new() -> TrackingStop {
        TrackingStop::default()
    }

    /// Stops the step: every run in progress is killed and no result is produced.
    pub fn stop(&self) {
        self.inner.stopped.store(true, Ordering::SeqCst);
        self.end_runs(true);
    }

    /// True after [`TrackingStop::stop`].
    pub fn is_stopped(&self) -> bool {
        self.inner.stopped.load(Ordering::SeqCst)
    }

    /// The budget ran out: every run in progress is killed and no run starts, but the step
    /// still ends with what it has.
    pub(crate) fn halt(&self) {
        self.inner.halted.store(true, Ordering::SeqCst);
        self.end_runs(false);
    }

    /// True after the budget ran out.
    pub(crate) fn is_halted(&self) -> bool {
        self.inner.halted.load(Ordering::SeqCst)
    }

    fn runs(&self) -> std::sync::MutexGuard<'_, Runs> {
        self.inner
            .runs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn end_runs(&self, all: bool) {
        for (_, cancel, halts) in &self.runs().live {
            if all || *halts {
                cancel.cancel();
            }
        }
        let slots = self
            .inner
            .slots
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        if let Some(slots) = slots {
            slots.wake();
        }
    }

    /// Wakes the step's waits for a process place in `slots` when it is stopped or halted.
    pub(crate) fn wake_on(&self, slots: &Arc<session::Slots>) {
        *self
            .inner
            .slots
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::clone(slots));
    }

    /// Makes `cancel` a run that [`TrackingStop::stop`] kills, and with `halts` one that the end
    /// of the budget kills too. A stop (or end of budget) that came first kills it at once.
    /// Returns what [`TrackingStop::unregister`] takes.
    fn register(&self, cancel: GitCancel, halts: bool) -> u64 {
        let mut runs = self.runs();
        if self.is_stopped() || (halts && self.is_halted()) {
            cancel.cancel();
        }
        runs.next += 1;
        let id = runs.next;
        runs.live.push((id, cancel, halts));
        id
    }

    fn unregister(&self, id: u64) {
        self.runs().live.retain(|(run, _, _)| *run != id);
    }
}

/// Runs `what` to the end once a process place in `slots` is free; [`None`] when the step was
/// stopped. The end of the budget does not stop it.
fn run(
    repo: &Repository,
    what: Run<'_>,
    stop: &TrackingStop,
    slots: &session::Slots,
) -> Result<Option<Vec<u8>>> {
    let Some(slot) = slots.take(|| stop.is_stopped()) else {
        return Ok(None);
    };
    let mut stream = repo.stream(what)?;
    let alive = slots.alive();
    let id = stop.register(stream.canceller(), false);
    let mut output = Vec::new();
    let read = std::io::Read::read_to_end(&mut stream, &mut output);
    stop.unregister(id);
    let label = stream.label().to_string();
    let finished = stream.finish();
    // The place is given back only once the process has been reaped.
    drop(alive);
    drop(slot);
    if stop.is_stopped() {
        return Ok(None);
    }
    read.map_err(|e| Error::git_io(label, &e))?;
    finished?;
    Ok(Some(output))
}

/// Computes the tracking of `repo`'s local branches, blocking until it is done, with a session
/// of its own (nothing is known before, nothing is kept after).
///
/// `checked_out` is the name of the checked-out local branch (`None` for a detached HEAD). The
/// result is `Ok(None)` when `stop` was used. Run it on a background thread, or use
/// [`start_tracking`]. Every run is a typed run of the Git engine.
pub fn compute_tracking(
    repo: &Repository,
    checked_out: Option<&str>,
    policy: TrackingPolicy,
    stop: &TrackingStop,
) -> Result<Option<Tracking>> {
    compute_tracking_in(
        repo,
        checked_out,
        policy,
        &TrackingSession::new(),
        stop,
        &|_| {},
    )
}

/// [`compute_tracking`] for an open repository's `session`, whose counts it uses and keeps.
/// `progress` gets every result before the last one, none complete: the states the listing
/// settled, then the states after each batch, each a copy of its own, in order. It is called
/// from the counting threads, one call at a time, and must not block.
pub fn compute_tracking_in(
    repo: &Repository,
    checked_out: Option<&str>,
    policy: TrackingPolicy,
    session: &TrackingSession,
    stop: &TrackingStop,
    progress: &(dyn Fn(Tracking) + Sync),
) -> Result<Option<Tracking>> {
    let started = Instant::now();
    // A stop wakes the waits for a process place.
    stop.wake_on(session.slots());
    let slots = session.slots();
    let result = |mode, states: HashMap<String, UpstreamState>| Tracking {
        mode,
        elapsed: started.elapsed(),
        states,
        complete: true,
    };
    if policy == TrackingPolicy::All {
        return Ok(count_all(repo, stop, slots)?.map(|states| result(TrackingMode::All, states)));
    }
    let Some(output) = run(repo, Run::Upstreams, stop, slots)? else {
        return Ok(None);
    };
    let planned = {
        let mut cache = session.cache();
        let planned = listing::plan(&listing::parse_listing(&output)?, &cache);
        cache.retain(&planned.live);
        planned
    };
    let countable = |name: &str| planned.pending.iter().any(|p| p.branch == name);
    let checked_out = checked_out.filter(|name| countable(name));
    let budget = match policy {
        TrackingPolicy::Auto { budget } => budget,
        _ => {
            let mut states = planned.states;
            if !count_one(repo, checked_out, &mut states, stop, slots)? {
                return Ok(None);
            }
            return Ok(Some(result(TrackingMode::CheckedOutOnly, states)));
        }
    };
    if planned.pending.is_empty() {
        return Ok(Some(result(TrackingMode::All, planned.states)));
    }
    let partial = |states: HashMap<String, UpstreamState>| Tracking {
        mode: TrackingMode::All,
        elapsed: started.elapsed(),
        states,
        complete: false,
    };
    progress(partial(planned.states.clone()));
    let report = |states: HashMap<String, UpstreamState>| progress(partial(states));
    let counted = batch::count(
        repo,
        checked_out,
        planned.states,
        planned.pending,
        session,
        stop,
        Some(budget),
        &report,
    )?;
    let Some(counted) = counted else {
        return Ok(None);
    };
    if !counted.halted {
        return Ok(Some(result(TrackingMode::All, counted.states)));
    }
    // The safety net: the batches stopped; the checked-out branch is counted alone.
    let mut states = counted.states;
    let not_yet = checked_out.filter(|b| states.get(*b) == Some(&UpstreamState::NotCounted));
    if !count_one(repo, not_yet, &mut states, stop, slots)? {
        return Ok(None);
    }
    Ok(Some(result(TrackingMode::CheckedOutOnly, states)))
}

/// The full count: one run, `%(upstream:track)` for every local branch.
fn count_all(
    repo: &Repository,
    stop: &TrackingStop,
    slots: &session::Slots,
) -> Result<Option<HashMap<String, UpstreamState>>> {
    let Some(output) = run(repo, Run::TrackingAll, stop, slots)? else {
        return Ok(None);
    };
    let mut states = HashMap::new();
    for line in parse_tracked(&output)? {
        if let Some(state) = state_of(&line) {
            states.insert(line.branch, state);
        }
    }
    Ok(Some(states))
}

/// The state a counting line stands for; `None` when the branch has no upstream.
fn state_of(line: &TrackedLine) -> Option<UpstreamState> {
    if line.upstream.is_empty() {
        return None;
    }
    Some(match line.track {
        Track::Gone => UpstreamState::Gone,
        Track::InSync => UpstreamState::Counts(AheadBehind {
            ahead: 0,
            behind: 0,
        }),
        Track::Counts(counts) => UpstreamState::Counts(counts),
    })
}

/// Counts the branch `name` alone, when there is one, into `states`. False when the step was
/// stopped.
fn count_one(
    repo: &Repository,
    name: Option<&str>,
    states: &mut HashMap<String, UpstreamState>,
    stop: &TrackingStop,
    slots: &session::Slots,
) -> Result<bool> {
    let Some(name) = name else {
        return Ok(true);
    };
    // The name was checked by the listing's plan; one Git could not have made is never asked.
    let Some(full) = RefName::branch(name) else {
        return Ok(true);
    };
    let Some(output) = run(repo, Run::TrackingOf(&full), stop, slots)? else {
        return Ok(false);
    };
    for line in parse_tracked(&output)? {
        if line.branch == name {
            match state_of(&line) {
                Some(state) => states.insert(line.branch, state),
                None => states.remove(name),
            };
        }
    }
    Ok(true)
}

/// A tracking step running on its own thread. Dropping the handle stops it.
#[derive(Debug)]
pub struct TrackingHandle {
    stop: TrackingStop,
    thread: Option<JoinHandle<()>>,
}

impl TrackingHandle {
    /// Stops the step; the sink is not called again.
    pub fn cancel(&self) {
        self.stop.stop();
    }

    /// True when the thread has ended.
    pub fn is_finished(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Waits for the thread to end.
    pub fn join(mut self) {
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for TrackingHandle {
    fn drop(&mut self) {
        self.stop.stop();
    }
}

/// Starts [`compute_tracking_in`] on a new thread and returns at once. `sink` gets each result
/// as it comes, the partial ones first; the last call holds the complete result, or the
/// failure. Nothing is sent once the step was stopped. A failure affects nothing else (the
/// commit load and the ref listing are other runs).
pub fn start_tracking<F>(
    repo: Repository,
    checked_out: Option<String>,
    policy: TrackingPolicy,
    session: TrackingSession,
    sink: F,
) -> std::io::Result<TrackingHandle>
where
    F: Fn(Result<Tracking>) + Send + 'static,
{
    let stop = TrackingStop::new();
    let thread_stop = stop.clone();
    let thread = std::thread::Builder::new()
        .name("gitmedussa-tracking".into())
        .spawn(move || {
            let sink = Mutex::new(sink);
            let send = |result: Result<Tracking>| {
                let sink = sink
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if !thread_stop.is_stopped() {
                    sink(result);
                }
            };
            let progress = |t: Tracking| send(Ok(t));
            let checked_out = checked_out.as_deref();
            match compute_tracking_in(
                &repo,
                checked_out,
                policy,
                &session,
                &thread_stop,
                &progress,
            ) {
                Ok(Some(tracking)) => send(Ok(tracking)),
                Ok(None) => {}
                Err(_) if thread_stop.is_stopped() => {}
                Err(e) => send(Err(e)),
            }
        })?;
    Ok(TrackingHandle {
        stop,
        thread: Some(thread),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stopped step's runs may not be reaped yet when the next step starts: every tracking
    /// run, the listing included, waits for a process place, so a repository never has more
    /// than four alive.
    #[test]
    fn the_listing_waits_for_a_process_place_like_the_batches() {
        let dir =
            std::env::temp_dir().join(format!("gitmedussa-tracking-places-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let folder = crate::test_support::make_repo(&dir, 1);
        let repo = crate::Git::start(None).unwrap().open(&folder).unwrap();
        let session = TrackingSession::new();
        let slots = session.slots();
        let held: Vec<_> = (0..BATCH_PROCESSES)
            .map(|_| slots.take(|| false).unwrap())
            .collect();
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let stop = TrackingStop::new();
                let t = compute_tracking_in(
                    &repo,
                    None,
                    TrackingPolicy::DEFAULT,
                    &session,
                    &stop,
                    &|_| {},
                );
                done.send(t.map(|t| t.is_some())).unwrap();
            });
            assert!(
                finished.recv_timeout(Duration::from_millis(300)).is_err(),
                "the listing ran while four places were taken"
            );
            assert_eq!(session.most_processes(), 0);
            drop(held);
            let ran = finished.recv_timeout(Duration::from_secs(20)).unwrap();
            assert!(ran.unwrap());
        });
        assert_eq!(session.most_processes(), 1, "the listing counts as alive");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn counts(ahead: u32, behind: u32) -> Track {
        Track::Counts(AheadBehind { ahead, behind })
    }

    #[test]
    fn the_track_text_is_read_in_all_its_forms() {
        assert_eq!(parse_track("").unwrap(), Track::InSync);
        assert_eq!(parse_track("[gone]").unwrap(), Track::Gone);
        assert_eq!(parse_track("[ahead 3]").unwrap(), counts(3, 0));
        assert_eq!(parse_track("[behind 14461]").unwrap(), counts(0, 14461));
        assert_eq!(parse_track("[ahead 1, behind 2]").unwrap(), counts(1, 2));
    }

    #[test]
    fn a_track_text_that_is_not_understood_is_unreadable_output() {
        for text in [
            "[ahead]",
            "[ahead x]",
            "ahead 1",
            "[sideways 1]",
            "[ahead 1, ahead 2]",
            "[ahead 99999999999]",
        ] {
            let e = parse_track(text).unwrap_err();
            assert!(
                matches!(e, Error::MalformedOutput { .. }),
                "{text:?}: {e:?}"
            );
        }
    }

    #[test]
    fn the_counting_run_gives_branch_upstream_and_track() {
        let out = b"refs/heads/main\0refs/remotes/origin/main\0[ahead 1]\n\
                    refs/heads/feature/x\0refs/remotes/origin/feature/x\0\n\
                    refs/heads/old\0refs/remotes/origin/old\0[gone]\n\
                    refs/heads/local-only\0\0\n";
        let lines = parse_tracked(out).unwrap();
        let got: Vec<_> = lines
            .iter()
            .map(|l| (l.branch.as_str(), l.upstream.as_str(), l.track))
            .collect();
        assert_eq!(
            got,
            [
                ("main", "refs/remotes/origin/main", counts(1, 0)),
                ("feature/x", "refs/remotes/origin/feature/x", Track::InSync),
                ("old", "refs/remotes/origin/old", Track::Gone),
                ("local-only", "", Track::InSync),
            ]
        );
    }

    #[test]
    fn a_counting_line_with_the_wrong_fields_is_unreadable_output() {
        for out in [
            &b"refs/heads/a\0x\n"[..],
            b"garbage\n",
            b"a\0b\0c\0d\n",
            b"refs/tags/v1\0\0\n",
        ] {
            let e = parse_tracked(out).unwrap_err();
            assert!(matches!(e, Error::MalformedOutput { .. }), "{out:?}: {e:?}");
        }
    }

    #[test]
    fn the_default_policy_counts_in_batches_with_a_safety_net_of_three_seconds() {
        assert_eq!(
            TrackingPolicy::DEFAULT,
            TrackingPolicy::Auto {
                budget: TrackingPolicy::BUDGET
            }
        );
        assert_eq!(TrackingPolicy::BUDGET, Duration::from_secs(3));
    }

    #[test]
    fn an_empty_tracking_knows_nothing() {
        let t = Tracking::empty();
        assert!(t.is_empty());
        assert_eq!(t.state("main"), None);
        let mut t = t;
        t.states.insert("main".into(), UpstreamState::Gone);
        assert_eq!(t.state("main"), Some(UpstreamState::Gone));
        assert_eq!(t.len(), 1);
    }
}
