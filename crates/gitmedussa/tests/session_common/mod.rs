//! Helpers of the tests of saving and restoring: a settings folder of its own in the temporary
//! folder (a test never touches the settings of the person who runs it), a write that is counted,
//! and settings built from folder names.
#![allow(dead_code)]

use gitmedussa::SaveWriter;
use gitmedussa_core::settings::{lexical_id, PendingSave, Settings, SettingsStore, TabSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// A folder that is removed when the value is dropped.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(name: &str) -> TempDir {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "gitmedussa-session-{}-{}-{name}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&dir).expect("a temporary folder");
        TempDir(dir)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// The settings file in the folder.
    pub fn file(&self) -> PathBuf {
        self.0.join(gitmedussa_core::settings::FILE_NAME)
    }

    /// The store on this folder.
    pub fn store(&self) -> SettingsStore {
        SettingsStore::open(Some(self.0.clone()))
    }

    /// What the file holds now.
    pub fn text(&self) -> String {
        std::fs::read_to_string(self.file()).unwrap_or_default()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A write that counts how often it ran and does the real write.
pub fn counting_writer() -> (SaveWriter, Arc<AtomicUsize>) {
    let count = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&count);
    let writer: SaveWriter = Arc::new(move |pending: PendingSave| {
        seen.fetch_add(1, Ordering::SeqCst);
        pending.write()
    });
    (writer, count)
}

pub fn writes(count: &AtomicUsize) -> usize {
    count.load(Ordering::SeqCst)
}

pub fn folder(name: &str) -> PathBuf {
    PathBuf::from("projects").join(name)
}

/// Settings with these tabs (folder names), the active one and these recents.
pub fn settings(tabs: &[&str], active: usize, recents: &[&str]) -> Settings {
    let mut settings = Settings::new();
    settings.tabs = TabSet::from_parts(
        tabs.iter().map(|name| folder(name)).collect(),
        Some(active),
        recents.iter().map(|name| folder(name)).collect(),
        |path: &Path| lexical_id(path),
    );
    settings
}
