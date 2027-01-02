//! Stub: not written yet.

use gpui::Global;
use std::path::{Path, PathBuf};

pub const NOTICES_FILE_NAME: &str = "THIRD-PARTY-NOTICES.txt";

pub struct NoticesPath(pub PathBuf);

impl Global for NoticesPath {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Install {
    MacApp,
    Folder,
}

pub(crate) fn beside_program(_program: &Path, _install: Install) -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(parts: &[&str]) -> PathBuf {
        parts.iter().collect()
    }

    #[test]
    fn in_a_mac_application_the_file_is_in_the_resources() {
        let program = path(&["Apps", "gitMedussa.app", "Contents", "MacOS", "gitmedussa"]);
        assert_eq!(
            beside_program(&program, Install::MacApp),
            Some(path(&[
                "Apps",
                "gitMedussa.app",
                "Contents",
                "Resources",
                "THIRD-PARTY-NOTICES.txt"
            ]))
        );
    }

    #[test]
    fn a_mac_program_outside_an_application_has_no_place_for_it() {
        for program in [
            path(&["target", "release", "gitmedussa"]),
            path(&["Contents", "bin", "gitmedussa"]),
            path(&["x", "MacOS", "gitmedussa"]),
            path(&["gitmedussa"]),
        ] {
            assert_eq!(
                beside_program(&program, Install::MacApp),
                None,
                "{program:?}"
            );
        }
    }

    #[test]
    fn elsewhere_the_file_is_in_the_folder_of_the_program() {
        let program = path(&["Programs", "gitMedussa", "gitmedussa.exe"]);
        assert_eq!(
            beside_program(&program, Install::Folder),
            Some(path(&["Programs", "gitMedussa", "THIRD-PARTY-NOTICES.txt"]))
        );
    }
}
