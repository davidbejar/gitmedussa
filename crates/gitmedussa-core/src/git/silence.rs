//! What happens when Git does not answer: the silence watchdog.
//!
//! (Stub for the red commit: nothing is watched yet.)

use std::process::ExitStatus;
use std::sync::{Arc, Weak};
use std::time::Duration;

use crate::error::Error;

/// How long Git may be silent before the user is asked about a run the user started.
pub const USER_SILENCE: Duration = Duration::from_secs(30);

/// How long Git may be silent before a run started by a refresh is stopped.
pub const REFRESH_SILENCE: Duration = Duration::from_secs(45);

/// Who started a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunOrigin {
    /// The user asked for it.
    User,
    /// A refresh started it by itself.
    Refresh,
}

/// The user's answer to "Git is not answering. Keep waiting or stop?".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SilenceAnswer {
    /// Wait for another silent period.
    KeepWaiting,
    /// Stop the silent runs.
    Stop,
}

/// What the watchdog tells the application.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SilenceEvent {
    /// The runs of the user that are silent now. Empty: nobody is asked any more.
    Silent {
        /// The commands in words, for example `git log`.
        commands: Vec<String>,
    },
    /// A run started by a refresh was stopped.
    RefreshStopped {
        /// The command in words.
        command: String,
    },
}

/// Sets where the watchdog's events go.
pub fn set_silence_listener(_listener: impl Fn(SilenceEvent) + Send + Sync + 'static) {}

/// Answers the question the last [`SilenceEvent::Silent`] asked.
pub fn answer_silence(_answer: SilenceAnswer) {}

/// The silent periods.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Limits {
    pub(crate) user: Duration,
    pub(crate) refresh: Duration,
}

/// Where the events of many runs meet.
pub(crate) struct Hub {
    _limits: Limits,
}

impl Hub {
    pub(crate) fn global() -> Arc<Hub> {
        Arc::new(Hub {
            _limits: Limits {
                user: USER_SILENCE,
                refresh: REFRESH_SILENCE,
            },
        })
    }

    #[cfg(test)]
    pub(crate) fn with_limits(limits: Limits) -> Arc<Hub> {
        Arc::new(Hub { _limits: limits })
    }

    #[cfg(test)]
    pub(crate) fn listen(&self, _listener: impl Fn(SilenceEvent) + Send + Sync + 'static) {}

    pub(crate) fn answer(&self, _answer: SilenceAnswer) {}
}

/// What a run is watched under.
#[derive(Clone)]
pub(crate) struct Policy {
    origin: RunOrigin,
    hub: Arc<Hub>,
}

impl Policy {
    pub(crate) fn new(origin: RunOrigin) -> Policy {
        Policy {
            origin,
            hub: Hub::global(),
        }
    }

    #[cfg(test)]
    pub(crate) fn on(hub: &Arc<Hub>, origin: RunOrigin) -> Policy {
        Policy {
            origin,
            hub: Arc::clone(hub),
        }
    }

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

/// What the timer can stop.
pub(crate) trait Stop: Send + Sync {}

/// One watched run.
pub(crate) struct Watch;

impl Watch {
    pub(crate) fn register(
        _policy: &Policy,
        _label: &str,
        _target: Weak<dyn Stop>,
    ) -> Option<Watch> {
        None
    }

    pub(crate) fn blocked(&self) {}

    pub(crate) fn unblocked(&self) {}

    pub(crate) fn stopped_error(&self, _status: Option<ExitStatus>) -> Option<Error> {
        None
    }
}
