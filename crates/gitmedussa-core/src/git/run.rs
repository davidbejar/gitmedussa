//! The typed runs: every `git` run gitMedussa makes, as a closed set of fixed templates.

use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::Path;

use crate::error::{Error, Result};
use crate::git::batch::Mode;
use crate::git::stream::GitStream;
use crate::git::{
    ConversionConfig, DiffSubcommand, GitCommand, RefName, Repository, WorkTreeSubcommand,
};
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

/// The `log` format of the history: id, parents, author date, author name and email, subject.
/// The parser (`load/record.rs`) reads the fields in this order.
pub(crate) const LOG_FORMAT: &str = "--format=%H%x00%P%x00%ad%x00%an%x00%ae%x00%s";

/// The `for-each-ref` format of the ref listing: name, type and target, peeled type and target,
/// and whether `HEAD` is on it. The parser is `load/refs.rs`.
pub(crate) const REFS_FORMAT: &str =
    "--format=%(refname)%00%(objecttype)%00%(objectname)%00%(*objecttype)%00%(*objectname)%00%(HEAD)";

const HISTORY: &[&str] = &[
    "--date-order",
    "--date=raw",
    "-z",
    LOG_FORMAT,
    "--branches",
    "--remotes",
    "--tags",
];

const COUNTING_FORMAT: &str = "--format=%(refname)%00%(upstream)%00%(upstream:track)";
const UPSTREAM_FORMAT: &str = "--format=%(refname)%00%(upstream)";

/// The keys the conversion config read asks for.
const CONVERSION_KEYS: &str = r"^(filter\..+|core\.autocrlf)$";

const RENAME_SCORE: &str = "-M50%";

const STASHES: &[&str] = &[
    "-g",
    "-z",
    "--ignore-missing",
    "--format=%H%x00%P%x00%ct%x00%gd%x00%gs",
    "refs/stash",
    "--",
];

const STATUS: &[&str] = &[
    "--porcelain=v2",
    "-z",
    "--branch",
    "--no-ahead-behind",
    "--untracked-files=normal",
    "--ignored=no",
    "--find-renames",
];

/// The one `rev-parse` run that opens a repository. Its answers come one per line, in this
/// order; `--show-toplevel` is last because it fails when there is no work tree, after the
/// others have been printed.
const OPEN: &[&str] = &[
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

impl Run<'_> {
    /// The command for this run in `repo`. Fails only when a path cannot be passed to this
    /// system's command line (a path that is not UTF-8 on Windows) or the filter overrides do
    /// not fit in the environment.
    pub(crate) fn command(&self, repo: &Repository) -> Result<GitCommand> {
        Ok(match *self {
            Run::History { with_head } => {
                let cmd = repo
                    .diff_command(DiffSubcommand::Log)
                    .env("GIT_FLUSH", "0")
                    .args(HISTORY);
                let cmd = if with_head { cmd.arg("HEAD") } else { cmd };
                cmd.arg("--")
            }
            Run::Refs => repo.command().args([
                "for-each-ref",
                REFS_FORMAT,
                "refs/heads",
                "refs/remotes",
                "refs/tags",
            ]),
            Run::Head => repo
                .command()
                .args(["rev-parse", "--verify", "--quiet", "HEAD"]),
            Run::Remotes => repo.command().arg("remote"),
            Run::TrackingAll => {
                repo.command()
                    .args(["for-each-ref", COUNTING_FORMAT, "refs/heads"])
            }
            Run::Upstreams => repo.command().args([
                "for-each-ref",
                UPSTREAM_FORMAT,
                "refs/heads",
                "refs/remotes",
            ]),
            Run::TrackingOf(name) => {
                repo.command()
                    .args(["for-each-ref", COUNTING_FORMAT, name.as_str()])
            }
            Run::Objects(mode) => repo.command().args(["cat-file", mode.flag()]).piped_stdin(),
            Run::Attributes { names, .. } => repo
                .command()
                .args(["check-attr", "-z", "--stdin"])
                .args(names.iter().map(|a| a.name()))
                .piped_stdin(),
            Run::ConversionConfig => repo.command().args([
                "config",
                "-z",
                "--includes",
                "--get-regexp",
                CONVERSION_KEYS,
            ]),
            Run::ChangedFiles {
                commit,
                first_parent,
                output,
                rename_limit,
            } => {
                let output = match output {
                    TreeDiffOutput::Raw => "--raw",
                    TreeDiffOutput::Numstat => "--numstat",
                };
                let cmd = repo.diff_command(DiffSubcommand::DiffTree).args([
                    "--no-relative",
                    "--ignore-submodules=none",
                    "-z",
                    "-r",
                    output,
                    RENAME_SCORE,
                ]);
                let cmd = cmd.arg(format!("-l{rename_limit}"));
                let cmd = match first_parent {
                    Some(parent) => cmd.arg(parent.to_hex().as_str()),
                    None => cmd.args(["--root", "--no-commit-id"]),
                };
                cmd.arg(commit.to_hex().as_str()).arg("--")
            }
            Run::Stashes => repo.diff_command(DiffSubcommand::Log).args(STASHES),
            Run::Status { config } => repo
                .work_tree_command_with(WorkTreeSubcommand::Status, config)?
                .args(STATUS),
            Run::IndexSizes { config, paths } => {
                let mut cmd = repo
                    .work_tree_command_with(WorkTreeSubcommand::LsFiles, config)?
                    .args(["--debug", "-z", "--"]);
                for path in paths {
                    cmd = cmd.arg(path_arg(path)?);
                }
                cmd
            }
            Run::Untracked { config, folder } => {
                let mut pathspec = folder.to_vec();
                pathspec.push(b'/');
                repo.work_tree_command_with(WorkTreeSubcommand::LsFiles, config)?
                    .args(["--others", "--exclude-standard", "-z", "--"])
                    .arg(path_arg(&pathspec)?)
            }
        })
    }

    /// What this run's stdin is.
    pub(crate) fn stdin(&self) -> Stdin {
        match self {
            Run::Objects(_) => Stdin::Piped,
            Run::Attributes { .. } => Stdin::Paths,
            _ => Stdin::Null,
        }
    }

    /// The bytes the engine writes to stdin for [`Stdin::Paths`]: each path ended by NUL.
    fn input(&self) -> Vec<u8> {
        let paths = match self {
            Run::Attributes { paths, .. } => *paths,
            _ => &[],
        };
        let mut input = Vec::with_capacity(paths.iter().map(|p| p.len() + 1).sum());
        for path in paths {
            input.extend_from_slice(path);
            input.push(0);
        }
        input
    }
}

