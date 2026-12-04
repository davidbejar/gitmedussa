//! Opening a repository.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::git::{Git, GitCommand};

/// Whether the repository has a commit-graph file, which makes the date-ordered history walk
/// start streaming at once (about 60 to 95 ms to the first commit at 100,000 commits, against
/// over 500 ms without). gitMedussa never writes one; the window shows a hint when it is missing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommitGraph {
    /// No commit-graph file: the history loads, but the first rows come later.
    Missing,
    /// One `objects/info/commit-graph` file.
    Single,
    /// A split commit-graph: `objects/info/commit-graphs/commit-graph-chain`.
    Chain,
}

/// An opened repository. Not yet built.
#[derive(Clone, Debug)]
pub struct Repository {
    git: Git,
    git_dir: PathBuf,
}

impl Repository {
    /// The `git` this repository was opened with.
    pub fn git(&self) -> &Git {
        &self.git
    }

    /// Not yet built.
    pub fn work_tree(&self) -> Option<&Path> {
        None
    }

    /// Not yet built.
    pub fn git_dir(&self) -> &Path {
        &self.git_dir
    }

    /// Not yet built.
    pub fn common_dir(&self) -> &Path {
        &self.git_dir
    }

    /// Not yet built.
    pub fn is_bare(&self) -> bool {
        false
    }

    /// Not yet built.
    pub fn commit_graph(&self) -> CommitGraph {
        CommitGraph::Missing
    }

    /// A run of `git` inside the repository.
    pub fn command(&self) -> GitCommand {
        self.git.command().current_dir(&self.git_dir)
    }
}

pub(crate) fn open(_git: &Git, folder: &Path, _env: &[(&str, &str)]) -> Result<Repository> {
    Err(Error::NotARepository {
        path: folder.to_path_buf(),
    })
}

/// The folder Git names in a "dubious ownership" refusal. Not yet built.
fn dubious_ownership_path(_stderr: &str) -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_comes_from_the_safe_directory_line() {
        let stderr = "fatal: detected dubious ownership in repository at '/Volumes/usb/my repo'\n\
                      '/Volumes/usb/my repo' is owned by:\n\t(inconvertible) (S-1-5-32-544)\n\
                      but the current user is:\n\tme\n\
                      To add an exception for this directory, call:\n\n\
                      \tgit config --global --add safe.directory '/Volumes/usb/my repo'\n";
        assert_eq!(
            dubious_ownership_path(stderr),
            Some(PathBuf::from("/Volumes/usb/my repo"))
        );
    }

    #[test]
    fn an_unquoted_path_is_taken_as_it_is() {
        let stderr = "fatal: detected dubious ownership in repository at '/srv/repo'\n\
                      To add an exception for this directory, call:\n\n\
                      \tgit config --global --add safe.directory /srv/repo\n";
        assert_eq!(
            dubious_ownership_path(stderr),
            Some(PathBuf::from("/srv/repo"))
        );
    }

    #[test]
    fn a_quote_inside_the_path_is_unescaped() {
        let stderr = "fatal: detected dubious ownership in repository at '/srv/it's'\n\
                      To add an exception for this directory, call:\n\n\
                      \tgit config --global --add safe.directory '/srv/it'\\''s'\n";
        assert_eq!(
            dubious_ownership_path(stderr),
            Some(PathBuf::from("/srv/it's"))
        );
    }

    #[test]
    fn the_older_wording_is_recognised() {
        // Git 2.35.2 to 2.35.x.
        let stderr = "fatal: unsafe repository ('/srv/repo' is owned by someone else)\n\
                      To add an exception for this directory, call:\n\n\
                      \tgit config --global --add safe.directory /srv/repo\n";
        assert_eq!(
            dubious_ownership_path(stderr),
            Some(PathBuf::from("/srv/repo"))
        );
    }

    #[test]
    fn other_errors_are_not_dubious_ownership() {
        assert_eq!(
            dubious_ownership_path(
                "fatal: not a git repository (or any of the parent directories): .git\n"
            ),
            None
        );
    }

    /// A real repository that Git is told (through its own test switch) belongs to someone else.
    #[test]
    fn a_repository_owned_by_someone_else_is_dubious_ownership_not_not_a_repository() {
        let git = Git::start(None).expect("tests need git on PATH");
        let root = std::env::temp_dir().join(format!("gitmedussa-dubious-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let init = git.command().current_dir(&root).args(["init", "-q"]).run();
        assert!(init.is_ok(), "{init:?}");
        // Keep the user's and the system's config out: a `safe.directory = *` there would trust
        // everything.
        let empty_config = root.join("empty-gitconfig");
        std::fs::write(&empty_config, "").unwrap();
        let empty_config = empty_config.to_string_lossy().into_owned();
        let env = [
            ("GIT_TEST_ASSUME_DIFFERENT_OWNER", "1"),
            ("GIT_CONFIG_GLOBAL", empty_config.as_str()),
            ("GIT_CONFIG_NOSYSTEM", "1"),
        ];
        let err = open(&git, &root, &env).unwrap_err();
        let _ = std::fs::remove_dir_all(&root);
        let Error::DubiousOwnership { path } = err else {
            panic!("expected dubious ownership, got {err:?}");
        };
        assert!(
            path.to_string_lossy()
                .contains(&format!("gitmedussa-dubious-{}", std::process::id())),
            "{}",
            path.display()
        );
    }
}
