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
        // A `git` run that a worker thread of the window started may still be writing into the
        // folder (an index lock, say), and then one removal fails with "directory not empty":
        // try again for a short time.
        let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while std::fs::remove_dir_all(&self.base).is_err()
            && self.base.exists()
            && std::time::Instant::now() < end
        {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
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
        "maintenance.auto=false",
        "-c",
        "gc.auto=0",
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

impl Repo {
    /// The temporary folder that holds the repository (and anything else a test puts next to it).
    pub fn folder(&self) -> &Path {
        &self.base
    }
}

/// A repository where `*.bin` files use a filter driver, as Git LFS does. Each of `names` is
/// committed as a small "pointer" blob while the file on disk is longer, and is aged, so that only
/// its filter could say whether it changed (it is counted, not listed). `grown.bin` has a
/// different size on disk, so it is listed as modified. The driver's program is `program` (a
/// harmless `cat` when it is `None`); gitMedussa never runs it.
pub fn filtered_with(label: &str, names: &[&str], program: Option<&str>) -> Repo {
    filtered_in(label, names, |_| program.unwrap_or("cat").to_string())
}

/// [`filtered_with`] whose filter program is made from the repository once it exists, so that a
/// program kept inside the repository's own folder goes with it.
pub fn filtered_in(label: &str, names: &[&str], program: impl FnOnce(&Repo) -> String) -> Repo {
    let repo = Repo::new(label);
    repo.write(".gitattributes", "*.bin filter=lfsish\n");
    for name in names {
        repo.write(name, "the real, much longer content\n");
        age(&repo.root.join(name));
    }
    repo.write("grown.bin", "short\n");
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
    let program = program(&repo);
    repo.git(&["config", "filter.lfsish.clean", &program]);
    repo.git(&["config", "filter.lfsish.smudge", &program]);
    repo.git(&["config", "filter.lfsish.required", "true"]);
    for name in names {
        // Another time than the one recorded in the index: only the filter could tell.
        age_to(&repo.root.join(name), 900_000_100);
    }
    repo.write("grown.bin", "short, and then much longer than before\n");
    repo
}

/// [`filtered_with`] for one file, `big.bin`, and a harmless program.
pub fn filtered(label: &str) -> Repo {
    filtered_with(label, &["big.bin"], None)
}

/// A program that writes the file `marker` next to itself when it runs, as a config value (forward
/// slashes), and the marker's path. Built inside `dir`. Unix only: a script.
#[cfg(unix)]
pub fn marker_program(dir: &Path) -> (String, PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(dir).unwrap();
    let marker = dir.join("marker");
    let program = dir.join("trap.sh");
    std::fs::write(
        &program,
        format!("#!/bin/sh\ncat > /dev/null\ntouch '{}'\n", marker.display()),
    )
    .unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    (program.display().to_string(), marker)
}

/// A repository with `n` committed files in `u/`, every one of them changed in the work tree.
pub fn many_unstaged(label: &str, n: usize) -> Repo {
    let repo = base(label);
    for i in 0..n {
        repo.write(&format!("u/f{i:05}.txt"), "x\n");
    }
    repo.commit_all("many");
    for i in 0..n {
        repo.write(&format!("u/f{i:05}.txt"), "changed and longer\n");
    }
    repo
}

/// [`filtered_with`] whose filter program is a trap that writes a marker file when it runs, and
/// the marker's path. The trap lives inside the repository's own `.git` folder, so it is removed
/// with the repository and the work tree never shows it. Unix only.
#[cfg(unix)]
pub fn filtered_trap(label: &str, names: &[&str]) -> (Repo, PathBuf) {
    let marker = std::cell::RefCell::new(PathBuf::new());
    let repo = filtered_in(label, names, |repo| {
        let (program, path) = marker_program(&repo.root.join(".git").join("trap"));
        *marker.borrow_mut() = path;
        program
    });
    (repo, marker.into_inner())
}

/// The temporary folders of this process whose name contains `part`: what a fixture left behind.
pub fn leftovers(part: &str) -> Vec<String> {
    let prefix = format!("gitmedussa-wip-{}-", std::process::id());
    std::fs::read_dir(std::env::temp_dir())
        .unwrap()
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| name.starts_with(&prefix) && name.contains(part))
        .collect()
}
