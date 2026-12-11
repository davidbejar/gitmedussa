//! The history symbol, a clock face: drawn as the other small symbols of the panels are, from a
//! stroked path (there is no asset source in the product). Used by the History button of the diff
//! header and by the icon of a changed-file row.
//!
//! The pixels it paints are not observable on the test platform (the standing exception for
//! painting); where it is placed is.

use gpui::{canvas, point, px, Bounds, IntoElement, PathBuilder, Pixels, Rgba, Styled, Window};

/// A 13 by 13 clock outline in `color`.
pub fn history_icon(color: impl Into<Rgba>) -> impl IntoElement {
    let color = color.into();
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| paint_clock(bounds, color, window),
    )
    .flex_none()
    .size(px(13.))
}

fn paint_clock(bounds: Bounds<Pixels>, color: Rgba, window: &mut Window) {
    let mut path = PathBuilder::stroke(px(1.2));
    let centre = (6.5_f32, 6.5_f32);
    let radius = 5.4_f32;
    let at = |x: f32, y: f32| point(bounds.left() + px(x), bounds.top() + px(y));
    const SIDES: usize = 24;
    for step in 0..=SIDES {
        let angle = step as f32 / SIDES as f32 * std::f32::consts::TAU;
        let (x, y) = (
            centre.0 + radius * angle.cos(),
            centre.1 + radius * angle.sin(),
        );
        if step == 0 {
            path.move_to(at(x, y));
        } else {
            path.line_to(at(x, y));
        }
    }
    // The hands: up to twelve, along to four.
    path.move_to(at(6.5, 3.5));
    path.line_to(at(6.5, 6.5));
    path.line_to(at(8.6, 7.8));
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}
