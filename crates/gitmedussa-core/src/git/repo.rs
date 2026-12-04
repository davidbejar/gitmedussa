//! Opening a repository. Not yet built.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::git::{Git, GitCommand};

/// Whether the repository has a commit-graph file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommitGraph {
    /// No commit-graph file.
    Missing,
}

/// An opened repository. Not yet built.
#[derive(Clone, Debug)]
pub struct Repository {
    git: Git,
    git_dir: PathBuf,
}

impl Repository {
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
