//! Finding the `git` program.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// Finds the `git` program. Not yet built.
pub fn find_git(_explicit: Option<&Path>) -> Result<PathBuf> {
    Err(Error::GitNotFound)
}
