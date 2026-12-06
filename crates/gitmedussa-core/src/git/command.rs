//! The one builder for every `git` run.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::error::{Error, Result};
use crate::git::stream::GitStream;

/// Global options put before the caller's arguments on every run. Command-line `-c` settings
/// override the system, user and repository config, so a repository cannot turn these back on.
///
/// - `--no-pager`: never start a pager (`core.pager`, `pager.<cmd>`, `GIT_PAGER`, `PAGER`).
/// - `core.quotePath=false`: paths with non-ASCII characters are printed as they are.
/// - `color.ui=false` and `color.{diff,branch,status,grep,showBranch}=false`: no colour codes,
///   even if the config says `always`. `color.ui` is only the default for the families, so each
///   family a read command follows is switched off too (`color.diff` covers `%C(auto)` in log
///   formats).
/// - `log.showSignature=false`: `git log` does not verify signatures, which would start the
///   program named by `gpg.program` (or `gpg.ssh.program`, `gpg.x509.program`).
/// - `log.mailmap=false`: names are printed as recorded; a caller that wants the mailmap asks for
///   it explicitly (`%aN`, `%aE`).
/// - `i18n.logOutputEncoding=UTF-8`: commit messages always come out as UTF-8.
/// - `core.fsmonitor=` (empty): no file-system monitor hook or daemon when the index is read.
///   Empty rather than `false`: before Git 2.36 the value is a hook path, and an empty one means
///   none in every version.
/// - `protocol.allow=never`: no transport by default, so nothing can reach the network or start
///   a remote helper or `core.sshCommand` (for example a lazy fetch in a partial clone). Only a
///   default: a repository's `protocol.<name>.allow` beats it, which is why `GIT_ALLOW_PROTOCOL`
///   is set as well (see the environment). Network commands, from milestone 2, need their own
///   builder.
const GLOBAL_ARGS: &[&str] = &[
    "--no-pager",
    "-c",
    "core.quotePath=false",
    "-c",
    "color.ui=false",
    "-c",
    "color.diff=false",
    "-c",
    "color.branch=false",
    "-c",
    "color.status=false",
    "-c",
    "color.grep=false",
    "-c",
    "color.showBranch=false",
    "-c",
    "log.showSignature=false",
    "-c",
    "log.mailmap=false",
    "-c",
    "i18n.logOutputEncoding=UTF-8",
    "-c",
    "core.fsmonitor=",
    "-c",
    "protocol.allow=never",
];

/// Environment set on every run, after every inherited `GIT_*` variable has been removed.
///
/// - `GIT_TERMINAL_PROMPT=0`: never ask for a user name or password on a terminal.
/// - `GIT_OPTIONAL_LOCKS=0`: read commands do not take locks to refresh the index in passing.
/// - `GIT_NO_LAZY_FETCH=1`: a partial clone does not fetch missing objects (Git 2.45 and newer;
///   older ones ignore it, and `GIT_ALLOW_PROTOCOL` stops the fetch there).
/// - `GIT_ALLOW_PROTOCOL=none`: the allowed transports are only those listed, and no transport
///   is called `none`. Unlike `-c protocol.allow=never`, which is only the default, it overrides
///   a repository's own `protocol.<name>.allow`, so a partial clone cannot fetch lazily on a Git
///   older than 2.45 either.
/// - `LC_ALL=C`: Git's messages are in English, so errors can be recognised; the output bytes
///   themselves do not depend on the locale. `LANGUAGE` is removed for the same reason.
const ENV: &[(&str, &str)] = &[
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GIT_OPTIONAL_LOCKS", "0"),
    ("GIT_NO_LAZY_FETCH", "1"),
    ("GIT_ALLOW_PROTOCOL", "none"),
    ("LC_ALL", "C"),
];

