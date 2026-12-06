//! The safe builder for runs that read working files: `git status` and `git ls-files`.

use std::ffi::OsString;

use crate::error::Result;
use crate::git::{GitCommand, Repository};

/// A `git` subcommand that reads working files, for [`Repository::work_tree_command`]: the only
/// way the product starts one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkTreeSubcommand {
    /// `git status`.
    Status,
    /// `git ls-files`.
    LsFiles,
}

impl WorkTreeSubcommand {
    /// The name `git` knows it by.
    pub fn name(self) -> &'static str {
        match self {
            WorkTreeSubcommand::Status => "status",
            WorkTreeSubcommand::LsFiles => "ls-files",
        }
    }
}

impl Repository {
    /// A run of `status` or `ls-files` on this repository.
    pub fn work_tree_command(&self, subcommand: WorkTreeSubcommand) -> Result<GitCommand> {
        let env: Vec<(OsString, OsString)> = Vec::new();
        Ok(self.command().arg(subcommand.name()).work_tree_safe(env))
    }
}
