//! The third-party notices file that every installer puts beside the program (ADR-0134,
//! `packaging/notices/notices.py`): where it is for the running program, and opening it.
//!
//! [`open`] hands one fixed path to the system: the file of the installation, worked out from the
//! program's own place. Nothing of a repository, of the settings or of what is typed goes into it.
//! It is not a general way to open files.

use gpui::{App, Global};
use std::path::{Path, PathBuf};

/// The file's name, as the installers write it.
pub const NOTICES_FILE_NAME: &str = "THIRD-PARTY-NOTICES.txt";

/// Where the notices file is looked for instead of beside the program. For the tests: the product
/// never sets it.
pub struct NoticesPath(pub PathBuf);

impl Global for NoticesPath {}

/// How the program is installed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Install {
    /// In a Mac application: `<name>.app/Contents/MacOS/<program>`, data in `Contents/Resources`.
    MacApp,
    /// In a folder of its own (Windows): data beside the program.
    Folder,
}

impl Install {
    /// The kind of installation of this build.
    const HERE: Install = if cfg!(target_os = "macos") {
        Install::MacApp
    } else {
        Install::Folder
    };
}

/// Where the notices file of the installation holding `program` would be. `None` when `program` is
/// not installed that way (a Mac build run outside an application).
pub(crate) fn beside_program(program: &Path, install: Install) -> Option<PathBuf> {
    let folder = program.parent()?;
    let folder = match install {
        Install::MacApp => {
            let contents = folder.parent()?;
            if folder.file_name()? != "MacOS" || contents.file_name()? != "Contents" {
                return None;
            }
            contents.join("Resources")
        }
        Install::Folder => folder.to_path_buf(),
    };
    Some(folder.join(NOTICES_FILE_NAME))
}

/// The notices file of the running program, if there is one: a build that was not installed (a
/// development build) has none.
pub(crate) fn find(cx: &App) -> Option<PathBuf> {
    let path = match cx.try_global::<NoticesPath>() {
        Some(set) => Some(set.0.clone()),
        None => std::env::current_exe()
            .ok()
            .and_then(|program| beside_program(&program, Install::HERE)),
    };
    path.filter(|path| path.is_file())
}

/// Asks the system to open the notices file with its program for text files. `path` is what
/// [`find`] gave. The test platform records the path and opens nothing.
pub(crate) fn open(path: &Path, cx: &mut App) {
    cx.open_with_system(path);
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
