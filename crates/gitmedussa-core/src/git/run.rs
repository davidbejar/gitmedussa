//! The typed runs: every `git` run gitMedussa makes, as a closed set of fixed templates.

use std::path::Path;

use crate::error::Result;
use crate::git::batch::Mode;
use crate::git::stream::GitStream;
use crate::git::{ConversionConfig, GitCommand, RefName, Repository};
use crate::oid::ObjectId;

/// A run in an opened repository. Every value in it is typed: object ids, a checked ref name,
/// paths, numbers and closed enums. The engine turns it into a command line from a fixed
/// template (see the module documentation).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Run<'a> {
    /// The whole history, date-ordered, streamed (the commit loader). `with_head` adds `HEAD`
    /// to the branches, remote-tracking branches and tags; Git refuses an unborn one.
    History { with_head: bool },
    /// The branches, remote-tracking branches and tags with what they point at.
    Refs,
    /// The commit `HEAD` names.
    Head,
    /// The names of the configured remotes.
    Remotes,
    /// Every local branch with its upstream and the ahead and behind counts.
    TrackingAll,
    /// Every local branch with its upstream, and every remote-tracking branch; no counting.
    Upstreams,
    /// One local branch with its upstream and the ahead and behind counts.
    TrackingOf(&'a RefName),
    /// A long-lived object reader (`cat-file --batch` or `--batch-check`), its stdin piped.
    Objects(Mode),
    /// The attributes `names` of each of `paths`, which go through stdin.
    Attributes {
        names: &'a [Attribute],
        paths: &'a [&'a [u8]],
    },
    /// The filter drivers and `core.autocrlf` from every config scope.
    ConversionConfig,
    /// What `commit` changed against `first_parent` (against nothing for a root commit).
    ChangedFiles {
        commit: ObjectId,
        first_parent: Option<ObjectId>,
        output: TreeDiffOutput,
        rename_limit: u32,
    },
    /// The stash entries.
    Stashes,
    /// The status of the work tree, every filter switched off.
    Status { config: &'a ConversionConfig },
    /// The index entries of `paths` with their recorded sizes, every filter switched off.
    IndexSizes {
        config: &'a ConversionConfig,
        paths: &'a [&'a [u8]],
    },
    /// The untracked files below `folder` (a folder of the work tree, relative to its top), every
    /// filter switched off.
    Untracked {
        config: &'a ConversionConfig,
        folder: &'a [u8],
    },
}

/// A run outside any repository.
#[derive(Clone, Copy, Debug)]
pub(crate) enum OutsideRun<'a> {
    /// `git --version`.
    Version,
    /// The one `rev-parse` that opens the repository containing `folder`.
    Open { folder: &'a Path },
}

/// The attributes gitMedussa reads with `check-attr`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Attribute {
    /// `filter`.
    Filter,
    /// `working-tree-encoding`.
    WorkingTreeEncoding,
    /// `text`.
    Text,
    /// `crlf`.
    Crlf,
    /// `eol`.
    Eol,
    /// `ident`.
    Ident,
}

impl Attribute {
    /// The name Git knows it by.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Attribute::Filter => "filter",
            Attribute::WorkingTreeEncoding => "working-tree-encoding",
            Attribute::Text => "text",
            Attribute::Crlf => "crlf",
            Attribute::Eol => "eol",
            Attribute::Ident => "ident",
        }
    }
}

/// What a changed-files run prints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TreeDiffOutput {
    /// `--raw`: modes, blobs, status and paths.
    Raw,
    /// `--numstat`: added and deleted line counts.
    Numstat,
}

/// What a run's stdin is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stdin {
    /// Nothing: Git can never wait for input.
    Null,
    /// A pipe the engine's long-lived reader writes requests to.
    Piped,
    /// The paths of the run, each ended by NUL, written by the engine.
    Paths,
}

impl Run<'_> {
    /// The command for this run in `repo`.
    pub(crate) fn command(&self, repo: &Repository) -> Result<GitCommand> {
        Ok(GitCommand::new(repo.git().program()))
    }

    /// What this run's stdin is.
    pub(crate) fn stdin(&self) -> Stdin {
        Stdin::Null
    }
}

impl OutsideRun<'_> {
    /// The command for this run with the `git` at `program`.
    pub(crate) fn command(&self, program: &Path) -> GitCommand {
        let _ = program;
        GitCommand::new(Path::new(""))
    }
}

impl Repository {
    /// Runs `run` to the end and returns its stdout.
    pub(crate) fn run(&self, run: Run<'_>) -> Result<Vec<u8>> {
        run.command(self)?.run()
    }

    /// Starts `run` and hands back its output as it arrives.
    pub(crate) fn stream(&self, run: Run<'_>) -> Result<GitStream> {
        run.command(self)?.stream()
    }
}

#[cfg(test)]
mod hostile;
#[cfg(test)]
mod pinning;
