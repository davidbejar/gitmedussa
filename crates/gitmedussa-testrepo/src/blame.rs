//! A small repository built by hand, one commit at a time, for the tests of blame (and of the
//! file history): the caller writes files, commits them as an author, renames and removes, and
//! gets the commit ids. Times are fixed: the first commit is at 2030-01-01 00:00:00 UTC and each
//! next one a minute after, so the same calls give the same ids on every system.

use std::path::{Path, PathBuf};
use std::process::Stdio;

use crate::{Error, Git};

/// 2030-01-01 00:00:00 UTC.
const FIRST_COMMIT: i64 = 1_893_456_000;

/// A repository made commit by commit. See the module documentation.
pub struct BlameRepo {
    dir: PathBuf,
    program: PathBuf,
    commits: i64,
}

fn os(bytes: &[u8]) -> std::ffi::OsString {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        std::ffi::OsStr::from_bytes(bytes).to_os_string()
    }
    #[cfg(not(unix))]
    {
        std::ffi::OsString::from(String::from_utf8_lossy(bytes).into_owned())
    }
}

impl BlameRepo {
    /// A new repository in `dir` (made if missing, refused if it holds anything), with `git` as
    /// the program.
    pub fn init(dir: &Path, program: &Path) -> Result<BlameRepo, Error> {
        if dir.exists() {
            if !dir.is_dir() || std::fs::read_dir(dir)?.next().is_some() {
                return Err(Error::NotEmpty(dir.to_path_buf()));
            }
        } else {
            std::fs::create_dir_all(dir)?;
        }
        let repo = BlameRepo {
            dir: dir.to_path_buf(),
            program: program.to_path_buf(),
            commits: 0,
        };
        repo.git(&["init", "-q", "--initial-branch=main", "--template="])?;
        Ok(repo)
    }

    /// The work tree.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn git_handle(&self) -> Git<'_> {
        Git {
            dir: &self.dir,
            program: &self.program,
        }
    }

    /// Runs `git args` here and returns its output.
    pub fn git(&self, args: &[&str]) -> Result<String, Error> {
        self.git_handle().text(args)
    }

    /// Writes `content` to the file `name` (relative, `/` between parts, bytes as Git names it),
    /// making the folders on the way.
    pub fn write(&self, name: &[u8], content: &[u8]) -> Result<(), Error> {
        let path = self.dir.join(os(name));
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, content)?;
        Ok(())
    }

    /// Deletes the file `name` from the work tree.
    pub fn remove(&self, name: &[u8]) -> Result<(), Error> {
        std::fs::remove_file(self.dir.join(os(name)))?;
        Ok(())
    }

    /// Moves the file `from` to `to` in the work tree (Git sees the rename when it compares).
    pub fn rename(&self, from: &[u8], to: &[u8]) -> Result<(), Error> {
        let target = self.dir.join(os(to));
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::rename(self.dir.join(os(from)), target)?;
        Ok(())
    }

    /// Stages everything (`git add -A`) and commits it as `author` (`Name` becomes
    /// `Name <name@example.com>`; the name is bytes, so one that is not UTF-8 can be made), with
    /// `message`. Returns the commit's id.
    pub fn commit(&mut self, author: &[u8], message: &str) -> Result<String, Error> {
        self.git(&["add", "-A"])?;
        self.commit_staged(author, message)
    }

    /// Commits what is staged (see [`BlameRepo::commit`]), nothing more.
    pub fn commit_staged(&mut self, author: &[u8], message: &str) -> Result<String, Error> {
        let when = format!("{} +0000", FIRST_COMMIT + 60 * self.commits);
        let mut mail = author
            .iter()
            .map(|b| {
                if b.is_ascii_alphanumeric() {
                    char::from(b.to_ascii_lowercase())
                } else {
                    '_'
                }
            })
            .collect::<String>();
        mail.push_str("@example.com");
        // The message goes through stdin: a very long one does not fit a command line on Windows.
        let args = ["commit", "-q", "--allow-empty", "-F", "-"];
        let mut child = self
            .git_handle()
            .command()
            .args(args)
            .env("GIT_AUTHOR_NAME", os(author))
            .env("GIT_AUTHOR_EMAIL", &mail)
            .env("GIT_AUTHOR_DATE", &when)
            .env("GIT_COMMITTER_NAME", "Committer")
            .env("GIT_COMMITTER_EMAIL", "committer@example.com")
            .env("GIT_COMMITTER_DATE", &when)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut stdin = child.stdin.take().expect("a piped stdin");
        let text = message.to_string();
        // Written on a thread, so that a full pipe cannot wait for output nobody reads yet.
        let writer = std::thread::spawn(move || {
            let _ = std::io::Write::write_all(&mut stdin, text.as_bytes());
        });
        let out = child.wait_with_output()?;
        let _ = writer.join();
        if !out.status.success() {
            return Err(Error::Git {
                command: args.join(" "),
                stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            });
        }
        self.commits += 1;
        Ok(self.git(&["rev-parse", "HEAD"])?.trim().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git_program() -> PathBuf {
        PathBuf::from("git")
    }

    #[test]
    fn the_same_calls_make_the_same_commits() {
        let id = |tag: &str| {
            let dir =
                std::env::temp_dir().join(format!("gm-blame-repo-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            let mut repo = BlameRepo::init(&dir, &git_program()).unwrap();
            repo.write(b"a/b.txt", b"one\ntwo\n").unwrap();
            let first = repo.commit(b"Ann", "first").unwrap();
            repo.rename(b"a/b.txt", b"c.txt").unwrap();
            let second = repo.commit(b"Bob", "second").unwrap();
            let log = repo.git(&["log", "--format=%an|%ae|%at|%s"]).unwrap();
            let _ = std::fs::remove_dir_all(&dir);
            (first, second, log)
        };
        let (a1, a2, log) = id("a");
        let (b1, b2, _) = id("b");
        assert_eq!((&a1, &a2), (&b1, &b2));
        assert_ne!(a1, a2);
        assert_eq!(
            log.lines().collect::<Vec<_>>(),
            [
                "Bob|bob@example.com|1893456060|second",
                "Ann|ann@example.com|1893456000|first"
            ]
        );
    }

    #[test]
    fn a_folder_that_holds_something_is_refused() {
        let dir = std::env::temp_dir().join(format!("gm-blame-repo-full-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("x"), b"").unwrap();
        assert!(matches!(
            BlameRepo::init(&dir, &git_program()),
            Err(Error::NotEmpty(_))
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
