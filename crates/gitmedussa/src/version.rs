//! The product version and the commit it was built from.

/// The product version: the workspace version in the root `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The short commit hash (7 hex characters) of the build, or `None` when the build had no commit
/// (no git and no `GITMEDUSSA_COMMIT`, for example a source archive). Set by `build.rs`.
pub fn commit() -> Option<&'static str> {
    option_env!("GITMEDUSSA_BUILD_COMMIT").filter(|c| !c.is_empty())
}

/// `Version 0.4.1 (e7dfba7)`, or `Version 0.4.1` when the build has no commit.
pub fn version_text() -> String {
    format_version(VERSION, commit())
}

/// The text for a version and an optional commit. A commit that is not exactly seven hex
/// characters is ignored.
fn format_version(version: &str, commit: Option<&str>) -> String {
    match commit.filter(|c| c.len() == 7 && c.bytes().all(|b| b.is_ascii_hexdigit())) {
        Some(commit) => format!("Version {version} ({commit})"),
        None => format!("Version {version}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_commit() {
        assert_eq!(
            format_version("0.4.1", Some("e7dfba7")),
            "Version 0.4.1 (e7dfba7)"
        );
    }

    #[test]
    fn without_commit() {
        assert_eq!(format_version("0.4.1", None), "Version 0.4.1");
    }

    #[test]
    fn too_long_commit_is_ignored() {
        assert_eq!(format_version("0.4.1", Some("e7dfba7a")), "Version 0.4.1");
    }

    #[test]
    fn short_or_non_hex_commit_is_ignored() {
        assert_eq!(format_version("0.4.1", Some("e7dfb")), "Version 0.4.1");
        assert_eq!(format_version("0.4.1", Some("e7dfbaz")), "Version 0.4.1");
        assert_eq!(format_version("0.4.1", Some("")), "Version 0.4.1");
    }

    // The hard-coded number is a deliberate guard: update it with each version.
    #[test]
    fn version_is_the_workspace_version() {
        assert_eq!(VERSION, "0.5.0");
    }

    #[test]
    fn built_text_is_consistent() {
        let text = version_text();
        match commit() {
            Some(c) => assert_eq!(text, format!("Version {VERSION} ({c})")),
            None => assert_eq!(text, format!("Version {VERSION}")),
        }
    }
}
