//! The real work tree port runs its folder listing, its working-file diff and its read of the
//! ignored folders with the origin it is given: a run of a refresh that Git leaves silent is
//! stopped by itself, a run of the user's is asked about (and the user stops it). Each read ends
//! with `GitStopped` and that origin.
//!
//! A stand-in `git` first on `PATH` runs the real Git, except that a command naming the word in
//! its `silent` file prints nothing. The process runs with short silent periods, set through the
//! core's `test-support` seam before any `git` runs. It is alone in its binary because `PATH`
//! and the watchdog belong to the process. Unix only: the stand-in is a shell script.
#![cfg(unix)]

use gitmedussa::{RealWorkTree, WorkTreePort};
use gitmedussa_core::{
    DiffOutcome, Error, RunOrigin, SilenceAnswer, SilenceEvent, WorkTreeDiff, WorkTreeFileRequest,
    WorkTreeSide,
};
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

/// What the watchdog asked about in the running case.
#[derive(Default)]
struct Asked {
    questions: Vec<Vec<String>>,
    /// The command the case left silent: the only one answered "Stop".
    target: String,
}

/// Starts a case in which the run the watchdog calls `command` is left silent.
fn leave_silent(asked: &Mutex<Asked>, command: &str) {
    *asked.lock().unwrap() = Asked {
        questions: Vec::new(),
        target: command.to_string(),
    };
}

/// The origin of the stop `read` ended with, with `word` left silent; and whether the user was
/// asked about a command whose words hold `label`.
fn stopped_as(
    fake: &Path,
    word: &str,
    label: &str,
    asked: &Mutex<Asked>,
    read: impl FnOnce() -> Option<Error>,
) -> (Option<RunOrigin>, bool) {
    leave_silent(asked, label);
    std::fs::write(fake.join("silent"), word).unwrap();
    let error = read();
    std::fs::remove_file(fake.join("silent")).unwrap();
    let origin = match error {
        Some(Error::GitStopped { origin, .. }) => Some(origin),
        other => panic!("{word}: not stopped: {other:?}"),
    };
    let was_asked = asked
        .lock()
        .unwrap()
        .questions
        .iter()
        .any(|commands| commands.iter().any(|command| command.contains(label)));
    (origin, was_asked)
}

