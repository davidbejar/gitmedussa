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

/// The `git` subcommands that produce a diff, for [`Git::diff_command`](crate::Git::diff_command)
/// and [`Repository::diff_command`](crate::Repository::diff_command): the one way the product
/// starts them.
///
/// A repository's own files can name programs for `git` to run while it makes a diff:
/// `diff.external` (or `GIT_EXTERNAL_DIFF`, which the builder removes) replaces the whole diff
/// with another program's output, and a `.gitattributes` line such as `*.txt diff=driver` with
/// `diff.driver.command` or `diff.driver.textconv` set does the same per file. Opening someone's
/// repository must never run their programs, so every run of these subcommands starts with
/// `--no-ext-diff --no-textconv` right after the subcommand name. Both are command-line options,
/// so they beat every config and attribute setting. A caller must not add `--ext-diff` or
/// `--textconv` afterwards: the later option would win.
///
/// Working-tree diffs (`git diff` without commits) read the working files through the clean
/// filters of `.gitattributes` (`filter.<name>.clean`), which are programs too; those runs are
/// not built here yet and need their own protection when they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffSubcommand {
    /// `git diff`.
    Diff,
    /// `git diff-tree`.
    DiffTree,
    /// `git show`.
    Show,
    /// `git log`, for `-p` and other runs that print patches.
    Log,
}

impl DiffSubcommand {
    /// The name `git` knows it by.
    pub fn name(self) -> &'static str {
        match self {
            DiffSubcommand::Diff => "diff",
            DiffSubcommand::DiffTree => "diff-tree",
            DiffSubcommand::Show => "show",
            DiffSubcommand::Log => "log",
        }
    }

    /// `cmd` with the subcommand and the options that keep it from running other programs.
    pub(crate) fn apply(self, cmd: GitCommand) -> GitCommand {
        cmd.arg(self.name()).args(DIFF_SAFE_ARGS)
    }
}

/// Placed right after a diff subcommand; see [`DiffSubcommand`].
const DIFF_SAFE_ARGS: [&str; 3] = ["--no-ext-diff", "--no-textconv", "--submodule=short"];

/// Windows: start `git` without a console window (`CREATE_NO_WINDOW`), so none flashes up.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// One run of `git`, built up and then started with [`GitCommand::run`] or
/// [`GitCommand::stream`]. Made by [`Git::command`](crate::Git::command) or
/// [`Repository::command`](crate::Repository::command).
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
}

impl GitCommand {
    pub(crate) fn new(program: &Path) -> GitCommand {
        GitCommand {
            program: program.to_path_buf(),
            cwd: None,
            args: Vec::new(),
            env: Vec::new(),
            piped_stdin: false,
        }
    }

    /// Gives the run a piped stdin, which [`GitStream::take_stdin`] hands over, instead of
    /// nothing. Only for the long-lived readers inside the engine; every other run keeps
    /// "stdin from nothing" so `git` can never wait for input.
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

    /// The command in words for error messages: `git` and its subcommand, for example `git log`.
    pub fn label(&self) -> String {
        let mut args = self.args.iter();
        while let Some(arg) = args.next() {
            let text = arg.to_string_lossy();
            if text == "-c" || text == "-C" {
                args.next();
            } else if !text.starts_with('-') {
                return format!("git {text}");
            }
        }
        match self.args.first() {
            Some(first) => format!("git {}", first.to_string_lossy()),
            None => "git".to_string(),
        }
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
    pub fn stream(self) -> Result<GitStream> {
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
        let mut stream = git
            .command()
            .args(["hash-object", "--stdin"])
            .piped_stdin()
            .stream()
            .unwrap();
        let mut stdin = stream.take_stdin().expect("stdin was piped");
        stdin.write_all(b"hello\n").unwrap();
        drop(stdin);
        let mut out = String::new();
        stream.read_to_string(&mut out).unwrap();
        stream.finish().unwrap();
        assert_eq!(out.trim(), "ce013625030ba8dba906f756967f9e9ca394464a");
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
