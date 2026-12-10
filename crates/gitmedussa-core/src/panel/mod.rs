//! The data behind the left panel: no UI, only plain values and pure functions.
//!
//! The pieces, in the order the view uses them:
//!
//! 1. [`list_remotes`] (one cheap `git remote` run) names the configured remotes, so that
//!    `origin/feature/x` and `my/fork/x` split into a remote and a branch correctly.
//! 2. [`PanelModel::build`] turns the loaded refs ([`GitRef`](crate::GitRef)) and the remote
//!    names into sections, remote groups and branch folders, sorted. It is rebuilt on every
//!    refresh.
//! 3. [`filter_model`] answers what a filter text leaves visible, as flags beside the model.
//! 4. [`FoldState`] remembers which sections, remote groups and folders are open (in memory
//!    only).
//! 5. [`flatten`] joins the model, the fold state, the filter result and the ahead/behind
//!    numbers into the flat list of [`PanelRow`]s that a virtual list draws.
//! 6. [`start_tracking`] computes ahead and behind in the background, after the panel is drawn,
//!    and never delays the first ref listing.
//!
//! # Collation
//!
//! Branch and folder names sort case-insensitively (Unicode simple lower-casing), ties broken
//! by the exact bytes, so the order is total and stable: `Alpha`, `alpha`, `beta`. Digits are
//! not read as numbers there (`item10` sorts before `item2`). Tags are the exception: they sort
//! by version number, see [`tag_order`].

mod collate;
mod filter;
mod fold;
mod model;
mod remotes;
mod rows;
mod tracking;
mod version;

pub use collate::cmp_names;
pub use filter::{filter_model, FilterResult};
pub use fold::{FoldKey, FoldState};
pub use model::{
    Folder, Node, NodeKind, PanelCounts, PanelEntry, PanelModel, RemoteGroup, Section, Tree,
};
pub use remotes::list_remotes;
pub use rows::{flatten, flatten_into, PanelRow, RowKind};
pub use tracking::{
    compute_tracking, compute_tracking_in, start_tracking, AheadBehind, Tracking, TrackingHandle,
    TrackingMode, TrackingPolicy, TrackingSession, TrackingStop, UpstreamState, BATCH_BRANCHES,
    BATCH_PROCESSES,
};
pub use version::tag_order;
