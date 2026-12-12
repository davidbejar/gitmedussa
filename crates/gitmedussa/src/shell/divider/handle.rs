//! The element that grabs a divider.

use super::{Side, Sizes, Spec};
use gpui::{
    div, px, App, Entity, InteractiveElement, IntoElement, ParentElement, RenderOnce, Styled,
    Window,
};

/// A divider: a thin strip along the inner edge of a pane that can be dragged.
#[derive(IntoElement)]
pub struct Divider {
    id: &'static str,
    sizes: Entity<Sizes>,
    spec: Spec,
    side: Side,
    shown: f32,
    room: f32,
    offset: f32,
}

impl Divider {
    /// A divider for the pane `spec` on `side`, drawn `shown` wide this frame.
    pub fn new(
        id: &'static str,
        sizes: &Entity<Sizes>,
        spec: Spec,
        side: Side,
        shown: f32,
    ) -> Divider {
        Divider {
            id,
            sizes: sizes.clone(),
            spec,
            side,
            shown,
            room: f32::INFINITY,
            offset: 0.,
        }
    }

    /// The most the pane may take now (see [`super::model::room`]).
    pub fn room(mut self, room: f32) -> Divider {
        self.room = room;
        self
    }

    /// How far the pane starts from its edge of the parent (zero when it is flush with it).
    pub fn offset(mut self, offset: f32) -> Divider {
        self.offset = offset;
        self
    }
}

impl RenderOnce for Divider {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let _ = (
            &self.sizes,
            self.spec,
            self.side,
            self.shown,
            self.room,
            self.offset,
        );
        div().id(self.id).absolute().w(px(6.))
    }
}