/// The `git` subcommands that print patches, for
/// [`Git::diff_command`](crate::Git::diff_command) and
/// [`Repository::diff_command`](crate::Repository::diff_command): the only way the product
/// starts them. A plain [`GitCommand`] for any of these, or for `diff-index`, `diff-files`,
/// `format-patch`, `blame`, `annotate`, `whatchanged`, `range-diff`, `reflog` or `stash` (which
/// have no safe builder yet, see below), is refused when it is started (see
/// [`GitCommand::stream`]), as is a safe one that adds an option listed below.
///
/// A repository's own files can name programs for `git` to run while it makes a diff:
/// `diff.external` (or `GIT_EXTERNAL_DIFF`, which the builder removes) replaces the whole diff
/// with another program's output, and a `.gitattributes` line such as `*.txt diff=driver` with
/// `diff.driver.command` or `diff.driver.textconv` set does the same per file. Opening someone's
/// repository must never run their programs, so every run of these subcommands starts with
/// `--no-ext-diff --no-textconv --submodule=short` right after the subcommand name. All three
/// are command-line options, so they beat every config and attribute setting.
///
/// `--submodule=short` is needed because of submodules: with `diff.submodule=diff` (or
/// `--submodule=diff`) Git shows a changed submodule by running a child `git diff` inside it,
/// which reads the *submodule's own* config and does not inherit `--no-ext-diff`, so a
/// `diff.external` there would run. `short` only prints the two commit ids.
///
/// A caller must not add `--ext-diff`, `--textconv` or `--submodule` (any value) afterwards: a
/// later option would win. Starting such a run fails with an error (also for the option written
/// as an abbreviation Git would accept, such as `--ext-d`; a bare `--text` is another option and
/// is allowed). Arguments after `--` are paths and are not examined. Setting `GIT_EXTERNAL_DIFF`
/// with [`GitCommand::env`] is refused as well.
///
/// # What the builder does not cover
///
/// - **Runs that read working files.** `diff` with no revision, `diff-files`, `diff-index`
///   against the work tree and `blame` without a revision read the working files through the
///   clean filters of `.gitattributes` (`filter.<name>.clean`), which are programs too, and the
///   three safe options do not stop them. Only runs that compare objects (`show`, `diff-tree`,
///   `log`) have a builder; `diff`, which compares the work tree when given fewer than two
///   revisions (and any files with `--no-index`), has none and is refused. `status` and
///   `ls-files` have their own builder,
///   [`Repository::work_tree_command`](crate::Repository::work_tree_command), which switches
///   every filter off, and are refused otherwise. Working-tree diffs are made by gitMedussa
///   itself from the index blob and the file on disk (`crate::work_tree`).
/// - **Subcommands without a builder.** `diff`, `diff-index`, `diff-files`, `format-patch`,
///   `blame`, `annotate`, `whatchanged`, `range-diff`, `reflog` and `stash` are refused. A later
///   package that needs one (stashes are read through `log -g` instead; `blame` runs textconv
///   by default and the safe options do stop it; `range-diff` ignores `--no-textconv`) adds it
///   to this enum after a real-`git` test proves it safe.
///
/// # Notes for callers
///
/// - Put `--` before any file path: a path that looks like an option or a revision must not be
///   read as one.
/// - Signature display (`--show-signature`, the `%G?` family of format codes) would start the
///   program named by `gpg.program`. It is held off only by the global `log.showSignature=false`
///   in every run (see the global options); do not ask for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffSubcommand {
    /// `git diff-tree`.
    DiffTree,
    /// `git show`.
    Show,
    /// `git log`: the history walk and `-p` runs.
    Log,
}

impl DiffSubcommand {
    /// The name `git` knows it by.
    pub fn name(self) -> &'static str {
        match self {
            DiffSubcommand::DiffTree => "diff-tree",
            DiffSubcommand::Show => "show",
            DiffSubcommand::Log => "log",
        }
    }

    /// `cmd` (which must have no subcommand yet) with the subcommand and the options that keep it
    /// from running other programs, marked as safe.
    pub(crate) fn apply(self, cmd: GitCommand) -> GitCommand {
        let mut cmd = cmd.arg(self.name()).args(DIFF_SAFE_ARGS);
        cmd.diff_safe = true;
        cmd
    }
}

/// Placed right after a diff subcommand; see [`DiffSubcommand`].
const DIFF_SAFE_ARGS: [&str; 3] = ["--no-ext-diff", "--no-textconv", "--submodule=short"];

/// Subcommands that can print a patch and so run an external diff or a textconv filter. A plain
/// run of any of them is refused.
const PATCH_SUBCOMMANDS: &[&str] = &[
    "diff",
    "diff-tree",
    "diff-index",
    "diff-files",
    "show",
    "log",
    "whatchanged",
    "format-patch",
    "range-diff",
    "blame",
    "annotate",
    "reflog",
    "stash",
];

