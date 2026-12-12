//! The texts of the messages the shell shows: one per [`Error`] variant, and the commit-graph hint.
//!
//! Pure functions, tested without GPUI.

use gitmedussa_core::settings::{Kept, Notice};
use gitmedussa_core::{Error, RunOrigin, UnsupportedReason};

/// The commands of a question in words: `git log` alone, or `git log, git status` for several.
pub fn git_command_words(commands: &[String]) -> String {
    commands.join(", ")
}

/// What the message area shows for an error: a short heading and the explanation under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErrorText {
    /// The heading, in a few words.
    pub heading: &'static str,
    /// The explanation: what happened and what to do.
    pub body: String,
}

/// The error page's button that loads the repository again.
pub const RETRY: &str = "Retry";

/// The error page's button that shows the rows loaded before the failure. A working label.
pub const SHOW_ROWS_LOADED: &str = "Show the rows loaded";

/// The note of the partial graph, in the status bar. A working text.
pub const HISTORY_INCOMPLETE: &str = "History is incomplete.";

/// The command that writes a commit-graph file. The application only shows it; it never runs it.
pub const COMMIT_GRAPH_COMMAND: &str = "git commit-graph write --reachable";

/// The fewest commits a history needs before the missing commit-graph hint is shown. Below it the
/// slower load is not worth a strip above the history.
///
/// 10,000 is the maintainer's decision of 2026-12-05.
pub const COMMIT_GRAPH_HINT_MIN_COMMITS: u32 = 10_000;

/// The text of the commit-graph hint, before the command.
pub const COMMIT_GRAPH_HINT: &str =
    "This repository has no commit-graph file, so its history loads slower. \
To speed it up, run this command once in the repository folder:";

/// The text of the message area for `error`. Every variant is matched by name, with no wildcard,
/// so a variant added to the core crate fails to compile here until it has a text.
///
/// The body is the error's own `Display` text, written in the core crate for the user, except
/// where that text starts by saying again what the heading says: then the body is written here.
pub fn error_text(error: &Error) -> ErrorText {
    let heading = match error {
        Error::GitNotFound => "Git was not found on this computer",
        Error::GitTooOld { .. } => "Git is too old",
        Error::NotARepository { .. } => "This folder is not a Git repository",
        Error::DubiousOwnership { .. } => "Git does not trust this folder",
        Error::GitFailed { .. } => "Git stopped with an error",
        Error::UnsupportedRepository(reason) => match reason {
            UnsupportedReason::Sha256 => "This repository format is not supported yet",
        },
        Error::GitIo { .. } => "Git could not be run",
        Error::MalformedOutput { .. } => "gitMedussa could not understand Git",
        Error::Cancelled { .. } => "The request was cancelled",
        Error::GitStopped { .. } => "Git did not answer",
    };
    let body = match error {
        Error::GitNotFound => "gitMedussa uses the Git program installed on this computer, and \
            could not find one. Install Git, then open gitMedussa again."
            .to_string(),
        Error::NotARepository { path } => format!(
            "\"{}\" is not inside a Git repository. Choose the main folder of a repository, \
            the one that contains a .git folder.",
            path.display()
        ),
        Error::DubiousOwnership { path } => format!(
            "Git refuses to open \"{p}\" because the folder belongs to another user. If you \
            trust this folder, run this command once in a terminal, then open the folder again:\n\
            git config --global --add safe.directory \"{p}\"",
            p = path.display()
        ),
        Error::GitIo { command, detail } => format!(
            "gitMedussa tried to run `{command}` and the system answered: {detail}. Check that \
            Git is installed properly and that you are allowed to run it."
        ),
        Error::GitStopped {
            command,
            origin: RunOrigin::User,
        } => format!(
            "gitMedussa stopped `{command}` because Git did not answer. A very large repository, \
            a slow or disconnected drive, or a stuck Git can cause this. Try again, or open the \
            folder again."
        ),
        Error::GitStopped {
            command,
            origin: RunOrigin::Refresh,
        } => format!(
            "The refresh was stopped because Git did not answer (`{command}`). Use Refresh to \
            try again."
        ),
        _ => error.to_string(),
    };
    ErrorText { heading, body }
}

