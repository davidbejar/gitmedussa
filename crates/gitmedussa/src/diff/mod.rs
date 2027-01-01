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
    BOTTOM_PAD, CACHE_SLACK, CACHES, FOREGROUND_BUILD_HUNKS, FOREGROUND_BUILD_LINES, MarkKind,
    PaintedBody, PaintedKind, PaintedMark, PaintedRow, PaintedSticky,
};
pub use choices::{DiffChoices, DiffMode, SharedChoices};
pub use demo::{DEMO_VARIABLE, DEMOS, demo_document, demo_name};
pub use display::{MAX_LINE_BYTES, NO_NEWLINE_MARKER, TAB_WIDTH};
pub(crate) use display::{display_line, truncation_marker};
pub(crate) use format::{group_digits, human_size, size_with_bytes};
pub use model::{
    BinaryDiff, BinarySide, ChangeStatus, DiffBody, DiffDocument, DiffHeader, DiffSource, Md5State,
    Side, SubmoduleDiff, TextDiff, TooLargeDiff, UnchangedReason,
};
pub use outcome::{
    document_for, header_for, md5_not_queued, md5_state, status_of, work_tree_document,
};
pub use rows::{HEADER_H, HUNK_GAP, LINE_H, Layout};
pub(crate) use scroll::{Axis, ScrollState, scrollbar};
pub(crate) use view::KEY_CONTEXT;
pub use view::{DiffEvent, DiffView, Scroll, bind_diff_keys};
pub(crate) use view::{
    action_button, checkbox, panel, quiet, segment, segmented, status_colour, title,
};
