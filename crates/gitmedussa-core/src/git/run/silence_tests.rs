//! The silence watchdog against the fake `git`: what is asked, what is stopped, what is kept.
//!
//! No test depends on a program starting, or a thread running, within a real-time bound. What
//! decides that Git is silent is the hub's clock, and a test that needs silence uses a hub whose
//! clock only moves when the test moves it (`manual`, [`Hub::advance`]). Real waits are upper
//! bounds only (a slow runner makes a test longer, never wrong), and no test asserts that
//! something took as long as a sleep.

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

/// A hub whose clock only moves when the test moves it.
fn manual(user: Duration, refresh: Duration) -> (Arc<Hub>, Events) {
    let hub = Hub::with_manual_clock(Limits { user, refresh });
    let events = Events::default();
    let sink = events.clone();
    hub.listen(move |event| {
        sink.log.0.lock().unwrap().push(event);
        sink.log.1.notify_all();
    });
    (hub, events)
}

/// Moves the hub's clock by `step` again and again, until `done` holds for what the listener has
/// heard. A reader that has not started waiting yet does not count the time before it, so the
/// first steps may change nothing; the real pause between steps only keeps the loop from
/// spinning, and the bound is an upper one.
fn advance_until(
    hub: &Arc<Hub>,
    events: &Events,
    step: Duration,
    what: &str,
    done: impl Fn(&[SilenceEvent]) -> bool,
) {
    let end = Instant::now() + PATIENCE;
    while !done(&events.all()) {
        assert!(
            Instant::now() < end,
            "no event for: {what}; got {:?}",
            events.all()
        );
        hub.advance(step);
        std::thread::sleep(Duration::from_millis(2));
    }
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
    let (hub, events) = manual(SHORT, NEVER);
    let run = on_thread({
        let hub = Arc::clone(&hub);
        move || command(&git, &hub, RunOrigin::User).run()
    });
    wait_for_file(&heartbeat(&dir)); // it is running: stopping it is a real stop
    advance_until(&hub, &events, SHORT, "the question", |e| {
        e.contains(&silent(&["git log"]))
    });
    hub.answer(SilenceAnswer::Stop, &["git log".to_string()]);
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
    let (hub, events) = manual(SHORT, NEVER);
    let run = on_thread({
        let hub = Arc::clone(&hub);
        move || command(&git, &hub, RunOrigin::User).run()
    });
    wait_for_file(&heartbeat(&dir));
    advance_until(&hub, &events, SHORT, "the first question", |e| {
        asked(e) == 1
    });
    hub.answer(SilenceAnswer::KeepWaiting, &["git log".to_string()]);
    assert_eq!(events.all().last(), Some(&silent(&[])), "the question goes");
    // A whole period must pass again, to the millisecond of the hub's clock.
    hub.advance(SHORT - Duration::from_millis(1));
    assert_eq!(asked(&events.all()), 1, "not yet");
    hub.advance(Duration::from_millis(2));
    assert_eq!(asked(&events.all()), 2, "asked again");
    hub.answer(SilenceAnswer::Stop, &["git log".to_string()]);
    assert!(run.result().is_err());
}

#[test]
fn an_answer_with_no_question_does_nothing() {
    let (hub, events) = hub(SHORT, NEVER);
    hub.answer(SilenceAnswer::Stop, &["git log".to_string()]);
    hub.answer(SilenceAnswer::KeepWaiting, &["git log".to_string()]);
    assert_eq!(events.all(), Vec::new());
}

#[test]
fn the_question_goes_by_itself_when_git_answers() {
    let dir = TempDir::new("silence-late");
    let git = fake(&dir, "answer-on-go");
    let (hub, events) = manual(SHORT, NEVER);
    let run = on_thread({
        let hub = Arc::clone(&hub);
        move || command(&git, &hub, RunOrigin::User).run()
    });
    wait_for_file(&heartbeat(&dir));
    advance_until(&hub, &events, SHORT, "the question", |e| asked(e) == 1);
    std::fs::write(dir.path().join("bin").join("go"), b"x").unwrap(); // Git answers
    events.wait_for("the question goes", |e| e.last() == Some(&silent(&[])));
    assert_eq!(run.result().unwrap(), b"late\n");
}