/// Subcommands that read working files and so can run a repository's clean filters (and, for
/// `status`, look inside submodules). A plain run of any of them is refused; see
/// [`WorkTreeSubcommand`](crate::WorkTreeSubcommand).
pub(crate) const WORK_TREE_SUBCOMMANDS: &[&str] = &["status", "ls-files"];

/// The subcommands the product runs without a builder of their own, each checked by
/// `check_plain_options`. With the patch subcommands that have a builder (`diff-tree`, `show`,
/// `log`, see [`DiffSubcommand`]) and the working-tree ones (`status`, `ls-files`, see
/// [`WorkTreeSubcommand`](crate::WorkTreeSubcommand)), and `git --version`, they are the only
/// runs the engine starts. All are built into Git: an alias of the same name is never used, and
/// no `git-<name>` program is looked for.
const ALLOWED_SUBCOMMANDS: &[&str] = &[
    "rev-parse",
    "for-each-ref",
    "cat-file",
    "check-attr",
    "config",
    "remote",
];

/// Every allowed run, in words for the refusal.
const ALLOWED_LIST: &str = "`--version`, `rev-parse`, `for-each-ref`, `cat-file`, \
                            `check-attr`, `config`, `remote`, `status`, `ls-files`, `diff-tree`, \
                            `show` and `log`";

/// The `config` actions that read; a `config` run must have one (spelled out in full).
const CONFIG_READ_ACTIONS: &[&str] = &[
    "--get",
    "--get-all",
    "--get-regexp",
    "--get-urlmatch",
    "--list",
    "-l",
];

/// Git's global options that take their value as the next argument (the others take it attached
/// with `=`, or none). Checked against `handle_options` in Git's `git.c`: `-c`, `-C`,
/// `--git-dir`, `--work-tree`, `--namespace`, `--config-env`, `--attr-source` and
/// `--shallow-file` accept a separate value; `--exec-path` and `--list-cmds` only an attached
/// one; `--literal-pathspecs`, `--no-optional-locks`, `--bare` and the rest are flags.
const GLOBAL_OPTIONS_WITH_VALUE: &[&str] = &[
    "-c",
    "-C",
    "--git-dir",
    "--work-tree",
    "--namespace",
    "--super-prefix",
    "--config-env",
    "--attr-source",
    "--shallow-file",
];

