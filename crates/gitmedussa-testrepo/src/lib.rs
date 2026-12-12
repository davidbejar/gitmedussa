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

pub use longfile::{LongFile, LongFileSummary};

mod blame;
mod data;
mod fixtures;
mod longfile;
mod rng;
mod script;
mod sim;
mod stream;

pub use script::{Built, Script, ScriptCommit, BASE_TIME};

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
    /// Two commits with large files on top of `main`, for the diff benchmark. Off by default: with
    /// it off the repository (and every commit id of it) is exactly what it was before the option
    /// existed.
    pub diff_fixtures: Option<DiffFixtures>,
    /// One long text file that many trunk commits change and that is moved once, for the blame
    /// benchmark. Off by default, like the fixtures: with it off the repository (and every commit
    /// id of it) is exactly what it was before the option existed. With it on, the commits, their
    /// authors, dates, messages, parents and refs are the same, only their trees differ, so the
    /// commit ids do.
    pub long_file: Option<LongFile>,
}

pub use blame::BlameRepo;

/// Where the fixture files are, relative to the root of the repository.
pub const FIXTURE_DIR: &str = "bench-diff";
/// The fixture files: a typical one (a few hundred lines), one just under the diff size limit, one
/// well above it. The same file name in the commit that adds them and in the one that changes them.
pub const FIXTURE_TYPICAL: &str = "bench-diff/typical.rs";
/// See [`FIXTURE_TYPICAL`].
pub const FIXTURE_NEAR_LIMIT: &str = "bench-diff/near-limit.rs";
/// See [`FIXTURE_TYPICAL`].
pub const FIXTURE_FORCED: &str = "bench-diff/forced.rs";

/// The sizes of the diff fixtures (see [`Options::diff_fixtures`]). The default is what the
/// benchmark uses: the limit of the product is 20,000 lines over both sides, so the near-limit file
/// has 10,000 lines a side (20,000 together: not over) and the forced one 200,000 a side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiffFixtures {
    /// Lines of the typical file, on each side.
    pub typical_lines: u32,
    /// Lines of the file just under the limit, on each side.
    pub near_limit_lines_per_side: u32,
    /// Lines of the file far above the limit, on each side.
    pub forced_lines_per_side: u32,
}

impl Default for DiffFixtures {
    fn default() -> Self {
        DiffFixtures {
            typical_lines: 300,
            near_limit_lines_per_side: 10_000,
            forced_lines_per_side: 200_000,
        }
    }
}

/// The two fixture commits, by object id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixtureCommits {
    /// The commit that adds the three files (the parent of `changed`).
    pub added: String,
    /// The commit that changes all three files, about one line in fifty: the head of `main`.
    pub changed: String,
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
            diff_fixtures: None,
            long_file: None,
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
    /// The fixture commits, when [`Options::diff_fixtures`] asked for them.
    pub fixtures: Option<FixtureCommits>,
    /// What became of the long file, when [`Options::long_file`] asked for it.
    pub long_file: Option<LongFileSummary>,
}

/// Why generation failed.
#[derive(Debug)]
pub enum Error {
    /// The folder exists and holds something. Nothing was written.
    NotEmpty(PathBuf),
    /// The options make no sense.
    BadOptions(String),
    /// A file system or process error.
    Io(std::io::Error),
    /// A Git command exited with an error.
    Git {
        /// The arguments of the command.
        command: String,
        /// Its standard error.
        stderr: String,
    },
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotEmpty(p) => {
                write!(f, "refusing to write into {}: it is not empty", p.display())
            }
            Error::BadOptions(why) => f.write_str(why),
            Error::Io(e) => e.fmt(f),
            Error::Git { command, stderr } => {
                write!(f, "`git {command}` failed: {}", stderr.trim())
            }
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

/// A Git program working in one folder, cut off from the machine's configuration and from every
/// `GIT_*` variable of the caller, so that the commit ids depend on the options only.
struct Git<'a> {
    dir: &'a Path,
    program: &'a Path,
}

