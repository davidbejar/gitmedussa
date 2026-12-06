//! Opening a repository.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::git::{DiffSubcommand, Git, GitCommand};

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

/// An opened repository: where its work tree and git dir are, and whether it has a
/// commit-graph file. Made by [`Git::open`]; cheap to clone and `Send`, so the loader thread
/// can have its own copy. Opening reads, it never writes.
///
/// - A folder anywhere inside a work tree opens that repository (Git's own discovery, up to the
///   file-system root; inherited `GIT_CEILING_DIRECTORIES` is ignored like every `GIT_*`).
/// - A bare repository opens read-only, without a work tree: the history is all milestone 1
///   needs. So does a folder inside a repository's `.git` folder.
/// - A folder that is not in a repository, does not exist or is a file:
///   [`Error::NotARepository`].
/// - A repository owned by another user and not listed in `safe.directory`:
///   [`Error::DubiousOwnership`], with the path Git wants in that setting.
/// - A SHA-256 repository: [`Error::UnsupportedRepository`].
///
/// Costs one `git rev-parse` run plus two file checks.
#[derive(Clone, Debug)]
pub struct Repository {
    git: Git,
    work_tree: Option<PathBuf>,
    git_dir: PathBuf,
    common_dir: PathBuf,
    is_bare: bool,
    commit_graph: CommitGraph,
    /// The opened folder is the work tree or inside it, and the work tree claims this git dir.
    opened_inside_work_tree: bool,
}

impl Repository {
    /// The `git` this repository was opened with.
    pub fn git(&self) -> &Git {
        &self.git
    }

    /// The top folder of the work tree; `None` for a bare repository or when a folder inside the
    /// `.git` folder was opened.
    pub fn work_tree(&self) -> Option<&Path> {
        self.work_tree.as_deref()
    }

    /// The work tree when gitMedussa may read its files (the uncommitted changes): only when the
    /// opened folder is the work tree or a folder inside it, and the work tree's own `.git` is
    /// this repository's git dir (a folder, or a "gitdir:" file as in a linked worktree or a
    /// submodule). A repository's config can name any folder as its work tree
    /// (`core.worktree`), a sibling or a folder above the opened one; the files of a folder the
    /// user did not open are not listed or read. `None` as well when there is no work tree.
    pub fn readable_work_tree(&self) -> Option<&Path> {
        self.work_tree
            .as_deref()
            .filter(|_| self.opened_inside_work_tree)
    }

    /// This checkout's git dir (`.git`, or `.git/worktrees/<name>` for a linked worktree).
    pub fn git_dir(&self) -> &Path {
        &self.git_dir
    }

    /// The git dir shared by all worktrees, which holds the objects and refs.
    pub fn common_dir(&self) -> &Path {
        &self.common_dir
    }

    /// True for a bare repository.
    pub fn is_bare(&self) -> bool {
        self.is_bare
    }

    /// Whether a commit-graph file existed when the repository was opened.
    pub fn commit_graph(&self) -> CommitGraph {
        self.commit_graph
    }

    /// A run of `git` on this repository, and on no other, whatever its config says.
    ///
    /// Git is not left to discover the repository again: the git dir that [`Git::open`] found is
    /// pinned with `--git-dir=<git dir>`. Otherwise a repository whose config sets
    /// `core.worktree` to a folder inside another repository would send every later run to that
    /// other repository's history, and one naming a plain folder would make them fail.
    ///
    /// - With a work tree, `--work-tree=<work tree>` pins the absolute folder Git reported, so a
    ///   relative `core.worktree` is not resolved again and the working directory is never
    ///   taken as the work tree. The run starts in that folder when it exists (so paths a caller
    ///   gives are relative to its top), else in the git dir.
    /// - Without one (bare, or the `.git` folder itself was opened), `GIT_IMPLICIT_WORK_TREE=0`,
    ///   which Git sets itself in that case: with an explicit git dir it would otherwise take the
    ///   working directory as the work tree. The run starts in the git dir.
    ///
    /// **`safe.directory`.** With an explicit git dir Git skips its ownership check (and
    /// `safe.bareRepository`). That is safe only because [`Git::open`] runs Git's own discovery,
    /// with both checks active, before any `Repository` exists: a repository Git refuses is
    /// never opened. Do not build a `Repository` any other way.
    pub fn command(&self) -> GitCommand {
        let mut git_dir = std::ffi::OsString::from("--git-dir=");
        git_dir.push(&self.git_dir);
        let cmd = self.git.command().global_arg(git_dir);
        match self.work_tree.as_deref() {
            Some(work_tree) => {
                let mut arg = std::ffi::OsString::from("--work-tree=");
                arg.push(work_tree);
                let cwd = if work_tree.is_dir() {
                    work_tree
                } else {
                    &self.git_dir
                };
                cmd.global_arg(arg).current_dir(cwd)
            }
            None => cmd
                .env("GIT_IMPLICIT_WORK_TREE", "0")
                .current_dir(&self.git_dir),
        }
    }
}