/// Windows: start `git` without a console window (`CREATE_NO_WINDOW`), so none flashes up.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// One run of `git`, built up and then started with [`GitCommand::run`] or
/// [`GitCommand::stream`]. Made by [`Git::command`](crate::Git::command) or
/// [`Repository::command`](crate::Repository::command).
///
/// **Only the runs the product needs start.** `git --version`, and the subcommands
/// `rev-parse`, `for-each-ref`, `cat-file`, `check-attr`, `config` and `remote` (plain),
/// `diff-tree`, `show` and `log` (through [`Repository::diff_command`](crate::Repository::diff_command)),
/// `status` and `ls-files` (through
/// [`Repository::work_tree_command`](crate::Repository::work_tree_command)). Every other
/// subcommand, an alias, a run with no subcommand, a caller's global option before the
/// subcommand (only the builders set `--git-dir`, `--work-tree` and `--literal-pathspecs`) and a
/// caller's `GIT_EXEC_PATH` are refused with [`Error::GitIo`] before anything starts. Each
/// allowed subcommand is built into Git, so neither an alias nor a `git-<name>` program can
/// stand in for it. The allowed ones are checked further: `cat-file` without `--filters` or
/// `--textconv` (any prefix), `config` only with a read action and never `--edit`, `remote`
/// only alone or with `-v`, `for-each-ref` without a `%(signature)` format, `log` and `show`
/// without `--show-signature` or a `%G` format.
///
/// Every run gets, whatever the caller adds:
///
/// - the absolute program path found at start-up (no PATH search per run, so a `git` in the
///   working folder or the repository is never picked up);
/// - stdin from nothing, so `git` can never wait for input (the one exception is the long-lived
///   object reader of [`ObjectReader`](crate::ObjectReader), which pipes it: the engine's own
///   `piped_stdin`, not available to callers);
/// - every inherited `GIT_*` variable removed (`GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE`,
///   `GIT_CONFIG_PARAMETERS`, `GIT_EXEC_PATH`, `GIT_PAGER`, `GIT_SSH_COMMAND`, `GIT_TRACE*`, Git
///   for Windows' `GIT_REDIRECT_STDOUT`, ...), so the parent's environment cannot redirect or
///   reconfigure us; then the variables listed under "Environment" below;
/// - the global options listed under "Options" below, before the caller's arguments;
/// - on Windows, no console window; on all systems, its own process group (macOS) or job object
///   (Windows), so that stopping it also stops anything it started.
///
/// Options: `--no-pager`, `-c core.quotePath=false`, `-c color.ui=false` and the same for
/// `color.diff`, `color.branch`, `color.status`, `color.grep`, `color.showBranch`,
/// `-c log.showSignature=false`, `-c log.mailmap=false`, `-c i18n.logOutputEncoding=UTF-8`,
/// `-c core.fsmonitor=`, `-c protocol.allow=never`.
///
/// Environment: `GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0`, `GIT_NO_LAZY_FETCH=1`,
/// `GIT_ALLOW_PROTOCOL=none`, `LC_ALL=C`; `LANGUAGE` removed.
///
/// The user's own system and global config still apply (`safe.directory`, `core.commitGraph`,
/// replace refs and so on): gitMedussa shows the repository as the user's Git sees it.
#[derive(Clone, Debug)]
pub struct GitCommand {
    program: PathBuf,
    cwd: Option<PathBuf>,
    args: Vec<OsString>,
    env: Vec<(OsString, OsString)>,
    piped_stdin: bool,
    diff_safe: bool,
    /// Built by [`WorkTreeSubcommand`](crate::WorkTreeSubcommand): may read working files.
    work_tree_safe: bool,
    /// The builder's own environment, set after the caller's (the filter overrides of a
    /// working-tree run).
    safe_env: Vec<(OsString, OsString)>,
    /// How many of the arguments right after the subcommand are the working-tree builder's own.
    own_args: usize,
    /// How many of the first arguments are global options a builder set itself (`--git-dir`,
    /// `--work-tree`, `--literal-pathspecs`); a caller's own global options are refused.
    own_globals: usize,
}

impl GitCommand {
    pub(crate) fn new(program: &Path) -> GitCommand {
        GitCommand {
            program: program.to_path_buf(),
            cwd: None,
            args: Vec::new(),
            env: Vec::new(),
            piped_stdin: false,
            diff_safe: false,
            work_tree_safe: false,
            safe_env: Vec::new(),
            own_args: 0,
            own_globals: 0,
        }
    }

    /// Adds a global option set by one of the engine's builders, before any other argument.
    pub(crate) fn global_arg(mut self, arg: impl Into<OsString>) -> GitCommand {
        debug_assert_eq!(
            self.args.len(),
            self.own_globals,
            "global options come first"
        );
        self.args.push(arg.into());
        self.own_globals += 1;
        self
    }

    /// Marks `self` (whose last arguments are the subcommand and then `own_args` options of the
    /// builder) as built by the working-tree builder, and gives it the builder's own
    /// environment, which is set after the caller's. See
    /// [`WorkTreeSubcommand`](crate::WorkTreeSubcommand).
    pub(crate) fn work_tree_safe(
        mut self,
        own_args: usize,
        env: Vec<(OsString, OsString)>,
    ) -> GitCommand {
        self.work_tree_safe = true;
        self.own_args = own_args;
        self.safe_env = env;
        self
    }

    /// Gives the run a piped stdin, which [`GitStream::take_stdin`] hands over, instead of
    /// nothing. Only for the long-lived readers inside the engine and for `check-attr --stdin`,
    /// whose input a thread of its own writes and closes; every other run keeps "stdin from
    /// nothing" so `git` can never wait for input.
    pub(crate) fn piped_stdin(mut self) -> GitCommand {
        self.piped_stdin = true;
        self
    }

    pub(crate) fn current_dir(mut self, dir: &Path) -> GitCommand {
        self.cwd = Some(dir.to_path_buf());
        self
    }

    /// Adds one argument.
    pub fn arg(mut self, arg: impl AsRef<OsStr>) -> GitCommand {
        self.args.push(arg.as_ref().to_os_string());
        self
    }

