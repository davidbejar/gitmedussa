//! The file history screen: the commits that changed one file, with the diff of the selected one.
//! See the module documents of [`model`] (what the list holds) and the other files of this folder.

pub mod chunk;
pub mod diff_pane;
pub mod file_view;
pub mod layout;
pub mod list;
pub mod model;
pub mod points;
pub mod sides;
pub mod source;
pub mod strip;
pub mod text;
pub mod uncommitted;
pub mod view;

pub use points::{HistoryPoint, PointSink};
#[doc(hidden)]
pub use source::source_with_git_and_stall;
pub use source::{
    real_source, source_with_git, HistorySource, Message, Sender, SidesJob, StartHistory, Stop,
};
pub use view::{
    bind_history_keys, DiffWorker, HistoryEnv, HistoryEvent, HistorySelection, HistoryView,
    ViewKind,
};
