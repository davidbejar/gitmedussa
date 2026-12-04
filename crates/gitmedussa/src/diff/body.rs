//! The body of the diff: the rows of one layout, painted by one canvas.

use super::rows::Layout;
use gpui::SharedString;

/// What kind of row was painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaintedKind {
    /// A hunk header.
    Header,
    /// An unchanged line.
    Context,
    /// A removed line (unified).
    Removed,
    /// An added line (unified).
    Added,
    /// A changed row of the split layout: a removed line, an added line, or both.
    Changed,
}

/// One row of the last frame.
#[derive(Clone, Debug, PartialEq)]
pub struct PaintedRow {
    /// The row number in the layout.
    pub row: u32,
    /// Its top, in pixels from the top of the body.
    pub top: f32,
    /// Its height.
    pub height: f32,
    /// What it is.
    pub kind: PaintedKind,
    /// The old line number shown (1-based), if any.
    pub old: Option<u32>,
    /// The new line number shown (1-based), if any.
    pub new: Option<u32>,
    /// The text that was shaped: in the unified layout, the one text in `[0]`; in the split
    /// layout, the old side in `[0]` and the new side in `[1]`.
    pub texts: [Option<SharedString>; 2],
}

/// What the last frame laid out and painted: refilled every frame into one reused buffer, so it
/// costs nothing proportional to the document. For tests and for debugging.
#[derive(Clone, Debug, Default)]
pub struct PaintedBody {
    /// The layout painted; `None` before the first frame with a text diff.
    pub layout: Option<Layout>,
    /// The visible rows, top to bottom.
    pub rows: Vec<PaintedRow>,
    /// The longest text handed to the text system in this frame, in bytes.
    pub longest_shaped_bytes: usize,
    /// How many texts were shaped (cache misses) in this frame.
    pub shaped: usize,
    /// The shaped texts the cache holds after this frame.
    pub cache_len: usize,
    /// How far the text of the rows was scrolled to the left, in pixels: one value for both
    /// sides of a split row.
    pub text_scroll_left: f32,
}