impl Repository {
    /// A repository at fixed paths that need not exist, for the tests of the typed runs.
    #[cfg(test)]
    pub(crate) fn for_tests(git: &Git, git_dir: &Path, work_tree: Option<&Path>) -> Repository {
        Repository {
            git: git.clone(),
            work_tree: work_tree.map(Path::to_path_buf),
            git_dir: git_dir.to_path_buf(),
            common_dir: git_dir.to_path_buf(),
            is_bare: work_tree.is_none(),
            commit_graph: CommitGraph::Missing,
            opened_inside_work_tree: work_tree.is_some(),
        }
    }
}

impl Repository {
    /// A run of `diff-tree`, `show` or `log` (the subcommands that can print patches that have a
    /// builder; see [`DiffSubcommand`]) on this repository (see [`Repository::command`]) that
    /// can never start an external diff program or a textconv filter named by the repository's
    /// config or `.gitattributes`, nor a submodule's: `--no-ext-diff --no-textconv
    /// --submodule=short` come right after the subcommand. This is the only way the product
    /// starts these subcommands: a plain [`Repository::command`] for one of them is refused when
    /// it is started. Add the arguments with [`GitCommand::arg`] and [`GitCommand::args`] as
    /// usual.
    pub fn diff_command(&self, subcommand: DiffSubcommand) -> GitCommand {
        subcommand.apply(self.command())
    }
}

/// The one `rev-parse` run that opens a repository. Its answers come one per line, in this
/// order; `--show-toplevel` is last because it fails when there is no work tree, after the
/// others have been printed.
const REV_PARSE_ARGS: &[&str] = &[
    "rev-parse",
    "--path-format=absolute",
    "--git-dir",
    "--git-common-dir",
    "--is-bare-repository",
    "--show-object-format",
    "--git-path",
    "objects/info",
    "--show-toplevel",
];

/// Opens the repository containing `folder`; `env` is added to the run (tests use it).
pub(crate) fn open(git: &Git, folder: &Path, env: &[(&str, &str)]) -> Result<Repository> {
    let not_a_repository = || Error::NotARepository {
        path: folder.to_path_buf(),
    };
    if !folder.is_dir() {
        return Err(not_a_repository());
    }
    let mut cmd = git.command().current_dir(folder).args(REV_PARSE_ARGS);
    for (key, value) in env {
        cmd = cmd.env(key, value);
    }
    let label = cmd.label();
    let mut stream = cmd.stream()?;
    let mut out = Vec::new();
    if let Err(e) = std::io::Read::read_to_end(&mut stream, &mut out) {
        return Err(Error::git_io(label, &e));
    }
    let (status, stderr) = stream.finish_with_stderr()?;

    let lines: Vec<&[u8]> = out
        .split(|&b| b == b'\n')
        .map(|line| line.strip_suffix(b"\r").unwrap_or(line))
        .filter(|line| !line.is_empty())
        .collect();
    let fail = || {
        Error::git_failed(
            label.as_str(),
            status.code(),
            &crate::git::stream::stderr_excerpt(&stderr),
        )
    };
    let work_tree = match (lines.len(), status.success()) {
        (6, true) => Some(native_path(lines[5])),
        // Older Git prints nothing for --show-toplevel without a work tree; newer Git fails on
        // it after printing the rest.
        (5, _) => None,
        (n, true) => {
            return Err(Error::malformed_output(
                label,
                format_args!("expected 6 lines, found {n}"),
            ))
        }
        (_, false) => {
            let text = String::from_utf8_lossy(&stderr);
            return Err(if let Some(path) = dubious_ownership_path(&text) {
                Error::DubiousOwnership { path }
            } else if text.contains("not a git repository") {
                not_a_repository()
            } else {
                fail()
            });
        }
    };
    match lines[3] {
        b"sha1" => {}
        b"sha256" => {
            return Err(Error::UnsupportedRepository(
                crate::error::UnsupportedReason::Sha256,
            ))
        }
        other => {
            return Err(Error::malformed_output(
                label,
                format_args!(
                    "unknown object format \"{}\"",
                    String::from_utf8_lossy(other)
                ),
            ))
        }
    }
    let is_bare = match lines[2] {
        b"true" => true,
        b"false" => false,
        other => {
            return Err(Error::malformed_output(
                label,
                format_args!(
                    "expected true or false for a bare repository, found \"{}\"",
                    String::from_utf8_lossy(other)
                ),
            ))
        }
    };
    let objects_info = native_path(lines[4]);
    let git_dir = native_path(lines[0]);
    let opened_inside_work_tree = work_tree
        .as_deref()
        .is_some_and(|top| is_inside(folder, top) && claims(top, &git_dir));
    Ok(Repository {
        git: git.clone(),
        opened_inside_work_tree,
        work_tree,
        git_dir,
        common_dir: native_path(lines[1]),
        is_bare,
        commit_graph: commit_graph_in(&objects_info),
    })
}

