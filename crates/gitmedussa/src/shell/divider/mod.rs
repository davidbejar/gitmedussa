//! Draggable dividers: the shared piece that every panel edge and column edge uses.
//!
//! A divider is a thin strip along the inner edge of a pane. The user drags it to change the
//! pane's size, double-clicks it to put the size back to its default, and the size is saved in
//! the settings file, one set for all tabs. A view that wants one says three things: which saved
//! size it is, its limits, and how wide the pane is drawn now. The drag, the limits, the reset,
//! the shrinking in a small window and the saving come with it.
//!
//! # The pieces
//!
//! - [`Spec`]: a [`LayoutKey`] (the name of the saved size: left panel, right panel, history
//!   list, blame gutter) and its [`Limits`] (default, minimum, maximum, in logical pixels). A
//!   `const` per divider is the way to write it. (The graph's columns keep their own keys and
//!   their own code in `graph/columns.rs`.)
//! - [`Sizes`]: one entity per window that holds every wanted size and the collapsed flags. The
//!   main window makes it, fills it from the settings file, saves when it sends [`Settled`], and
//!   hands a clone of the `Entity<Sizes>` to every view that has a divider.
//! - [`model`]: the pure arithmetic. [`model::shown`] gives the sizes to draw in a row of a
//!   given length (a small window cuts them; the wanted sizes stay), [`model::room`] gives the
//!   most a pane may take in a drag.
//! - [`Divider`]: the element. It sits inside the parent that holds the pane, as a child.
//!
//! # Using it
//!
//! The parent must be `.relative()` and the pane must start at the parent's edge (for a pane
//! that does not, give [`Divider::offset`] the distance). The pane is `.flex_none()` with the
//! width `model::shown` gave. Everything that is read is read in `render`, so nothing runs
//! while nothing is dragged.
//!
//! ```ignore
//! // 1. Once: the spec of the divider, with its limits.
//! const HISTORY_LIST: Spec = Spec {
//!     key: LayoutKey::HistoryList,
//!     limits: Limits { default: 320., min: 200., max: 640. },
//! };
//! const VIEW_MIN: f32 = 360.; // what the flexible part keeps, when the row allows it
//!
//! // 2. In the view's constructor: keep the entity, and redraw when it changes (a reset, a
//! //    collapse). A drag redraws the window by itself.
//! cx.observe(&sizes, |_, _, cx| cx.notify()).detach();
//!
//! // 3. In `render`: work out what is drawn, and put the divider in the parent.
//! let total = f32::from(window.viewport_size().width); // see "Where the length comes from"
//! let wanted = self.sizes.read(cx).wanted(&HISTORY_LIST);
//! let pane = Pane { limits: HISTORY_LIST.limits, wanted };
//! let [shown] = model::shown(&[pane], total, VIEW_MIN);
//! let room = model::room(total, VIEW_MIN, 0.); // 0: the sum of the other panes' wanted sizes
//! div()
//!     .relative()
//!     .flex()
//!     .size_full()
//!     .child(div().flex_none().w(px(shown)).h_full() /* the pane */)
//!     .child(div().flex_1().min_w_0() /* the flexible part */)
//!     .child(Divider::new("history-divider", &self.sizes, HISTORY_LIST, Side::Left, shown).room(room))
//! ```
//!
//! With several panes in a row, give [`model::shown`] all of them in the order they give way
//! (the first is cut first), and give [`model::room`] the sum of what the others are wanted at. A
//! pane on the right of its divider (the right panel) uses [`Side::Right`]: dragging left makes it wider.
//!
//! # Where the length comes from
//!
//! `model::shown` and `model::room` need the length of the row. A view does not know its width in
//! `render`: the layout comes after it. What works:
//!
//! - A row that spans the window: `window.viewport_size().width` (the main window's row).
//! - A view in the centre: the owner that makes the room for it passes the width it computed
//!   (the main window does this for the graph, which gets it through `expect_width`), or the view
//!   keeps the width it measured in the last frame (a `canvas` that stores its bounds in a
//!   `Cell`) and notifies when it changes. Both cost one frame of delay on a resize.
//! - With no length at all, give `f32::INFINITY`: nothing is cut, the drag is held by the limits
//!   only, and there is no shrinking to fit. That is a limit of the piece, not a feature.
//!
//! # Rules for the parent and the owner
//!
//! - The strip is a child of a `.relative()` parent that does not scroll. If the parent scrolls,
//!   the strip scrolls with it.
//! - One strip per divider, never one per row. A column header or the pane's own frame holds it.
//! - The owner passes the available width down. Do not measure it in the child when the owner
//!   knows it; `f32::INFINITY` only where no owner knows.
//! - The strip blocks the mouse (not the wheel): a click on it never reaches the row under it.
//!   Do not put anything clickable over the strip.
//! - The limits must be finite with `min <= default <= max`. A debug build panics in
//!   [`Divider::new`] when they are not.
//! - A divider with no fixed default (one whose size is worked out from the content) must not use
//!   [`Sizes::wanted`]: it returns the default of the spec when nothing is saved, and a made-up
//!   default would be saved or shown as if the user had chosen it.
//!
//! # Tests for a new divider
//!
//! The host in `tests/divider_common/mod.rs` and the tests in `tests/divider_host.rs` show how.
//! A new divider has tests for:
//!
//! - a drag with the pane on each side of the strip (if it can be on either);
//! - the limits, both ends, and a drag past them;
//! - a single click changes nothing and writes nothing;
//! - a double-click resets, and settles once;
//! - a narrow window shows less and keeps the saved size;
//! - nothing is written while the pointer moves (advance past the save pause mid-drag);
//! - a click on the strip does not click the row under it, and the wheel still scrolls.
//!
//! # What the window does with it
//!
//! [`Sizes`] sends [`Settled`] when a drag ends (the pointer is released, over the strip or
//! anywhere else), when a double-click resets, and when a collapse flag changes. Never while a
//! drag moves. The main window saves on [`Settled`] through the usual write path: after the
//! pause, off the main thread. A window with no settings store saves nothing.
//!
//! # Working choices (fix round 0.5.1)
//!
//! The hit area is 6 pixels wide ([`HANDLE_WIDTH`]), inside the pane, so it never lies on
//! the flexible part. It is invisible at rest. Under the pointer a line of [`LINE_WIDTH`] (2
//! pixels) shows in the middle of it in the accent colour at 60 % ([`hover_line`]); while the
//! divider is dragged the line is the accent, solid ([`held_line`]), wherever the pointer is. Code
//! that draws its own dividers (the graph) uses the same two colours. The cursor is the
//! column-resize cursor, and it stays so while dragging.
//! A saved size over the maximum is drawn at the maximum and kept in the file as it was, until
//! the user drags. A size that is the default is saved as nothing.

