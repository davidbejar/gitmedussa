//! The commit graph view and the wiring of the commit loader to it.
//!
//! See "Graph view and loader wiring" in `crates/README.md`.

mod session;

pub use session::{LoadStatus, Session};
