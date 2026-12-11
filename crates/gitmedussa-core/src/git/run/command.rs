//! Starting one `git` run: the program, the fixed global options and environment, and the
//! process handling. Only the typed runs (the parent module) can build a [`GitCommand`]; every
//! method here is visible to that module alone.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::error::{Error, Result};
use crate::git::silence::Policy;
use crate::git::stream::GitStream;

/// Global options put before the run's own arguments on every run. Command-line `-c` settings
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
/// - `log.mailmap=false`: names are printed as recorded.
/// - `i18n.logOutputEncoding=UTF-8`: commit messages always come out as UTF-8.
/// - `core.fsmonitor=` (empty): no file-system monitor hook or daemon when the index is read.
///   Empty rather than `false`: before Git 2.36 the value is a hook path, and an empty one means
///   none in every version.
/// - `protocol.allow=never`: no transport by default, so nothing can reach the network or start
///   a remote helper or `core.sshCommand` (for example a lazy fetch in a partial clone). Only a
///   default: a repository's `protocol.<name>.allow` beats it, which is why `GIT_ALLOW_PROTOCOL`
///   is set as well (see [`ENV`]).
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

/// Environment set on every run, after the inherited variables in [`is_scrubbed`] have been
/// removed. A typed run may add its own fixed variables after these (see the parent module).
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

/// Inherited variables removed besides every `GIT_*` one: they name a program Git could start
/// (a pager, an editor, a password prompt) or change the language of its messages.
const SCRUBBED: &[&str] = &["LANGUAGE", "PAGER", "EDITOR", "VISUAL", "SSH_ASKPASS"];

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// One run of `git`, built by a typed run and then started with [`GitCommand::run`] or
/// [`GitCommand::stream`].
///
/// Every run gets:
///
/// - the absolute program path found at start-up (no PATH search per run, so a `git` in the
///   working folder or the repository is never picked up);
/// - stdin from nothing, so `git` can never wait for input, unless the typed run pipes it for
///   input the engine writes itself;
/// - the process environment without the variables in [`is_scrubbed`], then [`ENV`], then the
///   typed run's own fixed variables;
/// - [`GLOBAL_ARGS`] before the run's own arguments;
/// - on Windows, no console window; on all systems, its own process group (macOS) or job object
///   (Windows), so that stopping it also stops anything it started.
///
/// The user's own system and global config still apply (`safe.directory`, `core.commitGraph`,
/// replace refs and so on): gitMedussa shows the repository as the user's Git sees it.
#[derive(Clone, Debug)]
pub(super) struct GitCommand {
    program: PathBuf,
    cwd: Option<PathBuf>,
    args: Vec<OsString>,
    env: Vec<(OsString, OsString)>,
    piped_stdin: bool,
    /// What the run is watched under; `None` only for a command built by a test.
    policy: Option<Policy>,
}

impl GitCommand {
    pub(super) fn new(program: &Path) -> GitCommand {
        GitCommand {
            program: program.to_path_buf(),
            cwd: None,
            args: Vec::new(),
            env: Vec::new(),
            piped_stdin: false,
            policy: None,
        }
    }

    /// Watches the run for silence (see `silence.rs`) under `policy`. Every typed run does.
    pub(super) fn watched(mut self, policy: &Policy) -> GitCommand {
        self.policy = Some(policy.clone());
        self
    }

    /// Whether the run is watched for silence.
    #[cfg(test)]
    pub(super) fn is_watched(&self) -> bool {
        self.policy.is_some()
    }

    /// Gives the run a piped stdin, which [`GitStream::take_stdin`] hands over, instead of
    /// nothing.
    pub(super) fn piped_stdin(mut self) -> GitCommand {
        self.piped_stdin = true;
        self
    }

    pub(super) fn current_dir(mut self, dir: &Path) -> GitCommand {
        self.cwd = Some(dir.to_path_buf());
        self
    }

    /// Adds one argument.
    pub(super) fn arg(mut self, arg: impl AsRef<OsStr>) -> GitCommand {
        self.args.push(arg.as_ref().to_os_string());
        self
    }

