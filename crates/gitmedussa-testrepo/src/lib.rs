//! Generator of real Git repositories with a deterministic synthetic history.
//!
//! Tests of other crates call [`make_small_repo`] (or [`generate`] with their own [`Options`]);
//! the speed benchmark runs the `gitmedussa-testrepo` binary, whose defaults are the
//! `synthetic-100k` dataset. The history goes through `git fast-import`, so 100,000 commits take
//! seconds. The `git` found on `PATH` does the work.

use std::path::{Path, PathBuf};
use std::time::Duration;

/// What to generate. `Options::default()` is the `synthetic-100k` dataset of the speed benchmark.
#[derive(Clone, Debug)]
pub struct Options {
    /// Total number of commits, merges included.
    pub commits: u32,
    /// Live local branches wanted, `main` included. The result can have fewer when the history is
    /// too short to supply them; [`Summary::branches`] is the real number.
    pub branches: u32,
    /// Tags wanted (half lightweight, half annotated).
    pub tags: u32,
    /// Seed of the pseudo-random choices. Same options and seed give the same commit ids.
    pub seed: u64,
    /// Run `git commit-graph write --reachable` at the end.
    pub commit_graph: bool,
    /// The Git program.
    pub git: PathBuf,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            commits: 100_000,
            branches: 400,
            tags: 40,
            seed: 1,
            commit_graph: true,
            git: PathBuf::from("git"),
        }
    }
}

impl Options {
    /// A small repository of `commits` commits with branches and tags in proportion.
    pub fn small(commits: u32) -> Options {
        Options {
            commits,
            branches: (commits / 25).clamp(2, 400),
            tags: (commits / 100).clamp(2, 40),
            ..Options::default()
        }
    }
}

/// What the generated repository contains. Tests assert on this.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    /// Commits in the repository (all refs).
    pub commits: u32,
    /// Commits with two or more parents.
    pub merges: u32,
    /// Commits with three or more parents.
    pub octopus_merges: u32,
    /// Live local branches (`refs/heads/*`), `main` included.
    pub branches: u32,
    /// Local branches whose tip is not reachable from `main`.
    pub unmerged_branches: u32,
    /// Remote-tracking branches (`refs/remotes/origin/*`).
    pub remote_branches: u32,
    /// Tags, lightweight and annotated.
    pub tags: u32,
    /// Annotated tags among them.
    pub annotated_tags: u32,
    /// Distinct author identities used.
    pub authors: u32,
    /// Object id of `main`, which is also `HEAD`.
    pub head: String,
    /// Whether the commit-graph file was written.
    pub commit_graph: bool,
    /// Time to build the history (init, import, refs, working tree).
    pub history_time: Duration,
    /// Time of the commit-graph write, when it ran.
    pub commit_graph_time: Option<Duration>,
}

/// Why generation failed.
#[derive(Debug)]
pub enum Error {
    /// The folder exists and is not empty. Nothing was written.
    NotEmpty(PathBuf),
    /// The options cannot be honoured.
    BadOptions(String),
    /// An I/O error.
    Io(std::io::Error),
    /// A Git command failed.
    Git {
        /// The arguments.
        command: String,
        /// What Git said.
        stderr: String,
    },
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotEmpty(p) => write!(f, "{} exists and is not empty", p.display()),
            Error::BadOptions(m) => write!(f, "{m}"),
            Error::Io(e) => write!(f, "{e}"),
            Error::Git { command, stderr } => write!(f, "git {command} failed: {}", stderr.trim()),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

/// Creates a repository in `dir` (made if missing, refused if it holds anything) with the history
/// described by `options`.
pub fn generate(dir: &Path, options: &Options) -> Result<Summary, Error> {
    let _ = (dir, options);
    todo!("generate")
}

/// The call for tests: a small repository of `commits` commits in `dir`, with the commit-graph
/// file written.
pub fn make_small_repo(dir: &Path, commits: u32, seed: u64) -> Result<Summary, Error> {
    generate(
        dir,
        &Options {
            seed,
            ..Options::small(commits)
        },
    )
}

/// Total size in bytes of every file under `dir` (the repository's size on disk, apparent size).
pub fn disk_bytes(dir: &Path) -> std::io::Result<u64> {
    let mut total = 0;
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let meta = entry.metadata()?;
        total += if meta.is_dir() {
            disk_bytes(&entry.path())?
        } else {
            meta.len()
        };
    }
    Ok(total)
}