#[test]
fn two_silent_runs_are_one_question_and_stop_stops_both() {
    let dir = TempDir::new("silence-two");
    let git = fake(&dir, "silent-hang");
    let (hub, events) = manual(SHORT, NEVER);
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
    advance_until(&hub, &events, SHORT, "both silent", |e| {
        e.iter().any(|e| {
            matches!(e, SilenceEvent::Silent { commands }
                if commands.len() == 2
                    && commands.contains(&"git log".to_string())
                    && commands.contains(&"git status".to_string()))
        })
    });
    hub.answer(
        SilenceAnswer::Stop,
        &["git log".to_string(), "git status".to_string()],
    );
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
    let git = fake(&dir, "trickle\n20");
    let period = Duration::from_millis(1000);
    let (hub, events) = manual(period, NEVER);
    let stream = command(&git, &hub, RunOrigin::User).stream().unwrap();
    let (rows, arrived) = mpsc::channel();
    let reader = std::thread::spawn(move || {
        for row in BufReader::new(stream).lines() {
            if rows.send(row.unwrap()).is_err() {
                break; // the test is done: the stream is dropped, which kills the fake
            }
        }
    });
    // Time passes while the reader waits for the next row, 19 periods of it in all, but never
    // a whole period between two rows.
    for _ in 0..20 {
        assert_eq!(arrived.recv_timeout(PATIENCE).unwrap(), "row");
        hub.advance(period * 9 / 10);
    }
    assert_eq!(events.all(), Vec::new());
    drop(arrived);
    reader.join().unwrap();
}

#[test]
fn a_stream_that_goes_silent_after_some_rows_trips_and_keeps_them() {
    let dir = TempDir::new("silence-rows");
    let git = fake(&dir, "rows-then-silent\n3");
    let (hub, events) = manual(SHORT, NEVER);
    let mut reader = BufReader::new(command(&git, &hub, RunOrigin::User).stream().unwrap());
    // The rows come first: whatever the machine's speed, the question is about what follows.
    let mut text = String::new();
    for _ in 0..3 {
        reader.read_line(&mut text).unwrap();
    }
    assert_eq!(text, "row 0\nrow 1\nrow 2\n");
    let run = on_thread(move || {
        let mut rest = String::new();
        reader.read_to_string(&mut rest).unwrap();
        (rest, reader.into_inner().finish())
    });
    advance_until(&hub, &events, SHORT, "the question", |e| asked(e) == 1);
    hub.answer(SilenceAnswer::Stop, &["git log".to_string()]);
    let (rest, finished) = run.result();
    assert_eq!(rest, "", "nothing more came");
    assert_eq!(
        finished.unwrap_err(),
        Error::git_stopped("git log", RunOrigin::User)
    );
}

#[test]
fn a_consumer_that_does_not_read_is_not_blamed_on_git() {
    let dir = TempDir::new("silence-slow-consumer");
    let git = fake(&dir, "lines\n400000"); // far more than a pipe holds
    let (hub, events) = manual(SHORT, SHORT);
    let mut stream = command(&git, &hub, RunOrigin::User).stream().unwrap();
    // Git is blocked writing and we are not reading: a long time passes, and it is not Git's.
    hub.advance(SHORT * 4);
    assert_eq!(events.all(), Vec::new());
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
    let (hub, events) = manual(NEVER, SHORT);
    let run = on_thread({
        let hub = Arc::clone(&hub);
        move || command(&git, &hub, RunOrigin::Refresh).run()
    });
    wait_for_file(&heartbeat(&dir));
    advance_until(&hub, &events, SHORT, "the stop", |e| !e.is_empty());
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
    let (hub, events) = manual(SHORT, NEVER);
    let run = on_thread({
        let hub = Arc::clone(&hub);
        move || {
            let mut stream = command(&git, &hub, RunOrigin::User).stream().unwrap();
            let mut out = Vec::new();
            stream.read_to_end(&mut out).unwrap();
            stream
        }
    });
    wait_for_file(&heartbeat(&dir));
    advance_until(&hub, &events, SHORT, "the question", |e| asked(e) == 1);
    hub.answer(SilenceAnswer::Stop, &["git log".to_string()]);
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
    let (hub, events) = manual(SHORT, NEVER);
    let mut stream = command(&git, &hub, RunOrigin::User).stream().unwrap();
    let cancel = stream.canceller();
    let run = on_thread(move || {
        let mut out = Vec::new();
        stream.read_to_end(&mut out).unwrap();
        stream.finish()
    });
    advance_until(&hub, &events, SHORT, "the question", |e| asked(e) == 1);
    cancel.cancel();
    events.wait_for("the question goes", |e| e.last() == Some(&silent(&[])));
    let error = run.result().unwrap_err();
    assert!(!matches!(error, Error::GitStopped { .. }), "{error:?}");
}

