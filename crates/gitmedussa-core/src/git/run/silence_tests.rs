//! The silence watchdog against the fake `git`: what is asked, what is stopped, what is kept.
//!
//! Every wait is an upper bound (a slow runner only makes a test longer), and no test asserts
//! that something took exactly as long as a sleep.

use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use super::command::GitCommand;
use crate::error::Error;
use crate::git::silence::{
    Hub, Limits, Policy, RunOrigin, SilenceAnswer, SilenceEvent, REFRESH_SILENCE, USER_SILENCE,
};
use crate::test_support::*;

/// The period the tests use for the runs they want to trip.
const SHORT: Duration = Duration::from_millis(300);

/// A period no test run reaches.
const NEVER: Duration = Duration::from_secs(600);

/// How long a test waits for something that has to happen (an upper bound).
const PATIENCE: Duration = Duration::from_secs(20);

fn fake(dir: &TempDir, mode: &str) -> PathBuf {
    let program = install_fake_git(&dir.path().join("bin"), mode);
    // Start it once first: the first start of a new program can be slow on some systems, and a
    // test about silence must not measure that.
    warm_up(&program);
    program
}

fn heartbeat(dir: &TempDir) -> PathBuf {
    dir.path().join("bin").join("heartbeat")
}

/// The events a hub sent, in order, and a way to wait for them.
#[derive(Clone, Default)]
struct Events {
    log: Arc<(Mutex<Vec<SilenceEvent>>, Condvar)>,
}

impl Events {
    fn all(&self) -> Vec<SilenceEvent> {
        self.log.0.lock().unwrap().clone()
    }

    fn wait_for(&self, what: &str, done: impl Fn(&[SilenceEvent]) -> bool) {
        let (lock, changed) = &*self.log;
        let end = Instant::now() + PATIENCE;
        let mut events = lock.lock().unwrap();
        while !done(&events) {
            let left = end.saturating_duration_since(Instant::now());
            assert!(!left.is_zero(), "no event for: {what}; got {events:?}");
            events = changed.wait_timeout(events, left).unwrap().0;
        }
    }
}

fn hub(user: Duration, refresh: Duration) -> (Arc<Hub>, Events) {
    let hub = Hub::with_limits(Limits { user, refresh });
    let events = Events::default();
    let sink = events.clone();
    hub.listen(move |event| {
        sink.log.0.lock().unwrap().push(event);
        sink.log.1.notify_all();
    });
    (hub, events)
}

fn silent(commands: &[&str]) -> SilenceEvent {
    SilenceEvent::Silent {
        commands: commands.iter().map(|c| c.to_string()).collect(),
    }
}

fn asked(events: &[SilenceEvent]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, SilenceEvent::Silent { commands } if !commands.is_empty()))
        .count()
}

fn command(git: &std::path::Path, hub: &Arc<Hub>, origin: RunOrigin) -> GitCommand {
    GitCommand::new(git)
        .arg("log")
        .watched(&Policy::on(hub, origin))
}

/// Runs `f` on a thread of its own; the result comes back, or the test fails after [`PATIENCE`].
struct Running<T>(mpsc::Receiver<T>);

fn on_thread<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Running<T> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    Running(rx)
}

impl<T> Running<T> {
    fn result(self) -> T {
        self.0
            .recv_timeout(PATIENCE)
            .expect("the run did not end in time")
    }
}

#[test]
fn a_silent_run_of_the_user_asks_and_stop_ends_it() {
    let dir = TempDir::new("silence-stop");
    let git = fake(&dir, "silent-hang");
    let (hub, events) = hub(SHORT, NEVER);
    let run = on_thread({
        let hub = Arc::clone(&hub);
        move || command(&git, &hub, RunOrigin::User).run()
    });
    events.wait_for("the question", |e| e.contains(&silent(&["git log"])));
    hub.answer(SilenceAnswer::Stop);
    events.wait_for("the question goes", |e| e.last() == Some(&silent(&[])));
    assert_eq!(
        run.result().unwrap_err(),
        Error::git_stopped("git log", RunOrigin::User)
    );
    assert!(heartbeat_stops(&heartbeat(&dir)), "the process is gone");
    assert!(
        !events
            .all()
            .iter()
            .any(|e| matches!(e, SilenceEvent::RefreshStopped { .. })),
        "a stop the user chose is not a refresh stop"
    );
}

