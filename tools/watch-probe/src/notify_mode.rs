//! The `notify` crate watcher, with the recommended backend for the platform.

use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::Duration;

use notify::{Config, RecursiveMode, Watcher};

use crate::COUNTERS;

/// Starts watching `root` recursively. Returns the watcher, which must be kept alive.
pub fn start(root: &Path, latency_ms: u64) -> Result<notify::RecommendedWatcher, String> {
    let config = Config::default().with_fsevent_latency(Duration::from_millis(latency_ms));
    let mut watcher = notify::RecommendedWatcher::new(
        |result: notify::Result<notify::Event>| match result {
            Ok(event) => {
                COUNTERS.events.fetch_add(1, Ordering::Relaxed);
                if event.need_rescan() {
                    COUNTERS.rescans.fetch_add(1, Ordering::Relaxed);
                }
            }
            Err(_) => {
                COUNTERS.errors.fetch_add(1, Ordering::Relaxed);
            }
        },
        config,
    )
    .map_err(|e| format!("create: {e}"))?;
    watcher
        .watch(root, RecursiveMode::Recursive)
        .map_err(|e| format!("watch: {e}"))?;
    Ok(watcher)
}
