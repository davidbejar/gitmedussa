//! The diff view: one file's diff in unified and split layouts, with the file header and its
//! switches, as in the approved mockup (docs/design/mockup/Diff.dc.html).

mod body;
mod choices;
mod demo;
mod display;
mod format;
mod messages;
mod model;
mod outcome;
mod rows;
mod scroll;
mod view;
mod width;

pub use body::{
    MarkKind, PaintedBody, PaintedKind, PaintedMark, PaintedRow, PaintedSticky, BOTTOM_PAD, CACHES,
    CACHE_SLACK, FOREGROUND_BUILD_HUNKS, FOREGROUND_BUILD_LINES,
};
pub use choices::{DiffChoices, DiffMode, SharedChoices};
pub use demo::{demo_document, demo_name, DEMOS, DEMO_VARIABLE};
pub(crate) use display::{display_line, truncation_marker};
pub use display::{MAX_LINE_BYTES, NO_NEWLINE_MARKER, TAB_WIDTH};
pub(crate) use format::{group_digits, human_size, size_with_bytes};
pub use model::{
    BinaryDiff, BinarySide, ChangeStatus, DiffBody, DiffDocument, DiffHeader, DiffSource, Md5State,
    Side, SubmoduleDiff, TextDiff, TooLargeDiff, UnchangedReason,
};
pub use outcome::{
    document_for, header_for, md5_not_queued, md5_state, status_of, work_tree_document,
};
pub use rows::{Layout, HEADER_H, HUNK_GAP, LINE_H};
pub(crate) use scroll::{scrollbar, Axis, ScrollState};
pub(crate) use view::KEY_CONTEXT;
pub(crate) use view::{
    action_button, checkbox, panel, quiet, segment, segmented, status_colour, title,
};
pub use view::{bind_diff_keys, DiffEvent, DiffView, Scroll};
