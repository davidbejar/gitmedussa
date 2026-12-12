//! The wanted sizes of all dividers and the collapsed side panels, in one entity.

use super::{Side, Spec};
use gitmedussa_core::settings::{LayoutKey, LayoutSettings};
use gpui::{Context, EventEmitter};

/// Sent when a change is final and worth saving: a drag ended, a reset, a collapse change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settled;

/// The sizes the user wants (one set for all tabs), the collapsed flags, and the drag in progress.
pub struct Sizes {
    saved: LayoutSettings,
}

impl EventEmitter<Settled> for Sizes {}

impl Sizes {
    /// Sizes that start as `saved`.
    pub fn new(saved: LayoutSettings) -> Sizes {
        Sizes { saved }
    }

    /// Takes in `saved` (the settings file read at start), with no event.
    pub fn load(&mut self, saved: LayoutSettings, cx: &mut Context<Self>) {
        let _ = (saved, cx);
    }

    /// The size wanted for `spec`, cut to its limits.
    pub fn wanted(&self, spec: &Spec) -> f32 {
        let _ = spec;
        0.
    }

    /// A drag asks for `asked` (what the pointer says) with `room` to take.
    pub fn drag_to(&mut self, spec: &Spec, asked: f32, room: f32, cx: &mut Context<Self>) {
        let _ = (spec, asked, room, cx);
    }

    /// A drag of `key` has started.
    pub fn begin_drag(&mut self, key: LayoutKey, cx: &mut Context<Self>) {
        let _ = (key, cx);
    }

    /// The divider being dragged, if any.
    pub fn dragging(&self) -> Option<LayoutKey> {
        None
    }

    /// The pointer was released: if a drag changed something, [`Settled`] is sent once.
    pub fn settle(&mut self, cx: &mut Context<Self>) {
        let _ = cx;
    }

    /// Puts `spec` back to its default, and settles.
    pub fn reset(&mut self, spec: &Spec, cx: &mut Context<Self>) {
        let _ = (spec, cx);
    }

    /// Whether the panel on `side` is collapsed.
    pub fn collapsed(&self, side: Side) -> bool {
        let _ = side;
        false
    }

    /// Collapses or opens the panel on `side`, and settles.
    pub fn set_collapsed(&mut self, side: Side, collapsed: bool, cx: &mut Context<Self>) {
        let _ = (side, collapsed, cx);
    }

    /// What is saved: the wanted sizes as they were set (a default is `None`) and the flags.
    pub fn to_settings(&self) -> LayoutSettings {
        self.saved
    }
}
