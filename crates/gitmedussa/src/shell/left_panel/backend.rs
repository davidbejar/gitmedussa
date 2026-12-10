//! What the panel asks of Git, behind a small trait so that a test can stand in for it: the
//! names of the remotes (which need the repository opened) and the ahead and behind step.

use gitmedussa_core::panel::{
    list_remotes, start_tracking, Tracking, TrackingPolicy, TrackingSession,
};
use gitmedussa_core::{Git, Repository, Result, RunOrigin};
use std::any::Any;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Where the ahead and behind results go, on a thread that does the work: the partial results
/// first, then the complete one or the failure. Nothing more is sent once the step was stopped
/// by dropping what [`PanelBackend::start_tracking`] returned. It must not block.
pub type TrackingSink = Box<dyn Fn(Result<Tracking>) + Send>;

/// The Git work of the left panel.
pub trait PanelBackend: Send + Sync {
    /// Opens the repository around `folder` and lists its remotes. Blocking: the panel calls it
    /// on a background thread. `None` when the repository cannot be opened (the panel then draws
    /// without remote names and without ahead and behind counts).
    fn open(&self, folder: &Path) -> Option<Vec<String>>;

    /// Starts the ahead and behind step for the repository that [`PanelBackend::open`] opened.
    /// Returns at once. The value returned stops the step when it is dropped. `None` when the
    /// step could not be started.
    fn start_tracking(
        &self,
        folder: &Path,
        checked_out: Option<String>,
        policy: TrackingPolicy,
        sink: TrackingSink,
    ) -> Option<Box<dyn Any>>;

    /// [`PanelBackend::start_tracking`] with Git's runs started by `origin`: an automatic
    /// refresh's counts stop by themselves after the refresh's period of silence, the user's
    /// ask the user. A backend that does not tell the origins apart need not implement it.
    fn start_tracking_as(
        &self,
        folder: &Path,
        checked_out: Option<String>,
        policy: TrackingPolicy,
        _origin: RunOrigin,
        sink: TrackingSink,
    ) -> Option<Box<dyn Any>> {
        self.start_tracking(folder, checked_out, policy, sink)
    }

    /// Tells the ahead and behind steps of `folder` which local branches the panel shows now,
    /// in the order shown (names like `feature/x`): what still waits to be counted is counted
    /// in that order, after the checked-out branch. It never starts a step again, and a branch
    /// already counted is not counted again.
    fn focus_tracking(&self, _folder: &Path, _branches: Vec<String>) {}

    /// Lists the remotes of the repository that [`PanelBackend::open`] opened again, with Git's
    /// runs started by `origin` (a refresh's). Blocking. `None` when it was not opened or the
    /// list cannot be read.
    fn remotes(&self, _folder: &Path, _origin: RunOrigin) -> Option<Vec<String>> {
        None
    }

    /// Lets go of what [`PanelBackend::open`] kept for `folder`. Called when the panel no longer
    /// shows that repository. Does nothing for a folder that was not opened.
    fn close(&self, _folder: &Path) {}
}

/// The backend that runs the installed `git`. It keeps each repository it opened, so the step
/// does not open it again.
#[derive(Default)]
pub struct RealBackend {
    repositories: Mutex<HashMap<PathBuf, Repository>>,
}

impl RealBackend {
    /// The ahead and behind session of the repository open at `folder` (tests read it).
    pub fn session(&self, folder: &Path) -> Option<TrackingSession> {
        let _ = folder;
        None
    }
}

impl PanelBackend for RealBackend {
    fn open(&self, folder: &Path) -> Option<Vec<String>> {
        let repository = Git::start(None).ok()?.open(folder).ok()?;
        let remotes = list_remotes(&repository).unwrap_or_default();
        self.repositories
            .lock()
            .ok()?
            .insert(folder.to_path_buf(), repository);
        Some(remotes)
    }

    fn remotes(&self, folder: &Path, origin: RunOrigin) -> Option<Vec<String>> {
        let repository = self.repositories.lock().ok()?.get(folder)?.clone();
        list_remotes(&repository.with_origin(origin)).ok()
    }

    fn start_tracking(
        &self,
        folder: &Path,
        checked_out: Option<String>,
        policy: TrackingPolicy,
        sink: TrackingSink,
    ) -> Option<Box<dyn Any>> {
        self.start_tracking_as(folder, checked_out, policy, RunOrigin::User, sink)
    }

    fn start_tracking_as(
        &self,
        folder: &Path,
        checked_out: Option<String>,
        policy: TrackingPolicy,
        origin: RunOrigin,
        sink: TrackingSink,
    ) -> Option<Box<dyn Any>> {
        let repository = self.repositories.lock().ok()?.get(folder)?.clone();
        let repository = repository.with_origin(origin);
        let handle = start_tracking(
            repository,
            checked_out,
            policy,
            TrackingSession::new(),
            sink,
        )
        .ok()?;
        Some(Box::new(handle))
    }

    fn close(&self, folder: &Path) {
        if let Ok(mut repositories) = self.repositories.lock() {
            repositories.remove(folder);
        }
    }
}
