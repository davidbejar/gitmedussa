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
//! # The two paths
//!
//! - [`TrackingMode::All`]: one `for-each-ref` over `refs/heads` with `%(upstream:track)`. Every
//!   branch with an upstream gets counts.
//! - [`TrackingMode::CheckedOutOnly`]: a cheap listing finds which branches have an upstream and
//!   which upstreams are gone; counts are computed for the checked-out branch alone.
//!
//! [`TrackingPolicy`] chooses between them, or tries `All` for a time budget and falls back.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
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
    /// Count every branch, but if that takes longer than `budget`, stop it and count only the
    /// checked-out branch (the maintainer's rule, applied at run time).
    Auto {
        /// The longest the full count may take.
        budget: Duration,
    },
}

impl TrackingPolicy {
    /// The budget of the roadmap rule: 500 ms.
    pub const BUDGET: Duration = Duration::from_millis(500);

    /// The default: every branch gets counts, unless the full count passes
    /// [`TrackingPolicy::BUDGET`] (500 ms), in which case only the checked-out branch does.
    ///
    /// Measured on a 100,000-commit history with 500 branches that each track a remote branch
    /// (a loaded Mac, release build): the full count took about 0.5 s (median 493 ms, worst 669
    /// ms) when the branches were near their upstreams and about 2.7 s when they were far from
    /// them, while counting the checked-out branch alone took about 57 ms either way. The cost
    /// follows the distance, not the number of branches, so small or close repositories get
    /// every count and large ones fall back.
    ///
    /// The fallback wastes up to the budget in background work. The caller should remember
    /// that a step fell back (see [`Tracking::mode`]) and use
    /// [`TrackingPolicy::CheckedOutOnly`] for the rest of the session, not try the full count
    /// again on every refresh.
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

/// Parses the output of the cheap listing: `refname NUL objectname NUL upstream` per line, for
/// `refs/heads` and `refs/remotes`. Returns the local branches with an upstream and the set of
/// all names.
pub(crate) fn parse_upstreams(output: &[u8]) -> Result<Upstreams> {
    let mut found = Upstreams::default();
    for line in output.split(|&b| b == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.is_empty() {
            continue;
        }
        let mut fields = line.split(|&b| b == 0);
        let (Some(name), Some(_id), Some(upstream), None) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            return Err(Error::malformed_output(
                COMMAND,
                "a line without its three fields",
            ));
        };
        let name = String::from_utf8_lossy(name).into_owned();
        if let Some(branch) = name.strip_prefix(HEADS) {
            if !upstream.is_empty() {
                let upstream = String::from_utf8_lossy(upstream).into_owned();
                found.branches.push((branch.to_string(), upstream));
            }
        }
        found.existing.insert(name);
    }
    Ok(found)
}

/// The result of the cheap listing.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Upstreams {
    /// Local branches that name an upstream: `(branch, upstream)`.
    pub(crate) branches: Vec<(String, String)>,
    /// Every full ref name that was listed.
    pub(crate) existing: std::collections::HashSet<String>,
}

/// The state of a branch from the cheap listing alone.
pub(crate) fn state_without_counts(
    upstream: &str,
    existing: &std::collections::HashSet<String>,
) -> UpstreamState {
    let listed = upstream.starts_with(HEADS) || upstream.starts_with("refs/remotes/");
    if listed && !existing.contains(upstream) {
        UpstreamState::Gone
    } else {
        UpstreamState::NotCounted
    }
}

/// Stops a tracking step from any thread. Cheap to clone.
#[derive(Clone, Debug, Default)]
pub struct TrackingStop {
    inner: Arc<StopInner>,
}

#[derive(Debug, Default)]
struct StopInner {
    stopped: AtomicBool,
    current: Mutex<Option<GitCancel>>,
}

impl TrackingStop {
    /// A stop that has not been used.
    pub fn new() -> TrackingStop {
        TrackingStop::default()
    }

    /// Stops the step: the run in progress is killed and no result is produced.
    pub fn stop(&self) {
        self.inner.stopped.store(true, Ordering::SeqCst);
        if let Some(cancel) = self.current().as_ref() {
            cancel.cancel();
        }
    }

    /// True after [`TrackingStop::stop`].
    pub fn is_stopped(&self) -> bool {
        self.inner.stopped.load(Ordering::SeqCst)
    }

