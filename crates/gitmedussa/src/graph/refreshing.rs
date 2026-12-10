//! The automatic refresh of the open repository, in the window: the watcher's signals, the
//! window's facts and the ends of reads go into the repository's [`RefreshSchedule`]; each refresh
//! it starts reads what its [`plan`] says: the status through the uncommitted panel, the history
//! through a comparison in the graph view.
//!
//! - The watcher is started by the repository's first load when it has opened the repository,
//!   before the history is read ([`Session::watch_with`]). Signals come tagged with the number of
//!   the watcher that sent them; a signal of a watcher that was replaced is dropped.
//! - A watcher that is lost, could not start, or is no longer on the folders it started on
//!   ([`WatchPort::still_valid`], checked on each activation and at the start of each refresh) is
//!   dropped: the automatic refresh is off, and the next history load starts a new one where it
//!   opens the repository. If that finds other folders than before, the repository is opened
//!   again at the same path.
//! - A watcher that is no longer valid while the repository's folder is not at its path any more
//!   (it was renamed or moved) shows [`REPOSITORY_GONE_NOTE`] and stops the automatic refreshes
//!   until the folder is there again; a manual refresh still runs. On Windows this is the only
//!   way to find out: the watch follows the folder to its new name and reports nothing. A
//!   repository with no watcher has nothing to ask: its next read that fails says it is gone.
//! - A catch-up with nothing heard reads the refs alone, in the background through the work
//!   tree's port, and loads the history only when they moved (or the read failed). Refs that
//!   moved, or a new history, although the watcher heard nothing since the last refresh, mean a
//!   deaf watch: everything is read, and the watcher starts again on the same folders.
//! - A repository that cannot be watched takes no catch-up on a window return when a refresh
//!   ended less than [`UNWATCHED_CATCH_UP_QUIET`] ago. The refresh that was skipped is handed
//!   back to the schedule unread; a manual refresh and a start with changes are never skipped.
//! - An automatic refresh that Git's silence stopped is retried once, after
//!   [`STOPPED_RETRY_AFTER`], as a rescan signal. A change on disk, a lost watch or a manual
//!   refresh in the meantime replaces it. A retry that is stopped too is not followed by
//!   another. A retry that falls due while the window does not allow a refresh is held by the
//!   schedule and runs once when it does. The timer is a task of the scope: closing the
//!   repository or dropping the window ends it.
//! - Errors keep what is shown and put a note in the status bar; the next refresh takes it away.
//! - The folders Git ignores as a whole are read for the watcher (decision item 16) after the
//!   first status read of an opened repository, as the user's, and after the status read of a
//!   refresh that [`reads_ignored_folders`], with that refresh's origin. A watcher started again
//!   gets a read of its own. A repository with no watcher reads none. See [`IgnoredReads`] for
//!   which list is given and when the status is read once more; a folder read never changes how
//!   its refresh ended.

use super::ignored_reads::{Found, IgnoredReads};
use super::record_at_rest::RecordAtRest;
use super::session::Session;
use super::view::{GraphView, RefreshEvent};
use super::wiring::StartLoad;
use crate::main_window::MainView;
use crate::page::PageId;
use crate::refresh::{lock, RefreshReason, Tagged, WatchHandoff, WatchSink};
use futures::StreamExt;
use gitmedussa_core::refresh::{
    plan, reads_ignored_folders, History, Outcome, Reads, RefreshRule, RefreshSchedule, Start,
    WatchState, WindowFacts,
};
use gitmedussa_core::refresh::{same_refs, same_stashes};
use gitmedussa_core::{Changes, Error, GitRef, ObjectId, RefKind, Result, RunOrigin, WatchSignal};
use gpui::{Context, Entity, Task, Window};
use std::path::Path;
use std::time::{Duration, Instant};

/// PROPOSAL: the note when the selected commit is not in the refreshed graph.
pub(crate) const COMMIT_GONE_NOTE: &str = "This commit no longer exists.";
/// PROPOSAL: the note when a refresh could not read the repository.
pub(crate) const REFRESH_FAILED_NOTE: &str = "Refresh failed. What is shown may be out of date.";
/// PROPOSAL: the note when the repository's folder is gone; the last view stays.
pub(crate) const REPOSITORY_GONE_NOTE: &str = "This repository is no longer there.";

/// A repository that cannot be watched takes no catch-up refresh on a window return when a
/// refresh ended less than this long ago (decision item 6). A parameter in code, 90 seconds for
/// now. A watched repository keeps its cheap catch-up on every return, and a manual Refresh is
/// never skipped.
pub const UNWATCHED_CATCH_UP_QUIET: Duration = Duration::from_secs(90);

/// An automatic refresh that Git's silence stopped is retried once by itself after this pause
/// (decision of 2026-12-08, second "Git time-out" row). A parameter in code, 3 minutes for now.
pub const STOPPED_RETRY_AFTER: Duration = Duration::from_secs(180);

