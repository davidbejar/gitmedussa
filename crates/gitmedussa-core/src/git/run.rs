//! The typed runs: every `git` run gitMedussa makes, as a closed set of fixed templates.
//!
//! Nothing outside the engine can express a Git run. A caller names a [`Run`] and passes typed
//! values only: [`ObjectId`]s, a checked [`RefName`], paths, numbers and closed enums. The engine
//! builds the whole command line and the whole environment itself; there is no option string,
//! format string, environment variable or free argument a caller can add. Only this module can
//! build a command (`command.rs` is its private child), and the pinning table (`pinning.rs`)
//! fixes the exact command line, environment, starting folder and stdin of every run: adding a
//! run or changing an option fails it.
//!
//! # The runs
//!
//! Every run in a repository starts with the global options of `command.rs`, then
//! `--git-dir=<git dir>` and, with a work tree, `--work-tree=<work tree>` (see
//! [`in_repository`]); runs that read working files and the file-log runs add `--literal-pathspecs`.
//!
//! Each run, the constant or arguments that follow, and how its data stays out of the options
//! (`pinning.rs` holds the exact command lines):
//!
//! - `Version`: `--version`. No input.
//! - `Open`: [`OPEN`] (`rev-parse`). No input; the folder is the starting folder.
//! - `History`: `log`, the diff-safe options, [`HISTORY`], `--stdin` when there are start ids,
//!   `HEAD` when asked, `--`. The start ids (stash commits) go through stdin, one per line, 40
//!   hex digits each: Git reads a line as a revision and refuses any line that starts with `-`,
//!   so an id can never be an option, and a stdin with no `--` line holds no path. Without
//!   starts: no input. [`Repository::stream_waiting_for_starts`] starts the same command line
//!   before the ids are known (the stashes of a reftable repository come from Git); its output
//!   waits until [`LaterStarts`] sends them or is dropped, which closes stdin.
//! - `Refs`: `for-each-ref` with [`REFS_FORMAT`] on `refs/heads refs/remotes refs/tags`.
//!   No input.
//! - `Head`: `rev-parse --verify --quiet HEAD^{commit}`: the commit `HEAD` names, peeled. No input.
//! - `Remotes`: `remote`. No input.
//! - `TrackingAll`, `Upstreams`: `for-each-ref` with a fixed format on fixed ref folders.
//!   No input.
//! - `TrackingOf`: `for-each-ref` with a fixed format on one [`RefName`]. It starts with
//!   `refs/heads/` by construction, never with `-`, and holds no glob character. Git reads it as
//!   a pattern, as for `TrackingBatch` below: the refs below it are listed and counted too.
//! - `TrackingBatch`: `for-each-ref` with a fixed format, `--`, then [`RefName`]s. Each starts
//!   with `refs/heads/` or `refs/remotes/` (checked), so none starts with `-`, and `--` ends the
//!   options anyway. Git reads each name as a pattern: one with no glob character matches that
//!   ref and the refs below it (`refs/heads/a` also matches `refs/heads/a/b`), and a
//!   [`RefName`] holds no glob character (`*`, `?`, `[`, `\` are refused). The caller keeps
//!   only the lines of the names it asked for. The list is never empty (that would match every
//!   ref) and is bounded by [`BATCH_REFS`] names and [`BATCH_BYTES`] bytes. The cost, for the
//!   threat model: a repository with many refs below a branch name (`refs/heads/a/...` under
//!   `refs/heads/a`) makes one run list and count each of them, and the engine puts no cap on
//!   the output, so the work is bounded only by the repository's refs and by the 3 s budget of
//!   the batched count; the caller keeps none of those lines.
//! - `Objects`: `cat-file --batch` or `--batch-check`. Ids go through stdin, 40 hex digits each.
//! - `Attributes`: `check-attr -z --stdin` and names from a closed enum. Paths go through stdin.
//! - `ConversionConfig`: `config -z --includes --get-regexp` with [`CONVERSION_KEYS`]. No input;
//!   one fixed read form. It also reads `core.ignoreCase`, for the ignored-folder guard.
//! - `IgnoreCase`: `config --includes --type=bool --get core.ignorecase`. No input; one fixed
//!   key. Git prints the effective value as `true` or `false`; exit code 1 means it is not set.
//!   Made only for a value the conversion read leaves to Git (see `work_tree.rs`).
//! - `ChangedFiles`: `diff-tree`, the diff-safe options, `--raw` or `--numstat`, `-l<n>`, then a
//!   parent or `--root`, the commit and `--`. Ids are hex by construction; `n` is a number.
//! - `Stashes`: `log`, the diff-safe options, [`STASHES`]. No input.
//! - `RefFormat`: `rev-parse --show-ref-format`. No input. Git before 2.45 prints the flag
//!   back, which is read as the files format.
//! - `Status`: `status --ignore-submodules=dirty` and [`STATUS`]. No input.
//! - `IgnoredFolders`: `status --ignore-submodules=dirty` and [`IGNORED_FOLDERS`]. No input.
//! - `FileLog`, `LaterCommits`: `--literal-pathspecs log`, the diff-safe options, the file-log
//!   options (see `FILE_LOG_COMMON`), `--follow -M50% -l1000` for the first and `--no-renames
//!   --no-follow` for the second, the global `-c core.precomposeUnicode=false` (and
//!   `-c diff.renameLimit=1000` for the first) before `log`, `--end-of-options`, the revision
//!   (`<id>`, or `<id>..<id>`: hex by construction), `--` and one path. The path is bytes from
//!   the repository's own data, treated as hostile: it follows `--`, `--literal-pathspecs` makes
//!   it no pattern and no pathspec magic, and a path that is not one file name (the blame runs'
//!   rule: empty, a NUL, an empty part, `.` or `..`, and on Windows a backslash or a colon, or not
//!   UTF-8) is refused before any process starts. No `GIT_FLUSH=0`: Git flushes after each commit
//!   on a pipe, so an entry arrives as it is found. No input.
//! - `IsAncestor`: `merge-base --is-ancestor <id> <id>`. No input. Exit code 1 is an answer.
//! - `IndexSizes`: `ls-files --debug -z --` and paths. After `--`, literal pathspecs.
//! - `Untracked`: `ls-files --others --exclude-standard -z --` and `<folder>/`. After `--`,
//!   literal pathspecs.
//! - `Blame`: [`BLAME`] (`-c blame.showRoot=false blame --incremental` and the pinned options),
//!   `-M` and `-C` when asked, the commit's 40 hex digits for a commit target (none for the work
//!   tree), `--`, then the one file path. The path must be one file name: not empty, no NUL, no
//!   empty, `.` or `..` part. The work-tree target is built like the other work-tree runs
//!   (literal pathspecs, filter drivers neutralised) and needs a work tree that may be read.
//!
//! `--` ends the options of `log`, `diff-tree`, `ls-files` and `for-each-ref` in every Git
//! version; nothing else is needed, so only the file-log runs use `--end-of-options` (Git 2.24;
//! the minimum is 2.31.0), in front of the revision, besides the `--` before the path. Every `--format` holds a
//! `%`: Git's `pretty.c` then reads it as a format of its own and never looks up a
//! `pretty.<name>` alias, and an explicit format means `format.pretty` is never read. No run
//! asks for a signature (`%G`, `%(signature)`, `--show-signature`), a patch, `--output`, `-O`,
//! `--remerge-diff`, `-v` on `status`, `--ext-diff` or `--textconv`.
//!
//! # The environment
//!
//! A run inherits the process environment except every `GIT_*` variable (in any case) and
//! `LANGUAGE`, `PAGER`, `EDITOR`, `VISUAL` and `SSH_ASKPASS` (see `command.rs`); then the engine
//! sets its fixed variables, then the run's own: `GIT_IMPLICIT_WORK_TREE=0` without a work
//! tree, `GIT_FLUSH=0` for the history, and the `GIT_CONFIG_COUNT` overrides that switch every
//! filter driver off for the runs that read working files. What stays inherited (`HOME`,
//! `XDG_CONFIG_HOME`, `PATH`, the Windows profile and temporary folders, ...) is the user's own
//! setup, which their Git reads too.
//!
//! # What the engine does not guarantee
//!
//! - Git still reads the files a config names: included config files, `core.attributesFile`,
//!   `core.excludesFile`, the mailmap file when asked for, `info/attributes`, replace refs, and
//!   so on. Reading is not running; none of them can start a program in these runs.
//! - Alternates (`objects/info/alternates`) make Git read objects from another folder the
//!   repository names.
//! - `core.worktree`: the work tree Git reports is pinned for every later run, and its files are
//!   read only when the opened folder is inside it and it claims the git dir (see
//!   [`Repository::readable_work_tree`]). The residual case: a folder above the opened one that
//!   `core.worktree` names and that holds its own `.git` naming this git dir is read, as a
//!   linked worktree or a separate git dir is.
//! - A filter driver added to the config between the config read and a working-tree run is not
//!   switched off (see `work_tree.rs`).