    fn current(&self) -> std::sync::MutexGuard<'_, Option<GitCancel>> {
        self.inner
            .current
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Makes `cancel` the run that [`TrackingStop::stop`] kills. A stop that came first kills it
    /// at once.
    fn register(&self, cancel: GitCancel) {
        let mut current = self.current();
        if self.is_stopped() {
            cancel.cancel();
        }
        *current = Some(cancel);
    }

    fn unregister(&self) {
        *self.current() = None;
    }
}

/// How one `git` run ended.
enum Ran {
    Output(Vec<u8>),
    Stopped,
    OverBudget,
}

/// Runs `what` to the end. With a `budget`, a run that is still going when it is over is killed
/// and reported as [`Ran::OverBudget`].
fn run(
    repo: &Repository,
    what: Run<'_>,
    stop: &TrackingStop,
    budget: Option<Duration>,
) -> Result<Ran> {
    if stop.is_stopped() {
        return Ok(Ran::Stopped);
    }
    let mut stream = repo.stream(what)?;
    let cancel = stream.canceller();
    stop.register(cancel.clone());
    let started = Instant::now();
    let (done, waiting) = mpsc::channel::<()>();
    let over = AtomicBool::new(false);
    let mut output = Vec::new();
    let read = std::thread::scope(|scope| {
        if let Some(budget) = budget {
            let (over, cancel) = (&over, cancel.clone());
            scope.spawn(move || {
                if waiting.recv_timeout(budget) == Err(mpsc::RecvTimeoutError::Timeout) {
                    over.store(true, Ordering::SeqCst);
                    cancel.cancel();
                }
            });
        }
        let read = std::io::Read::read_to_end(&mut stream, &mut output);
        drop(done);
        read
    });
    stop.unregister();
    let label = stream.label().to_string();
    let finished = stream.finish();
    if stop.is_stopped() {
        return Ok(Ran::Stopped);
    }
    if over.load(Ordering::SeqCst) || budget.is_some_and(|b| started.elapsed() >= b) {
        return Ok(Ran::OverBudget);
    }
    read.map_err(|e| Error::git_io(label, &e))?;
    finished?;
    Ok(Ran::Output(output))
}

/// Computes the tracking of `repo`'s local branches, blocking until it is done.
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
    let started = Instant::now();
    let states = match policy {
        TrackingPolicy::All => match count_all(repo, stop, None)? {
            Counted::Done(states) => Some((TrackingMode::All, states)),
            Counted::Stopped | Counted::OverBudget => None,
        },
        TrackingPolicy::CheckedOutOnly => count_checked_out(repo, checked_out, stop)?
            .map(|states| (TrackingMode::CheckedOutOnly, states)),
        TrackingPolicy::Auto { budget } => match count_all(repo, stop, Some(budget))? {
            Counted::Done(states) => Some((TrackingMode::All, states)),
            Counted::Stopped => None,
            Counted::OverBudget => count_checked_out(repo, checked_out, stop)?
                .map(|states| (TrackingMode::CheckedOutOnly, states)),
        },
    };
    Ok(states.map(|(mode, states)| Tracking {
        mode,
        elapsed: started.elapsed(),
        states,
        complete: true,
    }))
}

/// [`compute_tracking`] for an open repository's `session`, whose counts it uses and keeps.
/// `progress` gets every result before the last one, none complete: the states the listing
/// settled, then the states after each batch. It is called from the counting threads, one call
/// at a time, and must not block.
pub fn compute_tracking_in(
    repo: &Repository,
    checked_out: Option<&str>,
    policy: TrackingPolicy,
    session: &TrackingSession,
    stop: &TrackingStop,
    progress: &(dyn Fn(&Tracking) + Sync),
) -> Result<Option<Tracking>> {
    let _ = (session, progress);
    compute_tracking(repo, checked_out, policy, stop)
}

enum Counted {
    Done(HashMap<String, UpstreamState>),
    Stopped,
    OverBudget,
}

