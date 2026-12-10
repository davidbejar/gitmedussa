//! When a refresh starts: one at a time, signals merged, held while the window does not allow
//! it. A pure state machine: it takes the watcher's signals, the window's facts and the ends of
//! loads and refreshes as inputs, and answers with the refresh to start, if any. It owns no
//! timer and no thread, so it costs nothing while nothing happens.
//!
//! - **One refresh at a time.** Signals that arrive during a refresh are merged (the union of
//!   their classes) and one more refresh runs after it. There is never a queue of refreshes.
//! - **Not during the first load.** A signal that arrives while the repository's first load
//!   runs waits for it.
//! - **Held while not allowed.** While the window does not allow a refresh (see
//!   [`refresh_allowed`]), signals are merged and held here; the watcher is not paused. One
//!   refresh runs when the window comes back, with what was held, and always as a catch-up
//!   ([`Start::catch_up`]): a watch that hears nothing must not leave the view stale.
//! - **Each activation refreshes once**, watched or not, except an activation during the first
//!   load (the one at launch): the first load reads everything as it is then. The window's scope
//!   may hand a pure catch-up of an unwatched repository straight back (see
//!   `UNWATCHED_CATCH_UP_QUIET` in the application): the schedule does not know the time.
//! - **Signals heard during a history load** are merged like any other: the refresh after it
//!   compares the history again when one of them can change it, so a ref change that the load's
//!   listing missed is not lost.
//! - **Held while its tab is in the background** ([`RefreshSchedule::set_shown`]): the same as a
//!   window that does not allow a refresh, except that being shown again starts one only when
//!   something is held. The watcher goes on; its signals wait for the tab.
//! - **Git stopped by its silence** ([`Outcome::GitStopped`]): nothing starts by itself until the
//!   next change on disk or a manual refresh; the window coming back or being activated does not
//!   start one. The window's scope asks for one retry after a pause (as a rescan signal, which
//!   clears the stop); the schedule has no timer.

use crate::watch::Changes;

use super::window::{refresh_allowed, RefreshRule, WindowFacts};

/// A refresh to start now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Start {
    /// Every class to refresh, merged since the last refresh started.
    pub changes: Changes,
    /// The window came back or was activated since the last refresh started: a catch-up is due,
    /// whatever the watcher heard (a watch can be deaf).
    pub catch_up: bool,
    /// The user asked for it (a manual refresh, alone or merged with signals): its runs are the
    /// user's, so Git being silent asks the user instead of stopping them.
    pub manual: bool,
}

/// How a refresh ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// It read what it had to and updated the view.
    Done,
    /// A read failed; the old view stays and a note says so.
    Failed,
    /// Git was silent for too long and the refresh's run was stopped.
    GitStopped,
}

/// The refresh state of one open repository. See the module documentation.
#[derive(Debug)]
pub struct RefreshSchedule {
    rule: RefreshRule,
    facts: WindowFacts,
    /// The window's facts let a refresh run.
    allowed: bool,
    /// The window has let a refresh run at least once: only then is allowing again a comeback.
    ever_allowed: bool,
    /// The repository's first load still runs.
    first_load: bool,
    /// A refresh runs.
    running: bool,
    /// The classes waiting for the next refresh.
    pending: Changes,
    /// The next refresh runs even if the window does not allow one (the user asked for it).
    forced: bool,
    /// The next refresh is the user's.
    manual: bool,
    /// The last refresh was stopped by Git's silence: the window starts nothing by itself.
    stopped: bool,
    /// `pending` holds a change on disk or the user's request, not only the window's catch-up.
    asked: bool,
    /// The window came back or was activated: the next refresh is a catch-up.
    catch_up: bool,
    /// The repository's tab is shown (see [`RefreshSchedule::set_shown`]).
    shown: bool,
}

impl RefreshSchedule {
    /// The state when a repository is opened: its first load runs, nothing is pending. `facts`
    /// is what the window says at that moment.
    pub fn new(rule: RefreshRule, facts: WindowFacts) -> RefreshSchedule {
        let allowed = refresh_allowed(rule, facts);
        RefreshSchedule {
            rule,
            facts,
            allowed,
            ever_allowed: allowed,
            first_load: true,
            running: false,
            pending: Changes::NONE,
            forced: false,
            manual: false,
            stopped: false,
            asked: false,
            catch_up: false,
            shown: true,
        }
    }