use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::Path;

use crate::error::{Error, Result};
use crate::git::batch::Mode;
use crate::git::silence::Policy;
use crate::git::stream::GitStream;
use crate::git::{ConversionConfig, Git, RefName, Repository, RunOrigin};
use crate::oid::ObjectId;

mod command;

use command::GitCommand;

/// A run in an opened repository. Every value in it is typed: object ids, a checked ref name,
/// paths, numbers and closed enums. The engine turns it into a command line from a fixed
/// template (see the module documentation).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Run<'a> {
    /// The whole history, date-ordered, streamed (the commit loader). `with_head` adds `HEAD`
    /// to the branches, remote-tracking branches and tags; Git refuses an unborn one. `starts`
    /// are more commits to walk from (the stash commits); they go to stdin, not to the command
    /// line, so their number is not limited by it.
    History {
        with_head: bool,
        starts: &'a [ObjectId],
    },
    /// The branches, remote-tracking branches and tags with what they point at.
    Refs,
    /// The commit `HEAD` names, with an annotated tag peeled to its commit.
    Head,
    /// The names of the configured remotes.
    Remotes,
    /// Every local branch with its upstream and the ahead and behind counts.
    TrackingAll,
    /// Every local branch with its upstream, and every remote-tracking branch; no counting.
    Upstreams,
    /// One local branch with its upstream and the ahead and behind counts.
    TrackingOf(&'a RefName),
    /// The refs named, each with its object id, its upstream and the ahead and behind counts: a
    /// batch of local branches and the refs they track. Every name is under `refs/heads/` or
    /// `refs/remotes/`; there are at most [`BATCH_REFS`] of them and their lengths add up to at
    /// most [`BATCH_BYTES`]. The engine refuses any other list.
    TrackingBatch(&'a [RefName]),
    /// A long-lived object reader (`cat-file --batch` or `--batch-check`), its stdin piped.
    Objects(Mode),
    /// The attributes `names` of each of `paths`, which go through stdin.
    Attributes {
        names: &'a [Attribute],
        paths: &'a [&'a [u8]],
    },
    /// The filter drivers, `core.autocrlf` and `core.ignoreCase` from every config scope.
    ConversionConfig,
    /// The effective `core.ignoreCase`, from every config scope, as Git parses a boolean.
    IgnoreCase,
    /// What `commit` changed against `first_parent` (against nothing for a root commit).
    ChangedFiles {
        commit: ObjectId,
        first_parent: Option<ObjectId>,
        output: TreeDiffOutput,
        rename_limit: u32,
    },
    /// The stash entries.
    Stashes,
    /// The ref storage format Git reads the repository with.
    RefFormat,
    /// The status of the work tree, every filter switched off.
    Status { config: &'a ConversionConfig },
    /// The status of the work tree with the ignored entries Git matched by a rule, every filter
    /// switched off: the source of the folders the watcher may ignore.
    IgnoredFolders { config: &'a ConversionConfig },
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
    /// The commits that changed one file, from `start` back in time, following renames, each with
    /// what it did to the file (the earlier history of a file). `path` is bytes, taken literally.
    FileLog { start: ObjectId, path: &'a [u8] },
    /// The commits that changed one file between `start` (left out) and `head`, newest first,
    /// under the name the file had at `start` (the later history of a file). Only meaningful when
    /// `start` is an ancestor of `head`: see [`Run::IsAncestor`].
    LaterCommits {
        start: ObjectId,
        head: ObjectId,
        path: &'a [u8],
    },
    /// Whether `ancestor` is `descendant` or one of its ancestors: exit code 0 when it is, 1 when
    /// it is not; anything else is a failure.
    IsAncestor {
        ancestor: ObjectId,
        descendant: ObjectId,
    },
    /// The blame of one file, streamed with `--incremental`: who last changed each line. `path`
    /// is the file as Git names it, relative to the top of the work tree; `moved` and `copied`
    /// ask for `-M` and `-C`.
    Blame {
        target: BlameTarget<'a>,
        path: &'a [u8],
        moved: bool,
        copied: bool,
    },
}

/// What a [`Run::Blame`] blames.
#[derive(Clone, Copy, Debug)]
pub(crate) enum BlameTarget<'a> {
    /// The file as it is in a commit.
    Commit(ObjectId),
    /// The file on disk, as a change on top of `HEAD`: lines that are in no commit are reported
    /// under the all-zero id. During a merge Git adds `MERGE_HEAD` as a parent, so lines of the
    /// merged branch are blamed on their commits. Reads the work tree, so with every filter
    /// switched off. The caller checks the path first (`blame::check_on_disk`).
    WorkTree { config: &'a ConversionConfig },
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
    /// Object ids, 40 hex digits and a newline each, written by the engine.
    Ids,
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

/// Every patch-printing run starts with these, right after the subcommand: a repository's config
/// or `.gitattributes` (or a submodule's config) cannot start an external diff or a textconv
/// program even if Git printed a patch. All three are command-line options, so they beat every
/// config and attribute setting. `--submodule=short` keeps Git from running a child `git diff`
/// inside a submodule, which would read the submodule's own config.
const DIFF_SAFE: [&str; 3] = ["--no-ext-diff", "--no-textconv", "--submodule=short"];

const COUNTING_FORMAT: &str = "--format=%(refname)%00%(upstream)%00%(upstream:track)";
const UPSTREAM_FORMAT: &str = "--format=%(refname)%00%(objectname)%00%(upstream)";
const BATCH_FORMAT: &str = "--format=%(refname)%00%(objectname)%00%(upstream)%00%(upstream:track)";

/// The most ref names one [`Run::TrackingBatch`] takes.
pub(crate) const BATCH_REFS: usize = 64;
/// The most bytes the ref names of one [`Run::TrackingBatch`] add up to. With the global options
/// and two long folder paths the command line stays far below the 32,767 characters Windows
/// allows (a UTF-8 byte is at most one UTF-16 unit).
pub(crate) const BATCH_BYTES: usize = 8 * 1024;

/// The keys the conversion config read asks for. `core.ignorecase` is not a conversion setting;
/// it is read here so the ignored-folder guard needs no run of its own in the common case.
const CONVERSION_KEYS: &str = r"^(filter\..+|core\.autocrlf|core\.ignorecase)$";

const RENAME_SCORE: &str = "-M50%";

/// The options both file-log runs share, after [`DIFF_SAFE`]. `--root` shows a first commit (a
/// repository's `log.showRoot` would hide it); `--diff-merges=first-parent` compares a merge with
/// its first parent, as the changed files of a commit do, so a merge that changed the file against
/// it is listed once and `--follow` does not drop it (it prints nothing for a commit with no diff);
/// `-z --name-status` print the status and the paths of each entry; `--no-relative` and
/// `--ignore-submodules=none` keep the config's `diff.relative` and `diff.ignoreSubmodules` out.
/// There is no `GIT_FLUSH=0`: entries are few and far between, and Git flushes after each commit
/// by default on a pipe, so each arrives as it is found.
const FILE_LOG_COMMON: &[&str] = &[
    "--root",
    "--diff-merges=first-parent",
    "-z",
    "--date=raw",
    LOG_FORMAT,
    "--name-status",
    "--no-relative",
    "--ignore-submodules=none",
];
/// `--follow` makes the walk track the file across renames; `-M50%` and `-l1000` fix the rename
/// detection against `diff.renames` and `diff.renameLimit`, as for the changed files. `-l1000`
/// does not reach the rename search of `--follow` (checked with Git 2.54), the config key does:
/// see [`FILE_LOG_FOLLOW_CONFIG`].
const FILE_LOG_FOLLOW: &[&str] = &["--follow", RENAME_SCORE, "-l1000"];
/// The later commits do not follow: Git follows a name back in time, never forward. `--no-renames`
/// fixes the output against `diff.renames`, and `--no-follow` (the negation of `--follow`, in Git
/// since 2.31 at the latest) against `log.follow=true`, which `--no-renames` does not stop.
const FILE_LOG_LATER: &[&str] = &["--no-renames", "--no-follow"];
/// Global options of both file-log runs: a Mac's Git (which sets `core.precomposeUnicode`) would
/// otherwise rewrite the path it is given to its composed form, and so name another file.
const FILE_LOG_CONFIG: &[&str] = &["-c", "core.precomposeUnicode=false"];
/// Global options of the following run only: `diff.renameLimit` is the limit `--follow` reads (a
/// repository that sets it to a small number loses a rename among several others).
const FILE_LOG_FOLLOW_CONFIG: &[&str] = &["-c", "diff.renameLimit=1000"];
/// The options of every blame, in order (working choices of iteration 5, see
/// `docs/architecture/notes/blame-core.md`).
///
/// - `-c blame.showRoot=false`: a root commit keeps Git's `boundary` mark whatever the config
///   says.
/// - `--incremental`: the entries as Git finds them, newest commits first, with no file text.
/// - `--no-textconv`: no `diff.<driver>.textconv` program runs (blame runs it by default, and
///   with `diff.<driver>.cachetextconv` writes a cache note), and the lines Git counts are those
///   of the stored blob, which is the text the view shows.
/// - `--diff-algorithm=myers` and `--indent-heuristic`: Git's defaults, set on the command line
///   because `diff.algorithm` and `diff.indentHeuristic` change which commit a line is blamed on.
/// - `--no-ignore-revs-file`: clears the list of ignored revisions before any file is read, so
///   a `blame.ignoreRevsFile` in the config neither blames lines on another commit nor, when it
///   names a file the repository does not have, makes every blame fail. `--ignore-revs-file=`
///   (an empty name) does not do this: the empty entry comes after the config's in the same
///   list and Git then opens the missing file. `-c blame.ignoreRevsFile=` does not either: Git
///   sorts that empty entry before the others and reads the others after it.
///
/// `-M` and `-C` come next when asked, then the revision (a commit's blame only), then `--`
/// and the path. `--end-of-options` is not used: the revision is 40 hex digits and cannot be an
/// option, and the path follows `--`.
const BLAME: &[&str] = &[
    "-c",
    "blame.showRoot=false",
    "blame",
    "--incremental",
    "--no-textconv",
    "--diff-algorithm=myers",
    "--indent-heuristic",
    "--no-ignore-revs-file",
];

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

/// The ignored entries Git matched by a rule: a folder is one entry, and Git never looks inside
/// it; a folder holding a tracked file is walked instead. `traditional` would also print a folder
/// whose files only happen to be ignored now, and walks every ignored folder to find out. No
/// `--branch` and `--no-renames`: every NUL-ended field is a record of its own.
const IGNORED_FOLDERS: &[&str] = &[
    "--porcelain=v2",
    "-z",
    "--untracked-files=normal",
    "--ignored=matching",
    "--no-renames",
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
    /// Whether `path` may be asked for by a file-log run: see [`log_path_arg`].
    pub(crate) fn check_log_path(path: &[u8]) -> Result<()> {
        Run::check_log_path_for(path, cfg!(windows))
    }

    /// [`Run::check_log_path`] for the rules of another system (`windows`), for tests.
    pub(crate) fn check_log_path_for(path: &[u8], windows: bool) -> Result<()> {
        log_path_arg(path, windows).map(drop)
    }

    /// The command for this run in `repo`. Fails only when a path cannot be passed to this
    /// system's command line (a path that is not UTF-8 on Windows) or the filter overrides do
    /// not fit in the environment.
    fn command(&self, repo: &Repository) -> Result<GitCommand> {
        Ok(match *self {
            Run::History { with_head, starts } => history(repo, with_head, !starts.is_empty()),
            Run::Refs => in_repository(repo).args([
                "for-each-ref",
                REFS_FORMAT,
                "refs/heads",
                "refs/remotes",
                "refs/tags",
            ]),
            // The commit `HEAD` names, peeled: a `HEAD` that names an annotated tag (a hand-written
            // `.git/HEAD`; Git itself refuses to write one) walks the commit the tag names, and
            // that commit is what the graph labels and what the log starts from. A `HEAD` that
            // names no commit (an unborn branch, a tag of a tree) prints nothing.
            Run::Head => {
                in_repository(repo).args(["rev-parse", "--verify", "--quiet", "HEAD^{commit}"])
            }
            Run::Remotes => in_repository(repo).arg("remote"),
            Run::TrackingAll => {
                in_repository(repo).args(["for-each-ref", COUNTING_FORMAT, "refs/heads"])
            }
            Run::Upstreams => in_repository(repo).args([
                "for-each-ref",
                UPSTREAM_FORMAT,
                "refs/heads",
                "refs/remotes",
            ]),
            Run::TrackingOf(name) => {
                in_repository(repo).args(["for-each-ref", COUNTING_FORMAT, name.as_str()])
            }
            Run::TrackingBatch(names) => in_repository(repo)
                .args(["for-each-ref", BATCH_FORMAT, "--"])
                .args(batch_names(names)?),
            Run::Objects(mode) => in_repository(repo)
                .args(["cat-file", mode.flag()])
                .piped_stdin(),
            Run::Attributes { names, .. } => in_repository(repo)
                .args(["check-attr", "-z", "--stdin"])
                .args(names.iter().map(|a| a.name()))
                .piped_stdin(),
            Run::ConversionConfig => in_repository(repo).args([
                "config",
                "-z",
                "--includes",
                "--get-regexp",
                CONVERSION_KEYS,
            ]),
            Run::IgnoreCase => in_repository(repo).args([
                "config",
                "--includes",
                "--type=bool",
                "--get",
                "core.ignorecase",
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
                let cmd = in_repository(repo).arg("diff-tree").args(DIFF_SAFE).args([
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
            Run::Stashes => in_repository(repo).arg("log").args(DIFF_SAFE).args(STASHES),
            // Git before 2.45 does not know the option and prints it back as a line, as
            // `rev-parse` prints any flag it does not know; only `reftable` means reftable.
            Run::RefFormat => in_repository(repo).args(["rev-parse", "--show-ref-format"]),
            Run::Status { config } => reading_work_tree(repo, config)?
                .args(["status", "--ignore-submodules=dirty"])
                .args(STATUS),
            Run::IgnoredFolders { config } => reading_work_tree(repo, config)?
                .args(["status", "--ignore-submodules=dirty"])
                .args(IGNORED_FOLDERS),
            Run::IndexSizes { config, paths } => {
                let mut cmd = reading_work_tree(repo, config)?
                    .arg("ls-files")
                    .args(["--debug", "-z", "--"]);
                for path in paths {
                    cmd = cmd.arg(path_arg(path)?);
                }
                cmd
            }
            Run::Untracked { config, folder } => {
                let mut pathspec = folder.to_vec();
                pathspec.push(b'/');
                reading_work_tree(repo, config)?
                    .arg("ls-files")
                    .args(["--others", "--exclude-standard", "-z", "--"])
                    .arg(path_arg(&pathspec)?)
            }
            Run::FileLog { start, path } => file_log(
                repo,
                FILE_LOG_FOLLOW_CONFIG,
                FILE_LOG_FOLLOW,
                start.to_hex().as_str().to_owned(),
                path,
            )?,
            Run::LaterCommits { start, head, path } => file_log(
                repo,
                &[],
                FILE_LOG_LATER,
                format!("{}..{}", start.to_hex().as_str(), head.to_hex().as_str()),
                path,
            )?,
            // Two ids of 40 hex digits cannot be read as options.
            Run::IsAncestor {
                ancestor,
                descendant,
            } => in_repository(repo)
                .args(["merge-base", "--is-ancestor"])
                .arg(ancestor.to_hex().as_str())
                .arg(descendant.to_hex().as_str()),
            Run::Blame {
                target,
                path,
                moved,
                copied,
            } => {
                let cmd = match target {
                    BlameTarget::Commit(_) => in_repository(repo),
                    BlameTarget::WorkTree { config } => reading_work_tree(repo, config)?,
                };
                let path = file_path_arg(path)?;
                let mut cmd = cmd.args(BLAME);
                if moved {
                    cmd = cmd.arg("-M");
                }
                if copied {
                    cmd = cmd.arg("-C");
                }
                if let BlameTarget::Commit(commit) = target {
                    cmd = cmd.arg(commit.to_hex().as_str());
                }
                cmd.arg("--").arg(path)
            }
        })
    }

    /// What this run's stdin is.
    pub(crate) fn stdin(&self) -> Stdin {
        match self {
            Run::Objects(_) => Stdin::Piped,
            Run::Attributes { .. } => Stdin::Paths,
            Run::History { starts, .. } if !starts.is_empty() => Stdin::Ids,
            _ => Stdin::Null,
        }
    }

    /// The bytes the engine writes to stdin: for [`Stdin::Paths`] each path ended by NUL, for
    /// [`Stdin::Ids`] each id as 40 hex digits and a newline, and nothing else.
    fn input(&self) -> Vec<u8> {
        match self {
            Run::Attributes { paths, .. } => {
                let mut input = Vec::with_capacity(paths.iter().map(|p| p.len() + 1).sum());
                for path in *paths {
                    input.extend_from_slice(path);
                    input.push(0);
                }
                input
            }
            Run::History { starts: ids, .. } => hex_lines(ids),
            _ => Vec::new(),
        }
    }
}

impl OutsideRun<'_> {
    /// The command for this run with the `git` at `program`, watched as a run of the user's. A
    /// run of an opened `git` is watched under that `git`'s own policy instead.
    fn command(&self, program: &Path) -> GitCommand {
        match self {
            OutsideRun::Version => GitCommand::new(program)
                .watched(&Policy::new(RunOrigin::User))
                .arg("--version"),
            OutsideRun::Open { folder } => GitCommand::new(program)
                .watched(&Policy::new(RunOrigin::User))
                .current_dir(folder)
                .args(OPEN),
        }
    }
}

/// Runs `git --version` with the `git` at `program` and returns its stdout.
pub(crate) fn version(program: &Path) -> Result<Vec<u8>> {
    OutsideRun::Version.command(program).run()
}

/// Starts `git --version` with the `git` at `program`, for tests that need a real process.
#[cfg(test)]
pub(crate) fn version_stream(program: &Path) -> Result<GitStream> {
    OutsideRun::Version.command(program).stream()
}

/// Starts the `rev-parse` that opens the repository containing `folder`.
pub(crate) fn open_stream(git: &Git, folder: &Path) -> Result<GitStream> {
    OutsideRun::Open { folder }
        .command(git.program())
        .watched(git.policy())
        .stream()
}

/// [`open_stream`] with variables for Git's own test switches, after the engine's.
#[cfg(test)]
pub(crate) fn open_stream_with_env(
    git: &Git,
    folder: &Path,
    env: &[(&str, &str)],
) -> Result<GitStream> {
    let mut cmd = OutsideRun::Open { folder }
        .command(git.program())
        .watched(git.policy());
    for (key, value) in env {
        cmd = cmd.env(key, value);
    }
    cmd.stream()
}

/// The start of every run in `repo`: the program, the pinned git dir and work tree, and the
/// folder the run starts in.
///
/// Git is not left to discover the repository again: the git dir that [`Git::open`] found is
/// pinned with `--git-dir=<git dir>`. Otherwise a repository whose config sets `core.worktree`
/// to a folder inside another repository would send every later run to that other repository's
/// history, and one naming a plain folder would make them fail.
///
/// - With a work tree, `--work-tree=<work tree>` pins the absolute folder Git reported, so a
///   relative `core.worktree` is not resolved again and the working directory is never taken as
///   the work tree. The run starts in that folder when it exists, else in the git dir.
/// - Without one (bare, or the `.git` folder itself was opened), `GIT_IMPLICIT_WORK_TREE=0`,
///   which Git sets itself in that case: with an explicit git dir it would otherwise take the
///   working directory as the work tree. The run starts in the git dir.
///
/// **`safe.directory`.** With an explicit git dir Git skips its ownership check (and
/// `safe.bareRepository`). That is safe only because [`Git::open`] runs Git's own discovery,
/// with both checks active, before any `Repository` exists: a repository Git refuses is never
/// opened.
fn in_repository(repo: &Repository) -> GitCommand {
    let mut git_dir = OsString::from("--git-dir=");
    git_dir.push(repo.git_dir());
    let cmd = GitCommand::new(repo.git().program())
        .watched(repo.git().policy())
        .arg(git_dir);
    match repo.work_tree() {
        Some(work_tree) => {
            let mut arg = OsString::from("--work-tree=");
            arg.push(work_tree);
            let cwd = if work_tree.is_dir() {
                work_tree
            } else {
                repo.git_dir()
            };
            cmd.arg(arg).current_dir(cwd)
        }
        None => cmd
            .env("GIT_IMPLICIT_WORK_TREE", "0")
            .current_dir(repo.git_dir()),
    }
}

/// The start of a run that reads working files (`status`, `ls-files`): [`in_repository`], then
/// `--literal-pathspecs`, and every filter driver `config` defines switched off (see
/// [`ConversionConfig::neutralising_env`]).
fn reading_work_tree(repo: &Repository, config: &ConversionConfig) -> Result<GitCommand> {
    let mut cmd = in_repository(repo).arg("--literal-pathspecs");
    for (key, value) in config.neutralising_env()? {
        cmd = cmd.env(key, value);
    }
    Ok(cmd)
}

/// The names of a batch, checked: at least one, at most [`BATCH_REFS`] adding up to at most
/// [`BATCH_BYTES`], each under `refs/heads/` or `refs/remotes/`. An empty list would make Git
/// list every ref and count every branch.
fn batch_names(names: &[RefName]) -> Result<impl Iterator<Item = &str>> {
    let refuse = |why: &str| {
        Err(Error::git_io(
            "git for-each-ref",
            &std::io::Error::new(std::io::ErrorKind::InvalidInput, why.to_string()),
        ))
    };
    if names.is_empty() {
        return refuse("no branch to count");
    }
    if names.len() > BATCH_REFS
        || names.iter().map(|n| n.as_str().len()).sum::<usize>() > BATCH_BYTES
    {
        return refuse("too many branch names for one run");
    }
    let inside = |name: &str| name.starts_with("refs/heads/") || name.starts_with("refs/remotes/");
    if !names.iter().all(|n| inside(n.as_str())) {
        return refuse("a name that is not a branch or a remote-tracking branch");
    }
    Ok(names.iter().map(RefName::as_str))
}

/// The reason `path` is not the name of one file to blame, if it is not. `windows` says whether
/// the rules of Windows apply (a backslash and a colon are not part of a name there); the function
/// takes it so that the rule is tested on every system. The same rule decides the paths the tree lookup and the file on disk take.
pub(crate) fn blame_path_refusal(path: &[u8], windows: bool) -> Option<&'static str> {
    if path.contains(&0) {
        return Some("a path with a NUL byte");
    }
    if path
        .split(|&b| b == b'/')
        .any(|part| part.is_empty() || part == b"." || part == b"..")
    {
        return Some("a path that is not the name of one file");
    }
    if windows && path.iter().any(|&b| b == b'\\' || b == b':') {
        return Some("a path with a backslash or a colon, which Windows does not allow in a name");
    }
    None
}

/// The path of a file to blame as an argument: one name of a file of the work tree, in Git's
/// form (`/` between the parts). Refused: see [`blame_path_refusal`]. Anything else, a leading
/// `-` included, is data: it follows `--`.
fn file_path_arg(path: &[u8]) -> Result<OsString> {
    if let Some(why) = blame_path_refusal(path, cfg!(windows)) {
        return Err(Error::git_io(
            "git blame",
            &std::io::Error::new(std::io::ErrorKind::InvalidInput, why.to_string()),
        ));
    }
    path_arg(path)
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

/// A file-log run: `git --literal-pathspecs log`, the diff-safe options, `options`, then
/// `--end-of-options`, the revision (an id, or two ids with `..`: hex only) and `--`, so that
/// neither can be read as an option, and the path, which is taken literally (no pattern, no
/// pathspec magic) and only ever after `--`. Nothing here reads a working file, so there is no
/// filter to switch off.
fn file_log(
    repo: &Repository,
    config: &[&str],
    options: &[&str],
    revision: String,
    path: &[u8],
) -> Result<GitCommand> {
    let path = log_path_arg(path, cfg!(windows))?;
    Ok(in_repository(repo)
        .arg("--literal-pathspecs")
        .args(FILE_LOG_CONFIG)
        .args(config)
        .arg("log")
        .args(DIFF_SAFE)
        .args(FILE_LOG_COMMON)
        .args(options)
        .arg("--end-of-options")
        .arg(revision)
        .arg("--")
        .arg(path))
}

/// The path of a file-log run as a command-line argument, or why it is refused. The rule of what
/// is the name of one file is the blame runs' ([`blame_path_refusal`]: no NUL, no empty part, `.`
/// or `..`, and on Windows no backslash and no colon), so that both ask about the same paths. On
/// Windows the path must also be text (a command line holds nothing else there).
fn log_path_arg(path: &[u8], windows: bool) -> Result<OsString> {
    let refuse = |why: &str| {
        Err(Error::git_io(
            "git log",
            &std::io::Error::new(std::io::ErrorKind::InvalidInput, why.to_string()),
        ))
    };
    if let Some(why) = blame_path_refusal(path, windows) {
        return refuse(why);
    }
    if windows && std::str::from_utf8(path).is_err() {
        return refuse("a file path that is not UTF-8 cannot be asked for on Windows");
    }
    path_arg(path).or_else(|_| refuse("a file path that is not UTF-8"))
}

impl Repository {
    /// Runs `run` to the end and returns its stdout. A run whose input is paths or ids gets them
    /// on stdin, written by a thread of its own while the answer is read, so any number of them
    /// works without a deadlock.
    pub(crate) fn run(&self, run: Run<'_>) -> Result<Vec<u8>> {
        let cmd = run.command(self)?;
        if !matches!(run.stdin(), Stdin::Paths | Stdin::Ids) {
            return cmd.run();
        }
        let label = cmd.label();
        let mut stream = cmd.stream()?;
        let writer = feed(&mut stream, run.input(), &label)?;
        let mut out = Vec::new();
        let read = stream.read_to_end(&mut out);
        let _ = writer.join();
        read.map_err(|e| Error::git_io(label.as_str(), &e))?;
        stream.finish()?;
        Ok(out)
    }

    /// Starts `run` and hands back its output as it arrives. A run whose input is ids has them
    /// written by a thread of its own, which ends when everything is written or when Git has
    /// gone. For a run whose input is paths, use [`Repository::run`].
    pub(crate) fn stream(&self, run: Run<'_>) -> Result<GitStream> {
        let cmd = run.command(self)?;
        if run.stdin() != Stdin::Ids {
            return cmd.stream();
        }
        let label = cmd.label();
        let mut stream = cmd.stream()?;
        // The writer ends by itself (all written, or Git gone), so nothing waits for it.
        drop(feed(&mut stream, run.input(), &label)?);
        Ok(stream)
    }
}

/// The stdin of a history run that was started before its starts were known (see
/// [`Repository::stream_waiting_for_starts`]). Git reads the whole of it before it prints a
/// row, so the run waits until [`LaterStarts::send`] is called or this is dropped, which
/// closes the stdin with no id on it.
#[derive(Debug)]
pub(crate) struct LaterStarts {
    stdin: Option<std::process::ChildStdin>,
    label: String,
}

impl LaterStarts {
    /// Writes `ids` to the run's stdin, one per line as 40 hex digits, then closes it.
    pub(crate) fn send(mut self, ids: &[ObjectId]) -> Result<()> {
        let stdin = self
            .stdin
            .take()
            .ok_or_else(|| Error::malformed_output(self.label.as_str(), "no stdin"))?;
        // The writer ends by itself (all written, or Git gone), so nothing waits for it.
        drop(feed_stdin(stdin, hex_lines(ids), &self.label)?);
        Ok(())
    }
}

/// The command of the history run that waits for its starts.
fn history_waiting_command(repo: &Repository, with_head: bool) -> Result<GitCommand> {
    Ok(history(repo, with_head, true))
}

/// The history run, with `--stdin` when it has starts.
fn history(repo: &Repository, with_head: bool, with_starts: bool) -> GitCommand {
    let cmd = in_repository(repo)
        .env("GIT_FLUSH", "0")
        .arg("log")
        .args(DIFF_SAFE)
        .args(HISTORY);
    // The start ids go to stdin, never to the command line: thousands of stashes would not fit
    // in it. Git reads each line as a revision, and an id of 40 hex digits cannot be read as an
    // option. `--ignore-missing` comes before `--stdin`, because Git reads stdin where it meets
    // that option: an id whose object is gone (one bad line of a reflog) then costs only itself.
    let cmd = if with_starts {
        cmd.args(["--ignore-missing", "--stdin"]).piped_stdin()
    } else {
        cmd
    };
    let cmd = if with_head { cmd.arg("HEAD") } else { cmd };
    cmd.arg("--")
}

impl Repository {
    /// Starts the history run with `--stdin` before its starts are known: the same command line
    /// as [`Run::History`] with starts. Its output waits until the returned [`LaterStarts`]
    /// sends the ids or is dropped.
    pub(crate) fn stream_waiting_for_starts(
        &self,
        with_head: bool,
    ) -> Result<(GitStream, LaterStarts)> {
        let cmd = history_waiting_command(self, with_head)?;
        let label = cmd.label();
        let mut stream = cmd.stream()?;
        let stdin = stream.take_stdin();
        Ok((stream, LaterStarts { stdin, label }))
    }
}

/// Each id as 40 hex digits and a newline.
fn hex_lines(ids: &[ObjectId]) -> Vec<u8> {
    let mut input = Vec::with_capacity(ids.len() * 41);
    for id in ids {
        input.extend_from_slice(id.to_hex().as_str().as_bytes());
        input.push(b'\n');
    }
    input
}

/// Writes `input` to the stdin of `stream` from a thread of its own, then closes it, so that a
/// full output pipe can never stop the writing (and the reading never waits for it). A failed
/// write shows up as a short answer or a failing exit.
fn feed(
    stream: &mut GitStream,
    input: Vec<u8>,
    label: &str,
) -> Result<std::thread::JoinHandle<()>> {
    let stdin = stream
        .take_stdin()
        .ok_or_else(|| Error::malformed_output(label, "no stdin"))?;
    feed_stdin(stdin, input, label)
}

/// [`feed`] for a stdin already taken from its stream.
fn feed_stdin(
    mut stdin: std::process::ChildStdin,
    input: Vec<u8>,
    label: &str,
) -> Result<std::thread::JoinHandle<()>> {
    std::thread::Builder::new()
        .name("git-input".to_string())
        .spawn(move || {
            let _ = stdin.write_all(&input);
        })
        .map_err(|e| Error::git_io(label, &e))
}

#[cfg(test)]
mod hostile;
#[cfg(test)]
mod open_tests;
#[cfg(test)]
mod pinning;
#[cfg(test)]
mod silence_tests;
