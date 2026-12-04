//! Finding the `git` program.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// Finds the `git` program and returns its absolute path. Does not run it (see
/// [`Git::start`](crate::Git::start) for the version check).
///
/// Not yet built.
pub fn find_git(_explicit: Option<&Path>) -> Result<PathBuf> {
    Err(Error::GitNotFound)
}

/// The first `git` in the folders of a PATH value. Not yet built.
fn search_path(_path_var: Option<&OsStr>, _file_name: &str) -> Option<PathBuf> {
    None
}

/// Where Git for Windows installs itself, from the environment. Not yet built.
fn windows_install_candidates(_var: impl Fn(&str) -> Option<std::ffi::OsString>) -> Vec<PathBuf> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    struct Dir(PathBuf);

    impl Dir {
        fn new(label: &str) -> Dir {
            let path = std::env::temp_dir()
                .join(format!("gitmedussa-locate-{}-{label}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
            Dir(path)
        }

        fn with_file(self, name: &str) -> Dir {
            let file = self.0.join(name);
            std::fs::write(&file, b"").unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            self
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn path_var(dirs: &[&Path]) -> OsString {
        std::env::join_paths(dirs).unwrap()
    }

    #[test]
    fn the_first_folder_on_path_with_git_wins() {
        let empty = Dir::new("empty");
        let first = Dir::new("first").with_file("git-test");
        let second = Dir::new("second").with_file("git-test");
        let var = path_var(&[&empty.0, &first.0, &second.0]);
        assert_eq!(
            search_path(Some(&var), "git-test"),
            Some(first.0.join("git-test"))
        );
    }

    #[test]
    fn relative_and_empty_path_entries_are_skipped() {
        // A relative entry would be looked up from the working folder, which may be a
        // repository someone else made: never run a `git` from there.
        let here = Dir::new("relative").with_file("git-test");
        let var = OsString::from(if cfg!(windows) {
            ".;;relative"
        } else {
            ".::relative"
        });
        let old = std::env::current_dir().unwrap();
        // Only this test changes the working folder, and it restores it at once.
        std::env::set_current_dir(&here.0).unwrap();
        let found = search_path(Some(&var), "git-test");
        std::env::set_current_dir(old).unwrap();
        assert_eq!(found, None);
    }

    #[test]
    fn a_folder_named_git_is_not_the_program() {
        let dir = Dir::new("folder-named-git");
        std::fs::create_dir(dir.0.join("git-test")).unwrap();
        let var = path_var(&[&dir.0]);
        assert_eq!(search_path(Some(&var), "git-test"), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_cannot_be_run_is_skipped() {
        use std::os::unix::fs::PermissionsExt;
        let dir = Dir::new("not-executable");
        let file = dir.0.join("git-test");
        std::fs::write(&file, b"").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        let var = path_var(&[&dir.0]);
        assert_eq!(search_path(Some(&var), "git-test"), None);
    }

    #[test]
    fn no_path_finds_nothing() {
        assert_eq!(search_path(None, "git-test"), None);
    }

    #[test]
    fn git_for_windows_is_looked_for_where_its_installer_puts_it() {
        let var = |name: &str| -> Option<OsString> {
            match name {
                "ProgramW6432" => Some(r"C:\Program Files".into()),
                "ProgramFiles" => Some(r"C:\Program Files".into()),
                "ProgramFiles(x86)" => Some(r"C:\Program Files (x86)".into()),
                "LOCALAPPDATA" => Some(r"C:\Users\me\AppData\Local".into()),
                _ => None,
            }
        };
        let expected: Vec<PathBuf> = [
            r"C:\Program Files",
            r"C:\Program Files (x86)",
            r"C:\Users\me\AppData\Local\Programs",
        ]
        .iter()
        .map(|base| Path::new(base).join("Git").join("cmd").join("git.exe"))
        .collect();
        assert_eq!(windows_install_candidates(var), expected);
    }

    #[test]
    fn missing_variables_give_fewer_candidates() {
        let var = |name: &str| -> Option<OsString> {
            (name == "ProgramFiles").then(|| OsString::from(r"D:\Apps"))
        };
        assert_eq!(
            windows_install_candidates(var),
            vec![Path::new(r"D:\Apps")
                .join("Git")
                .join("cmd")
                .join("git.exe")]
        );
    }
}