    /// The watcher heard `changes`.
    pub fn signal(&mut self, changes: Changes) -> Option<Start> {
        if changes.is_empty() {
            return None;
        }
        self.stopped = false;
        self.asked = true;
        self.pending |= changes;
        self.try_start()
    }

    /// A refresh the user asked for: everything is read, whether the window allows a refresh
    /// or not, once the first load is done and the refresh running has ended.
    pub fn refresh_now(&mut self) -> Option<Start> {
        self.stopped = false;
        self.asked = true;
        self.forced = true;
        self.manual = true;
        self.pending |= Changes::RESCAN;
        self.try_start()
    }

    /// The window's facts changed (or were read again).
    pub fn window_changed(&mut self, facts: WindowFacts) -> Option<Start> {
        let was_allowed = self.allowed;
        let was_active = self.facts.active;
        self.facts = facts;
        self.allowed = refresh_allowed(self.rule, facts);
        let comeback = self.ever_allowed && !was_allowed && self.allowed;
        // An activation during the first load (the one at launch) needs no refresh: the first
        // load reads everything as it is then.
        let activated = !self.first_load && !was_active && facts.active;
        self.ever_allowed |= self.allowed;
        if (comeback || activated) && !self.stopped {
            self.catch_up = true;
        }
        self.try_start()
    }

    /// The repository's tab is shown (`true`) or in the background. A background tab holds what
    /// it hears, as a window that does not allow a refresh does; shown again, it starts one
    /// refresh when something is held (a signal, or the window's catch-up), and none otherwise.
    /// A refresh the user asks for still runs. A new schedule is shown.
    pub fn set_shown(&mut self, shown: bool) -> Option<Start> {
        self.shown = shown;
        self.try_start()
    }

    /// The window's catch-up, asked for by the caller: what a window that comes back asks for,
    /// for a tab that comes back when nothing is known to have changed (a repository that is not
    /// watched hears nothing). Nothing is asked before the first load ended (it reads everything)
    /// or after a refresh that Git's silence stopped (that one is not run by itself), and not
    /// while a refresh runs (it reads what a catch-up would).
    pub fn catch_up_now(&mut self) -> Option<Start> {
        if self.first_load || self.stopped || self.running {
            return None;
        }
        self.catch_up = true;
        self.try_start()
    }

    /// The repository's first load ended (finished, failed or stopped).
    pub fn first_load_finished(&mut self) -> Option<Start> {
        self.first_load = false;
        self.try_start()
    }

    /// The refresh that was started ended.
    pub fn refresh_finished(&mut self, outcome: Outcome) -> Option<Start> {
        self.running = false;
        if outcome == Outcome::GitStopped && !self.asked {
            // Only the window's catch-up came meanwhile: it is not run by itself.
            self.stopped = true;
            self.pending = Changes::NONE;
            self.catch_up = false;
        }
        self.try_start()
    }

    /// True while a refresh runs.
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// The classes waiting for the next refresh.
    pub fn pending(&self) -> Changes {
        self.pending
    }

    /// Starts the pending refresh when nothing stands in the way.
    fn try_start(&mut self) -> Option<Start> {
        if self.running
            || self.first_load
            || (self.pending.is_empty() && !self.catch_up)
            || !((self.allowed && self.shown) || self.forced)
        {
            return None;
        }
        self.running = true;
        self.forced = false;
        self.asked = false;
        let start = Start {
            changes: self.pending,
            catch_up: self.catch_up,
            manual: std::mem::take(&mut self.manual),
        };
        self.catch_up = false;
        self.pending = Changes::NONE;
        Some(start)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHOWN: WindowFacts = WindowFacts {
        visible: true,
        active: true,
    };
    const BEHIND: WindowFacts = WindowFacts {
        visible: true,
        active: false,
    };
    const HIDDEN: WindowFacts = WindowFacts {
        visible: false,
        active: false,
    };

    /// A schedule whose first load has ended, in a shown and active window.
    fn ready(rule: RefreshRule) -> RefreshSchedule {
        let mut s = RefreshSchedule::new(rule, SHOWN);
        assert_eq!(s.first_load_finished(), None, "nothing was pending");
        s
    }

    fn start(changes: Changes) -> Option<Start> {
        Some(Start {
            changes,
            catch_up: false,
            manual: false,
        })
    }

    /// A refresh the user asked for, with the classes merged into it.
    fn manual(changes: Changes) -> Option<Start> {
        Some(Start {
            changes,
            catch_up: false,
            manual: true,
        })
    }

    /// A catch-up refresh of the window, with the classes held meanwhile.
    fn catch_up(changes: Changes) -> Option<Start> {
        Some(Start {
            changes,
            catch_up: true,
            manual: false,
        })
    }

    #[test]
    fn a_signal_starts_a_refresh_with_its_classes() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert_eq!(s.signal(Changes::WORK_FILES), start(Changes::WORK_FILES));
        assert!(s.is_running());
    }

