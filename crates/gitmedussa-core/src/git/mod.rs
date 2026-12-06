//! The Git engine: finds the installed `git`, checks its version, opens repositories and runs
//! `git` safely.
//!
//! gitMedussa has no Git library inside; every Git operation is a run of the `git` program the
//! user installed. This module is the only place that starts it.
//!
//! - [`find_git`] locates the program; [`Git::start`] also checks its version against
//!   [`MINIMUM_GIT_VERSION`]. Run it once at start-up, off the main thread.
//! - [`Git::open`] turns a folder into a [`Repository`] (work tree, git dir, commit-graph state).
//! - [`GitCommand`] is the one builder for every run. It disables pagers, prompts, optional locks,
//!   colour and signature checks, fixes the output encoding and language, and drops every
//!   inherited `GIT_*` variable, so the output is the same on every machine and a repository's
//!   own config cannot make a read command start other programs (see [`GitCommand`] for the full
//!   list). [`GitCommand::run`] returns the whole output; [`GitCommand::stream`] hands back a
//!   [`GitStream`] to read a large output (the history) as it arrives.
//!
//! - [`ObjectReader`] serves object contents over long-lived `git cat-file` processes, from
//!   requests typed as [`ObjectId`](crate::ObjectId): kind and size, a streamed read, or a whole
//!   object under a size cap. It can be cancelled from another thread and restarts after any
//!   failure.
//! - [`Repository::diff_command`] is the only way to start `diff-tree`, `show` and `log` (the
//!   other subcommands that print patches, `diff` included, are refused until they have one):
//!   it adds `--no-ext-diff --no-textconv --submodule=short` so a repository's config or
//!   `.gitattributes` (or a submodule's config) can never start an external diff program or a
//!   textconv filter, and [`GitCommand::stream`] refuses to start those subcommands any other
//!   way (see [`DiffSubcommand`]). `grep`, `hash-object` without `--no-filters`, and `cat-file`
//!   with `--filters` or `--textconv` are refused too.
//! - [`Repository::work_tree_command`] is the only way to start `status` and `ls-files`, which
//!   read working files: it switches off every clean and process filter any config defines and
//!   keeps `status` out of submodules (see [`WorkTreeSubcommand`]).
//!
//! The commit loader calls this on its own thread. Nothing here touches the UI.

mod batch;
mod command;
mod locate;
mod object;
mod object_reader;
mod ref_name;
mod repo;
mod run;
mod stream;
mod tree;
mod work_tree;

use std::path::{Path, PathBuf};

pub use command::{DiffSubcommand, GitCommand};
pub use locate::find_git;
pub use object::{ObjectInfo, ObjectKind};
pub use object_reader::{
    CancelTicket, ObjectCancel, ObjectRead, ObjectReader, ObjectStream, DRAIN_LIMIT,
};
pub(crate) use ref_name::RefName;
pub use repo::{CommitGraph, Repository};
pub(crate) use run::{Attribute, OutsideRun, Run, TreeDiffOutput};
#[cfg(test)]
pub(crate) use run::{LOG_FORMAT, REFS_FORMAT};
pub use stream::{GitCancel, GitStream};
pub use work_tree::WorkTreeSubcommand;
pub(crate) use work_tree::{AutoCrlf, ConversionConfig};

use crate::error::{Error, Result};
use crate::version::GitVersion;

/// The oldest Git gitMedussa works with. A PROPOSAL awaiting the maintainer's confirmation; the
/// evidence is in `docs/architecture/decisions.md`. The hard floor is `git rev-parse
/// --path-format=absolute` (Git 2.31.0), which [`Git::open`] needs.
pub const MINIMUM_GIT_VERSION: GitVersion = GitVersion::new(2, 31, 0);

/// The installed `git`, checked: its absolute path and its version. Cheap to clone and `Send`, so
/// the loader thread can have its own copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Git {
    program: PathBuf,
    version: GitVersion,
}

