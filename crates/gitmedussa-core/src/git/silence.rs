//! What happens when Git does not answer: the silence watchdog.
//!
//! A run of `git` is *silent* while its reader is blocked waiting for output (or for the process
//! to exit) and nothing has come for a whole period. Time spent anywhere else does not count: a
//! consumer that has stopped reading, or a long-lived `cat-file` between two requests, is not
//! Git being silent. A stream that keeps producing rows never trips, however long it runs.
//!
//! - **Who started the run** is typed data, [`RunOrigin`], carried by the [`Git`](crate::Git)
//!   and the [`Repository`](crate::Repository) that run it, never by a run or a parameter. A run
//!   of the user's is *asked about* after [`USER_SILENCE`]: the application hears
//!   [`SilenceEvent::Silent`] and answers with [`answer_silence`]; nothing is stopped without
//!   that answer. A run of a refresh is *stopped by itself* after [`REFRESH_SILENCE`]; the
//!   application hears [`SilenceEvent::RefreshStopped`], and the run ends with
//!   [`Error::GitStopped`].
//! - **One question for all silent runs.** Opening a repository runs several `git` processes at
//!   once. The event lists every silent command; one answer applies to the commands the question
//!   named (the answer carries the list the user was looking at), so a run that turned silent
//!   after the question was drawn is not stopped unseen: it is asked about, with the next list.
//!   The list is empty when nothing is silent any more (Git answered, the run ended, or the
//!   user answered).
//! - **Keep waiting** starts a new silent period for every run that was silent: the question
//!   comes again after another full period without output.
//! - **Stopping** kills the process group (macOS) or the job object (Windows) of the run, see
//!   `tree.rs`: `SIGKILL` and `TerminateJobObject` cannot be ignored. The run's reader then
//!   sees the end of its output and reaps the process when it finishes or drops the run.
//!
//! # The automatic refresh
//!
//! The application's automatic refresh (a change on disk, the window coming back) starts its
//! status read, its refs read and its history load with [`RunOrigin::Refresh`]
//! (`LoadOptions::origin`, `Repository::with_origin`): Git being silent stops them after
//! [`REFRESH_SILENCE`] without asking. The window then shows a note in the status bar, which the
//! next refresh clears, and nothing is retried after [`Error::GitStopped`] until the next change
//! on disk or a manual refresh. The first open and a manual refresh are the user's.
//!
//! # The cost
//!
//! - **Threads.** One small thread (64 KiB stack) for the whole process, started by the first
//!   watched run. None per run.
//! - **Per read.** Two atomic stores, two atomic loads and one clock read on the reader's own
//!   thread, around a read that is blocked or copying a block of 64 KiB or more. Nothing per
//!   row.
//! - **Idle.** The thread sleeps until the earliest deadline of a run that is blocked in a
//!   read, and sleeps without a timeout when none is. A run that ends quickly leaves its
//!   deadline behind: the thread wakes once, at that deadline, finds nothing blocked, and
//!   sleeps for good. With no run, there are no wake-ups at all.
//! - **Memory.** About 100 bytes and a label per live run; the registry holds weak references,
//!   so a finished run costs nothing.
//!
//! # What is left out
//!
//! - A process that leaves its group on purpose (`setsid`) or, on Windows, one started in the
//!   microseconds before the job assignment, escapes the kill. Git does neither; its helpers
//!   (a lazy `git fetch` of an old partial clone, the real `git.exe` behind Git for Windows'
//!   wrapper) stay in the group or the job.
//! - A process stuck in the kernel (an unreachable network share) dies only when the system lets
//!   it. A run waiting for its exit looks at it less and less often (up to four times a second),
//!   and gives up after 30 seconds: the run ends with [`Error::GitStopped`], told once to a
//!   refresh's listener, and the process is left to the system.
//! - A grandchild that holds our end of stdout open after Git was killed would keep the reader
//!   from seeing the end; the group kill reaches it too.

use std::process::ExitStatus;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, Weak};
use std::time::{Duration, Instant};

use crate::error::Error;

/// How long Git may be silent before the user is asked about a run the user started.
pub const USER_SILENCE: Duration = Duration::from_secs(30);

/// How long Git may be silent before a run started by a refresh is stopped.
pub const REFRESH_SILENCE: Duration = Duration::from_secs(45);

/// The stack of the timer thread: it only reads atomics and calls the listener.
const TIMER_STACK: usize = 64 * 1024;

