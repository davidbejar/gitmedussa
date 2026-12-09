//! The state one watcher shares between the operating system's callback, its timer and the
//! owner: the pending classes, pause, the sink. No operating system call here; each platform
//! drives it, and the tests drive it with injected events and a fake clock.
//!
//! The timer rule every platform follows: at most one timer is armed at a time. A batch of
//! events arms one only when [`Hub::on_changes`] returns a time; when the timer fires,
//! [`Hub::on_timer`] either sends the signal or returns the next time. With nothing pending no
//! timer is armed, so an idle watcher never wakes up.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, RwLock};
use std::time::{Duration, Instant};

use super::classify::{Classifier, IgnoredDirs};
use super::coalesce::Coalescer;
use super::{CannotWatch, Changes, WatchSignal, MAX_WAIT, QUIET};

thread_local! {
    /// The hub whose callback this thread is running, as an address; 0 for none.
    static RUNNING: Cell<usize> = const { Cell::new(0) };
}

/// Marks this thread as running `hub`'s callback until dropped. A platform's stop path uses
/// [`in_callback_of`] to see that it was called from inside the sink, where waiting for the
/// callback to end would wait for itself.
#[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))]
pub(crate) struct CallbackScope {
    previous: usize,
}

#[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))]
impl CallbackScope {
    pub(crate) fn enter(hub: &Hub) -> CallbackScope {
        let previous = RUNNING.with(|r| r.replace(hub as *const Hub as usize));
        CallbackScope { previous }
    }
}

impl Drop for CallbackScope {
    fn drop(&mut self) {
        RUNNING.with(|r| r.set(self.previous));
    }
}

/// True when this thread is inside `hub`'s callback.
#[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))]
pub(crate) fn in_callback_of(hub: &Hub) -> bool {
    RUNNING.with(|r| r.get() == hub as *const Hub as usize)
}

/// The owner's callback.
pub(crate) type Sink = Box<dyn Fn(WatchSignal) + Send>;

/// The quiet window and the cap of the coalescing.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Timing {
    pub(crate) quiet: Duration,
    pub(crate) max_wait: Duration,
}

impl Timing {
    pub(crate) const DEFAULT: Timing = Timing {
        quiet: QUIET,
        max_wait: MAX_WAIT,
    };
}

#[derive(Debug)]
struct State {
    coalescer: Coalescer,
    paused: bool,
    missed: Changes,
    timer_armed: bool,
    lost: bool,
}

/// Code a test runs inside the hub (see `between_take_and_send`).
#[cfg(test)]
type Seam = Box<dyn Fn(&Hub) + Send>;

pub(crate) struct Hub {
    classifier: Classifier,
    ignored: RwLock<IgnoredDirs>,
    state: Mutex<State>,
    sink: Mutex<Option<Sink>>,
    stopped: AtomicBool,
    heard: AtomicU64,
    /// Runs in [`Hub::on_timer`] between taking the pending classes and sending them, so tests
    /// can force what another thread could do there.
    #[cfg(test)]
    between_take_and_send: Mutex<Option<Seam>>,
}

impl Hub {
    pub(crate) fn new(classifier: Classifier, sink: Sink, timing: Timing) -> Hub {
        Hub {
            classifier,
            ignored: RwLock::new(IgnoredDirs::default()),
            state: Mutex::new(State {
                coalescer: Coalescer::new(timing.quiet, timing.max_wait),
                paused: false,
                missed: Changes::NONE,
                timer_armed: false,
                lost: false,
            }),
            sink: Mutex::new(Some(sink)),
            stopped: AtomicBool::new(false),
            heard: AtomicU64::new(0),
            #[cfg(test)]
            between_take_and_send: Mutex::new(None),
        }
    }

    #[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))]
    pub(crate) fn classifier(&self) -> &Classifier {
        &self.classifier
    }

    /// Runs `f` with the classifier and the ignored folders, for one batch of events.
    #[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))]
    pub(crate) fn classify_with(
        &self,
        f: impl FnOnce(&Classifier, &IgnoredDirs) -> Changes,
    ) -> Changes {
        let ignored = self.ignored.read().unwrap_or_else(|e| e.into_inner());
        f(&self.classifier, &ignored)
    }