    /// Adds several arguments.
    pub(super) fn args<I, S>(mut self, args: I) -> GitCommand
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.args
            .extend(args.into_iter().map(|a| a.as_ref().to_os_string()));
        self
    }

    /// Sets one of the typed run's own environment variables, after [`ENV`].
    pub(super) fn env(mut self, key: impl AsRef<OsStr>, value: impl AsRef<OsStr>) -> GitCommand {
        self.env
            .push((key.as_ref().to_os_string(), value.as_ref().to_os_string()));
        self
    }

    /// Every argument Git gets, in order: the fixed global options, then the run's own.
    pub(super) fn argv(&self) -> Vec<OsString> {
        GLOBAL_ARGS
            .iter()
            .map(OsString::from)
            .chain(self.args.iter().cloned())
            .collect()
    }

    /// Every variable the engine sets, in the order it sets them, on top of the inherited
    /// environment without the variables in [`is_scrubbed`].
    pub(super) fn engine_env(&self) -> Vec<(OsString, OsString)> {
        ENV.iter()
            .map(|(k, v)| (OsString::from(k), OsString::from(v)))
            .chain(self.env.iter().cloned())
            .collect()
    }

    /// The folder the run starts in, if set.
    #[cfg(test)]
    pub(super) fn cwd(&self) -> Option<&Path> {
        self.cwd.as_deref()
    }

    /// Whether the run's stdin is a pipe.
    #[cfg(test)]
    pub(super) fn has_piped_stdin(&self) -> bool {
        self.piped_stdin
    }

    /// The command in words for error messages: `git` and its subcommand (the first argument
    /// that is not an option or the value of `-c` or `-C`), for example `git log`; `git
    /// --version` for the version check.
    pub(super) fn label(&self) -> String {
        let mut args = self.args.iter();
        let mut subcommand = None;
        while let Some(arg) = args.next() {
            let text = arg.to_string_lossy();
            if text == "-c" || text == "-C" {
                args.next(); // the value, which is no subcommand
            } else if !text.starts_with('-') {
                subcommand = Some(text.into_owned());
                break;
            }
        }
        match subcommand.or_else(|| self.args.first().map(|a| a.to_string_lossy().into_owned())) {
            Some(word) => format!("git {word}"),
            None => "git".to_string(),
        }
    }

    /// Runs `git` to the end and returns its stdout. For small outputs (a version, `rev-parse`,
    /// a ref list). A non-zero exit is [`Error::GitFailed`] with a short excerpt of stderr; a
    /// program that cannot be found is [`Error::GitNotFound`]; any other failure to start or read
    /// is [`Error::GitIo`].
    pub(super) fn run(self) -> Result<Vec<u8>> {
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
    pub(super) fn stream(self) -> Result<GitStream> {
        let label = self.label();
        let mut cmd = Command::new(&self.program);
        for (key, _) in std::env::vars_os() {
            if is_scrubbed(&key) {
                cmd.env_remove(key);
            }
        }
        cmd.envs(self.engine_env());
        if let Some(dir) = &self.cwd {
            cmd.current_dir(dir);
        }
        cmd.args(self.argv())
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
        GitStream::spawn(cmd, label, self.policy.as_ref()).map_err(|(label, e)| {
            if e.kind() == std::io::ErrorKind::NotFound && !self.program.is_file() {
                Error::GitNotFound
            } else {
                Error::git_io(label, &e)
            }
        })
    }
}

/// Whether an inherited variable is removed before a run: every `GIT_*` variable (`GIT_DIR`,
/// `GIT_WORK_TREE`, `GIT_INDEX_FILE`, `GIT_OBJECT_DIRECTORY`,
/// `GIT_ALTERNATE_OBJECT_DIRECTORIES`, `GIT_CONFIG*`, `GIT_EXEC_PATH`, `GIT_EXTERNAL_DIFF`,
/// `GIT_PAGER`, `GIT_EDITOR`, `GIT_ASKPASS`, `GIT_SSH*`, `GIT_TRACE*`, `GIT_ATTR_SOURCE`,
/// `GIT_NAMESPACE`, Git for Windows' `GIT_REDIRECT_STDOUT`, ...), so the parent's environment
/// cannot redirect or reconfigure a run, and the names in [`SCRUBBED`]. Names compare in any
/// case (Windows variable names are case-insensitive), as bytes, so a name with non-ASCII letters
/// cannot panic.
pub(super) fn is_scrubbed(name: &OsStr) -> bool {
    let Some(name) = name.to_str() else {
        return false;
    };
    let bytes = name.as_bytes();
    bytes
        .get(..4)
        .is_some_and(|head| head.eq_ignore_ascii_case(b"GIT_"))
        || SCRUBBED
            .iter()
            .any(|s| s.as_bytes().eq_ignore_ascii_case(bytes))
}

#[cfg(test)]
mod tests;
