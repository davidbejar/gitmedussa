//! The wanted sizes of all dividers and the collapsed side panels, in one entity.

use super::{model, Side, Spec};
use gitmedussa_core::settings::{LayoutKey, LayoutSettings};
use gpui::{Context, EventEmitter};

/// Sent when a change is final and worth saving: a drag ended, a reset, a collapse change.
/// Never sent while a drag moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settled;

/// The sizes the user wants (one set for all tabs), the collapsed flags, and the drag in progress.
///
/// The entity notifies on every change, so a view that draws from it observes it; it sends
/// [`Settled`] when the change is final, which is what the window saves on. Nothing in it runs
/// while nothing changes: no timer, no task.
pub struct Sizes {
    /// What is wanted and saved, as it was set (a size over the maximum stays as it was).
    saved: LayoutSettings,
    /// A size changed since the last [`Settled`].
    dirty: bool,
    /// The divider a drag has started on.
    dragging: Option<LayoutKey>,
}

impl EventEmitter<Settled> for Sizes {}

impl Sizes {
    /// Sizes that start as `saved`.
    pub fn new(saved: LayoutSettings) -> Sizes {
        Sizes {
            saved,
            dirty: false,
            dragging: None,
        }
    }

    /// Takes in `saved` (the settings file read at start), with no [`Settled`].
    pub fn load(&mut self, saved: LayoutSettings, cx: &mut Context<Self>) {
        self.saved = saved;
        self.dirty = false;
        cx.notify();
    }

    /// The size wanted for `spec`: the saved size or the default, cut to the limits. This is
    /// not what is drawn in a short row: see [`model::shown`].
    pub fn wanted(&self, spec: &Spec) -> f32 {
        let size = self.saved.size(spec.key).unwrap_or(spec.limits.default);
        spec.limits.clamp(size)
    }

    /// A drag asks for `asked` (what the pointer says) with `room` to take: the wanted size
    /// follows, inside the limits and the room. It is saved as the default (nothing) when it is
    /// the default. No [`Settled`]: that is for [`Sizes::settle`].
    pub fn drag_to(&mut self, spec: &Spec, asked: f32, room: f32, cx: &mut Context<Self>) {
        let value = model::dragged(spec.limits, asked, room, self.wanted(spec));
        let size = (value != spec.limits.default).then_some(value);
        if self.saved.size(spec.key) != size {
            self.saved.set_size(spec.key, size);
            self.dirty = true;
            cx.notify();
        }
    }

    /// A drag of `key` has started (the divider is drawn as held while it lasts).
    pub fn begin_drag(&mut self, key: LayoutKey, cx: &mut Context<Self>) {
        self.dragging = Some(key);
        cx.notify();
    }

    /// The divider being dragged, if any.
    pub fn dragging(&self) -> Option<LayoutKey> {
        self.dragging
    }

    /// The pointer was released (or a click ended): the drag is over, and if it changed
    /// something [`Settled`] is sent, once.
    pub fn settle(&mut self, cx: &mut Context<Self>) {
        if self.dragging.take().is_some() {
            cx.notify();
        }
        if std::mem::take(&mut self.dirty) {
            cx.emit(Settled);
        }
    }

    /// Puts `spec` back to its default, and settles.
    pub fn reset(&mut self, spec: &Spec, cx: &mut Context<Self>) {
        if self.saved.size(spec.key).is_some() {
            self.saved.set_size(spec.key, None);
            self.dirty = true;
            cx.notify();
        }
        self.settle(cx);
    }

    /// Whether the panel on `side` is collapsed.
    pub fn collapsed(&self, side: Side) -> bool {
        match side {
            Side::Left => self.saved.left_collapsed,
            Side::Right => self.saved.right_collapsed,
        }
    }

    /// Collapses or opens the panel on `side`; a change is settled at once.
    pub fn set_collapsed(&mut self, side: Side, collapsed: bool, cx: &mut Context<Self>) {
        if self.collapsed(side) == collapsed {
            return;
        }
        match side {
            Side::Left => self.saved.left_collapsed = collapsed,
            Side::Right => self.saved.right_collapsed = collapsed,
        }
        cx.notify();
        cx.emit(Settled);
    }

    /// What is saved: the wanted sizes as they were set (a default is `None`) and the flags.
    pub fn to_settings(&self) -> LayoutSettings {
        self.saved
    }
}
