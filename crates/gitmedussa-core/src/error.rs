//! The errors the user must be told about.
//!
//! One enum for everything that stops a repository from opening or loading and that the window
//! must explain in plain English. Produced by the Git engine (start-up check, running `git`) and
//! the commit loader; consumed by the window shell, which shows [`Error`]'s `Display` text, and
//! carried to the view inside `LoadEvent::Failed`.

use std::fmt;
use std::path::PathBuf;

use crate::git::RunOrigin;
use crate::oid::ParseObjectIdError;
use crate::version::GitVersion;

/// Longest stderr excerpt kept by [`Error::git_failed`], in characters.
pub const STDERR_EXCERPT_MAX_CHARS: usize = 300;

/// Something the user must be told about. Owned, `Clone` and `Send`, so it can cross threads.
///
/// `Display` gives the message to show, written for the user, not for a log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// No `git` program could be found.
    GitNotFound,
    /// Git is installed but older than gitMedussa needs.
    GitTooOld {
        /// The installed version.
        found: GitVersion,
        /// The oldest version that works.
        minimum: GitVersion,
    },
    /// The chosen folder is not a Git repository.
    NotARepository {
        /// The folder that was tried.
        path: PathBuf,
    },
    /// Git refuses to open the repository because it belongs to another user and is not listed
    /// in the user's `safe.directory` setting (Git's "dubious ownership" check). Built by the Git
    /// engine when it opens a repository.
    DubiousOwnership {
        /// The repository folder as Git names it, ready to be added to `safe.directory`.
        path: PathBuf,
    },
    /// A `git` command ran and failed.
    GitFailed {
        /// The command in words, for example `git log`.
        command: String,
        /// The exit code, or `None` when Git was stopped by a signal.
        exit_code: Option<i32>,
        /// A short excerpt of what Git printed on stderr (see [`Error::git_failed`]).
        stderr: String,
    },
    /// A repository gitMedussa cannot work with.
    UnsupportedRepository(UnsupportedReason),
    /// `git` could not be started or talked to (other than not being found): permission denied,
    /// a broken pipe, a read error on its output. Built with [`Error::git_io`].
    GitIo {
        /// The command in words, for example `git log`.
        command: String,
        /// The system's description of what went wrong.
        detail: String,
    },
    /// `git` ran, but printed something gitMedussa cannot read (a record without its fields, a
    /// bad object id, an unknown version text). Built with [`Error::malformed_output`] or
    /// [`Error::object_id`].
    MalformedOutput {
        /// The command in words, for example `git log`.
        command: String,
        /// What could not be read.
        detail: String,
    },
    /// A request that another thread cancelled (for example through
    /// [`ObjectCancel`](crate::ObjectCancel)). Not a failure of Git: the caller asked for it.
    /// Built with [`Error::cancelled`].
    Cancelled {
        /// The command in words, for example `git cat-file --batch`.
        command: String,
    },
    /// A `git` run that did not answer and was stopped: by the user's own choice when the run was
    /// started by the user, by itself after the limit when it was started by a refresh (see
    /// [`RunOrigin`]). Not a failure of Git's own: `git` was killed. Built by the Git engine.
    GitStopped {
        /// The command in words, for example `git log`.
        command: String,
        /// Who started the run.
        origin: RunOrigin,
    },
}

/// Why a repository is unsupported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnsupportedReason {
    /// The repository uses the SHA-256 object format; only SHA-1 is supported for now.
    Sha256,
}