impl Git<'_> {
    fn command(&self) -> Command {
        let mut c = Command::new(self.program);
        c.arg("-C").arg(self.dir);
        for (key, _) in std::env::vars_os() {
            if key
                .to_string_lossy()
                .to_ascii_uppercase()
                .starts_with("GIT_")
            {
                c.env_remove(key);
            }
        }
        c.env("GIT_CONFIG_NOSYSTEM", "1")
            .env(
                "GIT_CONFIG_GLOBAL",
                if cfg!(windows) { "NUL" } else { "/dev/null" },
            )
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("LC_ALL", "C");
        c
    }

    fn failure(args: &[&str], stderr: &[u8]) -> Error {
        Error::Git {
            command: args.join(" "),
            stderr: String::from_utf8_lossy(stderr).into_owned(),
        }
    }

    fn text(&self, args: &[&str]) -> Result<String, Error> {
        let out = self.command().args(args).stdin(Stdio::null()).output()?;
        if !out.status.success() {
            return Err(Self::failure(args, &out.stderr));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn run(&self, args: &[&str]) -> Result<(), Error> {
        self.text(args).map(drop)
    }
}

/// Creates a repository in `dir` (made if missing, refused if it holds anything) with the history
/// described by `options`.
pub fn generate(dir: &Path, options: &Options) -> Result<Summary, Error> {
    sim::check(options)?;
    if dir.exists() {
        if !dir.is_dir() || std::fs::read_dir(dir)?.next().is_some() {
            return Err(Error::NotEmpty(dir.to_path_buf()));
        }
    } else {
        std::fs::create_dir_all(dir)?;
    }
    let started = Instant::now();
    let git = Git {
        dir,
        program: &options.git,
    };
    git.run(&[
        "init",
        "-q",
        "--initial-branch=main",
        "--object-format=sha1",
        "--template=",
    ])?;

    let mut importer = git
        .command()
        .args(["fast-import", "--quiet", "--done"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    let pipe =
        std::io::BufWriter::with_capacity(1 << 20, importer.stdin.take().expect("stdin was piped"));
    let produced = sim::run(options, pipe).and_then(|(tally, mut pipe)| {
        pipe.flush()?;
        Ok(tally)
    });
    // The pipe is closed by now (dropped or flushed and consumed), so Git sees the end of input.
    let finished = importer.wait_with_output()?;
    if !finished.status.success() {
        return Err(Git::failure(&["fast-import"], &finished.stderr));
    }
    let tally = produced?;

    git.run(&["update-ref", "-d", sim::CURSOR_REF])?;
    if let Some(sizes) = &options.diff_fixtures {
        fixtures::append(&git, sizes)?;
    }
    git.run(&["pack-refs", "--all"])?;
    // HEAD already names main; this writes the small working tree and the index.
    git.run(&["reset", "-q", "--hard"])?;
    let head = git.text(&["rev-parse", "HEAD"])?.trim().to_owned();
    let fixture_commits = match options.diff_fixtures {
        Some(_) => Some(FixtureCommits {
            added: git.text(&["rev-parse", "HEAD~1"])?.trim().to_owned(),
            changed: head.clone(),
        }),
        None => None,
    };
    let history_time = started.elapsed();
    let commit_graph_time = if options.commit_graph {
        let t = Instant::now();
        git.run(&["commit-graph", "write", "--reachable"])?;
        Some(t.elapsed())
    } else {
        None
    };
    Ok(Summary {
        commits: tally.commits + if fixture_commits.is_some() { 2 } else { 0 },
        merges: tally.merges,
        octopus_merges: tally.octopus,
        branches: tally.branches,
        unmerged_branches: tally.unmerged,
        remote_branches: tally.remotes,
        tags: tally.tags,
        annotated_tags: tally.annotated_tags,
        authors: tally.authors,
        head,
        commit_graph: commit_graph_time.is_some(),
        history_time,
        commit_graph_time,
        fixtures: fixture_commits,
        long_file: tally.long_file,
    })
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