/// Who started a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunOrigin {
    /// The user asked for it (opening a repository, selecting a commit, opening a diff, a manual
    /// refresh): when Git is silent, the user is asked.
    User,
    /// A refresh started it by itself: when Git is silent, it is stopped.
    Refresh,
}

/// The user's answer to "Git is not answering. Keep waiting or stop?".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SilenceAnswer {
    /// Wait for another silent period before asking again.
    KeepWaiting,
    /// Stop the silent runs: each ends with [`Error::GitStopped`].
    Stop,
}

/// What the watchdog tells the application. The listener runs on the watchdog's thread or on a
/// reader's: it must hand the event over (send it on a channel) and return at once, and it must
/// not call back into this module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SilenceEvent {
    /// The runs of the user that are silent now, as commands in words (`git log`). Empty: nobody
    /// is asked any more, so a question on the screen goes.
    Silent {
        /// The commands in words, for example `git log`.
        commands: Vec<String>,
    },
    /// A run started by a refresh was stopped after [`REFRESH_SILENCE`]. Sent once, when the run
    /// ends.
    RefreshStopped {
        /// The command in words, for example `git status`.
        command: String,
    },
}

/// The silent periods of the process's watchdog: the product's, unless a test of the
/// application set its own first (see `set_test_silence_limits`, behind `test-support`).
static PROCESS_LIMITS: OnceLock<Limits> = OnceLock::new();

/// Gives this test process's watchdog the periods `user` and `refresh` instead of
/// [`USER_SILENCE`] and [`REFRESH_SILENCE`], so a test of the application can run the real
/// silence path without waiting the product's periods. Must come before the first `git` run
/// and the first listener: returns false, and changes nothing, once the watchdog started (or
/// the periods were set already). Only built with the `test-support` feature, which the
/// product's build never enables.
#[cfg(feature = "test-support")]
pub fn set_test_silence_limits(user: Duration, refresh: Duration) -> bool {
    PROCESS_LIMITS.set(Limits { user, refresh }).is_ok()
}

/// Sets where the watchdog's events go (one listener for the process; a later call replaces it).
pub fn set_silence_listener(listener: impl Fn(SilenceEvent) + Send + Sync + 'static) {
    Hub::global().listen(listener);
}