/// The automatic refresh of one repository. Held by its scope; dropping it drops the watcher.
pub(crate) struct RefreshScope {
    schedule: RefreshSchedule,
    handoff: WatchHandoff,
    start_load: StartLoad,
    /// The graph's first load has ended.
    first_load_done: bool,
    /// The window was active when last told.
    active: bool,
    /// The window was activated while this page was in the background: the folder is checked
    /// when the page is shown again (see [`window_changed`]).
    check_owed: bool,
    /// The last history compare could not be used: the next refresh compares again.
    history_owed: bool,
    /// Who started the refresh that ended in the round of effects now running; cleared when it
    /// is over (see [`running_origin`]).
    just_ended: Option<RunOrigin>,
    /// The folder is no longer at the repository's path: no automatic refresh runs.
    gone: bool,
    /// The refresh running, if any.
    run: Option<Run>,
    /// When the last refresh that read everything it had to ended, on the executor's clock (the
    /// test clock in tests). The first load is not a refresh. A refresh that failed or was
    /// stopped by Git's silence does not count: what is shown may be out of date.
    last_done: Option<Instant>,
    /// The pause before the one retry of an automatic refresh that Git's silence stopped. The
    /// timer is this task: dropping it (a change on disk, a manual refresh, the scope) cancels it.
    retry_wait: Option<Task<()>>,
    /// The pause is over: the next refresh that starts is the retry. If it is stopped too, no
    /// other is tried.
    retry_attempt: bool,
    /// The refs-only read of the running refresh; dropped with the scope.
    refs_read: Option<Task<()>>,
    /// The watcher's raw event count when the repository was last at rest (the end of the first
    /// load or of the last refresh): a catch-up that finds a change although it has not moved
    /// since means a deaf watch. A change heard but not yet signalled has moved it.
    heard_at_rest: Option<u64>,
    /// The stash record as read when the graph was last built or compared (at the end of the
    /// first load and of each refresh that loaded the history, and by each catch-up): a
    /// catch-up compares the record with it, not with the stashes shown, so an entry the load
    /// does not take for a stash is no change while it stays.
    record_at_rest: RecordAtRest,
    /// The read of the record at rest; dropped with the scope.
    record_read: Option<Task<()>>,
    /// The reads of the ignored folders, for the watcher.
    ignored: IgnoredReads,
    /// The read of the ignored folders that runs; a newer one replaces it, and it is dropped
    /// with the scope.
    ignored_read: Option<Task<()>>,
    /// A list that lost a folder ended while a refresh ran: the status is read once more after
    /// it, unless that refresh is retried (see [`stale_reread`]).
    stale_owed: bool,
    /// A folder read of an automatic refresh was stopped by Git while a refresh ran: that
    /// refresh is retried as a stopped one is (see [`folder_read_stopped`]).
    retry_owed: bool,
    /// The last refresh that ended was stopped by Git (or its folder read was): nothing more is
    /// read for it until its retry, a change on disk or a manual refresh.
    last_stopped: bool,
    /// A watch was lost and the catch-up refresh it asks for has not started yet: the next
    /// refresh that starts is that catch-up (see [`Run::after_lost_watch`]).
    lost_watch_owed: bool,
    /// Applies the watchers' signals; dropped with the scope.
    _signals: Task<()>,
}

/// What a running refresh still waits for.
#[derive(Debug)]
struct Run {
    status: bool,
    history: bool,
    /// The refs-only read runs.
    refs: bool,
    /// The status was read (or is being read) in this refresh.
    status_asked: bool,
    /// The number of the panel's read that answers this refresh's status read.
    status_read: u64,
    /// This refresh loaded the history.
    compared: bool,
    outcome: Outcome,
    /// A catch-up with nothing heard: a new history then suggests a deaf watch.
    quiet_catch_up: bool,
    /// The watcher's raw event count when the repository was last at rest.
    heard: Option<u64>,
    /// Who started it: the user (a manual refresh) or the refresh itself. Every read it makes
    /// runs with it, so a silent Git stops an automatic refresh and asks about the user's.
    origin: RunOrigin,
    /// This refresh is the one retry after a stopped one.
    retry: bool,
    /// The refs read found the refs or the stash record moved while the status read of this
    /// refresh had not answered: the history comparison waits for the answer, because Git may
    /// have been stopped (see [`refs_read`]).
    compare_waits: bool,
    /// This refresh is the catch-up after a lost watch: the status bar says it refreshes.
    after_lost_watch: bool,
}

impl RefreshScope {
    /// The refresh of the repository whose first load took `handoff`, in a window with `facts`.
    pub(crate) fn new(
        id: PageId,
        mut handoff: WatchHandoff,
        start_load: StartLoad,
        facts: WindowFacts,
        cx: &mut Context<MainView>,
    ) -> RefreshScope {
        let signals = handoff.rx.take().map(|mut rx| {
            cx.spawn(async move |main, cx| {
                while let Some(tagged) = rx.next().await {
                    if main
                        .update(cx, |main, cx| on_signal(main, id, tagged, cx))
                        .is_err()
                    {
                        break;
                    }
                }
            })
        });
        RefreshScope {
            schedule: RefreshSchedule::new(RefreshRule::for_this_platform(), facts),
            handoff,
            start_load,
            first_load_done: false,
            active: facts.active,
            check_owed: false,
            history_owed: false,
            just_ended: None,
            gone: false,
            run: None,
            last_done: None,
            retry_wait: None,
            retry_attempt: false,
            refs_read: None,
            heard_at_rest: None,
            record_at_rest: RecordAtRest::default(),
            record_read: None,
            ignored: IgnoredReads::default(),
            ignored_read: None,
            stale_owed: false,
            retry_owed: false,
            last_stopped: false,
            lost_watch_owed: false,
            _signals: signals.unwrap_or_else(|| Task::ready(())),
        }
    }

    /// True when no watcher runs.
    pub(crate) fn is_off(&self) -> bool {
        lock(&self.handoff.slot).watch.is_none()
    }

    /// The number of the watcher that runs, if one does. A watcher in the slot is always the
    /// one the slot's last number was made for: a new number is made only to start a watcher,
    /// and only when none runs or in its place.
    fn watcher(&self) -> Option<u32> {
        let slot = lock(&self.handoff.slot);
        slot.watch.as_ref().map(|_| slot.generation)
    }

    /// Gives `dirs` to the watcher that runs, if it is `watcher`.
    fn give_ignored(&self, watcher: u32, dirs: Vec<std::path::PathBuf>) {
        let slot = lock(&self.handoff.slot);
        if slot.generation == watcher {
            if let Some(watch) = slot.watch.as_ref() {
                watch.set_ignored_dirs(dirs);
            }
        }
    }

    /// True when the first load has ended and no watcher runs: the repository cannot be watched
    /// (or the watch is lost and not yet started again). Before the first load has ended no
    /// watcher has been tried.
    pub(crate) fn is_unwatched(&self) -> bool {
        self.first_load_done && self.is_off()
    }

