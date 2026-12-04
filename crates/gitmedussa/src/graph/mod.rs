//! The commit graph view and the wiring of the commit loader to it.
//!
//! See "Graph view and loader wiring" in `crates/README.md`.

mod columns;
mod geometry;
mod paint;
mod rowtext;
pub(crate) mod scrollbar;
mod scrollbar_view;
mod session;
mod text;
mod view;
mod wiring;

pub use session::{LoadStatus, Session};
pub use view::{bind_keys, GraphEvent, GraphView, PaintedRows, Selection};
pub(crate) use wiring::RepositoryScope;
pub use wiring::{
    open_main_window_with_loader, open_main_window_with_options, real_loader, StartLoad,
};