impl Git {
    /// Finds `git` (see [`find_git`]) and checks its version (see [`Git::at`]). This is the
    /// start-up check: [`Error::GitNotFound`] and [`Error::GitTooOld`] are what the window shows
    /// when it fails. Costs one `git --version` run.
    pub fn start(explicit: Option<&Path>) -> Result<Git> {
        Git::at(find_git(explicit)?)
    }

    /// Checks the `git` at `program` by running `git --version`:
    ///
    /// - the program cannot be found, or it is Apple's `/usr/bin/git` stand-in on a Mac without
    ///   the command line tools: [`Error::GitNotFound`];
    /// - it fails otherwise: [`Error::GitFailed`]; it prints something that is not a version:
    ///   [`Error::MalformedOutput`];
    /// - it is older than [`MINIMUM_GIT_VERSION`]: [`Error::GitTooOld`].
    pub fn at(program: impl Into<PathBuf>) -> Result<Git> {
        let program = program.into();
        let output = match OutsideRun::Version.command(&program).run() {
            Ok(output) => output,
            Err(Error::GitFailed { stderr, .. }) if is_apple_stub_without_tools(&stderr) => {
                return Err(Error::GitNotFound)
            }
            Err(e) => return Err(e),
        };
        let text = String::from_utf8_lossy(&output);
        let version = GitVersion::parse_git_output(&text)
            .map_err(|e| Error::malformed_output("git --version", e))?;
        if version < MINIMUM_GIT_VERSION {
            return Err(Error::GitTooOld {
                found: version,
                minimum: MINIMUM_GIT_VERSION,
            });
        }
        Ok(Git { program, version })
    }

    /// The absolute path of the `git` program.
    pub fn program(&self) -> &Path {
        &self.program
    }

    /// The version found at start-up.
    pub fn version(&self) -> GitVersion {
        self.version
    }

    /// A run of `git` outside any repository (its working folder is left as the process's). For
    /// commands inside a repository use [`Repository::command`].
    pub fn command(&self) -> GitCommand {
        GitCommand::new(&self.program)
    }

    /// A run of a diff-producing subcommand outside any repository, with the same protection as
    /// [`Repository::diff_command`]. Mostly for tests; commands in a repository use that.
    pub fn diff_command(&self, subcommand: DiffSubcommand) -> GitCommand {
        subcommand.apply(self.command())
    }

    /// Opens the repository that contains `folder`. See [`Repository`].
    pub fn open(&self, folder: &Path) -> Result<Repository> {
        repo::open(self, folder, &[])
    }
}

/// On a Mac without the command line tools, `/usr/bin/git` is a stand-in that fails with an
/// `xcrun` error (and offers to install the tools). For the user that is "Git is not installed".
fn is_apple_stub_without_tools(stderr: &str) -> bool {
    stderr.contains("xcrun: error") || stderr.contains("active developer path")
}

/// Runs the real `git` directly, not through the engine, for setting up test repositories:
/// commands the engine refuses (`init`, `hash-object`, ...). Clean `GIT_*` environment, fixed
/// identity; panics if it fails; returns stdout.
#[cfg(test)]
pub(crate) fn fixture_git(cwd: &Path, args: &[&str]) -> Vec<u8> {
    let mut cmd = std::process::Command::new(find_git(None).expect("tests need git on PATH"));
    for (key, _) in std::env::vars_os() {
        if key
            .to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("GIT_")
        {
            cmd.env_remove(key);
        }
    }
    let out = cmd
        .current_dir(cwd)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
        .args(["-c", "init.defaultBranch=main", "-c", "core.autocrlf=false"])
        .args(args)
        .output()
        .expect("run git");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_apple_stub_without_command_line_tools_is_recognised() {
        assert!(is_apple_stub_without_tools(
            "xcrun: error: invalid active developer path (/Library/Developer/CommandLineTools), \
             missing xcrun at: /Library/Developer/CommandLineTools/usr/bin/xcrun"
        ));
        assert!(!is_apple_stub_without_tools("fatal: boom"));
    }

    #[test]
    fn the_minimum_is_the_proposed_version() {
        assert_eq!(MINIMUM_GIT_VERSION.to_string(), "2.31.0");
    }
}
