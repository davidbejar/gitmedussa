//! Platforms without a watcher: every start is [`CannotWatch::Unsupported`].

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::hub::Hub;
use super::CannotWatch;

/// Never built.
pub(super) struct Backend;

impl Backend {
    pub(super) fn start(_hub: &Arc<Hub>) -> Result<Backend, CannotWatch> {
        Err(CannotWatch::Unsupported)
    }
}

pub(super) fn canonical_local_dir(_path: &Path) -> Result<PathBuf, CannotWatch> {
    Err(CannotWatch::Unsupported)
}
