//! Generator of real Git repositories with a deterministic synthetic history.
//!
//! Tests of other crates call [`make_small_repo`] (or [`generate`] with their own [`Options`]);
//! the speed benchmark runs the `gitmedussa-testrepo` binary, whose defaults are the
//! `synthetic-100k` dataset. The history goes through `git fast-import`, so 100,000 commits take
//! seconds. The `git` found on `PATH` does the work.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

mod data;
mod rng;
mod sim;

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
    sim::validate(options)?;
    if dir.exists() {
        if !dir.is_dir() || std::fs::read_dir(dir)?.next().is_some() {
            return Err(Error::NotEmpty(dir.to_path_buf()));
        }
    } else {
        std::fs::create_dir_all(dir)?;
    }
    let t0 = Instant::now();
    run_git(
        dir,
        options,
        &[
            "init",
            "-q",
            "--initial-branch=main",
            "--object-format=sha1",
            "--template=",
        ],
    )?;

    let mut child = git_command(dir, options)
        .args(["fast-import", "--quiet", "--done"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    let stats = {
        let stdin = child.stdin.take().expect("piped stdin");
        let mut w = std::io::BufWriter::with_capacity(1 << 20, stdin);
        let stats = sim::write_stream(options, &mut w);
        let flushed = w.flush();
        match (stats, flushed) {
            (Ok(s), Ok(())) => Ok(s),
            (Err(e), _) | (_, Err(e)) => Err(e),
        }
    };
    let output = child.wait_with_output()?;
    if !output.status.success() {
        return Err(Error::Git {
            command: "fast-import".into(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        });
    }
    let stats = stats?;
    run_git(dir, options, &["update-ref", "-d", sim::SCRATCH_REF])?;
    run_git(dir, options, &["pack-refs", "--all"])?;
    // HEAD already names main; this writes the (small) working tree and the index.
    run_git(dir, options, &["reset", "-q", "--hard"])?;
    let head = git_output(dir, options, &["rev-parse", "HEAD"])?
        .trim()
        .to_owned();
    let history_time = t0.elapsed();
    let commit_graph_time = if options.commit_graph {
        let t1 = Instant::now();
        run_git(dir, options, &["commit-graph", "write", "--reachable"])?;
        Some(t1.elapsed())
    } else {
        None
    };
    Ok(Summary {
        commits: stats.commits,
        merges: stats.merges,
        octopus_merges: stats.octopus,
        branches: stats.branches,
        unmerged_branches: stats.unmerged,
        remote_branches: stats.remote_branches,
        tags: stats.tags,
        annotated_tags: stats.annotated_tags,
        authors: stats.authors,
        head,
        commit_graph: commit_graph_time.is_some(),
        history_time,
        commit_graph_time,
    })
}

/// A Git command that ignores the machine's configuration: no system or global config file, no
/// templates, no pager, no prompts, a fixed locale.
fn git_command(dir: &Path, options: &Options) -> Command {
    let mut c = Command::new(&options.git);
    c.arg("-C").arg(dir);
    c.env("GIT_CONFIG_NOSYSTEM", "1")
        .env(
            "GIT_CONFIG_GLOBAL",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        )
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C");
    // Every other variable that names a repository, an identity, a date or a configuration of
    // the caller is dropped, so the commit ids depend on the options only.
    let inherited: Vec<_> = std::env::vars_os()
        .map(|(k, _)| k)
        .filter(|k| {
            let k = k.to_string_lossy().to_ascii_uppercase();
            k.starts_with("GIT_")
                && !matches!(
                    k.as_str(),
                    "GIT_CONFIG_NOSYSTEM" | "GIT_CONFIG_GLOBAL" | "GIT_TERMINAL_PROMPT"
                )
        })
        .collect();
    for k in inherited {
        c.env_remove(k);
    }
    c
}

fn git_output(dir: &Path, options: &Options, args: &[&str]) -> Result<String, Error> {
    let out = git_command(dir, options)
        .args(args)
        .stdin(Stdio::null())
        .output()?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(Error::Git {
            command: args.join(" "),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }
}

fn run_git(dir: &Path, options: &Options, args: &[&str]) -> Result<(), Error> {
    git_output(dir, options, args).map(|_| ())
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
