//! Stub.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::hub::Hub;
use super::CannotWatch;

pub(super) struct Backend;

impl Backend {
    pub(super) fn start(_hub: &Arc<Hub>) -> Result<Backend, CannotWatch> {
        Err(CannotWatch::Unsupported)
    }

    #[cfg(test)]
    pub(super) fn inject_change(&self, _path: &Path) {}

    #[cfg(test)]
    pub(super) fn inject_overflow(&self) {}
}

pub(super) fn canonical_local_dir(_path: &Path) -> Result<PathBuf, CannotWatch> {
    Err(CannotWatch::Unsupported)
}