#[test]
fn keep_waiting_asks_again_after_another_silent_period() {
    let dir = TempDir::new("silence-keep");
    let git = fake(&dir, "silent-hang");
    let (hub, events) = hub(SHORT, NEVER);
    let run = on_thread({
        let hub = Arc::clone(&hub);
        move || command(&git, &hub, RunOrigin::User).run()
    });
    events.wait_for("the first question", |e| asked(e) == 1);
    let kept = Instant::now();
    hub.answer(SilenceAnswer::KeepWaiting);
    events.wait_for("the question goes", |e| e.last() == Some(&silent(&[])));
    events.wait_for("the second question", |e| asked(e) == 2);
    assert!(
        kept.elapsed() >= SHORT - Duration::from_millis(50),
        "asked again after {:?}",
        kept.elapsed()
    );
    hub.answer(SilenceAnswer::Stop);
    assert!(run.result().is_err());
}

#[test]
fn an_answer_with_no_question_does_nothing() {
    let (hub, events) = hub(SHORT, NEVER);
    hub.answer(SilenceAnswer::Stop);
    hub.answer(SilenceAnswer::KeepWaiting);
    assert_eq!(events.all(), Vec::new());
}

#[test]
fn the_question_goes_by_itself_when_git_answers() {
    let dir = TempDir::new("silence-late");
    let git = fake(&dir, "late-line\n1200");
    let (hub, events) = hub(SHORT, NEVER);
    let run = on_thread({
        let hub = Arc::clone(&hub);
        move || command(&git, &hub, RunOrigin::User).run()
    });
    events.wait_for("the question", |e| asked(e) == 1);
    events.wait_for("the question goes", |e| e.last() == Some(&silent(&[])));
    assert_eq!(run.result().unwrap(), b"late\n");
}

#[test]
fn two_silent_runs_are_one_question_and_stop_stops_both() {
    let dir = TempDir::new("silence-two");
    let git = fake(&dir, "silent-hang");
    let (hub, events) = hub(SHORT, NEVER);
    let first = on_thread({
        let (git, hub) = (git.clone(), Arc::clone(&hub));
        move || command(&git, &hub, RunOrigin::User).run()
    });
    let second = on_thread({
        let hub = Arc::clone(&hub);
        move || {
            GitCommand::new(&git)
                .arg("status")
                .watched(&Policy::on(&hub, RunOrigin::User))
                .run()
        }
    });
    events.wait_for("both silent", |e| {
        e.iter().any(|e| {
            matches!(e, SilenceEvent::Silent { commands }
                if commands.len() == 2
                    && commands.contains(&"git log".to_string())
                    && commands.contains(&"git status".to_string()))
        })
    });
    hub.answer(SilenceAnswer::Stop);
    assert_eq!(
        first.result().unwrap_err(),
        Error::git_stopped("git log", RunOrigin::User)
    );
    assert_eq!(
        second.result().unwrap_err(),
        Error::git_stopped("git status", RunOrigin::User)
    );
    assert_eq!(events.all().last(), Some(&silent(&[])));
}

#[test]
fn a_stream_that_keeps_producing_rows_never_trips() {
    let dir = TempDir::new("silence-trickle");
    let git = fake(&dir, "trickle\n50");
    let (hub, events) = hub(Duration::from_millis(1000), NEVER);
    let mut stream = command(&git, &hub, RunOrigin::User).stream().unwrap();
    let mut rows = BufReader::new(&mut stream).lines();
    let end = Instant::now() + Duration::from_millis(2500);
    let mut seen = 0;
    while Instant::now() < end {
        assert_eq!(rows.next().unwrap().unwrap(), "row");
        seen += 1;
    }
    assert!(seen > 5, "only {seen} rows");
    drop(rows);
    drop(stream); // kills and reaps the fake
    assert_eq!(events.all(), Vec::new());
}