    /// One batch of `raw` events from the operating system, classified as `changes`, seen at
    /// `now`. Returns the time a timer must fire, when the caller must arm one.
    pub(crate) fn on_changes(&self, changes: Changes, raw: u64, now: Instant) -> Option<Instant> {
        self.heard.fetch_add(raw, Ordering::Relaxed);
        if changes.is_empty() || self.is_stopped() {
            return None;
        }
        let mut state = self.lock_state();
        if state.lost {
            return None;
        }
        if state.paused {
            state.missed |= changes;
            return None;
        }
        state.coalescer.add(changes, now);
        if state.timer_armed {
            return None;
        }
        state.timer_armed = true;
        state.coalescer.due()
    }

    /// The timer fired at `now`. Sends the pending classes if they are due. Returns the time the
    /// timer must fire again, if it must.
    pub(crate) fn on_timer(&self, now: Instant) -> Option<Instant> {
        let ready = {
            let mut state = self.lock_state();
            state.timer_armed = false;
            if state.paused || state.lost || self.is_stopped() {
                return None;
            }
            match state.coalescer.take_if_due(now) {
                Some(ready) => ready,
                None => {
                    let next = state.coalescer.due();
                    state.timer_armed = next.is_some();
                    return next;
                }
            }
        };
        #[cfg(test)]
        if let Some(f) = self.between_take_and_send.lock().unwrap().as_ref() {
            f(self);
        }
        self.send_changes(ready);
        None
    }

    /// Sends classes the timer took, unless a pause came in between: then they go to what
    /// [`Hub::resume`] returns. `paused` is read under the sink lock, which [`Hub::pause`] takes
    /// too, so no signal starts once a pause has returned.
    fn send_changes(&self, ready: Changes) {
        if self.is_stopped() {
            return;
        }
        let sink = self.sink.lock().unwrap_or_else(|e| e.into_inner());
        {
            let mut state = self.lock_state();
            if state.paused {
                state.missed |= ready;
                return;
            }
        }
        // Outside the state lock, so the sink may call pause or resume.
        if let Some(sink) = sink.as_ref() {
            sink(WatchSignal::Changed(ready));
        }
    }

    /// The watch stopped working: sends [`WatchSignal::Lost`] once, paused or not.
    pub(crate) fn lose(&self, reason: CannotWatch) {
        {
            let mut state = self.lock_state();
            if state.lost {
                return;
            }
            state.lost = true;
            state.coalescer.take_all();
        }
        self.deliver(WatchSignal::Lost(reason));
    }

    /// Waits for a sink call running on another thread, so that no change signal is sent once
    /// it returns. From inside the sink it does not wait: that call is the one running.
    pub(crate) fn pause(&self) {
        let _sink = if in_callback_of(self) {
            None
        } else {
            Some(self.sink.lock().unwrap_or_else(|e| e.into_inner()))
        };
        let mut state = self.lock_state();
        state.paused = true;
        let pending = state.coalescer.take_all();
        state.missed |= pending;
    }

    pub(crate) fn resume(&self) -> Changes {
        let mut state = self.lock_state();
        state.paused = false;
        std::mem::take(&mut state.missed)
    }

    pub(crate) fn set_ignored_dirs(&self, dirs: impl IntoIterator<Item = std::path::PathBuf>) {
        *self.ignored.write().unwrap_or_else(|e| e.into_inner()) = IgnoredDirs::new(dirs);
    }

    pub(crate) fn events_heard(&self) -> u64 {
        self.heard.load(Ordering::Relaxed)
    }