    /// True while the catch-up refresh after a lost watch runs.
    pub(crate) fn is_catching_up_after_lost_watch(&self) -> bool {
        self.run.as_ref().is_some_and(|run| run.after_lost_watch)
    }

    /// The watcher's raw event count, when one runs.
    fn heard(&self) -> Option<u64> {
        lock(&self.handoff.slot)
            .watch
            .as_ref()
            .map(|watch| watch.events_heard())
    }

    /// True when `start` is only the window's catch-up of a repository that cannot be watched
    /// and a refresh ended less than [`UNWATCHED_CATCH_UP_QUIET`] before `now`: nothing is read.
    /// A manual refresh, a start that carries a change (a lost watch's rescan) and a comparison
    /// that is owed never are.
    fn catch_up_is_quiet(&self, start: &Start, now: Instant) -> bool {
        self.is_off()
            && start.catch_up
            && start.changes.is_empty()
            && !start.manual
            && !self.history_owed
            && self.last_done.is_some_and(|ended| {
                now.saturating_duration_since(ended) < UNWATCHED_CATCH_UP_QUIET
            })
    }

    /// Asks the watcher, when one runs, whether its folders still lead where it started
    /// ([`WatchPort::still_valid`]). One that does not is dropped: the next load opens the
    /// repository again and starts a new one, on the same folders or on other ones. When the
    /// repository's folder is no longer at `path` either (it was renamed or moved: on Windows the
    /// watch follows the folder to its new name and says nothing), the repository is gone: false
    /// until it is there again. A repository with no watcher has nothing to ask; a failed read
    /// finds out that it is gone (see [`graph_refreshed`]).
    fn still_there(&mut self, path: &Path) -> bool {
        let invalid = lock(&self.handoff.slot)
            .watch
            .as_ref()
            .is_some_and(|watch| !watch.still_valid());
        if invalid {
            self.drop_watch();
            // What the watch did not hear is unknown: the quiet period does not apply.
            self.last_done = None;
            self.gone |= !path.exists();
        } else if self.gone && path.exists() {
            self.gone = false;
        }
        !self.gone
    }

    /// A change on disk or the user's request replaces the retry that waits or is due: it is
    /// not run on top of the refresh they start.
    fn cancel_retry(&mut self) {
        self.retry_wait = None;
        self.retry_attempt = false;
    }

    /// Starts the pause after which the stopped refresh is tried once more.
    fn wait_to_retry(&mut self, id: PageId, cx: &mut Context<MainView>) {
        self.retry_wait = Some(cx.spawn(async move |main, cx| {
            cx.background_executor().timer(STOPPED_RETRY_AFTER).await;
            main.update(cx, |main, cx| retry_due(main, id, cx)).ok();
        }));
    }

    /// Drops the watcher, if any (it no longer hears what it should).
    fn drop_watch(&mut self) {
        let old = lock(&self.handoff.slot).watch.take();
        drop(old);
    }

    /// A change was found that the watch did not signal since the last rest. When the watch
    /// has heard a change and not signalled it yet (it is in its debounce), it is not deaf: the
    /// classes it holds are taken and merged for the refresh after this one. Otherwise the
    /// watch is deaf and starts again.
    fn deaf_watch(&mut self) {
        let pending = lock(&self.handoff.slot)
            .watch
            .as_ref()
            .map_or(Changes::NONE, |watch| watch.take_pending());
        if pending.is_empty() {
            self.rewatch_now();
        } else {
            // A refresh runs now: the classes wait for the next one.
            let _ = self.schedule.signal(pending);
        }
    }

    /// Starts a watcher again at once, on the folders the last one watched.
    fn rewatch_now(&mut self) {
        let Some(roots) = lock(&self.handoff.slot).roots.clone() else {
            return;
        };
        let generation = {
            let mut slot = lock(&self.handoff.slot);
            slot.generation += 1;
            slot.generation
        };
        let tx = self.handoff.tx.clone();
        let sink: WatchSink = Box::new(move |signal| {
            let _ = tx.unbounded_send((generation, signal));
        });
        let started = (self.handoff.start)(&roots, sink).ok();
        let old = std::mem::replace(&mut lock(&self.handoff.slot).watch, started);
        drop(old);
    }
}

/// The scope's refresh, the graph and the repository's folder, when a repository with a refresh
/// is open.
fn parts(main: &mut MainView, id: PageId) -> Option<(Entity<GraphView>, std::path::PathBuf)> {
    let scope = main.scope_mut(id)?;
    scope.refresh.as_ref()?;
    Some((scope.graph.clone(), scope.path().to_path_buf()))
}

fn refresh_of(main: &mut MainView, id: PageId) -> Option<&mut RefreshScope> {
    main.scope_mut(id)?.refresh.as_mut()
}

/// Who started the refresh that runs now, or that ended a moment ago in the same round of
/// effects (a rebuild that has loaded everything says so before it tells the panel its refs):
/// the user for a manual one, the refresh itself for an automatic one. The user's when none
/// does (a first load, a load the user asked for).
pub(crate) fn running_origin(main: &mut MainView, id: PageId) -> RunOrigin {
    refresh_of(main, id)
        .and_then(|refresh| {
            refresh
                .run
                .as_ref()
                .map(|run| run.origin)
                .or(refresh.just_ended)
        })
        .unwrap_or(RunOrigin::User)
}

/// A watcher sent `signal`.
fn on_signal(
    main: &mut MainView,
    id: PageId,
    (generation, signal): Tagged,
    cx: &mut Context<MainView>,
) {
    let Some(refresh) = refresh_of(main, id) else {
        return;
    };
    if lock(&refresh.handoff.slot).generation != generation {
        return; // from a watcher that was replaced
    }
    let mut lost = false;
    let start = match signal {
        WatchSignal::Changed(changes) => {
            if !changes.is_empty() {
                refresh.cancel_retry();
            }
            refresh.schedule.signal(changes)
        }
        WatchSignal::Lost(_) => {
            refresh.cancel_retry();
            refresh.drop_watch();
            refresh.lost_watch_owed = true;
            lost = true;
            refresh.schedule.signal(Changes::RESCAN)
        }
    };
    if lost {
        main.notify_page(id, cx);
    }
    begin(main, id, start, cx);
}

