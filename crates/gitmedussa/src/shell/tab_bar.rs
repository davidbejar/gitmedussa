//! The tab bar: one tab, titled with the folder name.

use std::path::Path;

/// The title of the tab for the repository folder `path`: the last part of the path. A path with
/// no last part (a drive or filesystem root, `.` or `..`) is shown whole.
pub fn folder_title(path: &Path) -> String {
    match path.file_name() {
        Some(name) => name.to_string_lossy().into_owned(),
        None => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn the_title_is_the_folder_name() {
        let path = PathBuf::from("projects").join("notes");
        assert_eq!(folder_title(&path), "notes");
    }

    #[test]
    fn a_trailing_separator_does_not_change_the_title() {
        let path = PathBuf::from("projects").join("notes").join("");
        assert_eq!(folder_title(&path), "notes");
    }

    #[test]
    fn a_path_without_a_last_part_is_shown_whole() {
        let root = Path::new(std::path::MAIN_SEPARATOR_STR);
        assert_eq!(folder_title(root), std::path::MAIN_SEPARATOR_STR);
        assert_eq!(folder_title(Path::new(".")), ".");
        assert_eq!(folder_title(Path::new("..")), "..");
    }

    #[test]
    fn a_name_with_spaces_and_dots_is_kept() {
        assert_eq!(folder_title(Path::new("my repo.v2")), "my repo.v2");
    }
}