/// A result whose error is shown to the user.
pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// Builds [`Error::GitFailed`]. The stderr text is trimmed and cut to
    /// [`STDERR_EXCERPT_MAX_CHARS`] characters (on a character boundary, with `...` added when
    /// cut), so a huge error output does not travel through the program.
    pub fn git_failed(command: impl Into<String>, exit_code: Option<i32>, stderr: &str) -> Error {
        let trimmed = stderr.trim();
        let stderr = match trimmed.char_indices().nth(STDERR_EXCERPT_MAX_CHARS) {
            Some((cut, _)) => format!("{}...", &trimmed[..cut]),
            None => trimmed.to_string(),
        };
        Error::GitFailed {
            command: command.into(),
            exit_code,
            stderr,
        }
    }

    /// Builds [`Error::GitIo`] from the I/O error met while starting or reading `git`. (A `git`
    /// that is not found at all is [`Error::GitNotFound`]; deciding that is the Git engine's job.)
    pub fn git_io(command: impl Into<String>, err: &std::io::Error) -> Error {
        Error::GitIo {
            command: command.into(),
            detail: err.to_string(),
        }
    }

    /// Builds [`Error::MalformedOutput`].
    pub fn malformed_output(command: impl Into<String>, detail: impl fmt::Display) -> Error {
        Error::MalformedOutput {
            command: command.into(),
            detail: detail.to_string(),
        }
    }

    /// Builds [`Error::Cancelled`].
    pub fn cancelled(command: impl Into<String>) -> Error {
        Error::Cancelled {
            command: command.into(),
        }
    }

    /// Builds [`Error::GitStopped`].
    pub fn git_stopped(command: impl Into<String>, origin: RunOrigin) -> Error {
        Error::GitStopped {
            command: command.into(),
            origin,
        }
    }

    /// Maps an object id that could not be parsed from `command`'s output: a SHA-256 id means the
    /// repository is unsupported ([`UnsupportedReason::Sha256`]); anything else is
    /// [`Error::MalformedOutput`].
    pub fn object_id(command: impl Into<String>, err: ParseObjectIdError) -> Error {
        match err {
            ParseObjectIdError::Sha256Unsupported => {
                Error::UnsupportedRepository(UnsupportedReason::Sha256)
            }
            other => Error::malformed_output(command, other),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::GitNotFound => f.write_str(
                "Git was not found on this computer. Install Git and open gitMedussa again.",
            ),
            Error::GitTooOld { found, minimum } => write!(
                f,
                "Git {found} is installed, but gitMedussa needs Git {minimum} or newer. \
                 Update Git and try again."
            ),
            Error::NotARepository { path } => write!(
                f,
                "\"{}\" is not a Git repository. Choose the folder of a Git repository.",
                path.display()
            ),
            Error::DubiousOwnership { path } => write!(
                f,
                "Git refuses to open \"{p}\" because the folder belongs to another user. If you \
                 trust it, run: git config --global --add safe.directory \"{p}\"",
                p = path.display()
            ),
            Error::GitFailed {
                command,
                exit_code,
                stderr,
            } => {
                match exit_code {
                    Some(code) => write!(f, "Git failed: `{command}` exited with code {code}.")?,
                    None => write!(f, "Git failed: `{command}` was stopped before it finished.")?,
                }
                if !stderr.is_empty() {
                    write!(f, " {stderr}")?;
                }
                Ok(())
            }
            Error::UnsupportedRepository(UnsupportedReason::Sha256) => f.write_str(
                "This repository uses the SHA-256 object format, which gitMedussa does not \
                 support yet.",
            ),
            Error::GitIo { command, detail } => {
                write!(f, "Git could not be run: `{command}`: {detail}.")
            }
            Error::MalformedOutput { command, detail } => write!(
                f,
                "gitMedussa could not read the output of `{command}`: {detail}."
            ),
            Error::Cancelled { command } => {
                write!(f, "The Git request `{command}` was cancelled.")
            }
            Error::GitStopped {
                command,
                origin: RunOrigin::User,
            } => write!(f, "Git did not answer, so `{command}` was stopped."),
            Error::GitStopped {
                command,
                origin: RunOrigin::Refresh,
            } => write!(
                f,
                "Git did not answer in time, so the refresh was stopped (`{command}`)."
            ),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_not_found_says_what_to_do() {
        assert_eq!(
            Error::GitNotFound.to_string(),
            "Git was not found on this computer. Install Git and open gitMedussa again."
        );
    }

    #[test]
    fn git_too_old_names_both_versions() {
        let e = Error::GitTooOld {
            found: GitVersion::new(2, 17, 1),
            minimum: GitVersion::new(2, 30, 0),
        };
        assert_eq!(
            e.to_string(),
            "Git 2.17.1 is installed, but gitMedussa needs Git 2.30.0 or newer. Update Git and try again."
        );
    }

    #[test]
    fn not_a_repository_names_the_folder() {
        let e = Error::NotARepository {
            path: PathBuf::from("notes"),
        };
        assert_eq!(
            e.to_string(),
            "\"notes\" is not a Git repository. Choose the folder of a Git repository."
        );
    }

    #[test]
    fn dubious_ownership_names_the_folder_and_the_command_that_trusts_it() {
        let e = Error::DubiousOwnership {
            path: PathBuf::from("/Volumes/usb/project"),
        };
        assert_eq!(
            e.to_string(),
            "Git refuses to open \"/Volumes/usb/project\" because the folder belongs to another \
             user. If you trust it, run: git config --global --add safe.directory \
             \"/Volumes/usb/project\""
        );
    }

    #[test]
    fn git_failed_shows_command_code_and_stderr() {
        let e = Error::git_failed("git log", Some(128), "fatal: bad object HEAD\n");
        assert_eq!(
            e.to_string(),
            "Git failed: `git log` exited with code 128. fatal: bad object HEAD"
        );
    }

    #[test]
    fn git_failed_without_an_exit_code_says_it_was_stopped() {
        let e = Error::git_failed("git log", None, "");
        assert_eq!(
            e.to_string(),
            "Git failed: `git log` was stopped before it finished."
        );
    }

    #[test]
    fn git_failed_with_empty_stderr_has_no_trailing_text() {
        let e = Error::git_failed("git status", Some(1), "  \n");
        assert_eq!(
            e.to_string(),
            "Git failed: `git status` exited with code 1."
        );
    }

    #[test]
    fn git_failed_cuts_a_long_stderr_on_a_character_boundary() {
        let long = "\u{e9}".repeat(1000); // two bytes each
        let Error::GitFailed { stderr, .. } = Error::git_failed("git log", Some(1), &long) else {
            panic!("wrong variant");
        };
        assert_eq!(stderr.chars().count(), STDERR_EXCERPT_MAX_CHARS + 3);
        assert!(stderr.ends_with("..."));
        assert!(stderr.starts_with('\u{e9}'));
    }

    #[test]
    fn git_failed_keeps_a_short_stderr_as_is_apart_from_trimming() {
        let Error::GitFailed { stderr, .. } = Error::git_failed("git log", Some(1), "\n oops \n")
        else {
            panic!("wrong variant");
        };
        assert_eq!(stderr, "oops");
    }

    #[test]
    fn a_sha256_repository_is_explained() {
        assert_eq!(
            Error::UnsupportedRepository(UnsupportedReason::Sha256).to_string(),
            "This repository uses the SHA-256 object format, which gitMedussa does not support yet."
        );
    }

    #[test]
    fn git_io_names_the_command_and_the_system_message() {
        let io = std::io::Error::new(std::io::ErrorKind::BrokenPipe, "broken pipe");
        let e = Error::git_io("git log", &io);
        assert_eq!(
            e,
            Error::GitIo {
                command: "git log".into(),
                detail: "broken pipe".into()
            }
        );
        assert_eq!(
            e.to_string(),
            "Git could not be run: `git log`: broken pipe."
        );
    }

    #[test]
    fn malformed_output_names_the_command_and_what_was_unreadable() {
        let e = Error::malformed_output("git log", "a record has 3 fields, expected 8");
        assert_eq!(
            e.to_string(),
            "gitMedussa could not read the output of `git log`: a record has 3 fields, expected 8."
        );
    }

    #[test]
    fn a_sha256_object_id_means_an_unsupported_repository() {
        assert_eq!(
            Error::object_id("git log", ParseObjectIdError::Sha256Unsupported),
            Error::UnsupportedRepository(UnsupportedReason::Sha256)
        );
    }

    #[test]
    fn any_other_bad_object_id_is_malformed_output() {
        assert_eq!(
            Error::object_id("git log", ParseObjectIdError::BadLength(12)),
            Error::MalformedOutput {
                command: "git log".into(),
                detail: "an object id has 40 hex digits, found 12".into()
            }
        );
    }

    #[test]
    fn a_cancelled_request_says_so_and_names_the_command() {
        let e = Error::cancelled("git cat-file --batch");
        assert_eq!(
            e.to_string(),
            "The Git request `git cat-file --batch` was cancelled."
        );
        assert_ne!(e, Error::git_failed("git cat-file --batch", None, ""));
    }

    #[test]
    fn errors_can_cross_threads() {
        fn assert_send<T: Send + 'static>() {}
        assert_send::<Error>();
    }
}
