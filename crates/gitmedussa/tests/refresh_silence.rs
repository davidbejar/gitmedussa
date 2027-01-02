//! Git that does not answer, through the real path: the real loader, the real port, the real
//! watcher and the process's watchdog, with a stand-in `git` first on `PATH` that runs the real
//! Git, except that `git status` says nothing while a `silent` file lies beside it.
//!
//! An automatic refresh is stopped by itself after the refresh's period with the status bar
//! note, and the user is never asked; a manual refresh asks after the user's period. The process
//! runs with short periods of the same order as the product's (the user's shorter), set through
//! the core's `test-support` seam before any `git` runs. It is alone in its binary because
//! `PATH`, the watchdog's periods and its listener belong to the process. Unix only: the
//! stand-in is a shell script.
//!
//! The test platform runs a background read on the test's own thread, so the window cannot be
//! polled while Git is silent: the watchdog's events are recorded by the listener as they come,
//! and the user's answer is given from another thread, as the strip's button would.
#![cfg(unix)]

mod common;
#[path = "common/visual.rs"]
mod visual;

use crate::visual::VisualTestContext;
use gpui::TestBackgroundExecutorExt as _;

use gitmedussa::{
    GraphView, MainView, REFRESH_STOPPED_NOTE, RefreshReason, Session, StartState,
    open_main_window_with_refresh, real_loader, real_watch, real_work_tree,
};
use gitmedussa_core::SilenceEvent;
use gitmedussa_core::{LoadOptions, SilenceAnswer};
use gpui::{Entity, TestAppContext};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The user's period of this process (the product's is 30 s).
const USER_SILENCE: Duration = Duration::from_secs(2);

/// The refresh's period of this process (the product's is 45 s). A refresh run is stopped with no
/// question, so every healthy one must be quicker than this, on a busy machine too.
const REFRESH_SILENCE: Duration = Duration::from_secs(6);

/// What the watchdog said, with when.
type Heard = Arc<Mutex<Vec<(Instant, SilenceEvent)>>>;

/// The events heard since `since`: the commands of each question asked, and of each refresh
/// stopped.
fn heard_since(heard: &Heard, since: Instant) -> (Vec<(Duration, Vec<String>)>, Vec<Duration>) {
    let mut asked = Vec::new();
    let mut stopped = Vec::new();
    for (at, event) in heard.lock().unwrap().iter().filter(|(at, _)| *at >= since) {
        match event {
            SilenceEvent::Silent { commands } if !commands.is_empty() => {
                asked.push((*at - since, commands.clone()))
            }
            SilenceEvent::Silent { .. } => {}
            SilenceEvent::RefreshStopped { .. } => stopped.push(*at - since),
        }
    }
    (asked, stopped)
}

/// Whether a question names the `status` run.
fn names_status(commands: &[String]) -> bool {
    commands.iter().any(|command| command.contains("status"))
}

fn real_git() -> PathBuf {
    std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|dir| dir.join("git"))
        .find(|path| path.is_file())
        .expect("git on PATH")
}

fn git(real: &Path, folder: &Path, args: &[&str]) {
    let out = std::process::Command::new(real)
        .args([
            "-c",
            "user.name=Ada Lovelace",
            "-c",
            "user.email=ada@example.org",
        ])
        .args(["-c", "commit.gpgsign=false", "-c", "core.hooksPath="])
        .args(["-c", "maintenance.auto=false", "-c", "gc.auto=0"])
        .args(args)
        .current_dir(folder)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}");
}

/// Writes the stand-in `git` into `dir`: the real Git, except `status` while `silent` exists,
/// which prints nothing for up to 200 s (so a leftover ends by itself).
fn stand_in(dir: &Path, real: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    let script = dir.join("git");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\n\
             d=\"${{0%/*}}\"\n\
             if [ -f \"$d/silent\" ]; then\n\
               case \" $* \" in *\" status \"*)\n\
                 n=0; while [ $n -lt 4000 ]; do n=$((n+1)); sleep 0.05; done; exit 1;;\n\
               esac\n\
             fi\n\
             exec '{}' \"$@\"\n",
            real.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
}

struct Rig<'a> {
    main: Entity<MainView>,
    graph: Entity<GraphView>,
    cx: &'a mut VisualTestContext,
}