#[test]
fn a_watchdog_with_nothing_to_watch_does_not_wake_up() {
    let dir = TempDir::new("silence-idle");
    let git = fake(&dir, "marker");
    let (hub, _events) = manual(Duration::from_millis(200), Duration::from_millis(200));
    command(&git, &hub, RunOrigin::User).run().unwrap();
    hub.advance(Duration::from_secs(10)); // far past the run's deadline, with the run gone
    let before = hub.looks();
    std::thread::sleep(Duration::from_millis(300)); // a spinning thread would show in this
    assert_eq!(hub.looks(), before, "it looked while nothing was running");
    assert!(before <= 6, "it looked {before} times for one short run");
}

#[test]
fn a_run_that_ended_just_before_the_limit_is_not_stopped_nor_reported() {
    let dir = TempDir::new("silence-ended-first");
    let git = fake(&dir, "marker");
    let (hub, events) = hub(NEVER, NEVER); // the limit is "hit" by hand below, not by the timer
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

#[test]
fn stop_stops_only_the_runs_the_question_named() {
    let dir = TempDir::new("silence-named");
    let git = fake(&dir, "silent-hang");
    let (hub, events) = manual(SHORT, NEVER);
    let first = on_thread({
        let (git, hub) = (git.clone(), Arc::clone(&hub));
        move || command(&git, &hub, RunOrigin::User).run()
    });
    wait_for_file(&heartbeat(&dir));
    advance_until(&hub, &events, SHORT, "the first question", |e| {
        e.contains(&silent(&["git log"]))
    });
    // A second run turns silent after the question was drawn: the user has not seen it named.
    let second = on_thread({
        let hub = Arc::clone(&hub);
        move || {
            GitCommand::new(&git)
                .arg("status")
                .watched(&Policy::on(&hub, RunOrigin::User))
                .run()
        }
    });
    advance_until(&hub, &events, SHORT, "both silent", |e| {
        e.iter()
            .any(|e| matches!(e, SilenceEvent::Silent { commands } if commands.len() == 2))
    });
    hub.answer(SilenceAnswer::Stop, &["git log".to_string()]);
    assert_eq!(
        first.result().unwrap_err(),
        Error::git_stopped("git log", RunOrigin::User)
    );
    assert_eq!(
        events.all().last(),
        Some(&silent(&["git status"])),
        "the one the user did not see is asked about, still"
    );
    assert!(
        second.0.try_recv().is_err(),
        "the run that was not named runs on"
    );
    hub.answer(SilenceAnswer::Stop, &["git status".to_string()]);
    assert_eq!(
        second.result().unwrap_err(),
        Error::git_stopped("git status", RunOrigin::User)
    );
}

#[test]
fn an_answer_that_names_nothing_that_is_silent_changes_nothing() {
    let dir = TempDir::new("silence-unnamed");
    let git = fake(&dir, "silent-hang");
    let (hub, events) = manual(SHORT, NEVER);
    let run = on_thread({
        let hub = Arc::clone(&hub);
        move || command(&git, &hub, RunOrigin::User).run()
    });
    wait_for_file(&heartbeat(&dir));
    advance_until(&hub, &events, SHORT, "the question", |e| asked(e) == 1);
    let heard = events.all();
    hub.answer(SilenceAnswer::Stop, &[]);
    hub.answer(SilenceAnswer::Stop, &["git push".to_string()]);
    assert_eq!(events.all(), heard, "nothing was answered");
    assert!(run.0.try_recv().is_err(), "the run goes on");
    hub.answer(SilenceAnswer::Stop, &["git log".to_string()]);
    assert!(run.result().is_err());
}

#[test]
fn a_run_the_user_chose_to_stop_is_not_asked_about_again() {
    let dir = TempDir::new("silence-no-flash");
    let git = fake(&dir, "silent-hang");
    let (hub, events) = manual(SHORT, NEVER);
    let stream = command(&git, &hub, RunOrigin::User).stream().unwrap();
    let watch = stream.watch_of().unwrap();
    // The moment between the answer clearing "asked" and the timer carrying the stop out: a look
    // of the timer that finds the run silent must not put the question back.
    watch.choose_to_stop();
    watch.ask_now();
    assert_eq!(events.all(), Vec::new());
}

#[test]
fn a_stopped_process_that_does_not_end_is_given_up_on_and_reported_once() {
    let dir = TempDir::new("silence-stuck");
    let git = fake(&dir, "silent-hang");
    let (hub, events) = manual(NEVER, SHORT);
    let mut stream = command(&git, &hub, RunOrigin::Refresh).stream().unwrap();
    let cancel = stream.canceller();
    wait_for_file(&heartbeat(&dir));
    // As if it had been killed and the system keeps it: flagged stopped, still alive.
    stream.watch_of().unwrap().mark_stopped();
    stream.set_reap_limit(Duration::from_millis(300));
    let run = on_thread(move || stream.finish());
    assert_eq!(
        run.result().unwrap_err(),
        Error::git_stopped("git log", RunOrigin::Refresh)
    );
    assert_eq!(
        events.all(),
        vec![SilenceEvent::RefreshStopped {
            command: "git log".into()
        }]
    );
    cancel.cancel(); // the fake was never really killed
    assert!(heartbeat_stops(&heartbeat(&dir)));
}

#[test]
fn dropping_a_stream_kills_and_reaps_its_process() {
    let dir = TempDir::new("silence-drop");
    let git = fake(&dir, "silent-hang");
    let (hub, _events) = hub(NEVER, NEVER);
    let stream = command(&git, &hub, RunOrigin::User).stream().unwrap();
    let cancel = stream.canceller();
    wait_for_file(&heartbeat(&dir));
    assert!(!cancel.was_reaped());
    drop(stream);
    assert!(cancel.was_reaped(), "a zombie was left");
    assert!(heartbeat_stops(&heartbeat(&dir)), "the process is gone");
}

#[test]
fn a_run_that_ended_by_itself_with_an_error_after_its_deadline_failed_and_was_not_stopped() {
    let dir = TempDir::new("silence-failed-first");
    let git = fake(&dir, "fail-run"); // prints a fatal line and exits 3 at once
    let (hub, events) = hub(NEVER, NEVER);
    let mut stream = command(&git, &hub, RunOrigin::Refresh).stream().unwrap();
    let mut out = Vec::new();
    stream.read_to_end(&mut out).unwrap();
    assert!(stream.ended_but_not_noticed());
    // The deadline "hits" now, with the exit not recorded yet: the watchdog has to look first.
    assert!(!stream.watch_of().unwrap().stop_now(), "nothing to kill");
    assert!(!stream.watch_of().unwrap().was_stopped());
    let error = stream.finish().unwrap_err();
    assert!(
        matches!(
            error,
            Error::GitFailed {
                exit_code: Some(3),
                ..
            }
        ),
        "{error:?}"
    );
    assert_eq!(events.all(), Vec::new());
}

#[test]
fn a_run_that_ended_well_is_never_reported_as_stopped() {
    let dir = TempDir::new("silence-ended-well");
    let git = fake(&dir, "marker"); // exits 0
    let (hub, events) = hub(NEVER, NEVER);
    let mut stream = command(&git, &hub, RunOrigin::Refresh).stream().unwrap();
    let mut out = Vec::new();
    stream.read_to_end(&mut out).unwrap();
    assert!(stream.ended_but_not_noticed());
    // Even if it was flagged just as it ended: it ended well, and that is what it says.
    stream.watch_of().unwrap().mark_stopped();
    stream.finish().expect("it ended well");
    assert_eq!(events.all(), Vec::new(), "nothing was stopped");
}

#[test]
fn a_run_that_ended_at_its_deadline_costs_the_timer_one_look() {
    let dir = TempDir::new("silence-one-look");
    let git = fake(&dir, "silent-hang");
    let (hub, _events) = manual(NEVER, SHORT);
    let stream = command(&git, &hub, RunOrigin::Refresh).stream().unwrap();
    wait_for_file(&heartbeat(&dir));
    // The reader is waiting for output, and the process has ended and been reaped meanwhile
    // (a grandchild that still holds the pipe open does that).
    stream.watch_of().unwrap().blocked();
    stream.kill();
    assert!(stream.exited_within(PATIENCE));
    let before = hub.looks();
    hub.advance(SHORT * 2); // the deadline passes: there is nothing left to stop
    let after = hub.looks();
    assert!(
        after - before <= 3,
        "{} looks for one deadline",
        after - before
    );
    std::thread::sleep(Duration::from_millis(200)); // a timer that spins would show in this
    assert_eq!(
        hub.looks(),
        after,
        "the timer kept looking at a finished run"
    );
}

#[test]
fn the_second_listener_replaces_the_first() {
    let dir = TempDir::new("silence-listeners");
    let git = fake(&dir, "silent-hang");
    let (hub, first) = manual(NEVER, SHORT);
    let second = Events::default();
    let sink = second.clone();
    hub.listen(move |event| {
        sink.log.0.lock().unwrap().push(event);
        sink.log.1.notify_all();
    });
    let run = on_thread({
        let hub = Arc::clone(&hub);
        move || command(&git, &hub, RunOrigin::Refresh).run()
    });
    wait_for_file(&heartbeat(&dir));
    advance_until(&hub, &second, SHORT, "the stop", |e| !e.is_empty());
    assert!(run.result().is_err());
    assert_eq!(
        first.all(),
        Vec::new(),
        "the replaced listener hears nothing"
    );
}

#[test]
fn a_stop_is_told_to_the_listener_once_however_often_it_is_asked_about() {
    let dir = TempDir::new("silence-once");
    let git = fake(&dir, "silent-hang");
    let (hub, events) = manual(NEVER, SHORT);
    let stream = command(&git, &hub, RunOrigin::Refresh).stream().unwrap();
    wait_for_file(&heartbeat(&dir));
    let watch = stream.watch_of().unwrap();
    watch.blocked(); // as a reader waiting for output
    hub.advance(SHORT * 2);
    assert!(watch.was_stopped(), "the timer stopped it");
    assert!(watch.stopped_error(None).is_some());
    assert!(watch.stopped_error(None).is_some());
    let error = stream.finish().unwrap_err();
    assert_eq!(error, Error::git_stopped("git log", RunOrigin::Refresh));
    assert_eq!(
        events.all(),
        vec![SilenceEvent::RefreshStopped {
            command: "git log".into()
        }]
    );
}

#[test]
fn the_timer_is_not_woken_by_the_reads_of_a_stream() {
    let dir = TempDir::new("silence-reads");
    let git = fake(&dir, "lines\n5000");
    let (hub, _events) = hub(NEVER, NEVER);
    let mut stream = command(&git, &hub, RunOrigin::User).stream().unwrap();
    let mut small = [0u8; 8];
    let mut reads = 0;
    while reads < 1000 {
        assert_ne!(stream.read(&mut small).unwrap(), 0, "the fake ran dry");
        reads += 1;
    }
    assert!(
        hub.looks() <= 5,
        "the timer looked {} times for 1,000 reads",
        hub.looks()
    );
}

#[test]
fn an_answer_naming_a_label_once_stops_one_of_two_runs_with_that_label() {
    let dir = TempDir::new("silence-same-label");
    let git = fake(&dir, "silent-hang");
    let (hub, events) = manual(SHORT, NEVER);
    let first = on_thread({
        let (git, hub) = (git.clone(), Arc::clone(&hub));
        move || command(&git, &hub, RunOrigin::User).run()
    });
    wait_for_file(&heartbeat(&dir));
    advance_until(&hub, &events, SHORT, "the first question", |e| {
        e.contains(&silent(&["git log"]))
    });
    // A second `git log` (another package's run of the same command) turns silent later.
    let second = on_thread({
        let hub = Arc::clone(&hub);
        move || command(&git, &hub, RunOrigin::User).run()
    });
    advance_until(&hub, &events, SHORT, "both silent", |e| {
        e.contains(&silent(&["git log", "git log"]))
    });
    hub.answer(SilenceAnswer::Stop, &["git log".to_string()]);
    assert_eq!(
        first.result().unwrap_err(),
        Error::git_stopped("git log", RunOrigin::User),
        "the one asked about first is the one stopped"
    );
    assert_eq!(events.all().last(), Some(&silent(&["git log"])));
    assert!(second.0.try_recv().is_err(), "the other runs on");
    hub.answer(SilenceAnswer::Stop, &["git log".to_string()]);
    assert!(second.result().is_err());
}

#[test]
fn dropping_a_stream_whose_process_will_not_die_returns_after_the_limit() {
    let dir = TempDir::new("silence-drop-stuck");
    let git = fake(&dir, "silent-hang");
    let (hub, _events) = hub(NEVER, NEVER);
    let mut stream = command(&git, &hub, RunOrigin::User).stream().unwrap();
    let cancel = stream.canceller();
    wait_for_file(&heartbeat(&dir));
    stream.pretend_unkillable();
    stream.set_reap_limit(Duration::from_millis(300));
    on_thread(move || drop(stream)).result(); // it must not wait for ever
    assert!(!cancel.was_reaped(), "it was given up on, not reaped");
    cancel.cancel(); // the fake was never really killed
    assert!(heartbeat_stops(&heartbeat(&dir)));
}

/// A history run with a long list of start ids, written to its stdin by the `git-input` thread,
/// that Git never reads: the watchdog stops the run, and the writer, which was blocked on a full
/// pipe, ends with it. Nothing is left blocked, and nothing waits for it.
#[test]
fn a_history_run_stopped_by_the_watchdog_ends_its_stdin_writer() {
    use super::{feed, Run};
    use std::io::Read as _;

    let dir = TempDir::new("silence-writer");
    let git = fake(&dir, "silent-hang");
    let (hub, events) = manual(NEVER, SHORT);
    // 200,000 ids are 8 MB: far more than a pipe holds, and the fake never reads its stdin.
    let ids: Vec<crate::oid::ObjectId> = (0..200_000u32)
        .map(|n| {
            let mut bytes = [7u8; 20];
            bytes[..4].copy_from_slice(&n.to_be_bytes());
            crate::oid::ObjectId::from_bytes(bytes)
        })
        .collect();
    let input = Run::History {
        with_head: true,
        starts: &ids,
    }
    .input();
    assert!(input.len() > 8_000_000);
    let mut stream = command(&git, &hub, RunOrigin::Refresh)
        .piped_stdin()
        .stream()
        .unwrap();
    let writer = feed(&mut stream, input, "git log").unwrap();
    wait_for_file(&heartbeat(&dir));
    assert!(
        !writer.is_finished(),
        "the writer cannot be done: nothing reads what it writes"
    );
    let reader = on_thread(move || {
        let mut out = Vec::new();
        let read = stream.read_to_end(&mut out);
        (read, stream.finish())
    });
    advance_until(&hub, &events, SHORT, "the stop", |e| !e.is_empty());
    let (_, finished) = reader.result();
    assert_eq!(
        finished.unwrap_err(),
        Error::git_stopped("git log", RunOrigin::Refresh)
    );
    let end = Instant::now() + PATIENCE;
    while !writer.is_finished() {
        assert!(
            Instant::now() < end,
            "the stdin writer is still blocked after the run was stopped"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    writer.join().expect("the writer did not panic");
    assert!(heartbeat_stops(&heartbeat(&dir)), "the process is gone");
}
