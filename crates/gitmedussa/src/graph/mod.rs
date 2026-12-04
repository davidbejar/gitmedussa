//! The commit graph view and the wiring of the commit loader to it.
//!
//! See "Graph view and loader wiring" in `crates/README.md`.

mod geometry;
mod session;
mod text;
mod view;
mod wiring;

pub use session::{LoadStatus, Session};
pub use view::{GraphEvent, GraphView};
pub use wiring::{open_main_window_with_loader, real_loader, StartLoad};