impl Rig<'_> {
    /// Runs the window until `done`, failing after `limit`; `each` is checked on every turn.
    fn poll(
        &mut self,
        what: &str,
        limit: Duration,
        mut each: impl FnMut(&mut Self),
        mut done: impl FnMut(&mut Self) -> bool,
    ) {
        let start = Instant::now();
        loop {
            self.cx.run_until_parked();
            self.cx.update(|window, _| window.refresh());
            each(self);
            if done(self) {
                return;
            }
            assert!(start.elapsed() < limit, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn question(&mut self) -> Vec<String> {
        self.main
            .read_with(self.cx, |m, _| m.git_question().to_vec())
    }

    fn note(&mut self) -> Option<String> {
        self.main
            .read_with(self.cx, |m, _| m.status_note().map(str::to_string))
    }
}

#[gpui::test]
fn a_silent_git_stops_an_automatic_refresh_by_itself_and_asks_about_a_manual_one(
    cx: &mut TestAppContext,
) {
    assert!(
        gitmedussa_core::set_test_silence_limits(USER_SILENCE, REFRESH_SILENCE),
        "the periods are set before the watchdog starts"
    );
    let real = real_git();
    let base = std::env::temp_dir().join(format!("gitmedussa-silence-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (repo, fake) = (base.join("repo"), base.join("bin"));
    std::fs::create_dir_all(&repo).unwrap();
    git(&real, &repo, &["init", "-q", "-b", "main"]);
    std::fs::write(repo.join("one"), "one").unwrap();
    git(&real, &repo, &["add", "."]);
    git(&real, &repo, &["commit", "-q", "-m", "one"]);
    stand_in(&fake, &real);
    // The application finds `git` on `PATH`: the stand-in is found first.
    let path = std::env::var_os("PATH").unwrap();
    let mut dirs = vec![fake.clone()];
    dirs.extend(std::env::split_paths(&path));
    // SAFETY: the only test of this binary, and no thread of the engine has started yet: no other
    // thread reads or writes the environment now.
    unsafe { std::env::set_var("PATH", std::env::join_paths(dirs).unwrap()) };

    cx.executor().allow_parking();
    let first = Session::start(&repo, LoadOptions::default());
    let window = common::open_now(cx, |cx| {
        open_main_window_with_refresh(
            StartState::Repository(repo.clone()),
            Some(first),
            real_loader(),
            None,
            Some(real_work_tree()),
            real_watch(),
            cx,
        )
    });
    let main: Entity<MainView> = window.root(cx).expect("open");
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.update(|window, _| window.activate_window());
    // What the watchdog says reaches the window, as at launch.
    // The question about the silent `status` is answered "Stop" from another thread, as the user
    // would.
    let silent = fake.join("silent");
    let (sender, receiver) = futures::channel::mpsc::unbounded();
    let heard: Heard = Arc::default();
    let record = Arc::clone(&heard);
    gitmedussa_core::set_silence_listener(move |event| {
        record.lock().unwrap().push((Instant::now(), event.clone()));
        if let SilenceEvent::Silent { commands } = &event
            && !commands.is_empty()
        {
            // Only while the stand-in keeps `status` silent, and only that run: any other is a
            // healthy one on a busy machine, which is left to answer.
            let mine: Vec<String> = commands
                .iter()
                .filter(|c| silent.exists() && c.contains("status"))
                .cloned()
                .collect();
            if !mine.is_empty() {
                std::thread::spawn(move || {
                    gitmedussa_core::answer_silence(SilenceAnswer::Stop, &mine)
                });
            }
        }
        let _ = sender.unbounded_send(event);
    });
    main.update(cx, |m, cx| m.watch_git_silence(receiver, cx));
    let graph = main.read_with(cx, |m, _| m.graph().unwrap());
    let mut rig = Rig { main, graph, cx };
    let uncommitted = rig.main.read_with(rig.cx, |m, _| m.uncommitted().unwrap());
    rig.poll(
        "the first load and status",
        Duration::from_secs(120),
        |_| {},
        |rig| {
            rig.graph.read_with(rig.cx, |g, _| g.load_finished())
                && uncommitted.read_with(rig.cx, |p, _| p.snapshot().is_some())
        },
    );

    assert!(
        !gitmedussa_core::set_test_silence_limits(USER_SILENCE, REFRESH_SILENCE),
        "once the watchdog runs, its periods stay"
    );

    // An edit outside: the watcher's refresh reads the status, and Git says nothing.
    std::fs::write(fake.join("silent"), "").unwrap();
    let edited = Instant::now();
    std::fs::write(repo.join("two"), "two").unwrap();
    rig.poll(
        "the automatic refresh to stop",
        REFRESH_SILENCE + Duration::from_secs(120),
        |_| {},
        |rig| rig.note().as_deref() == Some(REFRESH_STOPPED_NOTE),
    );
    let (asked, stopped) = heard_since(&heard, edited);
    assert!(
        asked.is_empty(),
        "an automatic refresh never asks: {asked:?}"
    );
    assert_eq!(stopped.len(), 1, "stopped by itself");
    assert!(
        stopped[0] >= REFRESH_SILENCE - Duration::from_millis(500),
        "stopped by its silence, after {:?}",
        stopped[0]
    );
    assert!(rig.question().is_empty(), "no question strip");

    // A manual refresh is the user's: it asks (and the user stops it).
    let manual = Instant::now();
    rig.main
        .update(rig.cx, |m, cx| m.refresh_now(RefreshReason::Manual, cx));
    rig.poll(
        "the question",
        USER_SILENCE + Duration::from_secs(120),
        |_| {},
        |_| {
            let asked = heard_since(&heard, manual).0;
            asked.iter().any(|(_, commands)| names_status(commands))
        },
    );
    let (asked, stopped) = heard_since(&heard, manual);
    assert!(
        stopped.is_empty(),
        "a manual refresh is not stopped by itself"
    );
    let (after, _) = asked
        .iter()
        .find(|(_, commands)| names_status(commands))
        .expect("asked about the status");
    assert!(
        *after >= USER_SILENCE - Duration::from_millis(500),
        "{asked:?}"
    );
    std::fs::remove_file(fake.join("silent")).unwrap();
    rig.poll(
        "the question to go",
        Duration::from_secs(120),
        |_| {},
        |rig| rig.question().is_empty(),
    );
    rig.main.update(rig.cx, |m, cx| m.close_repository(cx));
    rig.cx.run_until_parked();
    let _ = std::fs::remove_dir_all(&base);
}