#[test]
fn a_stream_that_goes_silent_after_some_rows_trips_and_keeps_them() {
    let dir = TempDir::new("silence-rows");
    let git = fake(&dir, "rows-then-silent\n3");
    let (hub, events) = hub(SHORT, NEVER);
    let run = on_thread({
        let hub = Arc::clone(&hub);
        move || {
            let mut stream = command(&git, &hub, RunOrigin::User).stream().unwrap();
            let mut text = String::new();
            stream.read_to_string(&mut text).unwrap();
            (text, stream.finish())
        }
    });
    events.wait_for("the question", |e| asked(e) == 1);
    hub.answer(SilenceAnswer::Stop);
    let (text, finished) = run.result();
    assert_eq!(
        text, "row 0\nrow 1\nrow 2\n",
        "the rows already delivered stay"
    );
    assert_eq!(
        finished.unwrap_err(),
        Error::git_stopped("git log", RunOrigin::User)
    );
}

#[test]
fn a_consumer_that_does_not_read_is_not_blamed_on_git() {
    let dir = TempDir::new("silence-slow-consumer");
    let git = fake(&dir, "lines\n400000"); // far more than a pipe holds
    let (hub, events) = hub(SHORT, SHORT);
    let mut stream = command(&git, &hub, RunOrigin::User).stream().unwrap();
    std::thread::sleep(SHORT * 4); // git is blocked writing: we are not reading
    let mut bytes = 0;
    let mut block = vec![0u8; 64 * 1024];
    loop {
        match stream.read(&mut block).unwrap() {
            0 => break,
            n => bytes += n,
        }
    }
    stream.finish().unwrap();
    assert!(bytes > 1_000_000);
    assert_eq!(events.all(), Vec::new());
}

#[test]
fn a_run_of_a_refresh_is_stopped_by_itself_at_its_own_limit() {
    let dir = TempDir::new("silence-refresh");
    let git = fake(&dir, "silent-hang");
    let (hub, events) = hub(NEVER, SHORT);
    let run = on_thread({
        let hub = Arc::clone(&hub);
        move || command(&git, &hub, RunOrigin::Refresh).run()
    });
    assert_eq!(
        run.result().unwrap_err(),
        Error::git_stopped("git log", RunOrigin::Refresh)
    );
    assert_eq!(
        events.all(),
        vec![SilenceEvent::RefreshStopped {
            command: "git log".into()
        }],
        "told once, and nobody was asked"
    );
    assert!(heartbeat_stops(&heartbeat(&dir)), "the process is gone");
}

#[test]
fn a_run_that_the_user_cancels_is_not_asked_about() {
    let dir = TempDir::new("silence-cancel");
    let git = fake(&dir, "silent-hang");
    let (hub, events) = hub(NEVER, NEVER);
    let mut stream = command(&git, &hub, RunOrigin::User).stream().unwrap();
    let cancel = stream.canceller();
    let run = on_thread(move || {
        let mut out = Vec::new();
        stream.read_to_end(&mut out).unwrap();
        stream.finish()
    });
    wait_for_file(&heartbeat(&dir));
    cancel.cancel();
    let error = run.result().unwrap_err();
    assert!(
        !matches!(error, Error::GitStopped { .. }),
        "a cancel is not a stop: {error:?}"
    );
    assert_eq!(events.all(), Vec::new());
}

