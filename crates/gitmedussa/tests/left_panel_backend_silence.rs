//! The left panel's real backend runs its Git work with the origin it is given: the remote names
//! and the ahead and behind step of an automatic refresh are stopped by themselves when Git is
//! silent (and a note says so), those of the user are asked about. A refresh's ahead and behind
//! counts reach Git as the refresh's, not as the user's (decision item 8). The same holds for a
//! batch of the batched count: the step ends with the stop.
//!
//! A stand-in `git` first on `PATH` runs the real Git, except that a command naming the word in
//! its `silent` file prints nothing. The process runs with short silent periods, set through the
//! core's `test-support` seam before any `git` runs. It is alone in its binary because `PATH`
//! and the watchdog belong to the process. Unix only: the stand-in is a shell script.
#![cfg(unix)]

use gitmedussa::{PanelBackend, RealBackend, TrackingSink};
use gitmedussa_core::panel::TrackingPolicy;
use gitmedussa_core::{RunOrigin, SilenceAnswer, SilenceEvent};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The user's period of this process (the product's is 30 s). Only the run left silent is answered,
/// but a healthy run of the same command that is slower than this would be taken for it.
const USER_SILENCE: Duration = Duration::from_secs(2);

/// The refresh's period of this process (the product's is 45 s). A refresh run is stopped with no
/// question, so every healthy one must be quicker than this, on a busy machine too; each silent
/// case costs this long.
const REFRESH_SILENCE: Duration = Duration::from_secs(4);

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
        .args(args)
        .current_dir(folder)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}");
}

