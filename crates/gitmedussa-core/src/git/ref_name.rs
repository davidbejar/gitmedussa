//! A full ref name checked the way `git check-ref-format` checks one, for the typed runs that
//! put a ref name on Git's command line.

use std::fmt;

/// A full ref name (`refs/heads/main`) that `git check-ref-format` accepts and that cannot be
/// read as an option: it never starts with `-`. Made only by [`RefName::new`] and
/// [`RefName::branch`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RefName(String);

impl RefName {
    /// `name` when it is a valid full ref name (see [`is_valid`]); `None` otherwise.
    pub(crate) fn new(name: &str) -> Option<RefName> {
        is_valid(name).then(|| RefName(name.to_string()))
    }

    /// `refs/heads/<branch>` when that is a valid full ref name.
    pub(crate) fn branch(branch: &str) -> Option<RefName> {
        RefName::new(&format!("refs/heads/{branch}"))
    }

    /// The name as Git writes it.
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RefName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The rules of `git check-ref-format` (`check_refname_format` in Git's `refs.c`), without
/// `--allow-onelevel` and without `--refspec-pattern`, plus one of gitMedussa's own: the name
/// does not start with `-`.
fn is_valid(name: &str) -> bool {
    let forbidden = |b: u8| {
        b < 0x20
            || matches!(
                b,
                0x7f | b' ' | b'~' | b'^' | b':' | b'?' | b'*' | b'[' | b'\\'
            )
    };
    !name.starts_with('-')
        && name != "@"
        && name.contains('/')
        && !name.ends_with('.')
        && !name.contains("..")
        && !name.contains("@{")
        && !name.bytes().any(forbidden)
        && name
            .split('/')
            .all(|part| !part.is_empty() && !part.starts_with('.') && !part.ends_with(".lock"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_names_are_valid() {
        for name in [
            "refs/heads/main",
            "refs/heads/feature/x",
            "refs/remotes/origin/HEAD",
            "refs/tags/v1.0",
            "refs/heads/a-b_c",
            "refs/heads/--output=x",
            "refs/heads/évolution",
            "refs/heads/x.lock.y",
            "refs/heads/a@b",
        ] {
            assert!(RefName::new(name).is_some(), "{name}");
        }
        assert_eq!(RefName::branch("main").unwrap().as_str(), "refs/heads/main");
        assert_eq!(
            RefName::branch("--output=x").unwrap().as_str(),
            "refs/heads/--output=x"
        );
    }

    #[test]
    fn a_leading_dash_is_refused() {
        for name in ["-x/y", "--output=x/y", "-", "--end-of-options/x"] {
            assert!(RefName::new(name).is_none(), "{name}");
        }
    }

    #[test]
    fn names_git_check_ref_format_refuses_are_refused() {
        for name in [
            "",
            "main",              // one level
            "HEAD",              // one level
            "refs/heads/",       // ends with a slash
            "/refs/heads/x",     // starts with a slash
            "refs//heads/x",     // empty component
            "refs/heads/.x",     // component starts with a dot
            "refs/heads/x.",     // ends with a dot
            "refs/heads/x.lock", // component ends with .lock
            "refs/heads/x.lock/y",
            "refs/heads/a..b",
            "refs/heads/a b",
            "refs/heads/a\tb",
            "refs/heads/a\nb",
            "refs/heads/a\u{7f}b",
            "refs/heads/a~1",
            "refs/heads/a^",
            "refs/heads/a:b",
            "refs/heads/a?",
            "refs/heads/a*",
            "refs/heads/a[b",
            "refs/heads/a\\b",
            "refs/heads/a@{1}",
            "@",
            "refs/heads/@",
        ] {
            let valid = RefName::new(name).is_some();
            // `refs/heads/@` is valid for Git (only the whole name `@` is refused).
            assert_eq!(valid, name == "refs/heads/@", "{name:?}");
        }
        assert!(RefName::branch("a b").is_none());
        assert!(RefName::branch("").is_none());
        assert!(RefName::branch("x*").is_none());
    }
}
