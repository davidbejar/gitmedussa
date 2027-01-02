//! Helpers shared by the Git engine's integration tests: temporary folders, the fake `git`, tiny
//! real repositories made with plain `git` commands, and a timeout so a hang fails instead of
//! blocking the test run.
#![allow(dead_code)] // each test file uses a different part of this module

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::time::Duration;

/// A folder under the system temporary folder, removed when dropped.
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub fn new(label: &str) -> TempDir {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "gitmedussa-test-{}-{}-{label}",
            std::process::id(),
            n
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create a temporary folder");
        TempDir { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// The file name of `git` on this system.
pub fn git_file_name() -> &'static str {
    if cfg!(windows) { "git.exe" } else { "git" }
}

/// The fake `git` built from `tests/support/fake_git.rs` (an example target, which `cargo test`
/// builds before running the tests). Examples land in `<target>/<profile>/examples`; the test
/// executable sits somewhere below `<target>/<profile>` (its exact folder depends on the Cargo
/// version), so the nearest ancestor with that example wins. `cargo test --test <file>` alone does
/// not rebuild examples: after changing the fake, run `cargo test -p gitmedussa-core` (or
/// `cargo build -p gitmedussa-core --examples`) once.
pub fn fake_git_build() -> PathBuf {
    let exe = std::env::current_exe().expect("current_exe");
    let name = if cfg!(windows) {
        "fake-git.exe"
    } else {
        "fake-git"
    };
    exe.ancestors()
        .map(|dir| dir.join("examples").join(name))
        .find(|path| path.is_file())
        .unwrap_or_else(|| {
            panic!(
                "no examples/{name} above {}: run the tests with `cargo test -p gitmedussa-core`, \
                 which builds examples",
                exe.display()
            )
        })
}

/// Copies the fake `git` into `dir` as `git` (`git.exe`) with the given `mode.txt` text and
/// returns its path.
pub fn install_fake_git(dir: &Path, mode: &str) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let target = dir.join(git_file_name());
    // A new file every time: a program copied over one that has run keeps the same file, and
    // macOS then kills some of its later starts (it showed as `git --version` ending by a signal).
    #[cfg(unix)]
    let _ = std::fs::remove_file(&target);
    std::fs::copy(fake_git_build(), &target).expect("copy the fake git");
    std::fs::write(dir.join("mode.txt"), mode).unwrap();
    target
}

/// Starts the program once, so that the first start of a new program (which can be slow on some
/// systems) is not measured by the test that follows.
pub fn warm_up(program: &Path) {
    let _ = Command::new(program).arg("--version").output();
}

/// Runs `f` on another thread and fails the test if it takes longer than `secs` seconds.
pub fn within<T: Send + 'static>(
    secs: u64,
    what: &str,
    f: impl FnOnce() -> T + Send + 'static,
) -> T {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    match rx.recv_timeout(Duration::from_secs(secs)) {
        Ok(v) => v,
        Err(_) => panic!("{what} did not finish within {secs} s"),
    }
}

/// True when the number in a heartbeat file stops changing: the process that beats it is gone.
/// Only two successful, equal reads count (on Windows a read can fail while the file is being
/// written). The content may be empty: a kill can land between the truncate and the write.
pub fn heartbeat_stops(file: &Path) -> bool {
    let read = || std::fs::read_to_string(file).ok();
    // Allow a moment for the kill to land, then the beat must stand still for 400 ms.
    for _ in 0..25 {
        std::thread::sleep(Duration::from_millis(200));
        let first = read();
        std::thread::sleep(Duration::from_millis(400));
        if first.is_some() && read() == first {
            return true;
        }
    }
    false
}