/// Page `id` went to the background (`shown` false) or came back. In the background its watcher
/// goes on and what it hears is held; shown again, it refreshes once if something was heard
/// meanwhile (see [`RefreshSchedule::set_shown`]).
pub(crate) fn page_shown(main: &mut MainView, id: PageId, shown: bool, cx: &mut Context<MainView>) {
    let Some(refresh) = refresh_of(main, id) else {
        return;
    };
    let mut start = refresh.schedule.set_shown(shown);
    let (owed, unwatched) = (
        std::mem::take(&mut refresh.check_owed),
        refresh.is_unwatched(),
    );
    if shown {
        // A repository nobody watches may have changed while its tab was away: it is compared
        // once, as a window return does (and as that does, not within the quiet period of a
        // refresh).
        if start.is_none() && unwatched {
            if let Some(refresh) = refresh_of(main, id) {
                start = refresh.schedule.catch_up_now();
            }
        }
        // The window was activated while the tab was away: its folder is checked now.
        if owed && start.is_none() {
            check_folder(main, id, cx);
        }
    }
    begin(main, id, start, cx);
}

/// The user asked for a refresh.
pub(crate) fn refresh_now(
    main: &mut MainView,
    id: PageId,
    _reason: RefreshReason,
    cx: &mut Context<MainView>,
) {
    let Some(refresh) = refresh_of(main, id) else {
        return;
    };
    refresh.cancel_retry();
    let start = refresh.schedule.refresh_now();
    begin(main, id, start, cx);
}

/// The pause after a stopped automatic refresh is over: everything is read again, once. In a
/// window that does not allow a refresh the schedule holds it, and it runs when the window is
/// back; nothing forces it.
fn retry_due(main: &mut MainView, id: PageId, cx: &mut Context<MainView>) {
    let Some(refresh) = refresh_of(main, id) else {
        return;
    };
    refresh.retry_wait = None;
    refresh.retry_attempt = true;
    let start = refresh.schedule.signal(Changes::RESCAN);
    begin(main, id, start, cx);
}

/// The window's facts may have changed: on activation the watcher is checked first.
pub(crate) fn window_changed(
    main: &mut MainView,
    id: PageId,
    window: &Window,
    cx: &mut Context<MainView>,
) {
    let facts = WindowFacts {
        visible: window.is_visible(),
        active: window.is_window_active(),
    };
    let Some(refresh) = refresh_of(main, id) else {
        return;
    };
    let activated = facts.active && !refresh.active;
    refresh.active = facts.active;
    // Only the page shown reacts to the window: the others keep the schedule up to date (a
    // return is caught up when their tab is shown) and check their folder then.
    if activated {
        if main.is_active(id) {
            check_folder(main, id, cx);
        } else if let Some(refresh) = refresh_of(main, id) {
            refresh.check_owed = true;
        }
    }
    let Some(refresh) = refresh_of(main, id) else {
        return;
    };
    let start = refresh.schedule.window_changed(facts);
    begin(main, id, start, cx);
}

/// Asks the watcher whether the repository's folder is still where it was, on a window return
/// and at the start of each refresh (decision item 18). Returns false when the repository is
/// gone: the note says so, and the automatic refreshes stop (see [`RefreshScope::still_there`]).
fn check_folder(main: &mut MainView, id: PageId, cx: &mut Context<MainView>) -> bool {
    let Some(path) = main.scope_mut(id).map(|scope| scope.path().to_path_buf()) else {
        return true;
    };
    let Some(refresh) = refresh_of(main, id) else {
        return true;
    };
    let was_off = refresh.is_off();
    let there = refresh.still_there(&path);
    if refresh.is_off() != was_off {
        main.notify_page(id, cx);
    }
    if !there {
        if let Some(page) = main.page_mut(id) {
            page.set_refresh_note(REPOSITORY_GONE_NOTE, cx);
        }
    }
    there
}

/// The graph's load may have ended: the first one lets the refreshes start.
pub(crate) fn graph_changed(
    main: &mut MainView,
    id: PageId,
    graph: &Entity<GraphView>,
    cx: &mut Context<MainView>,
) {
    let ended = !matches!(
        graph.read(cx).load_status(),
        super::session::LoadStatus::Loading
    );
    let Some(refresh) = refresh_of(main, id) else {
        return;
    };
    if refresh.first_load_done || !ended {
        return;
    }
    refresh.first_load_done = true;
    // A first load that could not settle its stashes is compared again at the next refresh.
    refresh.history_owed |= graph.read(cx).stashes_unresolved();
    refresh.heard_at_rest = refresh.heard();
    read_record_at_rest(main, id, cx);
    let Some(refresh) = refresh_of(main, id) else {
        return;
    };
    let start = refresh.schedule.first_load_finished();
    begin(main, id, start, cx);
}