/// Answers the question a [`SilenceEvent::Silent`] asked. `shown` is the list of commands the
/// user was looking at when choosing: the answer applies to those runs only (a run that turned
/// silent after the question was drawn is asked about next). Returns at once: a stop is carried
/// out by the watchdog's thread. Does nothing when `shown` names no silent run.
pub fn answer_silence(answer: SilenceAnswer, shown: &[String]) {
    Hub::global().answer(answer, shown);
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panic while holding one of these locks leaves nothing half-done worth refusing.
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// Milliseconds since the first call, plus one: never zero, so zero can mean "not blocked".
fn now_ms() -> u64 {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    EPOCH.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

/// What tells the time to the watchdog: the real clock, or (in tests) one that only moves when
/// the test moves it, so that no test depends on how fast a thread or a process gets going.
enum Clock {
    Real,
    #[cfg(test)]
    Manual(AtomicU64),
}

impl Clock {
    fn now(&self) -> u64 {
        match self {
            Clock::Real => now_ms(),
            #[cfg(test)]
            Clock::Manual(at) => at.load(SeqCst) + 1,
        }
    }

    /// Whether the timer must be woken to see time pass (it cannot sleep until a real deadline).
    fn is_manual(&self) -> bool {
        match self {
            Clock::Real => false,
            #[cfg(test)]
            Clock::Manual(_) => true,
        }
    }
}

/// The silent periods.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Limits {
    pub(crate) user: Duration,
    pub(crate) refresh: Duration,
}

type Listener = Arc<dyn Fn(SilenceEvent) + Send + Sync>;

/// Where the events of many runs meet, with the timer that watches them. The application has one
/// (the global one); a test makes its own, with short periods and a timer of its own.
pub(crate) struct Hub {
    limits: Limits,
    listener: Mutex<Option<Listener>>,
    /// The runs of the user that are silent now and not yet answered.
    silent: Mutex<Vec<Arc<Entry>>>,
    timer: Arc<Timer>,
}

impl Hub {
    /// The hub of the process, with the product's periods (a test process may have set its
    /// own first).
    pub(crate) fn global() -> Arc<Hub> {
        static GLOBAL: OnceLock<Arc<Hub>> = OnceLock::new();
        Arc::clone(GLOBAL.get_or_init(|| {
            let limits = PROCESS_LIMITS.get_or_init(|| Limits {
                user: USER_SILENCE,
                refresh: REFRESH_SILENCE,
            });
            Hub::with_limits_inner(*limits, Clock::Real)
        }))
    }

    /// A hub with its own periods and timer, for tests.
    #[cfg(test)]
    pub(crate) fn with_limits(limits: Limits) -> Arc<Hub> {
        Hub::with_limits_inner(limits, Clock::Real)
    }

    /// A hub whose clock stands still until [`Hub::advance`] moves it: silence is decided by the
    /// test, not by how long a process or a thread takes to start.
    #[cfg(test)]
    pub(crate) fn with_manual_clock(limits: Limits) -> Arc<Hub> {
        Hub::with_limits_inner(limits, Clock::Manual(AtomicU64::new(0)))
    }

    fn with_limits_inner(limits: Limits, clock: Clock) -> Arc<Hub> {
        Arc::new(Hub {
            limits,
            listener: Mutex::new(None),
            silent: Mutex::new(Vec::new()),
            timer: Timer::new(clock),
        })
    }

    /// The time in milliseconds, on this hub's clock.
    fn now(&self) -> u64 {
        self.timer.clock.now()
    }

    pub(crate) fn listen(&self, listener: impl Fn(SilenceEvent) + Send + Sync + 'static) {
        *lock(&self.listener) = Some(Arc::new(listener));
    }

    fn emit(&self, event: SilenceEvent) {
        let listener = lock(&self.listener).clone();
        if let Some(listener) = listener {
            listener(event);
        }
    }

    /// Tells the listener which runs are silent now. Called with the list locked, so events
    /// keep the order of the changes.
    fn publish(&self, silent: &[Arc<Entry>]) {
        self.emit(SilenceEvent::Silent {
            commands: silent.iter().map(|e| e.label.clone()).collect(),
        });
    }

    /// The user's answer, for the silent runs that the question named: `shown` is the list of
    /// commands the user was looking at (a label counts once for each time it is named). A run
    /// that turned silent after the question was drawn is not among them: it stays asked about,
    /// and the new list goes out.
    pub(crate) fn answer(&self, answer: SilenceAnswer, shown: &[String]) {
        let mut silent = lock(&self.silent);
        let mut named: Vec<&str> = shown.iter().map(String::as_str).collect();
        let mut kept = Vec::with_capacity(silent.len());
        let mut answered = false;
        for entry in std::mem::take(&mut *silent) {
            let Some(at) = named.iter().position(|label| *label == entry.label) else {
                kept.push(entry);
                continue;
            };
            named.swap_remove(at);
            answered = true;
            // The choice is recorded before the question is let go of, so a look of the timer in
            // between finds the run chosen, never silent and unanswered.
            match answer {
                SilenceAnswer::KeepWaiting => entry.restart_wait(),
                SilenceAnswer::Stop => entry.stop_asked.store(true, SeqCst),
            }
            entry.asked.store(false, SeqCst);
        }
        *silent = kept;
        if !answered {
            return;
        }
        self.publish(&silent);
        drop(silent);
        // The thread carries a stop out, and plans the next question after a restart.
        self.timer.poke();
    }

    /// `entry` has been silent since `since` (a value of its `since`): asks the user about it,
    /// unless Git has answered in the meantime.
    fn ask(&self, entry: &Arc<Entry>, since: u64) {
        if entry.stop_asked.load(SeqCst) {
            return; // the user has chosen to stop it: the question must not come back
        }
        let mut silent = lock(&self.silent);
        if silent.iter().any(|e| Arc::ptr_eq(e, entry)) {
            return;
        }
        // Raise the flag, then look again: a reader that gets bytes now either sees the flag and
        // withdraws the question, or has already changed `since` and we do not ask.
        entry.asked.store(true, SeqCst);
        if entry.since.load(SeqCst) != since {
            entry.asked.store(false, SeqCst);
            return;
        }
        silent.push(Arc::clone(entry));
        self.publish(&silent);
    }

    /// Git answered, or the run ended: takes `entry` out of the question.
    fn withdraw(&self, entry: &Arc<Entry>) {
        let mut silent = lock(&self.silent);
        if let Some(at) = silent.iter().position(|e| Arc::ptr_eq(e, entry)) {
            silent.remove(at);
            self.publish(&silent);
        }
        entry.asked.store(false, SeqCst);
    }
}

impl Drop for Hub {
    fn drop(&mut self) {
        self.timer.close();
    }
}

/// What a run is watched under: who started it, and the hub that hears about it.
#[derive(Clone)]
pub(crate) struct Policy {
    origin: RunOrigin,
    hub: Arc<Hub>,
}

impl Policy {
    /// The policy of a run of `origin`, under the hub of the process.
    pub(crate) fn new(origin: RunOrigin) -> Policy {
        Policy {
            origin,
            hub: Hub::global(),
        }
    }

    /// The policy of a run of `origin` under `hub`, for tests.
    #[cfg(test)]
    pub(crate) fn on(hub: &Arc<Hub>, origin: RunOrigin) -> Policy {
        Policy {
            origin,
            hub: Arc::clone(hub),
        }
    }

    #[cfg(test)]
    pub(crate) fn origin(&self) -> RunOrigin {
        self.origin
    }

    pub(crate) fn with_origin(&self, origin: RunOrigin) -> Policy {
        Policy {
            origin,
            hub: Arc::clone(&self.hub),
        }
    }
}

impl std::fmt::Debug for Policy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Policy")
            .field("origin", &self.origin)
            .finish_non_exhaustive()
    }
}

