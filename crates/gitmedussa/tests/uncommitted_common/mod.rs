//! Real repositories in every uncommitted state, and the helpers the uncommitted-changes tests
//! share. Made with plain `git` commands in a temporary folder that is removed when dropped.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

/// A temporary folder holding one repository at `root`.
pub struct Repo {
    base: PathBuf,
    pub root: PathBuf,
}

impl Repo {
    pub fn new(label: &str) -> Repo {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let base =
            std::env::temp_dir().join(format!("gitmedussa-wip-{}-{n}-{label}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("repo");
        std::fs::create_dir_all(&root).unwrap();
        git(&root, &["init", "-q", "-b", "main"]);
        Repo { base, root }
    }

    pub fn write(&self, path: &str, text: &str) {
        let file = self.root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    pub fn git(&self, args: &[&str]) -> String {
        git(&self.root, args)
    }

    pub fn commit_all(&self, message: &str) {
        self.git(&["add", "."]);
        self.git(&["commit", "-q", "-m", message]);
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

fn command(folder: &Path) -> Command {
    let mut cmd = Command::new("git");
    for (key, _) in std::env::vars_os() {
        if key
            .to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("GIT_")
        {
            cmd.env_remove(key);
        }
    }
    cmd.current_dir(folder).args([
        "-c",
        "user.name=Ada Lovelace",
        "-c",
        "user.email=ada@example.org",
        "-c",
        "commit.gpgsign=false",
        "-c",
        "core.autocrlf=false",
    ]);
    cmd
}

pub fn git(folder: &Path, args: &[&str]) -> String {
    let out = command(folder).args(args).output().expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

pub fn git_lenient(folder: &Path, args: &[&str]) -> bool {
    command(folder)
        .args(args)
        .output()
        .expect("git runs")
        .status
        .success()
}

/// One commit with `keep.txt`, `edit.txt`, `gone.txt` and `staged-gone.txt`.
pub fn base(label: &str) -> Repo {
    let repo = Repo::new(label);
    for name in ["keep.txt", "edit.txt", "gone.txt", "staged-gone.txt"] {
        repo.write(name, &format!("{name}\n"));
    }
    repo.commit_all("one");
    repo
}

/// Two staged entries, two unstaged, and three untracked (one a folder with a nested folder).
pub fn messy(label: &str) -> Repo {
    let repo = base(label);
    repo.write("new.txt", "new\n");
    repo.git(&["add", "new.txt"]);
    repo.git(&["rm", "-q", "staged-gone.txt"]);
    repo.write("edit.txt", "edited and longer\n");
    std::fs::remove_file(repo.root.join("gone.txt")).unwrap();
    repo.write("loose.txt", "loose\n");
    repo.write("folder/a.txt", "a\n");
    repo.write("folder/deep/b.txt", "b\n");
    repo
}

/// A merge stopped on a conflict in `both.txt`, and `other.txt` staged by the merge.
pub fn conflicted(label: &str) -> Repo {
    let repo = Repo::new(label);
    repo.write("both.txt", "base\n");
    repo.commit_all("base");
    repo.git(&["checkout", "-q", "-b", "other"]);
    repo.write("both.txt", "theirs\n");
    repo.write("other.txt", "from other\n");
    repo.commit_all("theirs");
    repo.git(&["checkout", "-q", "main"]);
    repo.write("both.txt", "ours\n");
    repo.commit_all("ours");
    assert!(!git_lenient(&repo.root, &["merge", "other"]), "a conflict");
    repo
}

/// Sets the modification time of `path` to long ago, without changing it.
pub fn age(path: &Path) {
    age_to(path, 900_000_000)
}

/// Sets the modification time of `path` to `secs` after 1970, without changing it.
pub fn age_to(path: &Path, secs: u64) {
    let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    file.set_modified(std::time::UNIX_EPOCH + Duration::from_secs(secs))
        .unwrap();
}

/// A repository where `*.bin` files use a filter driver, as Git LFS does. `big.bin` is committed
/// as a small "pointer" blob while the file on disk is longer, and is aged, so that only its
/// filter could say whether it changed (it is counted, not listed). `grown.bin` has a different
/// size on disk, so it is listed as modified. The driver's program is never run by gitMedussa;
/// here it is a harmless `cat`.
pub fn filtered(label: &str) -> Repo {
    let repo = Repo::new(label);
    repo.write(".gitattributes", "*.bin filter=lfsish\n");
    repo.write("big.bin", "the real, much longer content\n");
    repo.write("grown.bin", "short\n");
    age(&repo.root.join("big.bin"));
    age(&repo.root.join("grown.bin"));
    repo.git(&["-c", "filter.lfsish.clean=echo pointer-v1", "add", "."]);
    repo.git(&[
        "-c",
        "filter.lfsish.clean=echo pointer-v1",
        "commit",
        "-q",
        "-m",
        "big",
    ]);
    repo.git(&["config", "filter.lfsish.clean", "cat"]);
    repo.git(&["config", "filter.lfsish.smudge", "cat"]);
    repo.git(&["config", "filter.lfsish.required", "true"]);
    // Another time than the one recorded in the index: only the filter could tell if it changed.
    age_to(&repo.root.join("big.bin"), 900_000_100);
    repo.write("grown.bin", "short, and then much longer than before\n");
    repo
}