/// Starts the refresh `start`, when there is one.
fn begin(main: &mut MainView, id: PageId, start: Option<Start>, cx: &mut Context<MainView>) {
    let Some(start) = start else {
        return;
    };
    let Some((graph, path)) = parts(main, id) else {
        return;
    };
    // A manual refresh runs whatever this says; it then finds out for itself.
    if !check_folder(main, id, cx) && !start.manual {
        let Some(refresh) = refresh_of(main, id) else {
            return;
        };
        // Not run: handed back to the schedule at once. The note says why.
        refresh.lost_watch_owed = false;
        let next = refresh.schedule.refresh_finished(Outcome::Failed);
        begin(main, id, next, cx);
        return;
    }
    let now = cx.background_executor().now();
    if let Some(refresh) = refresh_of(main, id) {
        if refresh.catch_up_is_quiet(&start, now) {
            // Not run: handed back to the schedule at once, and the note stays as it is.
            let next = refresh.schedule.refresh_finished(Outcome::Done);
            begin(main, id, next, cx);
            return;
        }
    }
    main.clear_page_status_note(id, cx);
    let with_status = main
        .scope_mut(id)
        .is_some_and(|scope| scope.work_tree_mut().is_some());
    let Some(panels) = main.panels(id) else {
        return;
    };
    let uncommitted = panels.uncommitted.clone();
    let Some(refresh) = refresh_of(main, id) else {
        return;
    };
    let watch = if refresh.is_off() {
        WatchState::Off
    } else {
        WatchState::Watching
    };
    let plan = plan(&start, watch, refresh.history_owed);
    let mut run = Run {
        status: false,
        history: false,
        refs: false,
        status_asked: false,
        status_read: 0,
        compared: false,
        outcome: Outcome::Done,
        quiet_catch_up: start.catch_up && start.changes.is_empty(),
        heard: refresh.heard_at_rest,
        origin: if start.manual {
            RunOrigin::User
        } else {
            RunOrigin::Refresh
        },
        retry: std::mem::take(&mut refresh.retry_attempt),
        compare_waits: false,
        after_lost_watch: std::mem::take(&mut refresh.lost_watch_owed),
    };
    refresh.retry_wait = None;
    let origin = run.origin;
    // `Reads::STASHES` needs no read of its own: the stash list comes with each history load,
    // and a stash change compares the history.
    if plan.reads.contains(Reads::REMOTES) {
        // The left panel's remote names: the panel reads them only when it opens otherwise.
        panels
            .left
            .update(cx, |panel, cx| panel.read_remotes_again(origin, cx));
    }
    let port = main
        .scope_mut(id)
        .and_then(|scope| scope.work_tree_mut().map(|tree| tree.port.clone()));
    let Some(refresh) = refresh_of(main, id) else {
        return;
    };
    let mut refs_port = None;
    match (plan.history, port) {
        (History::Skip, _) => {}
        (History::IfRefsDiffer, Some(port)) => {
            run.refs = true;
            refs_port = Some(port);
        }
        // No port to read the refs with: the history load lists them.
        (History::IfRefsDiffer, None) | (History::Compare, _) => {
            compare(refresh, &graph, &path, watch, &mut run, cx);
        }
    }
    let read_status = with_status && plan.reads.contains(Reads::STATUS);
    run.status = read_status;
    run.status_asked = read_status;
    let done = !run.status && !run.history && !run.refs;
    refresh
        .ignored
        .want(read_status && reads_ignored_folders(&start));
    refresh.run = Some(run);
    // The status read first: when Git stops it, the refs read that ends after it starts no
    // history load.
    if read_status {
        ask_status(main, id, &uncommitted, origin, cx);
    }
    if let (Some(port), Some(refresh)) = (refs_port, refresh_of(main, id)) {
        let record_read = refresh.record_at_rest.start();
        refresh.refs_read = Some(cx.spawn(async move |main, cx| {
            let read = cx
                .background_executor()
                .spawn(async move {
                    let refs = port.read_refs(origin)?;
                    let record = port.read_stash_record(origin)?;
                    Ok((refs, record))
                })
                .await;
            main.update(cx, |main, cx| refs_read(main, id, read, record_read, cx))
                .ok();
        }));
    }
    if done {
        finish(main, id, cx);
    }
}

/// Starts the status read of the running refresh through the panel, and notes which read
/// answers it.
fn ask_status(
    main: &mut MainView,
    id: PageId,
    uncommitted: &Entity<crate::shell::uncommitted::UncommittedPanel>,
    origin: RunOrigin,
    cx: &mut Context<MainView>,
) {
    let number = uncommitted.update(cx, |panel, cx| panel.refresh_as(origin, cx));
    if let Some(run) = refresh_of(main, id).and_then(|refresh| refresh.run.as_mut()) {
        run.status_read = number;
    }
}

/// Starts the history load of `run` and its comparison with the rows shown.
fn compare(
    refresh: &mut RefreshScope,
    graph: &Entity<GraphView>,
    path: &Path,
    watch: WatchState,
    run: &mut Run,
    cx: &mut Context<MainView>,
) {
    let mut session = (refresh.start_load)(path, run.origin);
    if watch == WatchState::Off {
        // The load opens the repository again: the watcher starts there.
        session.on_opened(refresh.handoff.hook());
    }
    if graph.update(cx, |graph, cx| graph.check(session, cx)) {
        // Paid now; a load that cannot be used owes it again (`Retry`, `Failed`).
        refresh.history_owed = false;
        run.history = true;
        run.compared = true;
    } else {
        refresh.history_owed = true;
    }
}

/// What a catch-up reads instead of the history: the refs and the stash record.
type RefsAndRecord = (Vec<GitRef>, Vec<(ObjectId, usize)>);

/// Reads the stash record in the background as the record at rest: what a later catch-up
/// compares its own read with.
fn read_record_at_rest(main: &mut MainView, id: PageId, cx: &mut Context<MainView>) {
    let port = main
        .scope_mut(id)
        .and_then(|scope| scope.work_tree_mut().map(|tree| tree.port.clone()));
    let Some(refresh) = refresh_of(main, id) else {
        return;
    };
    let Some(port) = port else {
        return;
    };
    let number = refresh.record_at_rest.start();
    refresh.record_read = Some(cx.spawn(async move |main, cx| {
        let read = cx
            .background_executor()
            // Read by nobody's request: a silent listing (reftable) is stopped, not asked about.
            .spawn(async move { port.read_stash_record(RunOrigin::Refresh) })
            .await;
        main.update(cx, |main, _| {
            if let (Ok(record), Some(refresh)) = (read, refresh_of(main, id)) {
                refresh.record_at_rest.ended(number, record);
                refresh.record_read = None;
            }
        })
        .ok();
    }));
}