impl PartialEq for Policy {
    fn eq(&self, other: &Policy) -> bool {
        self.origin == other.origin && Arc::ptr_eq(&self.hub, &other.hub)
    }
}

impl Eq for Policy {}

/// What the timer can stop: the process behind a run.
pub(crate) trait Stop: Send + Sync {
    /// Kills the run's process and everything it started, unless it has already ended, and marks
    /// `entry` stopped when it did. The decision and the kill are made under the one lock that
    /// also guards reaping, so a run is either stopped or ended, never both. False when nothing
    /// was killed.
    fn stop_silent(&self, entry: &Entry) -> bool;
}

/// One watched run, as the timer and the hub see it.
pub(crate) struct Entry {
    label: String,
    origin: RunOrigin,
    limit_ms: u64,
    hub: Arc<Hub>,
    target: Weak<dyn Stop>,
    /// When the reader started waiting, or zero when it is not waiting.
    since: AtomicU64,
    /// The value of `since` the timer has acted on already (a run of a refresh is stopped once
    /// per wait).
    handled: AtomicU64,
    /// The user has been asked about this run and has not answered.
    asked: AtomicBool,
    /// The user chose to stop it: the timer carries it out.
    stop_asked: AtomicBool,
    /// The process was killed because it did not answer.
    stopped: AtomicBool,
    /// The stop has been reported to the listener.
    reported: AtomicBool,
}

/// What the timer found to do about one run.
enum Check {
    /// Nothing, and no deadline.
    Idle,
    /// Look again at this time.
    Deadline(u64),
    /// Act now.
    Due(Action),
}

enum Action {
    /// Ask the user, because the wait that began at this value has gone on for a whole period.
    Ask(u64),
    /// Kill the process.
    Stop(u64),
}

impl Entry {
    /// Marks the run stopped. Called by [`Stop::stop_silent`] under the process lock.
    pub(crate) fn mark_stopped(&self) {
        self.stopped.store(true, SeqCst);
    }

    fn restart_wait(&self) {
        let current = self.since.load(SeqCst);
        if current != 0 {
            let _ = self
                .since
                .compare_exchange(current, self.hub.now(), SeqCst, SeqCst);
        }
    }

    fn check(&self, now: u64) -> Check {
        if self.stopped.load(SeqCst) {
            return Check::Idle;
        }
        let since = self.since.load(SeqCst);
        if self.stop_asked.load(SeqCst) {
            return Check::Due(Action::Stop(since));
        }
        if since == 0 || self.asked.load(SeqCst) || self.handled.load(SeqCst) == since {
            return Check::Idle;
        }
        let due = since + self.limit_ms;
        if now < due {
            return Check::Deadline(due);
        }
        Check::Due(match self.origin {
            RunOrigin::User => Action::Ask(since),
            RunOrigin::Refresh => Action::Stop(since),
        })
    }

    fn stop(&self) {
        if let Some(target) = self.target.upgrade() {
            target.stop_silent(self);
        }
    }
}

/// One watched run, held by its reader. Dropping it takes the run out of any question.
pub(crate) struct Watch {
    entry: Arc<Entry>,
}

