//! Deterministic synthetic repository generator, fed to `git fast-import`.
//!
//! See `README.md`, "Synthetic repository", for the shape of the history it produces.

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Generator settings.
#[derive(Clone, Debug)]
pub struct GenOptions {
    /// Total number of commits, merges included.
    pub commits: u32,
    /// Live local branches at the end (the design target is 300 to 500).
    pub branches: u32,
    /// Tags at the end.
    pub tags: u32,
    /// Random seed. Same seed and settings give the same commit ids.
    pub seed: u64,
    /// Run `git commit-graph write --reachable` afterwards.
    pub commit_graph: bool,
    /// The Git program.
    pub git: PathBuf,
    /// Extra environment variables for every Git process.
    pub extra_env: Vec<(OsString, OsString)>,
}

impl Default for GenOptions {
    fn default() -> Self {
        GenOptions {
            commits: 100_000,
            branches: 400,
            tags: 36,
            seed: 1,
            commit_graph: true,
            git: PathBuf::from("git"),
            extra_env: Vec::new(),
        }
    }
}

/// What the generated history contains.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GenStats {
    /// Commits written.
    pub commits: u32,
    /// Merge commits (two or more parents).
    pub merges: u32,
    /// Octopus merges (three or more parents).
    pub octopus: u32,
    /// Root commits.
    pub roots: u32,
    /// Live local branches.
    pub branches: u32,
    /// Remote-tracking branches (`refs/remotes/origin/*`).
    pub remote_branches: u32,
    /// Tags.
    pub tags: u32,
    /// Live branches that were never merged anywhere.
    pub unmerged_branches: u32,
}

/// Result of [`generate_repo`].
#[derive(Clone, Copy, Debug)]
pub struct GenReport {
    /// History statistics.
    pub stats: GenStats,
    /// Time spent generating and importing the history.
    pub import: Duration,
    /// Time spent writing the commit-graph, if requested.
    pub commit_graph: Option<Duration>,
    /// Total time.
    pub total: Duration,
}

/// Why generation failed.
#[derive(Debug)]
pub enum GenError {
    /// I/O error (starting Git, writing its input).
    Io(std::io::Error),
    /// A Git command failed.
    Git { command: String, stderr: String },
}

impl std::fmt::Display for GenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GenError::Io(e) => write!(f, "{e}"),
            GenError::Git { command, stderr } => write!(f, "git {command} failed: {}", stderr.trim()),
        }
    }
}

impl std::error::Error for GenError {}

impl From<std::io::Error> for GenError {
    fn from(e: std::io::Error) -> Self {
        GenError::Io(e)
    }
}

/// Writes the complete `git fast-import` stream for `options` to `out`.
pub fn write_stream(options: &GenOptions, out: &mut impl Write) -> std::io::Result<GenStats> {
    let _ = (options, out);
    todo!("write_stream")
}

/// Creates a new repository in `dir` (created if missing; must not already be a repository) and
/// fills it with the synthetic history.
pub fn generate_repo(dir: &Path, options: &GenOptions) -> Result<GenReport, GenError> {
    let _ = (dir, options);
    todo!("generate_repo")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream(seed: u64, commits: u32, branches: u32, tags: u32) -> (Vec<u8>, GenStats) {
        let opts = GenOptions { commits, branches, tags, seed, ..GenOptions::default() };
        let mut out = Vec::new();
        let stats = write_stream(&opts, &mut out).unwrap();
        (out, stats)
    }

    #[test]
    fn stream_is_deterministic_per_seed() {
        let (a, sa) = stream(11, 3_000, 40, 8);
        let (b, sb) = stream(11, 3_000, 40, 8);
        assert_eq!(a, b);
        assert_eq!(sa, sb);
        let (c, _) = stream(12, 3_000, 40, 8);
        assert_ne!(a, c);
    }

    #[test]
    fn stream_meets_the_requested_counts() {
        for (commits, branches, tags) in [(3_000, 40, 8), (20_000, 300, 36), (20_000, 500, 20), (200, 8, 2)] {
            let (s, st) = stream(5, commits, branches, tags);
            assert_eq!(st.commits, commits);
            assert_eq!(st.branches, branches);
            assert_eq!(st.tags, tags);
            let text = String::from_utf8_lossy(&s);
            assert_eq!(text.matches("\ncommit refs/").count() + usize::from(text.starts_with("commit ")), commits as usize);
            assert!(st.merges > commits / 20, "{st:?}");
            assert!(st.unmerged_branches <= branches);
            assert!(st.remote_branches > 0);
            assert!(text.ends_with("done\n"));
        }
        let (_, big) = stream(5, 20_000, 400, 36);
        assert!(big.octopus >= 3, "{big:?}");
        assert!(big.roots >= 2, "{big:?}");
    }
}