    /// Adds several arguments.
    pub fn args<I, S>(mut self, args: I) -> GitCommand
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.args
            .extend(args.into_iter().map(|a| a.as_ref().to_os_string()));
        self
    }

    /// Sets an environment variable for this run, on top of the safe environment (for example
    /// `GIT_FLUSH=0` for a long streamed walk). Use with care: it can undo a protection.
    pub fn env(mut self, key: impl AsRef<OsStr>, value: impl AsRef<OsStr>) -> GitCommand {
        self.env
            .push((key.as_ref().to_os_string(), value.as_ref().to_os_string()));
        self
    }

    /// Every argument Git gets, in order: the fixed global options, then the run's own.
    pub(crate) fn argv(&self) -> Vec<OsString> {
        GLOBAL_ARGS
            .iter()
            .map(OsString::from)
            .chain(self.args.iter().cloned())
            .collect()
    }

    /// Every variable the engine sets, in the order it sets them (on top of the inherited
    /// environment, from which some are removed: see [`GitCommand::stream`]).
    pub(crate) fn engine_env(&self) -> Vec<(OsString, OsString)> {
        ENV.iter()
            .map(|(k, v)| (OsString::from(k), OsString::from(v)))
            .chain(self.env.iter().cloned())
            .chain(self.safe_env.iter().cloned())
            .collect()
    }

    /// The folder the run starts in, if set.
    pub(crate) fn cwd(&self) -> Option<&Path> {
        self.cwd.as_deref()
    }

    /// Whether the run's stdin is a pipe.
    pub(crate) fn has_piped_stdin(&self) -> bool {
        self.piped_stdin
    }

    /// The position of the subcommand among the arguments: the first one that is not an option,
    /// skipping the values of `-c`, `-C` and the global options that take one.
    fn subcommand_index(&self) -> Option<usize> {
        let mut i = 0;
        while i < self.args.len() {
            let text = self.args[i].to_string_lossy();
            if GLOBAL_OPTIONS_WITH_VALUE.contains(&text.as_ref()) {
                i += 2;
            } else if text.starts_with('-') {
                i += 1;
            } else {
                return Some(i);
            }
        }
        None
    }

    /// The command in words for error messages: `git` and its subcommand, for example `git log`.
    pub fn label(&self) -> String {
        match self.subcommand_index() {
            Some(i) => format!("git {}", self.args[i].to_string_lossy()),
            None => match self.args.first() {
                Some(first) => format!("git {}", first.to_string_lossy()),
                None => "git".to_string(),
            },
        }
    }

    /// The allow-list: refuses every run but `--version` and the subcommands the product needs,
    /// each with its own checks, and a caller's global options or `GIT_EXEC_PATH`. See
    /// [`ALLOWED_SUBCOMMANDS`].
    fn check_safety(&self) -> Result<()> {
        let refuse = |detail: String| Error::GitIo {
            command: self.label(),
            detail,
        };
        if let Some((key, _)) = self
            .env
            .iter()
            .find(|(key, _)| key.to_string_lossy().eq_ignore_ascii_case("GIT_EXEC_PATH"))
        {
            return Err(refuse(format!(
                "the variable `{}` would let Git run programs from another folder",
                key.to_string_lossy()
            )));
        }
        let Some(at) = self.subcommand_index() else {
            if self.own_globals == 0 && self.args.len() == 1 && self.args[0] == "--version" {
                return Ok(());
            }
            return Err(refuse(
                "gitMedussa runs `git` only with a subcommand it needs, or `--version`".to_string(),
            ));
        };
        let name = self.args[at].to_string_lossy();
        if WORK_TREE_SUBCOMMANDS.contains(&name.as_ref()) {
            self.check_work_tree_safety(at, &name)?;
        } else if PATCH_SUBCOMMANDS.contains(&name.as_ref()) {
            self.check_patch_safety(at, &name)?;
        } else if ALLOWED_SUBCOMMANDS.contains(&name.as_ref()) {
            self.check_plain_options(at, &name)?;
        } else {
            return Err(refuse(format!(
                "gitMedussa does not run `{name}`; it runs only {}",
                ALLOWED_LIST
            )));
        }
        if at != self.own_globals {
            return Err(refuse(format!(
                "the option `{}` before the subcommand is set only by gitMedussa's own builders",
                self.args[self.own_globals].to_string_lossy()
            )));
        }
        Ok(())
    }

    /// The checks of the allowed subcommands that have no builder of their own.
    fn check_plain_options(&self, at: usize, name: &str) -> Result<()> {
        let refuse = |detail: String| Error::GitIo {
            command: self.label(),
            detail,
        };
        let args: Vec<String> = self.args[at + 1..]
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .take_while(|a| a != "--")
            .collect();
        let found = |test: &dyn Fn(&str) -> bool| args.iter().find(|a| test(a)).cloned();
        let bad = match name {
            "cat-file" => found(&|a| runs_cat_file_programs(a)),
            "for-each-ref" => found(&|a| a.contains("%(signature")),
            "config" => found(&|a| opens_config_editor(a)).or_else(|| {
                let reads = args
                    .iter()
                    .any(|a| CONFIG_READ_ACTIONS.contains(&a.as_str()));
                (!reads).then(|| "(no read action)".to_string())
            }),
            "remote" => match args.as_slice() {
                [] => None,
                [only] if only == "-v" || only == "--verbose" => None,
                [first, ..] => Some(first.clone()),
            },
            _ => None,
        };
        match bad {
            None => Ok(()),
            Some(arg) => Err(refuse(format!(
                "gitMedussa runs `{name}` only to read, without programs or writes; `{arg}` \
                 is refused"
            ))),
        }
    }

    /// Refuses a run of a patch-printing subcommand that was not built by the safe builder, and a
    /// safe one that adds an option which undoes it. See [`DiffSubcommand`].
    fn check_patch_safety(&self, at: usize, name: &str) -> Result<()> {
        let refuse = |detail: String| Error::GitIo {
            command: self.label(),
            detail,
        };
        if !self.diff_safe {
            return Err(refuse(format!(
                "gitMedussa runs `{name}` only through `diff_command`, which keeps a repository's \
                 config from starting an external diff or textconv program"
            )));
        }
        // The builder's own options sit right after the subcommand; the caller's come after them.
        let own = (at + 1 + DIFF_SAFE_ARGS.len()).min(self.args.len());
        for arg in self.args[own..].iter().map(|a| a.to_string_lossy()) {
            if arg == "--" {
                break;
            }
            if undoes_safe_diff_options(&arg) {
                return Err(refuse(format!(
                    "the option `{arg}` would undo the safe options of `diff_command`"
                )));
            }
            if checks_signatures(&arg) {
                return Err(refuse(format!(
                    "the option `{arg}` would check signatures, which starts `gpg.program`"
                )));
            }
        }
        if let Some((key, _)) = self.env.iter().find(|(key, _)| {
            key.to_string_lossy()
                .eq_ignore_ascii_case("GIT_EXTERNAL_DIFF")
        }) {
            return Err(refuse(format!(
                "the variable `{}` would undo the safe options of `diff_command`",
                key.to_string_lossy()
            )));
        }
        Ok(())
    }

    /// Refuses a run of a working-tree subcommand that was not built by the working-tree
    /// builder, and a built one that adds an option or a variable which undoes it. See
    /// [`WorkTreeSubcommand`](crate::WorkTreeSubcommand).
    fn check_work_tree_safety(&self, at: usize, name: &str) -> Result<()> {
        let refuse = |detail: String| Error::GitIo {
            command: self.label(),
            detail,
        };
        if !self.work_tree_safe {
            return Err(refuse(format!(
                "gitMedussa runs `{name}` only through `work_tree_command`, which keeps a \
                 repository's config from starting a filter program"
            )));
        }
        let own = (at + 1 + self.own_args).min(self.args.len());
        for arg in self.args[own..].iter().map(|a| a.to_string_lossy()) {
            if arg == "--" {
                break;
            }
            if undoes_work_tree_options(&arg) {
                return Err(refuse(format!(
                    "the option `{arg}` would undo the safe options of `work_tree_command`"
                )));
            }
        }
        if let Some((key, _)) = self.env.iter().find(|(key, _)| {
            key.to_str()
                .and_then(|k| k.as_bytes().get(..10))
                .is_some_and(|head| head.eq_ignore_ascii_case(b"GIT_CONFIG"))
        }) {
            return Err(refuse(format!(
                "the variable `{}` would undo the safe environment of `work_tree_command`",
                key.to_string_lossy()
            )));
        }
        Ok(())
    }

    /// Runs `git` to the end and returns its stdout. For small outputs (a version, `rev-parse`,
    /// a ref list). A non-zero exit is [`Error::GitFailed`] with a short excerpt of stderr; a
    /// program that cannot be found is [`Error::GitNotFound`]; any other failure to start or read
    /// is [`Error::GitIo`].
    pub fn run(self) -> Result<Vec<u8>> {
        let mut stream = self.stream()?;
        let mut out = Vec::new();
        if let Err(e) = std::io::Read::read_to_end(&mut stream, &mut out) {
            return Err(Error::git_io(stream.label(), &e));
        }
        stream.finish()?;
        Ok(out)
    }

    /// Starts `git` and hands back a [`GitStream`] to read its stdout as it arrives. See
    /// [`GitStream`] for reading, finishing and stopping it.
    ///
    /// A run outside the allow-list (see [`GitCommand`]) is refused with [`Error::GitIo`],
    /// without starting anything, and so is a run of a subcommand that can print patches
    /// (`show`, `log`, ...) not built by
    /// [`Repository::diff_command`](crate::Repository::diff_command) or
    /// [`Git::diff_command`](crate::Git::diff_command) (see [`DiffSubcommand`]). The check is
    /// made here, and in [`GitCommand::run`], which goes through it, in release builds too.
    pub fn stream(self) -> Result<GitStream> {
        self.check_safety()?;
        let label = self.label();
        let mut cmd = Command::new(&self.program);
        for (key, _) in std::env::vars_os() {
            if is_git_variable(&key) {
                cmd.env_remove(key);
            }
        }
        cmd.env_remove("LANGUAGE");
        cmd.envs(ENV.iter().copied());
        cmd.envs(self.env.iter().map(|(k, v)| (k, v)));
        cmd.envs(self.safe_env.iter().map(|(k, v)| (k, v)));
        if let Some(dir) = &self.cwd {
            cmd.current_dir(dir);
        }
        cmd.args(GLOBAL_ARGS)
            .args(&self.args)
            .stdin(if self.piped_stdin {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        GitStream::spawn(cmd, label).map_err(|(label, e)| {
            if e.kind() == std::io::ErrorKind::NotFound && !self.program.is_file() {
                Error::GitNotFound
            } else {
                Error::git_io(label, &e)
            }
        })
    }
}

/// `GIT_*`, in any case (Windows variable names are case-insensitive).
/// Compares bytes, not text, so a name with non-ASCII letters cannot panic.
fn is_git_variable(name: &OsStr) -> bool {
    name.to_str()
        .and_then(|n| n.as_bytes().get(..4))
        .is_some_and(|head| head.eq_ignore_ascii_case(b"GIT_"))
}

/// An option, as written by a caller, that would let a patch-printing run start an external
/// program again: `--ext-diff`, `--textconv` or `--submodule[=...]`, or an abbreviation of one
/// (Git accepts unambiguous prefixes). Too short to be an abbreviation, or `--text` (a different
/// option, which Git matches exactly): not.
fn undoes_safe_diff_options(arg: &str) -> bool {
    let name = arg.split('=').next().unwrap_or(arg);
    if !name.starts_with("--") || name.len() < 5 || name == "--text" {
        return false;
    }
    "--ext-diff".starts_with(name)
        || "--textconv".starts_with(name)
        || "--submodule".starts_with(name)
        || name.starts_with("--submodule")
}

/// A `cat-file` option that runs a filter or textconv program on the blob it prints:
/// `--filters` or `--textconv`, or any prefix from `--f` and `--t` on. Git accepts a prefix that
/// is unique among the long options and fails on an ambiguous one, so every prefix that could
/// resolve to either is refused (`--t` resolves to `--textconv`, for example).
fn runs_cat_file_programs(arg: &str) -> bool {
    let name = arg.split('=').next().unwrap_or(arg);
    name.len() >= 3 && ("--filters".starts_with(name) || "--textconv".starts_with(name))
}

/// A `config` option or word that opens an editor: `-e`, a short-option group holding `e`, a
/// prefix of `--edit` from `--ed` on, or the word `edit` (Git 2.46 and newer).
fn opens_config_editor(arg: &str) -> bool {
    let name = arg.split('=').next().unwrap_or(arg);
    let short_group = !name.starts_with("--") && name.starts_with('-') && name.contains('e');
    short_group || (name.len() >= 4 && "--edit".starts_with(name)) || name == "edit"
}

/// A `log` or `show` option that checks signatures, which starts `gpg.program`:
/// `--show-signature` (from `--show-s` on) or a format with a `%G` placeholder.
fn checks_signatures(arg: &str) -> bool {
    let name = arg.split('=').next().unwrap_or(arg);
    (name.len() >= 8 && "--show-signature".starts_with(name)) || arg.contains("%G")
}

/// An option, as written by a caller, that would let a working-tree run look inside submodules
/// again: `--ignore-submodules[=...]`, its negation `--no-ignore-submodules` (which resets it to
/// `none`), or `--recurse-submodules[=...]`, or an abbreviation Git would accept (`--ignore-` is
/// already unique among `status` options: `--ignored` has no dash). `--no-ig` is refused from
/// there on, which also refuses the harmless `--no-ignored`. `--no-recurse-submodules` is the
/// default and is refused only because it shares the prefix. The builder's other protections
/// are global options before the subcommand (`--literal-pathspecs`) and the environment, which
/// no option after the subcommand can reset.
fn undoes_work_tree_options(arg: &str) -> bool {
    let name = arg.split('=').next().unwrap_or(arg);
    let abbreviates = |full: &str, shortest: usize| {
        name.len() >= shortest && (full.starts_with(name) || name.starts_with(full))
    };
    abbreviates("--ignore-submodules", "--ignore-".len())
        || abbreviates("--no-ignore-submodules", "--no-ig".len())
        || abbreviates("--recurse-submodules", "--rec".len())
        || abbreviates("--no-recurse-submodules", "--no-rec".len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn cmd(args: &[&str]) -> GitCommand {
        GitCommand::new(Path::new("git")).args(args)
    }

    #[test]
    fn the_label_is_the_subcommand() {
        assert_eq!(cmd(&["log", "--date-order"]).label(), "git log");
        assert_eq!(cmd(&["--version"]).label(), "git --version");
        assert_eq!(
            cmd(&["-c", "a.b=c", "-C", "dir", "rev-parse"]).label(),
            "git rev-parse"
        );
        assert_eq!(cmd(&[]).label(), "git");
    }

    #[test]
    fn git_variables_are_recognised_in_any_case() {
        assert!(is_git_variable(OsStr::new("GIT_DIR")));
        assert!(is_git_variable(OsStr::new("git_dir")));
        assert!(!is_git_variable(OsStr::new("GITHUB_TOKEN")));
        assert!(!is_git_variable(OsStr::new("PATH")));
    }

    #[test]
    fn a_variable_name_with_non_ascii_letters_is_not_a_crash() {
        // Byte 4 falls inside a two-byte letter: slicing the name as text there would panic,
        // and a panic aborts the app.
        assert!(!is_git_variable(OsStr::new("GIT\u{e9}X")));
        assert!(!is_git_variable(OsStr::new("a\u{c4}\u{d6}")));
        assert!(is_git_variable(OsStr::new("GIT_\u{e9}")));
    }

    #[test]
    fn a_run_can_have_a_piped_stdin() {
        let git = crate::Git::start(None).expect("tests need git on PATH");
        let dir = std::env::temp_dir().join(format!("gitmedussa-stdin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::git::fixture_git(&dir, &["init", "-q"]);
        let mut stream = git
            .command()
            .current_dir(&dir)
            .args(["cat-file", "--batch-check"])
            .piped_stdin()
            .stream()
            .unwrap();
        let mut stdin = stream.take_stdin().expect("stdin was piped");
        stdin
            .write_all(b"ce013625030ba8dba906f756967f9e9ca394464a\n")
            .unwrap();
        drop(stdin);
        let mut out = String::new();
        stream.read_to_string(&mut out).unwrap();
        stream.finish().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(
            out.trim(),
            "ce013625030ba8dba906f756967f9e9ca394464a missing"
        );
    }

    #[test]
    fn a_run_without_a_piped_stdin_has_none() {
        let git = crate::Git::start(None).expect("tests need git on PATH");
        let mut stream = git.command().arg("--version").stream().unwrap();
        assert!(stream.take_stdin().is_none());
        std::io::copy(&mut stream, &mut std::io::sink()).unwrap();
        stream.finish().unwrap();
    }
}
