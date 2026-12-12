//! Draggable dividers: the shared piece that every panel edge and column edge uses.
//!
//! (The full guide is written with the implementation.)

mod handle;
pub mod model;
mod sizes;

pub use handle::Divider;
pub use model::{Limits, Pane};
pub use sizes::{Settled, Sizes};

use gitmedussa_core::settings::LayoutKey;
use gpui::{Bounds, Pixels};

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
    /// The size the pane would have if its divider were under the pointer at `pointer_x`: the
    /// strip lies inside the pane along its inner edge, so the pane's outer edge is `shown`
    /// away from the strip's far edge.
    pub fn size_at(self, strip: Bounds<Pixels>, shown: f32, pointer_x: Pixels) -> f32 {
        let _ = (self, strip, shown, pointer_x);
        f32::NAN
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