    #[test]
    fn an_empty_signal_starts_nothing() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert_eq!(s.signal(Changes::NONE), None);
        assert!(!s.is_running());
    }

    #[test]
    fn a_signal_during_the_first_load_waits_for_it() {
        let mut s = RefreshSchedule::new(RefreshRule::WhileVisible, SHOWN);
        assert_eq!(s.signal(Changes::RESCAN), None);
        assert_eq!(s.refresh_now(), None, "not even a manual one");
        assert_eq!(s.first_load_finished(), manual(Changes::RESCAN));
    }

    #[test]
    fn signals_during_a_refresh_are_merged_into_one_more_refresh_after_it() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert!(s.signal(Changes::INDEX).is_some());
        assert_eq!(s.signal(Changes::WORK_FILES), None, "never two at once");
        assert_eq!(s.signal(Changes::REFS), None);
        assert_eq!(s.pending(), Changes::WORK_FILES | Changes::REFS);
        assert_eq!(
            s.refresh_finished(Outcome::Done),
            start(Changes::WORK_FILES | Changes::REFS)
        );
        assert_eq!(s.refresh_finished(Outcome::Done), None, "no queue");
        assert!(!s.is_running());
    }

    #[test]
    fn a_rescan_merged_with_other_classes_stays_a_rescan() {
        let mut s = ready(RefreshRule::WhileVisible);
        s.signal(Changes::INDEX);
        s.signal(Changes::RESCAN);
        s.signal(Changes::STASH);
        let next = s.refresh_finished(Outcome::Done).expect("one more");
        assert!(next.changes.contains(Changes::RESCAN));
    }

    #[test]
    fn while_hidden_on_macos_signals_are_held_and_one_refresh_runs_when_it_comes_back() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert_eq!(s.window_changed(HIDDEN), None);
        assert_eq!(s.signal(Changes::WORK_FILES), None);
        assert_eq!(s.signal(Changes::REFS), None);
        assert!(!s.is_running());
        assert_eq!(
            s.window_changed(SHOWN),
            catch_up(Changes::WORK_FILES | Changes::REFS)
        );
    }

    #[test]
    fn on_macos_a_visible_window_behind_another_still_refreshes() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert_eq!(s.window_changed(BEHIND), None);
        assert_eq!(s.signal(Changes::INDEX), start(Changes::INDEX));
    }

    #[test]
    fn on_windows_an_inactive_window_holds_signals_until_it_is_active_again() {
        let mut s = ready(RefreshRule::WhileActive);
        assert_eq!(s.window_changed(BEHIND), None);
        assert_eq!(s.signal(Changes::INDEX), None);
        assert_eq!(s.window_changed(SHOWN), catch_up(Changes::INDEX));
    }

    #[test]
    fn the_window_coming_back_refreshes_once_even_with_no_signal() {
        for rule in [RefreshRule::WhileVisible, RefreshRule::WhileActive] {
            let mut s = ready(rule);
            assert_eq!(s.window_changed(HIDDEN), None);
            assert_eq!(s.window_changed(SHOWN), catch_up(Changes::NONE), "{rule:?}");
            assert_eq!(
                s.window_changed(SHOWN),
                None,
                "{rule:?}: the same facts again"
            );
        }
    }

    #[test]
    fn each_activation_refreshes_once_on_macos_too() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert_eq!(
            s.window_changed(BEHIND),
            None,
            "still visible: nothing to catch up"
        );
        assert_eq!(s.window_changed(SHOWN), catch_up(Changes::NONE));
    }

    #[test]
    fn the_activation_at_launch_is_not_a_comeback() {
        // The window opens before the system says it is active; the first load reads everything
        // as it is then, so an activation during it needs no refresh of its own.
        for rule in [RefreshRule::WhileVisible, RefreshRule::WhileActive] {
            let mut s = RefreshSchedule::new(rule, BEHIND);
            assert_eq!(s.window_changed(SHOWN), None, "{rule:?}");
            assert_eq!(s.first_load_finished(), None, "{rule:?}");
            assert_eq!(
                s.window_changed(SHOWN),
                None,
                "{rule:?}: the same facts again"
            );
        }
    }

    #[test]
    fn a_window_that_opened_inactive_refreshes_on_its_first_activation_after_the_first_load() {
        for rule in [RefreshRule::WhileVisible, RefreshRule::WhileActive] {
            let mut s = RefreshSchedule::new(rule, BEHIND);
            assert_eq!(s.first_load_finished(), None, "{rule:?}");
            assert_eq!(s.window_changed(SHOWN), catch_up(Changes::NONE), "{rule:?}");
        }
    }

    #[test]
    fn a_comeback_during_a_refresh_runs_once_after_it() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert!(s.signal(Changes::INDEX).is_some());
        assert_eq!(s.window_changed(HIDDEN), None);
        assert_eq!(s.window_changed(SHOWN), None);
        assert_eq!(s.refresh_finished(Outcome::Done), catch_up(Changes::NONE));
    }

    #[test]
    fn a_refresh_that_finished_while_hidden_holds_what_came_meanwhile() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert!(s.signal(Changes::INDEX).is_some());
        s.signal(Changes::WORK_FILES);
        assert_eq!(s.window_changed(HIDDEN), None);
        assert_eq!(s.refresh_finished(Outcome::Done), None);
        assert_eq!(s.pending(), Changes::WORK_FILES);
    }

    #[test]
    fn after_git_was_stopped_nothing_starts_by_itself() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert!(s.signal(Changes::INDEX).is_some());
        assert_eq!(s.refresh_finished(Outcome::GitStopped), None);
        assert_eq!(s.window_changed(HIDDEN), None);
        assert_eq!(
            s.window_changed(SHOWN),
            None,
            "coming back is not a change on disk"
        );
        assert_eq!(s.window_changed(BEHIND), None);
        assert_eq!(s.window_changed(SHOWN), None, "nor is an activation");
        assert_eq!(s.signal(Changes::WORK_FILES), start(Changes::WORK_FILES));
    }

    #[test]
    fn a_catch_up_that_ended_is_not_run_again() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert_eq!(s.window_changed(HIDDEN), None);
        assert_eq!(s.window_changed(SHOWN), catch_up(Changes::NONE));
        assert_eq!(s.refresh_finished(Outcome::Done), None);
    }

    #[test]
    fn after_git_was_stopped_a_signal_runs_and_the_window_catches_up_again_after_it() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert!(s.window_changed(HIDDEN).is_none());
        assert!(s.window_changed(SHOWN).is_some());
        assert_eq!(s.refresh_finished(Outcome::GitStopped), None);
        assert_eq!(s.signal(Changes::INDEX), start(Changes::INDEX));
        assert_eq!(s.refresh_finished(Outcome::Done), None);
        assert_eq!(s.window_changed(HIDDEN), None);
        assert_eq!(
            s.window_changed(SHOWN),
            catch_up(Changes::NONE),
            "the change on disk ended the stop"
        );
    }

    #[test]
    fn after_git_was_stopped_a_manual_refresh_starts_one() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert!(s.signal(Changes::INDEX).is_some());
        assert_eq!(s.refresh_finished(Outcome::GitStopped), None);
        assert_eq!(s.refresh_now(), manual(Changes::RESCAN));
        assert_eq!(s.refresh_finished(Outcome::Done), None);
        assert_eq!(s.window_changed(HIDDEN), None);
        assert_eq!(
            s.window_changed(SHOWN),
            catch_up(Changes::NONE),
            "back to normal"
        );
    }

    #[test]
    fn a_change_heard_while_git_was_silent_runs_after_the_stop() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert!(s.signal(Changes::INDEX).is_some());
        assert_eq!(s.signal(Changes::WORK_FILES), None);
        assert_eq!(
            s.refresh_finished(Outcome::GitStopped),
            start(Changes::WORK_FILES)
        );
    }

    #[test]
    fn a_comeback_during_a_refresh_that_git_stopped_is_not_run_by_itself() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert!(s.signal(Changes::INDEX).is_some());
        assert_eq!(s.window_changed(HIDDEN), None);
        assert_eq!(s.window_changed(SHOWN), None);
        assert_eq!(s.refresh_finished(Outcome::GitStopped), None);
        assert_eq!(s.pending(), Changes::NONE);
        assert_eq!(s.window_changed(HIDDEN), None);
        assert_eq!(s.window_changed(SHOWN), None, "still stopped");
    }

    #[test]
    fn after_a_change_ran_once_git_being_stopped_before_is_forgotten() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert!(s.signal(Changes::INDEX).is_some());
        assert_eq!(s.signal(Changes::WORK_FILES), None);
        assert!(s.refresh_finished(Outcome::GitStopped).is_some());
        assert_eq!(s.refresh_finished(Outcome::Done), None);
        assert_eq!(s.window_changed(HIDDEN), None);
        assert_eq!(s.window_changed(SHOWN), catch_up(Changes::NONE));
    }

    #[test]
    fn a_failed_refresh_is_not_retried_by_itself() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert!(s.signal(Changes::INDEX).is_some());
        assert_eq!(s.refresh_finished(Outcome::Failed), None);
        assert_eq!(s.pending(), Changes::NONE);
        assert_eq!(s.signal(Changes::INDEX), start(Changes::INDEX));
    }

    #[test]
    fn a_manual_refresh_runs_while_the_window_does_not_allow_one() {
        let mut s = ready(RefreshRule::WhileActive);
        assert_eq!(s.window_changed(BEHIND), None);
        assert_eq!(s.signal(Changes::INDEX), None);
        assert_eq!(s.refresh_now(), manual(Changes::INDEX | Changes::RESCAN));
    }

    #[test]
    fn a_manual_refresh_during_a_refresh_runs_once_after_it() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert!(s.signal(Changes::INDEX).is_some());
        assert_eq!(s.refresh_now(), None);
        assert_eq!(s.refresh_now(), None);
        assert_eq!(s.refresh_finished(Outcome::Done), manual(Changes::RESCAN));
        assert_eq!(s.refresh_finished(Outcome::Done), None);
    }

    #[test]
    fn a_manual_refresh_merged_with_signals_is_the_users_and_the_next_one_is_not() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert!(s.signal(Changes::INDEX).is_some());
        s.refresh_now();
        s.signal(Changes::WORK_FILES);
        assert_eq!(
            s.refresh_finished(Outcome::Done),
            manual(Changes::RESCAN | Changes::WORK_FILES)
        );
        s.signal(Changes::INDEX);
        assert_eq!(s.refresh_finished(Outcome::Done), start(Changes::INDEX));
    }

    #[test]
    fn a_tab_in_the_background_holds_the_signals_and_refreshes_once_when_shown() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert_eq!(s.set_shown(false), None);
        assert_eq!(s.signal(Changes::WORK_FILES), None);
        assert_eq!(s.signal(Changes::REFS), None);
        assert!(!s.is_running());
        assert_eq!(
            s.set_shown(true),
            start(Changes::WORK_FILES | Changes::REFS),
            "one refresh, with what was held, and no catch-up of its own"
        );
        assert_eq!(s.refresh_finished(Outcome::Done), None);
    }

    #[test]
    fn a_catch_up_asked_for_by_the_caller_starts_one_refresh_with_no_classes() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert_eq!(s.catch_up_now(), catch_up(Changes::NONE));
        assert!(s.is_running());
        assert_eq!(s.catch_up_now(), None, "one at a time");
        assert_eq!(
            s.refresh_finished(Outcome::Done),
            None,
            "and no second one after it"
        );
    }

    #[test]
    fn a_catch_up_asked_for_by_the_caller_waits_for_a_tab_in_the_background() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert_eq!(s.set_shown(false), None);
        assert_eq!(s.catch_up_now(), None);
        assert_eq!(s.set_shown(true), catch_up(Changes::NONE));
    }

    #[test]
    fn a_catch_up_asked_for_by_the_caller_is_not_made_after_git_stopped_a_refresh() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert!(s.signal(Changes::WORK_FILES).is_some());
        assert_eq!(s.refresh_finished(Outcome::GitStopped), None);
        assert_eq!(
            s.catch_up_now(),
            None,
            "nothing starts by itself after a stop"
        );
        assert_eq!(s.set_shown(false), None);
        assert_eq!(s.set_shown(true), None, "and nothing was held for later");
    }

    #[test]
    fn a_catch_up_asked_for_by_the_caller_is_not_made_during_the_first_load() {
        let mut s = RefreshSchedule::new(RefreshRule::WhileVisible, SHOWN);
        assert_eq!(s.catch_up_now(), None);
        assert_eq!(
            s.first_load_finished(),
            None,
            "the first load read everything"
        );
    }

    #[test]
    fn a_tab_shown_again_with_nothing_held_refreshes_nothing() {
        for rule in [RefreshRule::WhileVisible, RefreshRule::WhileActive] {
            let mut s = ready(rule);
            assert_eq!(s.set_shown(false), None);
            assert_eq!(s.set_shown(true), None, "{rule:?}");
            assert!(!s.is_running());
        }
    }

    #[test]
    fn a_window_return_while_the_tab_is_in_the_background_waits_for_the_tab() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert_eq!(s.set_shown(false), None);
        assert_eq!(s.window_changed(HIDDEN), None);
        assert_eq!(s.window_changed(SHOWN), None, "the tab is not shown");
        assert_eq!(s.set_shown(true), catch_up(Changes::NONE));
    }

    #[test]
    fn a_refresh_that_runs_when_the_tab_goes_to_the_background_ends_and_the_next_waits() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert!(s.signal(Changes::INDEX).is_some());
        assert_eq!(s.set_shown(false), None);
        assert_eq!(s.signal(Changes::WORK_FILES), None);
        assert_eq!(s.refresh_finished(Outcome::Done), None, "held for the tab");
        assert_eq!(s.set_shown(true), start(Changes::WORK_FILES));
    }

    #[test]
    fn a_tab_in_the_background_does_not_hold_the_users_refresh() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert_eq!(s.set_shown(false), None);
        assert_eq!(s.refresh_now(), manual(Changes::RESCAN));
    }

    #[test]
    fn a_tab_shown_again_while_its_refresh_still_runs_starts_nothing_twice() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert!(s.signal(Changes::INDEX).is_some());
        assert_eq!(s.set_shown(false), None);
        assert_eq!(s.signal(Changes::REFS), None);
        assert_eq!(s.set_shown(true), None, "one refresh at a time");
        assert_eq!(s.set_shown(true), None, "shown twice is shown once");
        assert_eq!(s.refresh_finished(Outcome::Done), start(Changes::REFS));
        assert_eq!(s.refresh_finished(Outcome::Done), None);
    }

    #[test]
    fn a_tab_in_the_background_during_its_first_load_waits_for_the_tab_too() {
        let mut s = RefreshSchedule::new(RefreshRule::WhileVisible, SHOWN);
        assert_eq!(s.set_shown(false), None);
        assert_eq!(s.signal(Changes::WORK_FILES), None);
        assert_eq!(s.first_load_finished(), None, "held for the tab");
        assert_eq!(s.set_shown(true), start(Changes::WORK_FILES));
    }

    #[test]
    fn a_tab_in_the_background_after_git_stopped_its_refresh_starts_nothing_on_return() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert!(s.signal(Changes::INDEX).is_some());
        assert_eq!(s.refresh_finished(Outcome::GitStopped), None);
        assert_eq!(s.set_shown(false), None);
        assert_eq!(s.set_shown(true), None, "a stop is not undone by the tab");
    }

    #[test]
    fn a_tab_shown_again_in_a_hidden_window_waits_for_the_window() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert_eq!(s.window_changed(HIDDEN), None);
        assert_eq!(s.set_shown(false), None);
        assert_eq!(s.signal(Changes::INDEX), None);
        assert_eq!(s.set_shown(true), None, "the window is still hidden");
        assert_eq!(s.window_changed(SHOWN), catch_up(Changes::INDEX));
    }
}
