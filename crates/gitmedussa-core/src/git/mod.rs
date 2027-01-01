//! The Git engine: finds the installed `git`, checks its version, opens repositories and runs
//! `git` safely.
//!
//! gitMedussa has no Git library inside; every Git operation is a run of the `git` program the
//! user installed. This module is the only place that starts it.
//!
//! - [`find_git`] locates the program; [`Git::start`] also checks its version against
//!   [`MINIMUM_GIT_VERSION`]. Run it once at start-up, off the main thread.
//! - [`Git::open`] turns a folder into a [`Repository`] (work tree, git dir, commit-graph state).
//! - The typed runs (`run.rs`) are every `git` run gitMedussa makes, as a closed set: each has a
//!   fixed command line and environment, and takes only typed values (object ids, a checked ref
//!   name, paths after `--` or through stdin, numbers and closed enums). Nothing outside this
//!   module can build or start any other run: there is no public builder, no option string, no
//!   format string and no environment variable a caller can pass. Every run disables pagers,
//!   prompts, optional locks, colour and signature checks, fixes the output encoding and
//!   language, and runs in an environment without any inherited `GIT_*` variable, pager or
//!   editor; patch-printing runs start no external diff or textconv program, and runs that read
//!   working files switch every filter off. See the module documentation of `run.rs` for the
//!   table of runs and what the engine guarantees and does not.
//! - [`ObjectReader`] serves object contents over long-lived `git cat-file` processes, from
//!   requests typed as [`ObjectId`](crate::ObjectId): kind and size, a streamed read, or a whole
//!   object under a size cap. It can be cancelled from another thread and restarts after any
//!   failure.
//!
//! - **Silence.** A run whose reader waits for Git for [`USER_SILENCE`] (30 s) with nothing
//!   arriving is asked about, when the user started it, or stopped by itself after
//!   [`REFRESH_SILENCE`] (45 s), when a refresh did; one shared thread watches every run. See
//!   `silence.rs` for the rules, the cost and what is left out, [`RunOrigin`] for who started a
//!   run, and [`Repository::with_origin`] for the refresh's way in.
//!
//! The commit loader calls this on its own thread. Nothing here touches the UI.

mod batch;
mod locate;
mod object;
mod object_reader;
mod ref_name;
mod repo;
mod run;
mod silence;
mod stream;
mod tree;
mod work_tree;

use std::path::{Path, PathBuf};

pub use locate::find_git;
pub use object::{ObjectInfo, ObjectKind};
pub use object_reader::{
    CancelTicket, DRAIN_LIMIT, ObjectCancel, ObjectRead, ObjectReader, ObjectStream,
};
pub(crate) use ref_name::RefName;
pub use repo::{CommitGraph, Repository};
pub(crate) use run::{
    Attribute, BATCH_BYTES, BATCH_REFS, BlameTarget, LaterStarts, Run, TreeDiffOutput,
    blame_path_refusal,
};
#[cfg(test)]
pub(crate) use run::{LOG_FORMAT, REFS_FORMAT};
#[cfg(feature = "test-support")]
pub use silence::set_test_silence_limits;
pub use silence::{
    REFRESH_SILENCE, RunOrigin, SilenceAnswer, SilenceEvent, USER_SILENCE, answer_silence,
    set_silence_listener,
};
pub use stream::{GitCancel, GitStream};
pub(crate) use work_tree::{AutoCrlf, ConversionConfig};

use crate::error::{Error, Result};
use crate::version::GitVersion;

/// The oldest Git gitMedussa works with, kept by the maintainer on 2026-12-08; the decision and
/// its evidence are in `docs/decisions/adr/0089-require-git-2-31-0.md`. The hard floor is
/// `git rev-parse --path-format=absolute` (Git 2.31.0), which [`Git::open`] needs.
pub const MINIMUM_GIT_VERSION: GitVersion = GitVersion::new(2, 31, 0);

/// The installed `git`, checked: its absolute path and its version. Cheap to clone and `Send`, so
/// the loader thread can have its own copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Git {
    program: PathBuf,
    version: GitVersion,
    policy: silence::Policy,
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
        let output = match run::version(&program) {
            Ok(output) => output,
            Err(Error::GitFailed { stderr, .. }) if is_apple_stub_without_tools(&stderr) => {
                return Err(Error::GitNotFound);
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
        Ok(Git {
            program,
            version,
            policy: silence::Policy::new(RunOrigin::User),
        })
    }

    /// Who starts the runs of this `git`.
    #[cfg(test)]
    pub(crate) fn origin(&self) -> RunOrigin {
        self.policy.origin()
    }

    /// The absolute path of the `git` program.
    pub fn program(&self) -> &Path {
        &self.program
    }

    /// The same `git` for runs that `origin` started: the runs of a refresh are stopped by
    /// themselves when Git does not answer, the runs of the user ask the user (see
    /// [`RunOrigin`]). Repositories opened with it, and everything built on them, keep it.
    pub fn with_origin(&self, origin: RunOrigin) -> Git {
        Git {
            policy: self.policy.with_origin(origin),
            ..self.clone()
        }
    }

    /// A `git` at `program` that is not asked about its version, watched under `hub` (a test's
    /// own, with short periods and its own listener).
    #[cfg(test)]
    pub(crate) fn watched_by(
        program: impl Into<PathBuf>,
        hub: &std::sync::Arc<silence::Hub>,
        origin: RunOrigin,
    ) -> Git {
        Git {
            program: program.into(),
            version: MINIMUM_GIT_VERSION,
            policy: silence::Policy::on(hub, origin),
        }
    }

    /// What every run of this `git` is watched under.
    pub(crate) fn policy(&self) -> &silence::Policy {
        &self.policy
    }

    /// The version found at start-up.
    pub fn version(&self) -> GitVersion {
        self.version
    }

    /// Opens the repository that contains `folder`. See [`Repository`].
    pub fn open(&self, folder: &Path) -> Result<Repository> {
        repo::open(self, folder)
    }
}

/// On a Mac without the command line tools, `/usr/bin/git` is a stand-in that fails with an
/// `xcrun` error (and offers to install the tools). For the user that is "Git is not installed".
fn is_apple_stub_without_tools(stderr: &str) -> bool {
    stderr.contains("xcrun: error") || stderr.contains("active developer path")
}

/// Runs the real `git` directly, not through the engine, for setting up test repositories:
/// commands the engine has no typed run for (`init`, `hash-object`, ...). Clean `GIT_*`
/// environment, fixed identity; panics if it fails; returns stdout.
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