/// The refs-only read of the running refresh ended (its record read numbered `record_read`).
/// Refs and a stash record that equal the graph's end it; any that moved (a watch that missed
/// them) or a failed read compare the history and read everything, once the status read of the
/// same refresh has answered without Git being stopped.
fn refs_read(
    main: &mut MainView,
    id: PageId,
    read: Result<RefsAndRecord>,
    record_read: u64,
    cx: &mut Context<MainView>,
) {
    let Some((graph, _)) = parts(main, id) else {
        return;
    };
    let Some(refresh) = refresh_of(main, id) else {
        return;
    };
    refresh.refs_read = None;
    if !refresh.run.as_ref().is_some_and(|run| run.refs) {
        return;
    }
    let Some(mut run) = refresh.run.take() else {
        return;
    };
    run.refs = false;
    let same = read.as_ref().is_ok_and(|(refs, record)| {
        let graph = graph.read(cx);
        let shown: Vec<GitRef> = graph
            .refs()
            .iter()
            .filter(|r| r.kind != RefKind::Stash)
            .cloned()
            .collect();
        // Without a record at rest (its read failed or has not ended), the stashes shown.
        let same_record = match refresh.record_at_rest.record() {
            Some(at_rest) => at_rest == record,
            None => same_stashes(record, graph.stashes()),
        };
        same_refs(refs, &shown) && same_record
    });
    // Git stopped (this read, or the status read of the same refresh): the refresh ends as
    // stopped, and nothing more is read until the next change on disk or a manual refresh.
    if matches!(read, Err(Error::GitStopped { .. })) {
        run.outcome = Outcome::GitStopped;
    }
    let stopped = run.outcome == Outcome::GitStopped;
    if let Some((_, record)) = read.as_ref().ok().filter(|_| same && !stopped) {
        // Compared and found the same: the record at rest. (A record that differs is compared
        // by the history load, whose end reads the record at rest again; a stopped refresh
        // compared nothing.) This read is newer than an at-rest read still running: that one
        // is dropped.
        refresh.record_read = None;
        refresh.record_at_rest.ended(record_read, record.clone());
    }
    let moved = !same && !stopped;
    if moved && read.is_ok() && run.heard.is_some() && run.heard == refresh.heard() {
        // The watch heard nothing of a change of refs or stashes: it may be deaf.
        refresh.deaf_watch();
        run.quiet_catch_up = false;
    }
    // The status read of this refresh may still be out, and Git may have stopped it: nothing
    // more is started until it has answered, whichever of the two reads is handled first. The
    // wait costs the rest of the status read, and only in a catch-up that found the refs moved.
    run.compare_waits = moved && run.status;
    let compare_now = moved && !run.status;
    let done = !moved && !run.status && !run.history;
    refresh.run = Some(run);
    if compare_now {
        compare_moved(main, id, cx);
    } else if done {
        finish(main, id, cx);
    }
}

/// The refs (or the stash record) moved and nothing stopped the refresh: compares the history,
/// asks for the status when this refresh has not, and reads the remote names again.
fn compare_moved(main: &mut MainView, id: PageId, cx: &mut Context<MainView>) {
    let Some((graph, path)) = parts(main, id) else {
        return;
    };
    let with_status = main
        .scope_mut(id)
        .is_some_and(|scope| scope.work_tree_mut().is_some());
    let Some(panels) = main.panels(id) else {
        return;
    };
    let uncommitted = panels.uncommitted.clone();
    let Some(refresh) = refresh_of(main, id) else {
        return;
    };
    let Some(mut run) = refresh.run.take() else {
        return;
    };
    let watch = if refresh.is_off() {
        WatchState::Off
    } else {
        WatchState::Watching
    };
    compare(refresh, &graph, &path, watch, &mut run, cx);
    let read_status = with_status && !run.status_asked;
    run.status |= read_status;
    run.status_asked |= read_status;
    let done = !run.status && !run.history;
    let origin = run.origin;
    refresh.run = Some(run);
    if read_status {
        ask_status(main, id, &uncommitted, origin, cx);
    }
    // The refs moved: the remote names may have too.
    panels
        .left
        .update(cx, |panel, cx| panel.read_remotes_again(origin, cx));
    if done {
        finish(main, id, cx);
    }
}

/// The status read of the running refresh ended; `error` when it failed.
pub(crate) fn status_read(
    main: &mut MainView,
    id: PageId,
    read: std::result::Result<bool, &Error>,
    cx: &mut Context<MainView>,
) {
    let Some(panels) = main.panels(id) else {
        return;
    };
    let ended = panels.uncommitted.read(cx).reads_ended();
    let Some(refresh) = refresh_of(main, id) else {
        return;
    };
    let heard_now = refresh.heard();
    let mut deaf = false;
    let Some(run) = refresh.run.as_mut() else {
        // Not a refresh's read: the first one after the repository was opened.
        ignored_owed(main, id, RunOrigin::User, false, cx);
        return;
    };
    if !run.status || ended < run.status_read {
        return; // not this refresh's read, or an earlier one
    }
    run.status = false;
    if read == Ok(true) && run.quiet_catch_up && run.heard.is_some() && run.heard == heard_now {
        // The work tree changed although the watch heard nothing since the last rest.
        deaf = true;
        run.quiet_catch_up = false;
    }
    let error = read.err();
    let stopped = matches!(error, Some(Error::GitStopped { .. }));
    let (origin, retry) = (run.origin, run.retry);
    match error {
        Some(Error::GitStopped { .. }) => run.outcome = Outcome::GitStopped,
        Some(_) if run.outcome == Outcome::Done => run.outcome = Outcome::Failed,
        _ => {}
    }
    // The comparison the refs read found and held back starts now, unless Git was stopped.
    let compare_now = std::mem::take(&mut run.compare_waits) && run.outcome != Outcome::GitStopped;
    let done = !run.history && !run.refs && !compare_now;
    if deaf {
        refresh.deaf_watch();
    }
    // After the deaf watch was started again: the folders go to the watcher that runs now.
    ignored_after_status(main, id, origin, retry, stopped, cx);
    if compare_now {
        compare_moved(main, id, cx);
    } else if done {
        finish(main, id, cx);
    }
}