#[test]
fn a_process_that_ignores_polite_signals_is_killed_and_reaped() {
    let dir = TempDir::new("silence-ignore-term");
    let git = fake(&dir, "ignore-term");
    let (hub, events) = hub(SHORT, NEVER);
    let run = on_thread({
        let hub = Arc::clone(&hub);
        move || {
            let mut stream = command(&git, &hub, RunOrigin::User).stream().unwrap();
            let mut out = Vec::new();
            stream.read_to_end(&mut out).unwrap();
            stream
        }
    });
    events.wait_for("the question", |e| asked(e) == 1);
    hub.answer(SilenceAnswer::Stop);
    let stream = run.result();
    assert!(heartbeat_stops(&heartbeat(&dir)), "the process is gone");
    let process = stream.weak_shared();
    assert!(
        stream.stderr_thread_ends(),
        "no thread is left reading stderr"
    );
    assert_eq!(
        stream.finish().unwrap_err(),
        Error::git_stopped("git log", RunOrigin::User)
    );
    assert!(
        process.upgrade().is_none(),
        "the process handle is released"
    );
}

#[test]
fn every_run_is_watched_under_the_policy_of_its_git() {
    let (hub, _events) = hub(SHORT, SHORT);
    let a = Policy::on(&hub, RunOrigin::User);
    let b = a.with_origin(RunOrigin::Refresh);
    assert_eq!(a.origin(), RunOrigin::User);
    assert_eq!(b.origin(), RunOrigin::Refresh);
    assert_ne!(a, b);
    assert_eq!(a, a.with_origin(RunOrigin::User));
}

#[test]
fn the_texts_of_a_stop_name_the_command() {
    assert_eq!(
        Error::git_stopped("git log", RunOrigin::User).to_string(),
        "Git did not answer, so `git log` was stopped."
    );
    assert_eq!(
        Error::git_stopped("git status", RunOrigin::Refresh).to_string(),
        "Git did not answer in time, so the refresh was stopped (`git status`)."
    );
}

#[test]
fn the_default_periods_are_thirty_and_forty_five_seconds() {
    assert_eq!(USER_SILENCE, Duration::from_secs(30));
    assert_eq!(REFRESH_SILENCE, Duration::from_secs(45));
}

#[test]
fn the_question_goes_when_the_user_cancels_the_run_that_was_silent() {
    let dir = TempDir::new("silence-cancel-asked");
    let git = fake(&dir, "silent-hang");
    let (hub, events) = hub(SHORT, NEVER);
    let mut stream = command(&git, &hub, RunOrigin::User).stream().unwrap();
    let cancel = stream.canceller();
    let run = on_thread(move || {
        let mut out = Vec::new();
        stream.read_to_end(&mut out).unwrap();
        stream.finish()
    });
    events.wait_for("the question", |e| asked(e) == 1);
    cancel.cancel();
    events.wait_for("the question goes", |e| e.last() == Some(&silent(&[])));
    let error = run.result().unwrap_err();
    assert!(!matches!(error, Error::GitStopped { .. }), "{error:?}");
}

#[test]
fn a_watchdog_with_nothing_to_watch_does_not_wake_up() {
    let dir = TempDir::new("silence-idle");
    let git = fake(&dir, "marker");
    let (hub, _events) = hub(Duration::from_millis(200), Duration::from_millis(200));
    command(&git, &hub, RunOrigin::User).run().unwrap();
    std::thread::sleep(Duration::from_millis(800)); // past the leftover deadline
    let before = hub.looks();
    std::thread::sleep(Duration::from_millis(800));
    assert_eq!(hub.looks(), before, "it looked while nothing was running");
    assert!(before <= 6, "it looked {before} times for one short run");
}

#[test]
fn a_run_that_ended_just_before_the_limit_is_not_stopped_nor_reported() {
    let dir = TempDir::new("silence-ended-first");
    let git = fake(&dir, "marker");
    let (hub, events) = hub(NEVER, Duration::from_millis(100));
    let mut stream = command(&git, &hub, RunOrigin::Refresh).stream().unwrap();
    let mut out = Vec::new();
    stream.read_to_end(&mut out).unwrap();
    assert!(stream.exited_within(PATIENCE), "it ended");
    // The limit "hits" now, after the process has ended: nothing is killed.
    let watch = stream.watch_of().unwrap();
    assert!(!watch.stop_now(), "an ended run is not stopped");
    assert!(!watch.was_stopped());
    stream.finish().expect("it ended well, and says so");
    assert_eq!(events.all(), Vec::new());
}