/// What the settings notice says about a settings file that could not be used, or `None` for a
/// notice of the store that is not shown. It names the file by its name only, never by its path.
/// The sentences are working texts.
pub fn settings_notice_text(notice: &Notice) -> Option<String> {
    let Notice::Unreadable { kept, .. } = notice else {
        return None;
    };
    Some(match kept {
        Kept::Aside(name) => format!(
            "The settings file could not be read. It was kept as {name} and the defaults are used."
        ),
        Kept::InPlace => "The settings file could not be opened. It was left as it is, the \
            defaults are used, and your settings are not saved in this session."
            .to_string(),
        Kept::AlreadyGone => "The settings file could not be read. It had already been moved \
            aside, most likely by another copy of gitMedussa, and the defaults are used. Your \
            settings are not saved in this session."
            .to_string(),
        Kept::InPlaceAfterFailedBackup(_) => "The settings file could not be read, and it could \
            not be kept aside. It was left as it is, the defaults are used, and your settings \
            are not saved in this session."
            .to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitmedussa_core::{GitVersion, RunOrigin};
    use std::path::PathBuf;

    /// One value of every variant of [`Error`] (and of [`UnsupportedReason`]).
    fn every_error() -> Vec<Error> {
        vec![
            Error::GitNotFound,
            Error::GitTooOld {
                found: GitVersion::new(2, 17, 1),
                minimum: GitVersion::new(2, 30, 0),
            },
            Error::NotARepository {
                path: PathBuf::from("projects").join("notes"),
            },
            Error::DubiousOwnership {
                path: PathBuf::from("projects").join("notes"),
            },
            Error::git_failed("git log", Some(128), "fatal: bad object HEAD"),
            Error::UnsupportedRepository(UnsupportedReason::Sha256),
            Error::git_io(
                "git log",
                &std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied"),
            ),
            Error::malformed_output("git log", "a record has 3 fields"),
            Error::cancelled("git cat-file --batch"),
            Error::git_stopped("git log", RunOrigin::User),
        ]
    }

    #[test]
    fn every_error_has_a_heading_and_an_explanation() {
        for error in every_error() {
            let text = error_text(&error);
            assert!(!text.heading.is_empty(), "heading of {error:?}");
            assert!(text.body.len() > 20, "body of {error:?}");
        }
    }

    #[test]
    fn the_headings_differ_between_kinds_of_error() {
        let headings: Vec<&str> = every_error()
            .iter()
            .map(|error| error_text(error).heading)
            .collect();
        for (i, a) in headings.iter().enumerate() {
            for b in &headings[i + 1..] {
                assert_ne!(a, b);
            }
        }
    }

    #[test]
    fn the_body_does_not_repeat_the_heading() {
        for error in every_error() {
            let text = error_text(&error);
            let heading = text.heading.trim_end_matches('.').to_lowercase();
            assert!(
                !text.body.to_lowercase().starts_with(&heading),
                "the body of {error:?} starts with its heading"
            );
        }
    }

    #[test]
    fn a_folder_that_is_not_a_repository_is_named() {
        let path = PathBuf::from("projects").join("notes");
        let text = error_text(&Error::NotARepository { path: path.clone() });
        assert!(text.heading.contains("not a Git repository"));
        assert!(text.body.contains(&path.display().to_string()));
        assert!(text.body.contains(".git"), "it says what to look for");
    }

    #[test]
    fn a_missing_git_is_explained_and_says_what_to_do() {
        let text = error_text(&Error::GitNotFound);
        assert!(text.heading.contains("Git was not found"));
        assert!(text.body.contains("Install Git"));
        assert!(text.body.contains("open gitMedussa again"));
    }

    #[test]
    fn a_folder_owned_by_another_user_is_named_with_the_command_that_trusts_it() {
        let path = PathBuf::from("projects").join("notes");
        let shown = path.display().to_string();
        let text = error_text(&Error::DubiousOwnership { path });
        assert!(text.body.contains(&shown));
        assert!(text.body.contains("another user"));
        assert!(
            text.body.contains("If you trust this folder"),
            "{}",
            text.body
        );
        assert!(
            text.body.contains(&format!(
                "git config --global --add safe.directory \"{shown}\""
            )),
            "{}",
            text.body
        );
    }

    #[test]
    fn an_old_git_names_both_versions() {
        let text = error_text(&Error::GitTooOld {
            found: GitVersion::new(2, 17, 1),
            minimum: GitVersion::new(2, 30, 0),
        });
        assert!(text.heading.contains("too old"));
        assert!(text.body.contains("2.17.1"));
        assert!(text.body.contains("2.30.0"));
    }

    #[test]
    fn a_failed_git_command_shows_what_git_said() {
        let text = error_text(&Error::git_failed(
            "git log",
            Some(128),
            "fatal: bad object",
        ));
        assert!(text.body.contains("git log"));
        assert!(text.body.contains("128"));
        assert!(text.body.contains("fatal: bad object"));
    }

    #[test]
    fn the_hint_shows_the_command_and_says_why() {
        assert_eq!(COMMIT_GRAPH_COMMAND, "git commit-graph write --reachable");
        assert!(COMMIT_GRAPH_HINT.contains("commit-graph"));
        assert!(COMMIT_GRAPH_HINT.contains("slower"));
    }

    #[test]
    fn a_stopped_command_says_git_did_not_answer_and_names_the_command() {
        let text = error_text(&Error::git_stopped("git log", RunOrigin::User));
        assert_eq!(text.heading, "Git did not answer");
        assert!(text.body.contains("`git log`"), "{}", text.body);
        assert!(text.body.contains("stopped"), "{}", text.body);
    }

    #[test]
    fn a_stopped_refresh_says_how_to_try_again() {
        let text = error_text(&Error::git_stopped("git status", RunOrigin::Refresh));
        assert_eq!(text.heading, "Git did not answer");
        assert!(text.body.contains("`git status`") && text.body.contains("Refresh"));
    }

    #[test]
    fn several_commands_are_named_together() {
        assert_eq!(git_command_words(&["git log".into()]), "git log");
        assert_eq!(
            git_command_words(&["git log".into(), "git for-each-ref".into()]),
            "git log, git for-each-ref"
        );
    }

    #[test]
    fn the_settings_notice_names_the_backup_by_its_name_only() {
        let notice = Notice::Unreadable {
            why: gitmedussa_core::settings::ReadFailure::NotText,
            kept: Kept::Aside("settings.txt.unreadable-20261211T101500Z".into()),
        };
        assert_eq!(
            settings_notice_text(&notice).as_deref(),
            Some(
                "The settings file could not be read. It was kept as \
                 settings.txt.unreadable-20261211T101500Z and the defaults are used."
            )
        );
    }

    #[test]
    fn a_file_left_in_place_says_that_nothing_is_saved() {
        use gitmedussa_core::settings::ReadFailure;
        for kept in [
            Kept::InPlace,
            Kept::InPlaceAfterFailedBackup(std::io::ErrorKind::PermissionDenied),
        ] {
            let text = settings_notice_text(&Notice::Unreadable {
                why: ReadFailure::CannotOpen(std::io::ErrorKind::PermissionDenied),
                kept,
            })
            .unwrap();
            assert!(text.contains("left as it is"), "{text}");
            assert!(text.contains("not saved in this session"), "{text}");
        }
    }

    #[test]
    fn a_file_another_copy_moved_says_so_and_that_nothing_is_saved() {
        let text = settings_notice_text(&Notice::Unreadable {
            why: gitmedussa_core::settings::ReadFailure::Unparsable,
            kept: Kept::AlreadyGone,
        })
        .unwrap();
        assert!(text.contains("already been moved aside"), "{text}");
        assert!(text.contains("another copy"), "{text}");
        assert!(text.contains("not saved in this session"), "{text}");
    }

    #[test]
    fn the_other_store_notices_are_not_shown() {
        for notice in [
            Notice::NoFolder,
            Notice::NewerVersion(9),
            Notice::Damaged { lines: 2 },
        ] {
            assert_eq!(settings_notice_text(&notice), None);
        }
    }
}