impl Watch {
    /// Starts watching a run: `label` is its command in words, `target` the process to stop.
    /// `None` when the timer thread could not be started: the run then goes unwatched.
    pub(crate) fn register(policy: &Policy, label: &str, target: Weak<dyn Stop>) -> Option<Watch> {
        let hub = &policy.hub;
        let limit = match policy.origin {
            RunOrigin::User => hub.limits.user,
            RunOrigin::Refresh => hub.limits.refresh,
        };
        let entry = Arc::new(Entry {
            label: label.to_string(),
            origin: policy.origin,
            limit_ms: u64::try_from(limit.as_millis()).unwrap_or(u64::MAX).max(1),
            hub: Arc::clone(hub),
            target,
            since: AtomicU64::new(0),
            handled: AtomicU64::new(0),
            asked: AtomicBool::new(false),
            stop_asked: AtomicBool::new(false),
            stopped: AtomicBool::new(false),
            reported: AtomicBool::new(false),
        });
        hub.timer
            .add(Arc::downgrade(&entry))
            .then_some(Watch { entry })
    }

    /// The reader starts waiting for Git (a read, or the process's exit).
    pub(crate) fn blocked(&self) {
        let entry = &self.entry;
        let now = entry.hub.now();
        entry.since.store(now, SeqCst);
        if entry.asked.load(SeqCst) {
            entry.hub.withdraw(entry); // a question about an earlier wait
        }
        // The thread must look at this run by its deadline; wake it only if it sleeps past it.
        if now + entry.limit_ms < entry.hub.timer.next_wake.load(SeqCst) {
            entry.hub.timer.poke();
        }
    }

    /// The reader has what it waited for.
    pub(crate) fn unblocked(&self) {
        let entry = &self.entry;
        entry.since.store(0, SeqCst);
        if entry.asked.load(SeqCst) {
            entry.hub.withdraw(entry); // Git answered: the question goes
        }
    }

    /// The error of a run that was stopped for not answering, once its process has ended with
    /// `status`; `None` when it was not stopped, or when it had in fact ended well. Tells a
    /// refresh's listener, once.
    pub(crate) fn stopped_error(&self, status: Option<ExitStatus>) -> Option<Error> {
        let entry = &self.entry;
        if !entry.stopped.load(SeqCst) || status.is_some_and(|s| s.success()) {
            return None;
        }
        if !entry.reported.swap(true, SeqCst) && entry.origin == RunOrigin::Refresh {
            entry.hub.emit(SilenceEvent::RefreshStopped {
                command: entry.label.clone(),
            });
        }
        Some(Error::git_stopped(entry.label.as_str(), entry.origin))
    }

    /// The state between the user's choice to stop and the timer carrying it out.
    #[cfg(test)]
    pub(crate) fn choose_to_stop(&self) {
        self.entry.stop_asked.store(true, SeqCst);
    }

    /// What the timer does when it finds the run silent and the run is the user's.
    #[cfg(test)]
    pub(crate) fn ask_now(&self) {
        self.entry
            .hub
            .ask(&self.entry, self.entry.since.load(SeqCst));
    }

    /// Flags the run stopped without killing anything (a process that will not die).
    #[cfg(test)]
    pub(crate) fn mark_stopped(&self) {
        self.entry.mark_stopped();
    }

    /// Whether the run was stopped for not answering.
    pub(crate) fn was_stopped(&self) -> bool {
        self.entry.stopped.load(SeqCst)
    }

    /// Does what the timer does when the run's period is over and it is a refresh's run.
    #[cfg(test)]
    pub(crate) fn stop_now(&self) -> bool {
        self.entry
            .target
            .upgrade()
            .is_some_and(|t| t.stop_silent(&self.entry))
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.entry.since.store(0, SeqCst);
        if self.entry.asked.load(SeqCst) {
            self.entry.hub.withdraw(&self.entry);
        }
    }
}

/// The one thread that watches every run of a hub.
struct Timer {
    clock: Clock,
    state: Mutex<TimerState>,
    wake: Condvar,
    /// When the thread will next look, in [`now_ms`] time; `u64::MAX` while it is parked or
    /// scanning, so that anything that starts waiting then wakes it.
    next_wake: AtomicU64,
    /// How many times the thread has looked at the runs.
    #[cfg(test)]
    looks: AtomicU64,
    /// The value of `looks` when the thread last went to sleep: every look up to it is done.
    #[cfg(test)]
    settled: AtomicU64,
}

struct TimerState {
    entries: Vec<Weak<Entry>>,
    started: bool,
    closed: bool,
}

impl Timer {
    fn new(clock: Clock) -> Arc<Timer> {
        Arc::new(Timer {
            clock,
            state: Mutex::new(TimerState {
                entries: Vec::new(),
                started: false,
                closed: false,
            }),
            wake: Condvar::new(),
            next_wake: AtomicU64::new(u64::MAX),
            #[cfg(test)]
            looks: AtomicU64::new(0),
            #[cfg(test)]
            settled: AtomicU64::new(0),
        })
    }