/// The status read of the running refresh (started by `origin`; `retry` when it is the retry of
/// a stopped one) ended (`stopped`: Git did not answer it). A refresh that reads the ignored
/// folders reads them now, in place of any read still running; when Git was stopped they are
/// not asked for, and the watcher is left with no list, since the last one may be stale. Any
/// other refresh reads them only for a watcher that has had no read.
fn ignored_after_status(
    main: &mut MainView,
    id: PageId,
    origin: RunOrigin,
    retry: bool,
    stopped: bool,
    cx: &mut Context<MainView>,
) {
    let Some(refresh) = refresh_of(main, id) else {
        return;
    };
    if !refresh.ignored.take_wanted() {
        ignored_owed(main, id, origin, retry, cx);
        return;
    }
    if !stopped {
        read_ignored(main, id, origin, retry, cx);
        return;
    }
    if let Some(watcher) = refresh.watcher() {
        refresh.ignored_read = None;
        if let Some(give) = refresh.ignored.clear(watcher) {
            refresh.give_ignored(watcher, give.dirs);
        }
    }
}

/// Reads the ignored folders, as `origin`, when the watcher that runs has had no read: the
/// first one after the repository was opened, or one started again.
fn ignored_owed(
    main: &mut MainView,
    id: PageId,
    origin: RunOrigin,
    retry: bool,
    cx: &mut Context<MainView>,
) {
    let owed = refresh_of(main, id)
        .and_then(|refresh| {
            refresh
                .watcher()
                .map(|watcher| refresh.ignored.owed(watcher))
        })
        .unwrap_or(false);
    if owed {
        read_ignored(main, id, origin, retry, cx);
    }
}

/// Starts a read of the ignored folders in the background, as `origin`, for the watcher that
/// runs, in place of any read still running; `retry` when the refresh that starts it is the
/// retry of a stopped one. Nothing without a watcher or a work tree port.
fn read_ignored(
    main: &mut MainView,
    id: PageId,
    origin: RunOrigin,
    retry: bool,
    cx: &mut Context<MainView>,
) {
    let port = main
        .scope_mut(id)
        .and_then(|scope| scope.work_tree_mut().map(|tree| tree.port.clone()));
    let Some(refresh) = refresh_of(main, id) else {
        return;
    };
    let (Some(port), Some(watcher)) = (port, refresh.watcher()) else {
        return;
    };
    let number = refresh.ignored.start(watcher);
    refresh.ignored_read = Some(cx.spawn(async move |main, cx| {
        let found = cx
            .background_executor()
            .spawn(async move { port.ignored_folders(origin) })
            .await;
        main.update(cx, |main, cx| {
            ignored_read(main, id, number, watcher, retry, found, cx)
        })
        .ok();
    }));
}

/// The read of the ignored folders numbered `number`, started for `watcher` (by the retry of a
/// stopped refresh when `retry`), found `found`: its list goes to the watcher, unless a newer
/// read or another watcher took its place, or the watcher holds it already. A list that lost a
/// folder reads the status once more (see [`stale_reread`]). A read of an automatic refresh
/// that Git's watchdog stopped is retried (see [`folder_read_stopped`]).
fn ignored_read(
    main: &mut MainView,
    id: PageId,
    number: u64,
    watcher: u32,
    retry: bool,
    found: Found,
    cx: &mut Context<MainView>,
) {
    let Some(refresh) = refresh_of(main, id) else {
        return;
    };
    if !refresh.ignored.is_current(number) {
        return; // a newer read took its place
    }
    let current = refresh.watcher();
    let stopped = !retry
        && matches!(
            found,
            Err(Error::GitStopped {
                origin: RunOrigin::Refresh,
                ..
            })
        );
    let give = refresh.ignored.ended(number, watcher, current, found);
    refresh.ignored_read = None;
    if let Some(give) = give {
        refresh.give_ignored(watcher, give.dirs);
        if give.stale {
            stale_reread(main, id, cx);
        }
    }
    if stopped {
        folder_read_stopped(main, id, cx);
    }
}

/// A list lost a folder: changes in it were dropped while it was listed, so the status is read
/// once more, as a change of working files (a refresh that reads no folders, so this cannot
/// loop). While a refresh runs, after it. Not when the refresh it belongs to was stopped by Git
/// and nothing else runs next: its retry reads everything (decided rule: only a change on disk,
/// a lost watch or a manual refresh replaces the retry), or, when it is not retried, nothing is
/// read until one of those.
fn stale_reread(main: &mut MainView, id: PageId, cx: &mut Context<MainView>) {
    let Some(refresh) = refresh_of(main, id) else {
        return;
    };
    if refresh.run.is_some() {
        refresh.stale_owed = true;
        return;
    }
    // A retry waits only after a refresh that was stopped: `last_stopped` covers it.
    if refresh.last_stopped {
        return;
    }
    let start = refresh.schedule.signal(Changes::WORK_FILES);
    begin(main, id, start, cx);
}

/// A folder read of an automatic refresh (not of its retry) was stopped by Git's watchdog: the
/// refresh is retried as a stopped one is, once after [`STOPPED_RETRY_AFTER`], reading
/// everything, unless a retry waits already. While a refresh runs, decided when it ends.
/// Working choice of the main agent, an open question for the maintainer.
fn folder_read_stopped(main: &mut MainView, id: PageId, cx: &mut Context<MainView>) {
    let Some(refresh) = refresh_of(main, id) else {
        return;
    };
    if refresh.run.is_some() {
        refresh.retry_owed = true;
        return;
    }
    refresh.last_stopped = true;
    if refresh.retry_wait.is_none() {
        refresh.wait_to_retry(id, cx);
    }
}

