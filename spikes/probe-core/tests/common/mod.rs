//! Helpers shared by the integration tests: hermetic `git` calls and temporary directories.
//!
//! Every `git` started by a test goes through [`git_cmd`], which ignores the developer's system
//! and global configuration, clears variables that would point Git elsewhere, and fixes identity
//! and dates, so the tests behave the same on every machine and on CI (macOS and Windows).

#![allow(dead_code)]

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

/// A directory under the system temp directory, removed (best effort) on drop. Pack files are
/// read-only on Windows, so removal failures are ignored.
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub fn new(tag: &str) -> TempDir {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "probe-core-{tag}-{}-{}-{nanos}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&path).unwrap();
        TempDir { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = make_writable(&self.path);
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn make_writable(dir: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let p = entry.path();
        if entry.file_type()?.is_dir() {
            let _ = make_writable(&p);
        } else {
            let mut perms = entry.metadata()?.permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            perms.set_readonly(false);
            let _ = std::fs::set_permissions(&p, perms);
        }
    }
    Ok(())
}

/// An empty file used as the global Git configuration.
fn empty_config() -> PathBuf {
    let p = std::env::temp_dir().join(format!("probe-core-empty-gitconfig-{}", std::process::id()));
    if !p.exists() {
        std::fs::write(&p, b"").unwrap();
    }
    p
}

/// Environment that isolates Git from the machine's configuration.
pub fn hermetic_env() -> Vec<(OsString, OsString)> {
    let mut env: Vec<(OsString, OsString)> = vec![
        ("GIT_CONFIG_NOSYSTEM".into(), "1".into()),
        ("GIT_CONFIG_GLOBAL".into(), empty_config().into_os_string()),
        ("GIT_AUTHOR_NAME".into(), "Test Author".into()),
        ("GIT_AUTHOR_EMAIL".into(), "author@example.com".into()),
        ("GIT_COMMITTER_NAME".into(), "Test Committer".into()),
        ("GIT_COMMITTER_EMAIL".into(), "committer@example.com".into()),
        ("GIT_AUTHOR_DATE".into(), "1700000000 +0000".into()),
        ("GIT_COMMITTER_DATE".into(), "1700000000 +0000".into()),
        ("GIT_TERMINAL_PROMPT".into(), "0".into()),
    ];
    if let Some(parent) = std::env::temp_dir().parent() {
        env.push((
            "GIT_CEILING_DIRECTORIES".into(),
            parent.as_os_str().to_owned(),
        ));
    }
    env
}

/// A hermetic `git -C <dir>` command.
pub fn git_cmd(dir: &Path) -> Command {
    let mut c = Command::new("git");
    c.arg("-C").arg(dir);
    for var in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_NAMESPACE",
    ] {
        c.env_remove(var);
    }
    c.envs(hermetic_env());
    c
}

/// Runs git and returns stdout (trimmed); panics with stderr on failure.
pub fn git(dir: &Path, args: &[&str]) -> String {
    let out = git_cmd(dir)
        .args(args)
        .output()
        .expect("cannot start git (is it on PATH?)");
    assert!(
        out.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Runs git with `input` on stdin; panics with stderr on failure.
pub fn git_stdin(dir: &Path, args: &[&str], input: &[u8]) -> String {
    let mut child = git_cmd(dir)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("cannot start git (is it on PATH?)");
    child.stdin.take().unwrap().write_all(input).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// `git init` with a fixed branch name and hash, ignoring the machine's defaults.
pub fn init_repo(dir: &Path) {
    git(
        dir,
        &[
            "init",
            "-q",
            "--initial-branch=main",
            "--object-format=sha1",
            ".",
        ],
    );
}