/// Writes the stand-in `git` into `dir`: the real Git, except a command with the word that the
/// `silent` file holds among its arguments, which prints nothing for up to 200 s.
fn stand_in(dir: &Path, real: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    let script = dir.join("git");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\n\
             d=\"${{0%/*}}\"\n\
             if [ -f \"$d/silent\" ]; then\n\
               w=$(cat \"$d/silent\")\n\
               case \" $* \" in *\" $w \"*)\n\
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

/// What the watchdog said since the last call: the questions asked of the user (each answered
/// "Stop" from another thread, as the user would) and the refresh runs it stopped by itself.
#[derive(Default)]
struct Heard {
    asked: Vec<Vec<String>>,
    stopped: Vec<String>,
    /// The command the running case left silent: the only one answered "Stop".
    target: Option<&'static str>,
}

/// Runs `work` with `word` left silent and returns what the watchdog said meanwhile. `command`
/// is what the watchdog calls the silent run.
fn silent_while(
    fake: &Path,
    word: &str,
    command: &'static str,
    heard: &Mutex<Heard>,
    work: impl FnOnce(),
) -> Heard {
    *heard.lock().unwrap() = Heard {
        target: Some(command),
        ..Heard::default()
    };
    std::fs::write(fake.join("silent"), word).unwrap();
    work();
    std::fs::remove_file(fake.join("silent")).unwrap();
    std::mem::take(&mut *heard.lock().unwrap())
}

#[test]
fn the_real_backend_runs_the_remote_names_and_the_counts_with_the_origin_given() {
    assert!(gitmedussa_core::set_test_silence_limits(
        USER_SILENCE,
        REFRESH_SILENCE
    ));
    let real = real_git();
    let base =
        std::env::temp_dir().join(format!("gitmedussa-panel-silence-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (repo, fake) = (base.join("repo"), base.join("bin"));
    std::fs::create_dir_all(&repo).unwrap();
    git(&real, &repo, &["init", "-q", "-b", "main"]);
    std::fs::write(repo.join("one"), "one").unwrap();
    git(&real, &repo, &["add", "."]);
    git(&real, &repo, &["commit", "-q", "-m", "one"]);
    // main is one commit ahead of its upstream, so the batched count has a batch to run.
    git(
        &real,
        &repo,
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    std::fs::write(repo.join("two"), "two").unwrap();
    git(&real, &repo, &["add", "."]);
    git(&real, &repo, &["commit", "-q", "-m", "two"]);
    git(
        &real,
        &repo,
        &[
            "config",
            "remote.origin.fetch",
            "+refs/heads/*:refs/remotes/origin/*",
        ],
    );
    git(&real, &repo, &["config", "branch.main.remote", "origin"]);
    git(
        &real,
        &repo,
        &["config", "branch.main.merge", "refs/heads/main"],
    );
    stand_in(&fake, &real);
    let path = std::env::var_os("PATH").unwrap();
    let mut dirs = vec![fake.clone()];
    dirs.extend(std::env::split_paths(&path));
    // SAFETY: the only test of this binary, and no thread of the engine has started yet: no other
    // thread reads or writes the environment now.
    unsafe { std::env::set_var("PATH", std::env::join_paths(dirs).unwrap()) };
    let heard: Arc<Mutex<Heard>> = Arc::default();
    let record = Arc::clone(&heard);
    gitmedussa_core::set_silence_listener(move |event| match event {
        SilenceEvent::Silent { commands } if !commands.is_empty() => {
            let mut heard = record.lock().unwrap();
            heard.asked.push(commands.clone());
            // Stop only the run this case left silent. Any other the watchdog asks about is a
            // healthy one on a busy machine: unanswered, it goes on and ends by itself.
            let mine: Vec<String> = commands
                .iter()
                .filter(|c| heard.target.is_some_and(|t| c.contains(t)))
                .cloned()
                .collect();
            if !mine.is_empty() {
                std::thread::spawn(move || {
                    gitmedussa_core::answer_silence(SilenceAnswer::Stop, &mine)
                });
            }
        }
        SilenceEvent::Silent { .. } => {}
        SilenceEvent::RefreshStopped { command } => {
            record.lock().unwrap().stopped.push(command);
        }
    });
    let backend = RealBackend::default();
    assert!(backend.open(&repo).is_some(), "the repository opens");

    for origin in [RunOrigin::Refresh, RunOrigin::User] {
        // The remote names.
        let said = silent_while(&fake, "remote", "remote", &heard, || {
            assert_eq!(backend.remotes(&repo, origin), None, "{origin:?}: stopped");
        });
        check(origin, "remote", &said);

        // The ahead and behind step.
        let (tx, rx) = std::sync::mpsc::channel();
        let sink: TrackingSink = Box::new(move |result| {
            tx.send(result.is_err()).ok();
        });
        let said = silent_while(&fake, "for-each-ref", "for-each-ref", &heard, || {
            let guard = backend.start_tracking_as(
                &repo,
                Some("main".to_string()),
                TrackingPolicy::All,
                origin,
                sink,
            );
            assert!(guard.is_some(), "the step starts");
            let start = Instant::now();
            // Stopped by the watchdog, it ends with the stop (or with nothing, once dropped).
            let _ = rx.recv_timeout(Duration::from_secs(120));
            assert!(
                start.elapsed() < Duration::from_secs(120),
                "{origin:?}: ended"
            );
            drop(guard);
        });
        check(origin, "for-each-ref", &said);

        // A batch of the batched count: only the batch runs name `--`, so the listing before
        // it answers.
        let (tx, rx) = std::sync::mpsc::channel();
        let sink: TrackingSink = Box::new(move |result| {
            tx.send(result.is_err()).ok();
        });
        let said = silent_while(&fake, "--", "for-each-ref", &heard, || {
            let guard = backend.start_tracking_as(
                &repo,
                Some("main".to_string()),
                // The product's policy has a budget of 3 s, which would end the silent batch
                // before the refresh's period here does: this one leaves the watchdog to act.
                TrackingPolicy::Auto {
                    budget: Duration::from_secs(120),
                },
                origin,
                sink,
            );
            assert!(guard.is_some(), "the step starts");
            let deadline = Instant::now() + Duration::from_secs(120);
            let mut failed = false;
            while let Ok(is_err) =
                rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            {
                if is_err {
                    failed = true;
                    break;
                }
            }
            assert!(failed, "{origin:?}: the batched step ends with the stop");
            drop(guard);
        });
        check(origin, "for-each-ref", &said);
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// A run of a refresh was stopped by itself and nobody was asked; a run of the user's asked and
/// nothing was stopped by itself.
fn check(origin: RunOrigin, word: &str, said: &Heard) {
    let named = |command: &String| command.contains(word);
    match origin {
        RunOrigin::Refresh => {
            assert!(
                said.stopped.iter().any(named),
                "{word} as {origin:?}: not stopped by itself: {:?}",
                said.stopped
            );
            assert!(
                said.asked.is_empty(),
                "{word} as {origin:?}: the user was asked"
            );
        }
        RunOrigin::User => {
            assert!(
                said.asked.iter().flatten().any(named),
                "{word} as {origin:?}: the user was not asked: {:?}",
                said.asked
            );
            assert!(
                said.stopped.is_empty(),
                "{word} as {origin:?}: stopped by itself"
            );
        }
    }
}
