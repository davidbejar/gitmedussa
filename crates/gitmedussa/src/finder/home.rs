//! The home folder shortened to `~` in the repository paths of the finder.
//!
//! The function takes the home folder and the path style as arguments, so the tests run the
//! Windows rules on a Mac and the reverse.

/// The rules of a system's paths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PathStyle {
    /// `/` separates; names are compared as they are written.
    Posix,
    /// `\` and `/` both separate; names and the drive letter are compared without regard to case.
    Windows,
}

impl PathStyle {
    /// The style of the system this build runs on.
    pub(crate) const fn native() -> Self {
        if cfg!(windows) {
            PathStyle::Windows
        } else {
            PathStyle::Posix
        }
    }
}

/// The user's home folder, from the environment: `USERPROFILE` on Windows, `HOME` elsewhere.
/// A value that is empty or not absolute is not used.
pub(crate) fn home_folder() -> Option<String> {
    let name = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    let home = std::env::var(name).ok()?;
    let absolute = std::path::Path::new(&home).is_absolute();
    (absolute && !home.is_empty()).then_some(home)
}

/// The text to show for `path`: `~` for the home folder itself, `~` and the rest for a path inside
/// it, the path as it is for anything else or when `home` is unknown. Only whole folder names
/// count: `/Users/annabel` is not inside `/Users/anna`.
pub(crate) fn shorten_home(path: &str, home: Option<&str>, style: PathStyle) -> String {
    let Some(home) = home else {
        return path.to_string();
    };
    let is_separator = |c: char| c == '/' || (style == PathStyle::Windows && c == '\\');
    let home = home.trim_end_matches(is_separator);
    // A home folder that is only a root (`/`, `C:\`) is no folder to shorten to.
    if home.is_empty() || (style == PathStyle::Windows && home.ends_with(':')) {
        return path.to_string();
    }
    let same = |a: char, b: char| match style {
        PathStyle::Posix => a == b,
        PathStyle::Windows => {
            (is_separator(a) && is_separator(b)) || a == b || a.to_lowercase().eq(b.to_lowercase())
        }
    };
    let mut chars = path.char_indices();
    for wanted in home.chars() {
        match chars.next() {
            Some((_, c)) if same(c, wanted) => {}
            _ => return path.to_string(),
        }
    }
    let rest = chars.next().map_or("", |(at, _)| &path[at..]);
    if rest.is_empty() {
        return "~".to_string();
    }
    if !rest.starts_with(is_separator) {
        return path.to_string();
    }
    if rest.trim_start_matches(is_separator).is_empty() {
        return "~".to_string();
    }
    format!("~{rest}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use PathStyle::{Posix, Windows};

    const MAC: Option<&str> = Some("/Users/anna");
    const WIN: Option<&str> = Some("C:\\Users\\Anna");

    #[test]
    fn a_path_inside_the_home_folder_becomes_tilde_and_the_rest() {
        assert_eq!(
            shorten_home("/Users/anna/code/repo", MAC, Posix),
            "~/code/repo"
        );
    }

    #[test]
    fn the_home_folder_itself_becomes_a_tilde() {
        assert_eq!(shorten_home("/Users/anna", MAC, Posix), "~");
        assert_eq!(shorten_home("/Users/anna/", MAC, Posix), "~");
        assert_eq!(
            shorten_home("/Users/anna", Some("/Users/anna/"), Posix),
            "~"
        );
    }

    #[test]
    fn a_path_that_only_shares_a_prefix_of_the_name_stays_whole() {
        assert_eq!(
            shorten_home("/Users/annabel/code", MAC, Posix),
            "/Users/annabel/code"
        );
        assert_eq!(shorten_home("/Users/annabel", MAC, Posix), "/Users/annabel");
    }

    #[test]
    fn a_path_outside_stays_whole_and_a_short_path_does_not_panic() {
        assert_eq!(shorten_home("/opt/repo", MAC, Posix), "/opt/repo");
        assert_eq!(shorten_home("/Users", MAC, Posix), "/Users");
        assert_eq!(shorten_home("", MAC, Posix), "");
    }

    #[test]
    fn an_unknown_or_root_home_folder_leaves_the_path_whole() {
        assert_eq!(shorten_home("/Users/anna/x", None, Posix), "/Users/anna/x");
        assert_eq!(
            shorten_home("/Users/anna/x", Some(""), Posix),
            "/Users/anna/x"
        );
        assert_eq!(
            shorten_home("/Users/anna/x", Some("/"), Posix),
            "/Users/anna/x"
        );
        assert_eq!(shorten_home("C:\\x", Some("C:\\"), Windows), "C:\\x");
    }

    #[test]
    fn the_posix_rules_compare_case() {
        assert_eq!(
            shorten_home("/users/anna/code", MAC, Posix),
            "/users/anna/code"
        );
    }

    #[test]
    fn windows_keeps_backslashes_after_the_tilde() {
        assert_eq!(
            shorten_home("C:\\Users\\Anna\\code\\repo", WIN, Windows),
            "~\\code\\repo"
        );
        assert_eq!(shorten_home("C:\\Users\\Anna", WIN, Windows), "~");
    }

    #[test]
    fn windows_compares_drive_and_names_without_regard_to_case() {
        assert_eq!(
            shorten_home("c:\\users\\ANNA\\code", WIN, Windows),
            "~\\code"
        );
    }

    #[test]
    fn windows_takes_both_separators_and_a_trailing_one() {
        assert_eq!(shorten_home("C:/Users/Anna/code", WIN, Windows), "~/code");
        assert_eq!(
            shorten_home("C:\\Users/Anna\\code", WIN, Windows),
            "~\\code"
        );
        assert_eq!(shorten_home("C:\\Users\\Anna\\", WIN, Windows), "~");
        assert_eq!(
            shorten_home("C:\\Users\\Anna\\code", Some("C:\\Users\\Anna\\"), Windows),
            "~\\code"
        );
        assert_eq!(
            shorten_home("C:/Users/Anna", Some("C:\\Users\\Anna"), Windows),
            "~"
        );
    }

    #[test]
    fn windows_does_not_shorten_a_longer_name_or_another_drive() {
        assert_eq!(
            shorten_home("C:\\Users\\Annabel\\code", WIN, Windows),
            "C:\\Users\\Annabel\\code"
        );
        assert_eq!(
            shorten_home("D:\\Users\\Anna\\code", WIN, Windows),
            "D:\\Users\\Anna\\code"
        );
    }
}
