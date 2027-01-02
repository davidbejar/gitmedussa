//! The real work tree port reads the stash record with the origin it is given. In a reftable
//! repository the record is Git's own stash list: when Git leaves it silent, a refresh's listing
//! is stopped by itself (and a note says so), the user's is asked about (and the user stops it).
//! The same for the run that asks Git for the format. Either way the record is the stop, with
//! its origin, so that a refresh ends as stopped and reads nothing more.
//!
//! A stand-in `git` first on `PATH` runs the real Git, except that a command naming the word in
//! its `silent` file prints nothing. The process runs with short silent periods, set through the
//! core's `test-support` seam before any `git` runs. It is alone in its binary because `PATH`
//! and the watchdog belong to the process. Unix only: the stand-in is a shell script.
#![cfg(unix)]

use gitmedussa::{RealWorkTree, WorkTreePort};
use gitmedussa_core::{Error, RunOrigin, SilenceAnswer, SilenceEvent};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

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
        .args(["-c", "maintenance.auto=false", "-c", "gc.auto=0"])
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

/// What the watchdog said: the questions asked of the user and the refresh runs it stopped.
#[derive(Default)]
struct Heard {
    asked: Vec<Vec<String>>,
    stopped: Vec<String>,
    /// The command the running case left silent: the only one answered "Stop".
    target: Option<&'static str>,
}

#[test]
fn the_real_port_reads_the_stash_record_with_the_origin_given() {
    assert!(gitmedussa_core::set_test_silence_limits(
        USER_SILENCE,
        REFRESH_SILENCE
    ));
    let real = real_git();
    let base =
        std::env::temp_dir().join(format!("gitmedussa-record-silence-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (repo, fake) = (base.join("repo"), base.join("bin"));
    std::fs::create_dir_all(&repo).unwrap();
    let made = std::process::Command::new(&real)
        .args(["init", "-q", "--ref-format=reftable", "-b", "main"])
        .current_dir(&repo)
        .status()
        .unwrap();
    if !made.success() {
        assert!(
            std::env::var_os("GITMEDUSSA_TEST_NO_REFTABLE").is_some_and(|v| v == "1"),
            "this Git cannot make a reftable repository; set GITMEDUSSA_TEST_NO_REFTABLE=1 to \
             skip the reftable tests on this machine"
        );
        eprintln!("skipped: this Git cannot make a reftable repository");
        return;
    }
    std::fs::write(repo.join("one"), "one").unwrap();
    git(&real, &repo, &["add", "."]);
    git(&real, &repo, &["commit", "-q", "-m", "one"]);
    std::fs::write(repo.join("one"), "changed").unwrap();
    git(&real, &repo, &["stash", "push", "-q"]);
    stand_in(&fake, &real);
    let path = std::env::var_os("PATH").unwrap();
    let mut dirs = vec![fake.clone()];
    dirs.extend(std::env::split_paths(&path));
    // SAFETY: the only test of this binary, and no thread of the engine has started yet: no other
    // thread reads or writes the environment now.
    unsafe { std::env::set_var("PATH", std::env::join_paths(dirs).unwrap()) };
    // The question about the run left silent is answered "Stop" from another thread, as the
    // user would.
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
    let port = RealWorkTree::new(&repo);
    assert_eq!(
        port.read_stash_record(RunOrigin::User)
            .map(|r| r.len())
            .ok(),
        Some(1),
        "the record of a listing that answers"
    );
    // The format run (`git rev-parse`) and the listing (`git log`), each left silent: the stop
    // is the record's answer, with its origin, so that a refresh ends as stopped and reads
    // nothing more; a listing that fails is no stashes (`tests/load_stash_reftable.rs`).
    for (word, command) in [("--show-ref-format", "git rev-parse"), ("-g", "git log")] {
        for origin in [RunOrigin::Refresh, RunOrigin::User] {
            *heard.lock().unwrap() = Heard {
                target: Some(command),
                ..Heard::default()
            };
            std::fs::write(fake.join("silent"), word).unwrap();
            let read = port.read_stash_record(origin);
            std::fs::remove_file(fake.join("silent")).unwrap();
            match read {
                Err(Error::GitStopped { origin: by, .. }) => {
                    assert_eq!(by, origin, "{command} {origin:?}: stopped as")
                }
                other => panic!("{command} {origin:?}: not stopped: {other:?}"),
            }
            let said = std::mem::take(&mut *heard.lock().unwrap());
            let asked = said.asked.iter().flatten().any(|c| c.contains(command));
            let stopped = said.stopped.iter().any(|c| c.contains(command));
            assert_eq!(
                asked,
                origin == RunOrigin::User,
                "{command} {origin:?}: asked"
            );
            assert_eq!(
                stopped,
                origin == RunOrigin::Refresh,
                "{command} {origin:?}: stopped"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&base);
}
