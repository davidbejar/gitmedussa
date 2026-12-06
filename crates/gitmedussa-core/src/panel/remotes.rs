//! The names of the configured remotes.

use crate::error::Result;
use crate::git::Repository;

/// Lists the configured remotes (`git remote`), so that a remote-tracking branch such as
/// `my/fork/feature/x` can be split into the remote `my/fork` and the branch `feature/x`.
///
/// One cheap run through the safe builder; it reads configuration only and starts nothing the
/// repository names. Call it on a background thread, beside the ref listing.
pub fn list_remotes(repo: &Repository) -> Result<Vec<String>> {
    let output = repo.command().arg("remote").run()?;
    Ok(parse_remote_names(&output))
}

/// Parses the output of `git remote`: one name per line.
pub(crate) fn parse_remote_names(output: &[u8]) -> Vec<String> {
    output
        .split(|&b| b == b'\n')
        .map(|line| line.strip_suffix(b"\r").unwrap_or(line))
        .filter(|line| !line.is_empty())
        .map(|line| String::from_utf8_lossy(line).into_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_name_per_line_blank_lines_and_carriage_returns_dropped() {
        assert_eq!(
            parse_remote_names(b"origin\nmy/fork\r\n\nupstream\n"),
            ["origin", "my/fork", "upstream"]
        );
        assert!(parse_remote_names(b"").is_empty());
        assert!(parse_remote_names(b"\n\n").is_empty());
    }

    #[test]
    fn a_name_that_is_not_utf8_is_converted() {
        assert_eq!(parse_remote_names(b"caf\xe9\n"), ["caf\u{fffd}"]);
    }
}
