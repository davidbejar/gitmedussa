//! The commit graph view and the wiring of the commit loader to it.
//!
//! See "Graph view and loader wiring" in `crates/README.md`.

mod columns;
pub(crate) mod file_diff;
mod geometry;
mod paint;
mod rowtext;
pub(crate) mod scrollbar;
mod scrollbar_view;
mod session;
mod summary;
pub(crate) mod text;
mod view;
mod wiring;

pub use session::{LoadStatus, Session};
pub use summary::{CommitSummary, ParentLink};
pub use view::{bind_keys, GraphEvent, GraphView, PaintedRows, Selection, SelectionChanged};
pub(crate) use wiring::RepositoryScope;
pub use wiring::{
    open_main_window_with_details, open_main_window_with_loader, open_main_window_with_options,
    open_main_window_with_worker, real_details, real_loader, real_worker, DetailsPort,
    StartDetails, StartLoad, StartWorker,
};