    /// From now on the sink is never called. The platform calls this first when it stops.
    pub(crate) fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
    }

    #[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))]
    pub(crate) fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }

    fn lock_state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Calls the sink unless stopped. The sink lock is held during the call; it is taken
    /// elsewhere only by [`Hub::release_sink`], after the platform made sure no callback runs.
    fn deliver(&self, signal: WatchSignal) {
        if self.is_stopped() {
            return;
        }
        let sink = self.sink.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(sink) = sink.as_ref() {
            sink(signal);
        }
    }

    /// Drops the sink (and what it holds). Only once no callback can be running.
    #[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))]
    pub(crate) fn release_sink(&self) {
        let sink = self.sink.lock().unwrap_or_else(|e| e.into_inner()).take();
        drop(sink);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::Arc;

    const QUIET: Duration = Duration::from_millis(200);
    const MAX: Duration = Duration::from_secs(5);

    pub(crate) fn recording() -> (Sink, Arc<Mutex<Vec<WatchSignal>>>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let into = Arc::clone(&seen);
        (Box::new(move |s| into.lock().unwrap().push(s)), seen)
    }

    /// A hub with a fake clock and the one-timer rule a platform follows.
    struct Driver {
        hub: Hub,
        seen: Arc<Mutex<Vec<WatchSignal>>>,
        timer: Option<Instant>,
        t0: Instant,
    }

    impl Driver {
        fn new() -> Driver {
            let classifier = Classifier::new(
                Some(PathBuf::from("/r")),
                PathBuf::from("/r/.git"),
                PathBuf::from("/r/.git"),
            );
            let (sink, seen) = recording();
            let timing = Timing {
                quiet: QUIET,
                max_wait: MAX,
            };
            Driver {
                hub: Hub::new(classifier, sink, timing),
                seen,
                timer: None,
                t0: Instant::now(),
            }
        }

        fn at(&self, us: u64) -> Instant {
            self.t0 + Duration::from_micros(us)
        }

        /// Fires every timer due up to `us`, then delivers a batch at `us`.
        fn event(&mut self, us: u64, changes: Changes) {
            self.advance(us);
            if let Some(at) = self.hub.on_changes(changes, 1, self.at(us)) {
                assert!(self.timer.is_none(), "one timer at a time");
                self.timer = Some(at);
            }
        }

        fn advance(&mut self, us: u64) {
            while let Some(at) = self.timer.filter(|at| *at <= self.at(us)) {
                self.timer = self.hub.on_timer(at);
            }
        }

        fn signals(&self) -> Vec<WatchSignal> {
            self.seen.lock().unwrap().clone()
        }
    }

    fn changed(c: Changes) -> WatchSignal {
        WatchSignal::Changed(c)
    }

    #[test]
    fn one_change_is_sent_after_the_quiet_window() {
        let mut d = Driver::new();
        d.event(0, Changes::WORK_FILES);
        d.advance(199_000);
        assert!(d.signals().is_empty());
        d.advance(200_000);
        assert_eq!(d.signals(), [changed(Changes::WORK_FILES)]);
        assert_eq!(d.timer, None, "nothing pending: no timer, no wake-up");
    }

    #[test]
    fn a_burst_of_ten_thousand_events_is_one_signal() {
        let mut d = Driver::new();
        for i in 0..10_000u64 {
            let class = if i == 5_000 {
                Changes::INDEX
            } else {
                Changes::WORK_FILES
            };
            d.event(i * 100, class);
        }
        d.advance(60_000_000);
        assert_eq!(d.signals(), [changed(Changes::WORK_FILES | Changes::INDEX)]);
    }

    #[test]
    fn a_burst_that_never_pauses_is_sent_at_the_cap() {
        let mut d = Driver::new();
        for i in 0..240u64 {
            d.event(i * 50_000, Changes::WORK_FILES);
        }
        // 12 s of events: one signal at 5 s, one at 10 s, then the end of the burst.
        d.advance(60_000_000);
        assert_eq!(d.signals().len(), 3, "{:?}", d.signals());
    }

    #[test]
    fn events_that_change_nothing_never_arm_a_timer() {
        let mut d = Driver::new();
        for i in 0..1_000u64 {
            d.event(i, Changes::NONE);
        }
        assert_eq!(d.timer, None);
        d.advance(60_000_000);
        assert!(d.signals().is_empty());
        assert_eq!(d.hub.events_heard(), 1_000, "raw events are counted");
    }

    #[test]
    fn paused_changes_are_kept_for_resume_and_never_sent() {
        let mut d = Driver::new();
        d.event(0, Changes::INDEX);
        d.hub.pause();
        d.event(10_000, Changes::REFS);
        d.event(20_000, Changes::STASH);
        d.advance(60_000_000);
        assert!(d.signals().is_empty(), "nothing is sent while paused");
        assert_eq!(
            d.hub.resume(),
            Changes::INDEX | Changes::REFS | Changes::STASH,
            "the pending change and those made while paused"
        );
        assert_eq!(d.hub.resume(), Changes::NONE, "taken once");
    }

    #[test]
    fn resume_with_nothing_missed_is_empty_and_sending_starts_again() {
        let mut d = Driver::new();
        d.hub.pause();
        d.advance(1_000_000);
        assert_eq!(d.hub.resume(), Changes::NONE);
        d.event(2_000_000, Changes::WORK_FILES);
        d.advance(3_000_000);
        assert_eq!(d.signals(), [changed(Changes::WORK_FILES)]);
    }

    #[test]
    fn a_timer_armed_before_pause_sends_nothing_after_it() {
        let mut d = Driver::new();
        d.event(0, Changes::WORK_FILES);
        d.hub.pause();
        d.advance(1_000_000);
        d.hub.resume();
        d.event(2_000_000, Changes::REFS);
        d.advance(3_000_000);
        assert_eq!(d.signals(), [changed(Changes::REFS)]);
    }

    #[test]
    fn a_pause_between_the_take_and_the_send_keeps_the_change_for_resume() {
        let mut d = Driver::new();
        *d.hub.between_take_and_send.lock().unwrap() = Some(Box::new(|hub| hub.pause()));
        d.event(0, Changes::WORK_FILES);
        d.advance(1_000_000);
        assert!(d.signals().is_empty(), "sent after pause returned");
        assert_eq!(d.hub.resume(), Changes::WORK_FILES);
    }

    #[test]
    fn the_ignore_rules_class_is_coalesced_and_kept_through_a_pause() {
        let rules = Changes::WORK_FILES | Changes::IGNORE_RULES;
        let mut d = Driver::new();
        d.event(0, Changes::WORK_FILES);
        d.event(10_000, rules);
        d.event(20_000, Changes::REFS);
        d.advance(60_000_000);
        assert_eq!(d.signals(), [changed(rules | Changes::REFS)]);
        d.hub.pause();
        d.event(70_000_000, rules);
        d.advance(80_000_000);
        assert_eq!(d.hub.resume(), rules, "kept for resume");
        assert_eq!(d.signals().len(), 1, "nothing sent while paused");
    }

    #[test]
    fn an_overflow_with_an_ignore_rule_change_is_a_rescan() {
        // A rescan stands for every class; the rules class may come with it or not.
        let mut d = Driver::new();
        d.event(0, Changes::WORK_FILES | Changes::IGNORE_RULES);
        d.event(10_000, Changes::RESCAN);
        d.advance(60_000_000);
        let [WatchSignal::Changed(c)] = d.signals()[..] else {
            panic!("{:?}", d.signals());
        };
        assert!(c.contains(Changes::RESCAN), "{c:?}");
    }

    #[test]
    fn a_lost_watch_is_reported_once_and_then_silent() {
        let mut d = Driver::new();
        d.event(0, Changes::WORK_FILES);
        d.hub.lose(CannotWatch::ReadFailed(5));
        d.hub.lose(CannotWatch::Internal);
        d.event(10_000, Changes::REFS);
        d.advance(60_000_000);
        assert_eq!(d.signals(), [WatchSignal::Lost(CannotWatch::ReadFailed(5))]);
    }

    #[test]
    fn a_lost_watch_is_reported_even_while_paused() {
        let d = Driver::new();
        d.hub.pause();
        d.hub.lose(CannotWatch::ReadFailed(5));
        assert_eq!(d.signals(), [WatchSignal::Lost(CannotWatch::ReadFailed(5))]);
    }

    #[test]
    fn nothing_is_sent_once_stopped() {
        let mut d = Driver::new();
        d.event(0, Changes::WORK_FILES);
        d.hub.stop();
        d.advance(60_000_000);
        d.hub.lose(CannotWatch::Internal);
        assert!(d.signals().is_empty());
        assert_eq!(d.hub.on_changes(Changes::REFS, 1, d.at(70_000_000)), None);
    }

    #[test]
    fn ignored_dirs_apply_to_the_next_batch() {
        let d = Driver::new();
        let path = PathBuf::from("/r/target/out.o");
        let class = || d.hub.classify_with(|c, ig| c.classify(&path, ig));
        assert_eq!(class(), Changes::WORK_FILES);
        d.hub.set_ignored_dirs([PathBuf::from("target")]);
        assert_eq!(class(), Changes::NONE);
        d.hub.set_ignored_dirs([]);
        assert_eq!(class(), Changes::WORK_FILES);
    }

    #[test]
    fn releasing_the_sink_drops_what_it_holds() {
        let held = Arc::new(());
        let inside = Arc::clone(&held);
        let classifier = Classifier::new(None, PathBuf::from("/b"), PathBuf::from("/b"));
        let hub = Hub::new(
            classifier,
            Box::new(move |_| {
                let _ = &inside;
            }),
            Timing::DEFAULT,
        );
        assert_eq!(Arc::strong_count(&held), 2);
        hub.stop();
        hub.release_sink();
        assert_eq!(Arc::strong_count(&held), 1);
    }
}
