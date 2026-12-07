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
//!   refresh runs when the window comes back, with what was held, and always at least a rescan:
//!   a watch that hears nothing must not leave the view stale.
//! - **Each activation refreshes once**, watched or not, except the activation at launch.
//! - **Signals heard during a history load are reported** with the refresh that takes them
//!   ([`Start::heard_during_load`]): the refs were read beside the log, so a ref change heard
//!   then may not show in what the graph was built from.
//! - **Git stopped by its silence** ([`Outcome::GitStopped`]): nothing starts by itself until the
//!   next change on disk or a manual refresh; the window coming back or being activated does not
//!   start one.

use crate::watch::Changes;

use super::window::{refresh_allowed, RefreshRule, WindowFacts};

/// A refresh to start now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Start {
    /// Every class to refresh, merged since the last refresh started.
    pub changes: Changes,
    /// The part of `changes` that was heard while a history load ran.
    pub heard_during_load: Changes,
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
}

impl RefreshSchedule {
    /// The state when a repository is opened: its first load runs, nothing is pending. `facts`
    /// is what the window says at that moment.
    pub fn new(rule: RefreshRule, facts: WindowFacts) -> RefreshSchedule {
        RefreshSchedule { rule, facts }
    }

    /// The watcher heard `changes`.
    pub fn signal(&mut self, changes: Changes) -> Option<Start> {
        let _ = changes;
        None
    }

    /// A refresh the user asked for: everything is read, whether the window allows a refresh
    /// or not, once the first load is done and the refresh running has ended.
    pub fn refresh_now(&mut self) -> Option<Start> {
        None
    }

    /// The window's facts changed (or were read again).
    pub fn window_changed(&mut self, facts: WindowFacts) -> Option<Start> {
        let _ = (facts, self.rule, refresh_allowed);
        None
    }

    /// The repository's first load ended (finished, failed or stopped).
    pub fn first_load_finished(&mut self) -> Option<Start> {
        None
    }

    /// A refresh started a history load.
    pub fn history_load_started(&mut self) {}

    /// The history load of a refresh ended.
    pub fn history_load_finished(&mut self) {}

    /// The refresh that was started ended.
    pub fn refresh_finished(&mut self, outcome: Outcome) -> Option<Start> {
        let _ = outcome;
        None
    }

    /// True while a refresh runs.
    pub fn is_running(&self) -> bool {
        false
    }

    /// The classes waiting for the next refresh.
    pub fn pending(&self) -> Changes {
        Changes::NONE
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
            heard_during_load: Changes::NONE,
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
    fn a_signal_during_the_first_load_waits_for_it_and_is_reported_as_heard_during_a_load() {
        let mut s = RefreshSchedule::new(RefreshRule::WhileVisible, SHOWN);
        assert_eq!(s.signal(Changes::RESCAN), None);
        assert_eq!(s.refresh_now(), None, "not even a manual one");
        assert_eq!(
            s.first_load_finished(),
            Some(Start {
                changes: Changes::RESCAN,
                heard_during_load: Changes::RESCAN,
            })
        );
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
    fn a_ref_signal_heard_during_a_history_load_is_reported_with_the_next_refresh() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert!(s.signal(Changes::REFS).is_some());
        s.history_load_started();
        assert_eq!(s.signal(Changes::REFS), None);
        s.history_load_finished();
        assert_eq!(s.signal(Changes::WORK_FILES), None, "after the load");
        assert_eq!(
            s.refresh_finished(Outcome::Done),
            Some(Start {
                changes: Changes::REFS | Changes::WORK_FILES,
                heard_during_load: Changes::REFS,
            })
        );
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
            start(Changes::WORK_FILES | Changes::REFS | Changes::RESCAN)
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
        assert_eq!(
            s.window_changed(SHOWN),
            start(Changes::INDEX | Changes::RESCAN)
        );
    }

    #[test]
    fn the_window_coming_back_refreshes_once_even_with_no_signal() {
        for rule in [RefreshRule::WhileVisible, RefreshRule::WhileActive] {
            let mut s = ready(rule);
            assert_eq!(s.window_changed(HIDDEN), None);
            assert_eq!(s.window_changed(SHOWN), start(Changes::RESCAN), "{rule:?}");
            assert_eq!(s.window_changed(SHOWN), None, "{rule:?}: the same facts again");
        }
    }

    #[test]
    fn each_activation_refreshes_once_on_macos_too() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert_eq!(s.window_changed(BEHIND), None, "still visible: nothing to catch up");
        assert_eq!(s.window_changed(SHOWN), start(Changes::RESCAN));
    }

    #[test]
    fn the_activation_at_launch_is_not_a_comeback() {
        for rule in [RefreshRule::WhileVisible, RefreshRule::WhileActive] {
            // The window opens before the system says it is active.
            let mut s = RefreshSchedule::new(rule, BEHIND);
            assert_eq!(s.window_changed(SHOWN), None, "{rule:?}: during the first load");
            assert_eq!(s.first_load_finished(), None, "{rule:?}");
            let mut s = RefreshSchedule::new(rule, BEHIND);
            assert_eq!(s.first_load_finished(), None, "{rule:?}");
            assert_eq!(s.window_changed(SHOWN), None, "{rule:?}: after the first load");
        }
    }

    #[test]
    fn a_comeback_during_a_refresh_runs_once_after_it() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert!(s.signal(Changes::INDEX).is_some());
        assert_eq!(s.window_changed(HIDDEN), None);
        assert_eq!(s.window_changed(SHOWN), None);
        assert_eq!(s.refresh_finished(Outcome::Done), start(Changes::RESCAN));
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
        assert_eq!(s.window_changed(SHOWN), None, "coming back is not a change on disk");
        assert_eq!(s.window_changed(BEHIND), None);
        assert_eq!(s.window_changed(SHOWN), None, "nor is an activation");
        assert_eq!(s.signal(Changes::WORK_FILES), start(Changes::WORK_FILES));
    }

    #[test]
    fn after_git_was_stopped_a_manual_refresh_starts_one() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert!(s.signal(Changes::INDEX).is_some());
        assert_eq!(s.refresh_finished(Outcome::GitStopped), None);
        assert_eq!(s.refresh_now(), start(Changes::RESCAN));
        assert_eq!(s.refresh_finished(Outcome::Done), None);
        assert_eq!(s.window_changed(HIDDEN), None);
        assert_eq!(s.window_changed(SHOWN), start(Changes::RESCAN), "back to normal");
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
        assert_eq!(s.refresh_now(), start(Changes::INDEX | Changes::RESCAN));
    }

    #[test]
    fn a_manual_refresh_during_a_refresh_runs_once_after_it() {
        let mut s = ready(RefreshRule::WhileVisible);
        assert!(s.signal(Changes::INDEX).is_some());
        assert_eq!(s.refresh_now(), None);
        assert_eq!(s.refresh_now(), None);
        assert_eq!(s.refresh_finished(Outcome::Done), start(Changes::RESCAN));
        assert_eq!(s.refresh_finished(Outcome::Done), None);
    }
}