impl OutsideRun<'_> {
    /// The command for this run with the `git` at `program`.
    pub(crate) fn command(&self, program: &Path) -> GitCommand {
        match self {
            OutsideRun::Version => GitCommand::new(program).arg("--version"),
            OutsideRun::Open { folder } => GitCommand::new(program).current_dir(folder).args(OPEN),
        }
    }
}

/// A path as a command-line argument.
fn path_arg(path: &[u8]) -> Result<OsString> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        Ok(std::ffi::OsStr::from_bytes(path).to_os_string())
    }
    #[cfg(not(unix))]
    {
        std::str::from_utf8(path)
            .map(OsString::from)
            .map_err(|_| Error::malformed_output("git status", "a path that is not UTF-8"))
    }
}

impl Repository {
    /// Runs `run` to the end and returns its stdout. A run whose input is paths gets them on
    /// stdin, written by a thread of its own while the answer is read, so any number of paths
    /// works without a deadlock.
    pub(crate) fn run(&self, run: Run<'_>) -> Result<Vec<u8>> {
        let cmd = run.command(self)?;
        if run.stdin() != Stdin::Paths {
            return cmd.run();
        }
        let input = run.input();
        let label = cmd.label();
        let mut stream = cmd.stream()?;
        let mut stdin = stream
            .take_stdin()
            .ok_or_else(|| Error::malformed_output(label.as_str(), "no stdin"))?;
        let writer = std::thread::Builder::new()
            .name("git-input".to_string())
            .spawn(move || {
                // A failed write shows up as a short answer or a failing exit.
                let _ = stdin.write_all(&input);
            })
            .map_err(|e| Error::git_io(label.as_str(), &e))?;
        let mut out = Vec::new();
        let read = stream.read_to_end(&mut out);
        let _ = writer.join();
        read.map_err(|e| Error::git_io(label.as_str(), &e))?;
        stream.finish()?;
        Ok(out)
    }

    /// Starts `run` and hands back its output as it arrives. For a run whose input is paths,
    /// use [`Repository::run`].
    pub(crate) fn stream(&self, run: Run<'_>) -> Result<GitStream> {
        run.command(self)?.stream()
    }
}

#[cfg(test)]
mod hostile;
#[cfg(test)]
mod pinning;
