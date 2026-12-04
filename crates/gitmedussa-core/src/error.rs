//! The errors the user must be told about.
//!
//! One enum for everything that stops a repository from opening or loading and that the window
//! must explain in plain English. Produced by the Git engine (start-up check, running `git`) and
//! the commit loader; consumed by the window shell, which shows [`Error`]'s `Display` text, and
//! carried to the view inside `LoadEvent::Failed`.

use std::fmt;
use std::path::PathBuf;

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
    fn errors_can_cross_threads() {
        fn assert_send<T: Send + 'static>() {}
        assert_send::<Error>();
    }
}
