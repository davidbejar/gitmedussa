//! The commit graph view and the wiring of the commit loader to it.
//!
//! See "Graph view and loader wiring" in `crates/README.md`.

mod columns;
pub(crate) mod cut;
pub(crate) mod file_diff;
mod geometry;
mod hover_zone;
mod ignored_reads;
mod paint;
pub(crate) mod peeks;
mod record_at_rest;
mod refreshing;
mod rowtext;
pub(crate) mod scrollbar;
pub(crate) mod scrollbar_view;
mod search;
mod session;
mod snake;
pub(crate) mod stash_diff;
mod stash_head;
mod stash_snake;
mod summary;
mod tail;
pub(crate) mod text;
mod uncommitted;
mod view;
pub(crate) mod wip_diff;
mod wiring;

pub(crate) use columns::{Chosen, is_wide};
pub use peeks::PeekPort;
pub use refreshing::{STOPPED_RETRY_AFTER, UNWATCHED_CATCH_UP_QUIET};
pub(crate) use refreshing::{page_shown, refresh_now, running_origin};
pub use search::RowMark;
pub use session::{Checked, LoadStatus, OpenedHook, Session};
pub use summary::{CommitSummary, ParentLink};
#[allow(unused_imports)]
pub(crate) use uncommitted::{
    CountKind, ROW_LABEL, link_of_commit_row, operation_notice, row_parts,
};
pub use uncommitted::{HeadPos, UncommittedPlace, UncommittedSummary};
pub(crate) use view::SharedColumns;
pub use view::{
    Comparison, GraphEvent, GraphView, PaintedRows, PeekWanted, RefreshEvent, Selection,
    SelectionChanged, VisibilityChanged, bind_keys,
};
pub use wiring::{
    DetailsPort, PeekStart, StartLoad, StartPeek, StartWorker, open_main_window_with_loader,
    open_main_window_with_options, open_main_window_with_peek, open_main_window_with_refresh,
    open_main_window_with_work_tree, open_main_window_with_worker, real_loader, real_peek,
    real_worker,
};
pub(crate) use wiring::{RepositoryScope, Starters, start_page};