    /// Registers a run; starts the thread on the first one. False if the thread cannot start.
    fn add(self: &Arc<Timer>, entry: Weak<Entry>) -> bool {
        let mut state = lock(&self.state);
        if state.entries.len() >= 32 {
            // Runs that ended are only dropped from the list when the thread looks; keep it short.
            state.entries.retain(|weak| weak.strong_count() > 0);
        }
        if !state.started {
            let timer = Arc::clone(self);
            let spawned = std::thread::Builder::new()
                .name("git-silence".into())
                .stack_size(TIMER_STACK)
                .spawn(move || timer.watch());
            if spawned.is_err() {
                return false;
            }
            state.started = true;
        }
        state.entries.push(entry);
        true
    }

    /// Makes the thread look at the runs again. Takes the lock the thread holds from its last
    /// look until it sleeps, so the wake-up cannot be lost.
    fn poke(&self) {
        let _state = lock(&self.state);
        self.wake.notify_one();
    }

    fn close(&self) {
        lock(&self.state).closed = true;
        self.wake.notify_all();
    }

    /// The thread: look at every run, act on the ones that are due, sleep until the next
    /// deadline (without a timeout when no run is waiting), repeat.
    fn watch(self: Arc<Timer>) {
        let mut state = lock(&self.state);
        loop {
            if state.closed {
                return;
            }
            #[cfg(test)]
            self.looks.fetch_add(1, SeqCst);
            self.next_wake.store(u64::MAX, SeqCst);
            let now = self.clock.now();
            let mut earliest: Option<u64> = None;
            let mut due: Vec<(Arc<Entry>, Action)> = Vec::new();
            state.entries.retain(|weak| {
                let Some(entry) = weak.upgrade() else {
                    return false;
                };
                match entry.check(now) {
                    Check::Idle => {}
                    Check::Deadline(at) => earliest = Some(earliest.map_or(at, |e| e.min(at))),
                    Check::Due(action) => due.push((entry, action)),
                }
                true
            });
            if !due.is_empty() {
                drop(state);
                for (entry, action) in due {
                    match action {
                        Action::Ask(since) => entry.hub.ask(&entry, since),
                        Action::Stop(since) => {
                            // Recorded before the stop is tried, whatever it finds: a run that
                            // ended meanwhile (nothing to kill) must not be found due again.
                            entry.handled.store(since, SeqCst);
                            entry.stop_asked.store(false, SeqCst);
                            entry.stop();
                        }
                    }
                }
                state = lock(&self.state);
                continue;
            }
            #[cfg(test)]
            self.settled.store(self.looks.load(SeqCst), SeqCst);
            state = match earliest {
                None => self.wake.wait(state).unwrap_or_else(|e| e.into_inner()),
                // A clock that only the test moves has no real deadline to sleep until.
                Some(at) if self.clock.is_manual() => {
                    self.next_wake.store(at, SeqCst);
                    self.wake.wait(state).unwrap_or_else(|e| e.into_inner())
                }
                Some(at) => {
                    self.next_wake.store(at, SeqCst);
                    let wait = Duration::from_millis(at.saturating_sub(self.clock.now()));
                    self.wake
                        .wait_timeout(state, wait)
                        .unwrap_or_else(|e| e.into_inner())
                        .0
                }
            };
        }
    }
}

#[cfg(test)]
impl Hub {
    /// How many times the timer thread has looked at the runs.
    pub(crate) fn looks(&self) -> u64 {
        self.timer.looks.load(SeqCst)
    }

    /// Moves a manual clock forward and returns once the timer has looked at the runs again with
    /// the new time (and done what it found to do): what a test asserts next is settled.
    pub(crate) fn advance(&self, by: Duration) {
        let Clock::Manual(at) = &self.timer.clock else {
            panic!("only a hub with a manual clock can be advanced");
        };
        at.fetch_add(by.as_millis() as u64, SeqCst);
        // Read after the clock moved: a look counted past this value began after the move.
        let before = self.timer.looks.load(SeqCst);
        if !lock(&self.timer.state).started {
            return; // no run was ever watched: nothing looks
        }
        self.timer.poke();
        let end = Instant::now() + Duration::from_secs(20);
        while self.timer.settled.load(SeqCst) <= before {
            assert!(Instant::now() < end, "the timer never looked again");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}
