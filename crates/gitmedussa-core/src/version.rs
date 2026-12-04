//! The version of the installed Git.
//!
//! Produced by the Git engine from the output of `git --version`; consumed by the start-up check
//! (`Error::GitTooOld`) and by the error messages.

use std::fmt;

/// A Git version: major, minor, patch. Ordered by those three numbers in that order.
///
/// Any suffix (`(Apple Git-154)`, `.windows.1`, `-rc1`) is dropped: only the three numbers matter
/// for the "is it new enough" check.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GitVersion {
    /// Major number.
    pub major: u32,
    /// Minor number.
    pub minor: u32,
    /// Patch number (0 when Git prints only two numbers).
    pub patch: u32,
}

/// The output of `git --version` could not be understood.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseVersionError {
    /// The text that was given, trimmed.
    pub text: String,
}

/// The number at the start of `part` (`"0-rc1"` gives 0); `None` when it does not start with a
/// digit or is missing.
fn leading_number(part: Option<&str>) -> Option<u32> {
    let part = part?;
    let end = part
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(part.len());
    part[..end].parse().ok()
}

impl GitVersion {
    /// A version from its three numbers.
    pub const fn new(major: u32, minor: u32, patch: u32) -> GitVersion {
        GitVersion {
            major,
            minor,
            patch,
        }
    }

    /// Parses the output of `git --version`, for example `git version 2.39.5 (Apple Git-154)` or
    /// `git version 2.47.1.windows.1`. A trailing newline is fine.
    pub fn parse_git_output(output: &str) -> Result<GitVersion, ParseVersionError> {
        let fail = || ParseVersionError {
            text: output.trim().to_string(),
        };
        let rest = output.trim().strip_prefix("git version").ok_or_else(fail)?;
        let token = rest.split_whitespace().next().ok_or_else(fail)?;
        let mut parts = token.split('.');
        let major = leading_number(parts.next()).ok_or_else(fail)?;
        let minor = leading_number(parts.next()).ok_or_else(fail)?;
        let patch = leading_number(parts.next()).unwrap_or(0);
        Ok(GitVersion::new(major, minor, patch))
    }
}

impl fmt::Display for GitVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

impl fmt::Display for ParseVersionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "could not read a Git version from \"{}\"", self.text)
    }
}

impl std::error::Error for ParseVersionError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(major: u32, minor: u32, patch: u32) -> GitVersion {
        GitVersion::new(major, minor, patch)
    }

    #[test]
    fn parses_plain_output() {
        assert_eq!(
            GitVersion::parse_git_output("git version 2.43.0\n"),
            Ok(v(2, 43, 0))
        );
    }

    #[test]
    fn parses_apple_output() {
        assert_eq!(
            GitVersion::parse_git_output("git version 2.39.5 (Apple Git-154)"),
            Ok(v(2, 39, 5))
        );
    }

    #[test]
    fn parses_windows_output_with_crlf() {
        assert_eq!(
            GitVersion::parse_git_output("git version 2.47.1.windows.1\r\n"),
            Ok(v(2, 47, 1))
        );
    }

    #[test]
    fn parses_release_candidates() {
        assert_eq!(
            GitVersion::parse_git_output("git version 2.45.0-rc1"),
            Ok(v(2, 45, 0))
        );
        assert_eq!(
            GitVersion::parse_git_output("git version 2.45.0.rc2"),
            Ok(v(2, 45, 0))
        );
    }

    #[test]
    fn a_missing_patch_number_is_zero() {
        assert_eq!(
            GitVersion::parse_git_output("git version 2.30"),
            Ok(v(2, 30, 0))
        );
    }

    #[test]
    fn rejects_garbage() {
        for text in [
            "",
            "hello",
            "git version",
            "git version x.y.z",
            "git version 2",
            "2.39.5",
        ] {
            assert!(GitVersion::parse_git_output(text).is_err(), "{text:?}");
        }
    }

    #[test]
    fn the_error_keeps_the_text() {
        let err = GitVersion::parse_git_output("  hello\n").unwrap_err();
        assert_eq!(err.text, "hello");
        assert_eq!(
            err.to_string(),
            "could not read a Git version from \"hello\""
        );
    }

    #[test]
    fn versions_are_ordered_by_major_then_minor_then_patch() {
        assert!(v(2, 39, 5) < v(2, 40, 0));
        assert!(v(2, 9, 0) < v(2, 10, 0));
        assert!(v(2, 47, 1) < v(2, 47, 2));
        assert!(v(1, 99, 99) < v(2, 0, 0));
        assert_eq!(v(2, 30, 0), v(2, 30, 0));
    }

    #[test]
    fn a_version_is_twelve_bytes() {
        assert_eq!(std::mem::size_of::<GitVersion>(), 12);
    }

    #[test]
    fn displays_as_dotted_numbers() {
        assert_eq!(v(2, 39, 5).to_string(), "2.39.5");
    }
}