mod handle;
pub mod model;
mod sizes;

pub use handle::{
    held_line, hover_line, rest_line, Divider, HANDLE_WIDTH, LINE_WIDTH, REST_WIDTH,
};
pub use model::{Limits, Pane};
pub use sizes::{Settled, Sizes};

use gitmedussa_core::settings::LayoutKey;
use gpui::{px, Bounds, Pixels};

/// Which side of its divider the pane lies on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The pane is on the left of the divider (the left panel, a list with the view to its
    /// right). Its size grows when the divider is dragged to the right.
    Left,
    /// The pane is on the right of the divider (the right panel). Its size grows when the
    /// divider is dragged to the left.
    Right,
}

impl Side {
    /// The size the pane would have if its edge were under the pointer at `pointer_x`. The strip
    /// lies inside the pane along its inner edge, so the pane's outer edge is `shown` away from
    /// the strip's far edge.
    pub fn size_at(self, strip: Bounds<Pixels>, shown: f32, pointer_x: Pixels) -> f32 {
        let shown = px(shown);
        match self {
            Side::Left => f32::from(pointer_x - (strip.right() - shown)),
            Side::Right => f32::from((strip.left() + shown) - pointer_x),
        }
    }
}

/// One divider: which saved size it is, and its limits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spec {
    /// The name of the saved size.
    pub key: LayoutKey,
    /// The default, minimum and maximum.
    pub limits: Limits,
}