/// The graph said what a refresh did to it.
pub(crate) fn graph_refreshed(
    main: &mut MainView,
    id: PageId,
    event: &RefreshEvent,
    cx: &mut Context<MainView>,
) {
    let Some((graph, path)) = parts(main, id) else {
        return;
    };
    match event {
        RefreshEvent::SelectedGone => {
            // Beside `HEAD`'s commit, selected in its place, until the user selects something.
            if let Some(panels) = main.panels(id) {
                panels
                    .details
                    .update(cx, |panel, cx| panel.set_note(Some(COMMIT_GONE_NOTE), cx));
            }
            return;
        }
        RefreshEvent::RowsMoved => return,
        RefreshEvent::Restart => {
            let Some(refresh) = refresh_of(main, id) else {
                return;
            };
            let origin = refresh
                .run
                .as_ref()
                .map_or(RunOrigin::User, |run| run.origin);
            let session: Session = (refresh.start_load)(&path, origin);
            graph.update(cx, |graph, cx| graph.rebuild(session, cx));
            return;
        }
        RefreshEvent::Failed(error) => {
            let gone = !path.exists();
            if let Some(page) = main.page_mut(id) {
                page.set_refresh_note(
                    if gone {
                        REPOSITORY_GONE_NOTE
                    } else {
                        REFRESH_FAILED_NOTE
                    },
                    cx,
                );
            }
            let stopped = matches!(error, Error::GitStopped { .. });
            if let Some(refresh) = refresh_of(main, id) {
                refresh.history_owed = true;
                if let Some(run) = refresh.run.as_mut() {
                    run.outcome = if stopped {
                        Outcome::GitStopped
                    } else {
                        Outcome::Failed
                    };
                }
            }
        }
        RefreshEvent::Retry => {
            if let Some(refresh) = refresh_of(main, id) {
                refresh.history_owed = true;
            }
        }
        RefreshEvent::Labels | RefreshEvent::Rebuilt => {
            // A stash shown in the details panel follows its new number and message.
            let Some(panel) = main.panels(id).map(|panels| panels.stash) else {
                return;
            };
            let renamed = panel.read(cx).shown_stash().and_then(|shown| {
                graph
                    .read(cx)
                    .stashes()
                    .iter()
                    .find(|s| s.id == shown.id)
                    .cloned()
            });
            if let Some(stash) = renamed {
                panel.update(cx, |panel, cx| panel.retitle(&stash, cx));
            }
            let Some(refresh) = refresh_of(main, id) else {
                return;
            };
            // A rebuild whose load left its stashes unresolved owes a comparison: owed before
            // the end of this refresh can start the next one.
            if *event == RefreshEvent::Rebuilt && graph.read(cx).stashes_unresolved() {
                refresh.history_owed = true;
            }
            let deaf = *event == RefreshEvent::Rebuilt
                && refresh.run.as_ref().is_some_and(|run| {
                    run.quiet_catch_up && run.heard.is_some() && run.heard == refresh.heard()
                });
            if deaf {
                refresh.deaf_watch();
            }
        }
    }
    let Some(refresh) = refresh_of(main, id) else {
        return;
    };
    let Some(run) = refresh.run.as_mut() else {
        return;
    };
    if !run.history {
        return;
    }
    run.history = false;
    if !run.status && !run.refs {
        finish(main, id, cx);
    }
}

/// The running refresh has read everything it had to: the next one may start. A watcher started
/// again on other folders opens the repository again.
fn finish(main: &mut MainView, id: PageId, cx: &mut Context<MainView>) {
    let Some(refresh) = refresh_of(main, id) else {
        return;
    };
    let Some(run) = refresh.run.take() else {
        return;
    };
    refresh.just_ended = Some(run.origin);
    let main_view = cx.weak_entity();
    cx.defer(move |cx| {
        main_view
            .update(cx, |main, _| {
                if let Some(refresh) = refresh_of(main, id) {
                    refresh.just_ended = None;
                }
            })
            .ok();
    });
    let moved = std::mem::take(&mut lock(&refresh.handoff.slot).moved);
    refresh.heard_at_rest = refresh.heard();
    if run.outcome == Outcome::Done {
        refresh.last_done = Some(cx.background_executor().now());
    }
    if run.compared {
        read_record_at_rest(main, id, cx);
    }
    let Some(refresh) = refresh_of(main, id) else {
        return;
    };
    let mut next = refresh.schedule.refresh_finished(run.outcome);
    // A folder read of this refresh that Git stopped counts as a stop of the refresh for its
    // retry, and only for that (see [`folder_read_stopped`]).
    let stopped = run.outcome == Outcome::GitStopped || std::mem::take(&mut refresh.retry_owed);
    // An automatic refresh that Git's silence stopped is retried once, unless a change that came
    // meanwhile starts the next refresh, or this was the retry.
    if stopped && run.origin == RunOrigin::Refresh && !run.retry && next.is_none() && !moved {
        refresh.wait_to_retry(id, cx);
    }
    refresh.last_stopped = stopped;
    // The status read owed for a list that lost a folder (see [`stale_reread`]): one more
    // refresh, after the next one if there is one, unless this stopped refresh is retried or
    // ends the reads.
    if std::mem::take(&mut refresh.stale_owed) && !(stopped && next.is_none()) {
        let alone = refresh.schedule.signal(Changes::WORK_FILES);
        next = next.or(alone);
    }
    main.notify_page(id, cx);
    if moved {
        // Opened again in the same tab, which replaces the page. A page in the background
        // opens again when its tab is shown, not before.
        if main.is_active(id) {
            main.reload_page(id, cx);
        } else if let Some(page) = main.page_mut(id) {
            page.reopen_on_select = true;
        }
        return;
    }
    // A watcher this refresh started again (where its load opened the repository) gets its
    // list.
    ignored_owed(main, id, run.origin, run.retry, cx);
    begin(main, id, next, cx);
}
