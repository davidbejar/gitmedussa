//! Shared data core for the gitMedussa UI toolkit probes.
//!
//! Both probes (GPUI and Slint) load the same [`snapshot::Snapshot`] file and draw rows obtained
//! through the same pull-based row API, so the comparison measures the toolkits and not the data
//! path. See `README.md` for the full description.

pub mod date;
pub mod diff;
pub mod generate;
pub mod history;
pub mod layout;
pub mod loader;
pub mod rng;
pub mod rows;
pub mod snapshot;