/// Whether `folder` is `top` or below it, compared as real paths (symlinks and, on Windows,
/// short names resolved). A path that cannot be resolved is not inside.
fn is_inside(folder: &Path, top: &Path) -> bool {
    match (std::fs::canonicalize(folder), std::fs::canonicalize(top)) {
        (Ok(folder), Ok(top)) => folder.starts_with(top),
        _ => false,
    }
}

/// Whether the work tree `top` claims the git dir `git_dir` as its own: `top/.git` is that
/// folder, or a "gitdir:" file pointing to it (a linked worktree, a submodule, a separate git
/// dir). A work tree that only the repository's `core.worktree` chose, such as a folder above
/// the one the user opened, has no such `.git` and is not read. The gitfile is read only if it
/// is a regular file, without blocking, and at most 4 KiB of it.
fn claims(top: &Path, git_dir: &Path) -> bool {
    let dot_git = top.join(".git");
    let target = match std::fs::symlink_metadata(&dot_git) {
        Ok(meta) if meta.is_file() => match gitfile_target(&dot_git) {
            Some(target) => top.join(target),
            None => return false,
        },
        // A folder, or a symlink to one, as Git itself accepts.
        Ok(_) if dot_git.is_dir() => dot_git,
        _ => return false,
    };
    match (
        std::fs::canonicalize(target),
        std::fs::canonicalize(git_dir),
    ) {
        (Ok(target), Ok(git_dir)) => target == git_dir,
        _ => false,
    }
}

/// The path of a `gitdir: <path>` file (`read_gitfile_gently` in Git's `setup.c`).
///
/// Only a regular file reaches this (see [`claims`]); Git itself refuses to open a repository
/// whose `.git` is a named pipe ("not a regular file"). The open without blocking and the type
/// check after it guard only against a swap between that check and the open, which only a
/// race reaches, so no test covers it.
fn gitfile_target(path: &Path) -> Option<PathBuf> {
    use crate::work_tree::disk::{open_regular, read_bounded, Bounded};
    let file = open_regular(path).ok()?;
    let Bounded::Data(data) = read_bounded(file, 4096).ok()? else {
        return None;
    };
    let target = data.strip_prefix(b"gitdir: ")?.trim_ascii_end();
    (!target.is_empty()).then(|| native_path(target))
}

/// What `objects/info` holds: Git reads a single commit-graph file first, then a chain.
fn commit_graph_in(objects_info: &Path) -> CommitGraph {
    if objects_info.join("commit-graph").is_file() {
        CommitGraph::Single
    } else if objects_info
        .join("commit-graphs")
        .join("commit-graph-chain")
        .is_file()
    {
        CommitGraph::Chain
    } else {
        CommitGraph::Missing
    }
}

/// A path as Git prints it, as this system writes paths: Git for Windows prints UTF-8 with
/// forward slashes (`C:/Users/me/repo`), which become backslashes; on macOS the bytes are used
/// as they are.
fn native_path(bytes: &[u8]) -> PathBuf {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        PathBuf::from(std::ffi::OsStr::from_bytes(bytes))
    }
    #[cfg(not(unix))]
    {
        PathBuf::from(String::from_utf8_lossy(bytes).replace('/', "\\"))
    }
}

/// When `stderr` is Git's refusal to open a repository owned by someone else, the folder it
/// tells the user to add to `safe.directory`. Recognises both wordings: "unsafe repository" (Git
/// 2.35.2 to 2.37, and the backports to 2.30.3 to 2.34.x) and "detected dubious ownership" (Git
/// 2.38 and newer, checked in `setup.c` at those tags); both end with the
/// `git config --global --add safe.directory <path>` line, the path shell-quoted when needed.
fn dubious_ownership_path(stderr: &str) -> Option<PathBuf> {
    if !(stderr.contains("dubious ownership") || stderr.contains("unsafe repository")) {
        return None;
    }
    let marker = "safe.directory ";
    let line = stderr.lines().rev().find(|l| l.contains(marker))?;
    let raw = line[line.find(marker)? + marker.len()..].trim();
    let path = match raw.strip_prefix('\'').and_then(|r| r.strip_suffix('\'')) {
        Some(inner) => inner.replace("'\\''", "'"),
        None => raw.to_string(),
    };
    (!path.is_empty()).then(|| PathBuf::from(path))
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
        // Git 2.35.2 to 2.37.x (setup.c at v2.35.2, v2.36.0, v2.37.0).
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
        crate::git::fixture_git(&root, &["init", "-q"]);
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