#[test]
fn the_real_port_lists_folders_and_reads_working_files_with_the_origin_given() {
    assert!(gitmedussa_core::set_test_silence_limits(
        USER_SILENCE,
        REFRESH_SILENCE
    ));
    let real = real_git();
    let base = std::env::temp_dir().join(format!("gitmedussa-port-silence-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (repo, fake) = (base.join("repo"), base.join("bin"));
    std::fs::create_dir_all(repo.join("folder")).unwrap();
    git(&real, &repo, &["init", "-q", "-b", "main"]);
    std::fs::write(repo.join("one"), "one").unwrap();
    git(&real, &repo, &["add", "."]);
    git(&real, &repo, &["commit", "-q", "-m", "one"]);
    std::fs::write(repo.join("folder").join("a.txt"), "a").unwrap();
    std::fs::write(repo.join("loose.txt"), "loose").unwrap();
    stand_in(&fake, &real);
    let path = std::env::var_os("PATH").unwrap();
    let mut dirs = vec![fake.clone()];
    dirs.extend(std::env::split_paths(&path));
    // SAFETY: the only test of this binary, and no thread of the engine has started yet: no other
    // thread reads or writes the environment now.
    unsafe { std::env::set_var("PATH", std::env::join_paths(dirs).unwrap()) };
    // The question about the run left silent is answered "Stop" from another thread, as the
    // user would.
    let asked: Arc<Mutex<Asked>> = Arc::default();
    let record = Arc::clone(&asked);
    gitmedussa_core::set_silence_listener(move |event| {
        if let SilenceEvent::Silent { commands } = event
            && !commands.is_empty()
        {
            let mut asked = record.lock().unwrap();
            asked.questions.push(commands.clone());
            // Stop only the run this case left silent. Any other the watchdog asks about is a
            // healthy one on a busy machine: unanswered, it goes on and ends by itself.
            let mine: Vec<String> = commands
                .iter()
                .filter(|c| !asked.target.is_empty() && c.contains(&asked.target))
                .cloned()
                .collect();
            if !mine.is_empty() {
                std::thread::spawn(move || {
                    gitmedussa_core::answer_silence(SilenceAnswer::Stop, &mine)
                });
            }
        }
    });
    let port = RealWorkTree::new(&repo);
    let request = WorkTreeFileRequest {
        side: WorkTreeSide::Untracked,
        path: b"loose.txt".to_vec().into(),
        old_blob: None,
        old_mode: 0,
        new_blob: None,
        new_mode: 0o100644,
        ignore_whitespace: false,
        force: false,
    };
    // A tracked file changed on disk: its old side is read through `git cat-file --batch`.
    std::fs::write(repo.join("one"), "one, changed").unwrap();
    let blob = std::process::Command::new(&real)
        .args(["rev-parse", "HEAD:one"])
        .current_dir(&repo)
        .output()
        .expect("git runs")
        .stdout;
    let blob =
        gitmedussa_core::ObjectId::from_hex(String::from_utf8(blob).unwrap().trim()).unwrap();
    let changed = WorkTreeFileRequest {
        side: WorkTreeSide::Unstaged,
        path: b"one".to_vec().into(),
        old_blob: Some(blob),
        old_mode: 0o100644,
        new_blob: None,
        new_mode: 0o100644,
        ignore_whitespace: false,
        force: false,
    };
    let diff = |origin| match port.diff(&request, origin) {
        WorkTreeDiff::Diff(DiffOutcome::Failed(error)) => Some(error),
        other => panic!("not a failed diff: {other:?}"),
    };
    let list = |origin| port.untracked_files(b"folder", 100, origin).err();
    let ignored = |origin| port.ignored_folders(origin).err();
    for origin in [RunOrigin::Refresh, RunOrigin::User] {
        // The read of the ignored folders: its status run, and its `git config` run before it
        // (the conversion config, which also holds `core.ignoreCase`).
        let (stopped, was_asked) =
            stopped_as(&fake, "--ignored=matching", "status", &asked, || {
                ignored(origin)
            });
        assert_eq!(stopped, Some(origin), "the folders are read as {origin:?}");
        assert_eq!(was_asked, origin == RunOrigin::User, "folders {origin:?}");
        let (stopped, was_asked) =
            stopped_as(&fake, "--get-regexp", "config", &asked, || ignored(origin));
        assert_eq!(stopped, Some(origin), "the config is read as {origin:?}");
        assert_eq!(was_asked, origin == RunOrigin::User, "config {origin:?}");
        if cfg!(target_os = "macos") {
            // A value only the installed Git can read for sure: on a volume that ignores case,
            // Git is asked in a `git config` run of its own, between the two.
            git(&real, &repo, &["config", "core.ignorecase", "0x1"]);
            let (stopped, was_asked) =
                stopped_as(&fake, "core.ignorecase", "config", &asked, || {
                    ignored(origin)
                });
            git(&real, &repo, &["config", "core.ignorecase", "true"]);
            assert_eq!(stopped, Some(origin), "the case is read as {origin:?}");
            assert_eq!(was_asked, origin == RunOrigin::User, "case {origin:?}");
        }
        let (stopped, was_asked) =
            stopped_as(&fake, "ls-files", "ls-files", &asked, || list(origin));
        assert_eq!(stopped, Some(origin), "the listing runs as {origin:?}");
        assert_eq!(was_asked, origin == RunOrigin::User, "listing {origin:?}");
        let (stopped, was_asked) =
            stopped_as(&fake, "check-attr", "check-attr", &asked, || diff(origin));
        assert_eq!(stopped, Some(origin), "the diff runs as {origin:?}");
        assert_eq!(was_asked, origin == RunOrigin::User, "diff {origin:?}");
        // The read of the old side: the stop names the command that `GitSilence` leaves out of
        // the status bar's note (the diff then says it itself, see `diff::outcome`).
        leave_silent(&asked, "cat-file");
        std::fs::write(fake.join("silent"), "--batch").unwrap();
        let stopped = port.diff(&changed, origin);
        std::fs::remove_file(fake.join("silent")).unwrap();
        match stopped {
            WorkTreeDiff::Diff(DiffOutcome::Failed(Error::GitStopped {
                command,
                origin: stopped_origin,
            })) => {
                assert_eq!(command, "git cat-file --batch", "the old side {origin:?}");
                assert_eq!(stopped_origin, origin);
            }
            other => panic!("the old side {origin:?}: not stopped: {other:?}"),
        }
    }
    let _ = std::fs::remove_dir_all(&base);
}