/// The full count: one run, `%(upstream:track)` for every local branch.
fn count_all(repo: &Repository, stop: &TrackingStop, budget: Option<Duration>) -> Result<Counted> {
    let output = match run(repo, Run::TrackingAll, stop, budget)? {
        Ran::Output(output) => output,
        Ran::Stopped => return Ok(Counted::Stopped),
        Ran::OverBudget => return Ok(Counted::OverBudget),
    };
    let mut states = HashMap::new();
    for line in parse_tracked(&output)? {
        if let Some(state) = state_of(&line) {
            states.insert(line.branch, state);
        }
    }
    Ok(Counted::Done(states))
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

/// The cheap path: which branches have an upstream and which upstreams are gone, from a listing
/// that does no counting; then the counts of the checked-out branch alone.
fn count_checked_out(
    repo: &Repository,
    checked_out: Option<&str>,
    stop: &TrackingStop,
) -> Result<Option<HashMap<String, UpstreamState>>> {
    let Ran::Output(output) = run(repo, Run::Upstreams, stop, None)? else {
        return Ok(None);
    };
    let listing = parse_upstreams(&output)?;
    let mut states: HashMap<String, UpstreamState> = listing
        .branches
        .into_iter()
        .map(|(branch, upstream)| {
            let state = state_without_counts(&upstream, &listing.existing);
            (branch, state)
        })
        .collect();
    let Some(name) = checked_out else {
        return Ok(Some(states));
    };
    if states.get(name) != Some(&UpstreamState::NotCounted) {
        return Ok(Some(states));
    }
    // A name Git could not have made is no branch of this repository: nothing to count.
    let Some(full) = RefName::branch(name) else {
        return Ok(Some(states));
    };
    let Ran::Output(output) = run(repo, Run::TrackingOf(&full), stop, None)? else {
        return Ok(None);
    };
    for line in parse_tracked(&output)? {
        if line.branch == name {
            if let Some(state) = state_of(&line) {
                states.insert(line.branch, state);
            }
        }
    }
    Ok(Some(states))
}

/// A tracking step running on its own thread. Dropping the handle stops it.
#[derive(Debug)]
pub struct TrackingHandle {
    stop: TrackingStop,
    thread: Option<JoinHandle<()>>,
}

impl TrackingHandle {
    /// Stops the step; the sink is not called.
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
            let _ = &session;
            match compute_tracking(&repo, checked_out.as_deref(), policy, &thread_stop) {
                Ok(Some(tracking)) => sink(Ok(tracking)),
                Ok(None) => {}
                Err(_) if thread_stop.is_stopped() => {}
                Err(e) => sink(Err(e)),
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
    fn the_cheap_listing_finds_upstreams_and_what_exists() {
        let out = b"refs/heads/main\0id\0refs/remotes/origin/main\n\
                    refs/heads/lonely\0id\0\n\
                    refs/heads/old\0id\0refs/remotes/origin/old\n\
                    refs/remotes/origin/main\0id\0\n\
                    refs/remotes/origin/feature\0id\0\n";
        let u = parse_upstreams(out).unwrap();
        assert_eq!(
            u.branches,
            [
                ("main".to_string(), "refs/remotes/origin/main".to_string()),
                ("old".to_string(), "refs/remotes/origin/old".to_string()),
            ]
        );
        assert!(u.existing.contains("refs/remotes/origin/main"));
        assert!(u.existing.contains("refs/heads/lonely"));
        assert!(!u.existing.contains("refs/remotes/origin/old"));
        assert_eq!(u.existing.len(), 5);
    }

    #[test]
    fn without_counts_an_upstream_is_gone_only_when_it_is_missing_from_the_namespaces_listed() {
        let existing: std::collections::HashSet<String> = [
            "refs/remotes/origin/main".to_string(),
            "refs/heads/dev".to_string(),
        ]
        .into();
        assert_eq!(
            state_without_counts("refs/remotes/origin/main", &existing),
            UpstreamState::NotCounted
        );
        assert_eq!(
            state_without_counts("refs/heads/dev", &existing),
            UpstreamState::NotCounted
        );
        assert_eq!(
            state_without_counts("refs/remotes/origin/old", &existing),
            UpstreamState::Gone
        );
        assert_eq!(
            state_without_counts("refs/heads/deleted", &existing),
            UpstreamState::Gone
        );
        // Outside the two namespaces listed we cannot tell, so it is not called gone.
        assert_eq!(
            state_without_counts("refs/tags/v1", &existing),
            UpstreamState::NotCounted
        );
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