/// Waits until a heartbeat file exists (the process has started beating).
pub fn wait_for_file(file: &Path) {
    // An upper bound only: a loaded machine may take a long time to start a program.
    for _ in 0..1500 {
        if file.exists() {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let listing: Vec<_> = file
        .parent()
        .and_then(|d| std::fs::read_dir(d).ok())
        .map(|it| it.flatten().map(|e| e.file_name()).collect())
        .unwrap_or_default();
    panic!(
        "{} never appeared; folder holds {listing:?}",
        file.display()
    );
}

/// The real `git` on PATH, for making fixture repositories.
pub fn system_git() -> PathBuf {
    gitmedussa_core::find_git(None).expect("tests need git on PATH")
}

/// Runs the real `git` with a clean `GIT_*` environment and a fixed identity, and returns its
/// trimmed stdout. Panics with stderr if it fails.
pub fn git<I, S>(cwd: &Path, args: I) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut cmd = Command::new(system_git());
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().to_ascii_uppercase().starts_with("GIT_") {
            cmd.env_remove(k);
        }
    }
    cmd.current_dir(cwd)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "maintenance.auto=false",
            "-c",
            "gc.auto=0",
            "-c",
            "init.defaultBranch=main",
            "-c",
            "core.autocrlf=false",
        ])
        .args(args);
    let out = cmd.output().expect("run git");
    assert!(
        out.status.success(),
        "git failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

/// A new repository at `dir` with `commits` empty commits; returns `dir`.
pub fn make_repo(dir: &Path, commits: usize) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    git(dir, ["init", "-q"]);
    for i in 0..commits {
        git(
            dir,
            [
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                &format!("commit {i}"),
            ],
        );
    }
    dir.to_path_buf()
}

/// Two paths name the same folder (Git prints real paths with forward slashes; Windows temp
/// folders may use 8.3 short names; macOS temp folders sit behind a symlink).
pub fn same_folder(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Runs the real `git` like [`git`], but returns whether it succeeded and its stdout instead of
/// panicking: for the "trap is armed" controls, where the trap program makes `git` fail.
pub fn git_lenient<I, S>(cwd: &Path, args: I) -> (bool, String)
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut cmd = Command::new(system_git());
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().to_ascii_uppercase().starts_with("GIT_") {
            cmd.env_remove(k);
        }
    }
    cmd.current_dir(cwd)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "maintenance.auto=false",
            "-c",
            "gc.auto=0",
        ])
        .args(args)
        .stdin(std::process::Stdio::null());
    let out = cmd.output().expect("run git");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

/// A trap program: the fake `git` in `marker` mode, alone in its own folder `dir`, which creates
/// `dir/marker` when anything runs it. Returns the program as a config value (forward slashes,
/// so Git's shell reads it as one word on Windows too) and the marker path.
pub fn marker_program(dir: &Path) -> (String, PathBuf) {
    let program = install_fake_git(dir, "marker");
    (
        program.to_string_lossy().replace('\\', "/"),
        dir.join("marker"),
    )
}

/// Installs the trap program as the hook `name` in `hooks` (with `.exe` on Windows, which Git for
/// Windows finds as the hook); it creates `hooks/marker` when run.
pub fn marker_hook(hooks: &Path, name: &str) -> PathBuf {
    std::fs::create_dir_all(hooks).unwrap();
    let file = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    std::fs::copy(fake_git_build(), hooks.join(file)).expect("copy the fake git as a hook");
    std::fs::write(hooks.join("mode.txt"), "marker").unwrap();
    hooks.join("marker")
}

/// Sets the modification time of `path` to a fixed date long ago, without changing its content
/// or size: the index's stat data no longer matches, so Git has to compare the content.
pub fn age_file(path: &Path) {
    age_file_to(path, 1_000_000_000);
}

/// Sets the modification time of `path` to `secs` seconds after 1970.
pub fn age_file_to(path: &Path, secs: u64) {
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(path)
        .expect("open to set the time");
    file.set_modified(std::time::UNIX_EPOCH + Duration::from_secs(secs))
        .expect("set the modification time");
}

/// Every file below `dir` with its bytes, keyed by path: two snapshots compare equal only if no
/// file was added, removed or changed.
pub fn snapshot(dir: &Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
    let mut out = std::collections::BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(folder) = stack.pop() {
        for entry in std::fs::read_dir(&folder).unwrap().flatten() {
            let path = entry.path();
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                stack.push(path);
            } else if kind.is_symlink() {
                out.insert(path.clone(), b"<symlink>".to_vec());
            } else {
                out.insert(path.clone(), std::fs::read(&path).unwrap());
            }
        }
    }
    out
}
