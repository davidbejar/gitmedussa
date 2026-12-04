//! The small drawn symbols of the panel: the status glyph of a file (a rounded square with a
//! plus, a dot, a minus or an arrow in it) and the folder of the tree view. As the mockup's
//! SVGs, built from elements and a stroked path; there is no asset source in the product.
//!
//! The pixels they paint are not observable on the test platform (the standing exception for
//! painting); their placement in the rows is.

use crate::theme;
use gitmedussa_core::ChangeStatus;
use gpui::{canvas, div, point, px, Bounds, PathBuilder, Pixels, Rgba, Window};
use gpui::{IntoElement, ParentElement, Styled};

/// The colour of a status, as the mockup's `status()` gives it.
pub fn status_color(status: ChangeStatus) -> Rgba {
    match status {
        ChangeStatus::Added => theme::added(),
        ChangeStatus::Modified | ChangeStatus::TypeChanged => theme::modified(),
        ChangeStatus::Deleted => theme::deleted(),
        ChangeStatus::Renamed => theme::renamed(),
    }
}

/// A 14 by 14 status glyph. A change of kind is drawn as a modification.
pub fn status_glyph(status: ChangeStatus) -> impl IntoElement {
    let color = status_color(status);
    let bar = |left: f32, top: f32, width: f32, height: f32| {
        div()
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(width))
            .h(px(height))
            .rounded(px(0.7))
            .bg(color)
    };
    // The box has a one-pixel border, so the inside is 12 by 12 and its centre is (6, 6).
    let frame = div()
        .relative()
        .flex_none()
        .size(px(14.))
        .rounded(px(3.))
        .border_1()
        .border_color(color);
    match status {
        ChangeStatus::Added => frame
            .child(bar(3.5, 5.3, 5., 1.4))
            .child(bar(5.3, 3.5, 1.4, 5.)),
        ChangeStatus::Deleted => frame.child(bar(3.5, 5.3, 5., 1.4)),
        ChangeStatus::Modified | ChangeStatus::TypeChanged => frame.child(
            div()
                .absolute()
                .left(px(4.3))
                .top(px(4.3))
                .size(px(3.4))
                .rounded_full()
                .border_1()
                .border_color(color),
        ),
        ChangeStatus::Renamed => frame.child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| paint_arrow(bounds, color, window),
            )
            .absolute()
            .size_full(),
        ),
    }
}

/// An arrow pointing right, in the box.
fn paint_arrow(bounds: Bounds<Pixels>, color: Rgba, window: &mut Window) {
    let mut path = PathBuilder::stroke(px(1.4));
    let at = |x: f32, y: f32| point(bounds.left() + px(x), bounds.top() + px(y));
    path.move_to(at(2.5, 6.));
    path.line_to(at(7.5, 6.));
    path.move_to(at(5.5, 4.));
    path.line_to(at(7.5, 6.));
    path.line_to(at(5.5, 8.));
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// A 13 by 13 folder outline.
pub fn folder_icon(color: Rgba) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let mut path = PathBuilder::stroke(px(1.2));
            let at = |x: f32, y: f32| point(bounds.left() + px(x), bounds.top() + px(y));
            path.move_to(at(1.5, 3.));
            path.line_to(at(5., 3.));
            path.line_to(at(6.5, 4.5));
            path.line_to(at(11.5, 4.5));
            path.line_to(at(11.5, 10.5));
            path.line_to(at(1.5, 10.5));
            path.close();
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(13.))
}
