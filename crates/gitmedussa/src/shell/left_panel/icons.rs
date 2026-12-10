//! The small icons of the left panel, drawn as stroked paths: the mockup's SVGs on a 24 by 24
//! grid, scaled to the size asked for. There is no asset source in the product, so they are
//! painted like the glyphs of the commit details panel.
//!
//! The pixels they paint are not observable on the test platform (the standing exception for
//! painting); where they sit in the rows is.

use gpui::{canvas, point, px, Bounds, IntoElement, PathBuilder, Pixels, Rgba, Styled, Window};

/// One step of an icon path, in the 24 by 24 grid.
#[derive(Clone, Copy)]
enum Op {
    /// Starts a new line at a point.
    M(f32, f32),
    /// A straight line to a point.
    L(f32, f32),
    /// A curve to the last two numbers, bent towards the first two.
    Q(f32, f32, f32, f32),
    /// A cubic curve to the last two numbers, with the two control points before.
    C(f32, f32, f32, f32, f32, f32),
    /// Closes the line back to where it started.
    Z,
    /// A whole circle: centre and radius.
    Circle(f32, f32, f32),
}

use Op::{Circle, C, L, M, Q, Z};

const CHEVRON_DOWN: &[Op] = &[M(6., 9.), L(12., 15.), L(18., 9.)];
const CHEVRON_RIGHT: &[Op] = &[M(9., 6.), L(15., 12.), L(9., 18.)];
const CHEVRON_LEFT: &[Op] = &[M(15., 6.), L(9., 12.), L(15., 18.)];
const LOCAL: &[Op] = &[
    M(5., 15.),
    L(5., 6.5),
    Q(5., 5., 6.5, 5.),
    L(17.5, 5.),
    Q(19., 5., 19., 6.5),
    L(19., 15.),
    Z,
    M(2.5, 18.5),
    L(21.5, 18.5),
];
const CLOUD: &[Op] = &[
    M(7.5, 18.5),
    L(17., 18.5),
    C(19.5, 18.5, 21.5, 16.8, 21.5, 14.5),
    C(21.5, 12.4, 19.8, 10.7, 17.6, 10.55),
    C(17.2, 7.9, 14.8, 6., 12., 6.),
    C(9., 6., 6.6, 8.3, 6.1, 11.4),
    C(4., 11.6, 2.4, 13.2, 2.4, 15.),
    C(2.4, 17., 4.5, 18.5, 7.5, 18.5),
    Z,
];
const STASH: &[Op] = &[
    M(3.5, 4.5),
    L(20.5, 4.5),
    L(20.5, 8.5),
    L(3.5, 8.5),
    Z,
    M(5., 8.5),
    L(5., 19.),
    Q(5., 20., 6., 20.),
    L(18., 20.),
    Q(19., 20., 19., 19.),
    L(19., 8.5),
    M(10., 12.5),
    L(14., 12.5),
];
const TAG: &[Op] = &[
    M(3.5, 12.),
    L(3.5, 4.5),
    Q(3.5, 3.5, 4.5, 3.5),
    L(12., 3.5),
    L(20.5, 12.),
    L(12., 20.5),
    Z,
    Circle(8., 8., 1.3),
];
const FOLDER: &[Op] = &[
    M(3.5, 7.),
    Q(3.5, 5.5, 5., 5.5),
    L(9.2, 5.5),
    L(11.2, 7.5),
    L(19., 7.5),
    Q(20.5, 7.5, 20.5, 9.),
    L(20.5, 17.5),
    Q(20.5, 19., 19., 19.),
    L(5., 19.),
    Q(3.5, 19., 3.5, 17.5),
    Z,
];
const BRANCH: &[Op] = &[
    Circle(6., 5., 2.2),
    Circle(6., 19., 2.2),
    Circle(18., 7., 2.2),
    M(6., 7.2),
    L(6., 16.8),
    M(18., 9.2),
    C(18., 14.2, 12., 13.6, 6.8, 17.4),
];
const TICK: &[Op] = &[M(5., 12.5), L(9.5, 17.), L(19., 7.)];
const ARROW_UP: &[Op] = &[
    M(12., 19.),
    L(12., 5.),
    M(6.5, 10.5),
    L(12., 5.),
    L(17.5, 10.5),
];
const ARROW_DOWN: &[Op] = &[
    M(12., 5.),
    L(12., 19.),
    M(6.5, 13.5),
    L(12., 19.),
    L(17.5, 13.5),
];
const FILTER: &[Op] = &[
    M(4., 6.),
    L(20., 6.),
    M(7., 12.),
    L(17., 12.),
    M(10., 18.),
    L(14., 18.),
];

const SEARCH: &[Op] = &[Circle(11., 11., 6.5), M(20., 20.), L(15.8, 15.8)];

/// Which icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    /// A fold arrow pointing down: the thing is open.
    ChevronDown,
    /// A fold arrow pointing right: the thing is folded.
    ChevronRight,
    /// An arrow pointing left: the strip of the collapsed right panel.
    ChevronLeft,
    /// The Local section.
    Local,
    /// The Remote section and a remote group.
    Cloud,
    /// The Stashes section and a stash.
    Stash,
    /// The Tags section and a tag.
    Tag,
    /// A branch folder.
    Folder,
    /// A branch.
    Branch,
    /// The mark of the checked-out branch.
    Tick,
    /// Commits ahead.
    ArrowUp,
    /// Commits behind.
    ArrowDown,
    /// The filter box's icon.
    Filter,
    /// The search box's icon: a magnifying glass.
    Search,
}

impl Icon {
    fn ops(self) -> &'static [Op] {
        match self {
            Icon::ChevronDown => CHEVRON_DOWN,
            Icon::ChevronRight => CHEVRON_RIGHT,
            Icon::ChevronLeft => CHEVRON_LEFT,
            Icon::Local => LOCAL,
            Icon::Cloud => CLOUD,
            Icon::Stash => STASH,
            Icon::Tag => TAG,
            Icon::Folder => FOLDER,
            Icon::Branch => BRANCH,
            Icon::Tick => TICK,
            Icon::ArrowUp => ARROW_UP,
            Icon::ArrowDown => ARROW_DOWN,
            Icon::Filter => FILTER,
            Icon::Search => SEARCH,
        }
    }
}

/// An icon `size` pixels square, drawn with a line `stroke` wide on the 24 unit grid, in `color`.
pub fn icon(which: Icon, size: f32, stroke: f32, color: Rgba) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| paint(which.ops(), bounds, stroke, color, window),
    )
    .flex_none()
    .size(px(size))
}

fn paint(ops: &[Op], bounds: Bounds<Pixels>, stroke: f32, color: Rgba, window: &mut Window) {
    let scale = f32::from(bounds.size.width) / 24.;
    let at = |x: f32, y: f32| point(bounds.left() + px(x * scale), bounds.top() + px(y * scale));
    let mut path = PathBuilder::stroke(px((stroke * scale).max(1.)));
    for op in ops {
        match *op {
            M(x, y) => path.move_to(at(x, y)),
            L(x, y) => path.line_to(at(x, y)),
            Q(cx, cy, x, y) => path.curve_to(at(x, y), at(cx, cy)),
            C(c1x, c1y, c2x, c2y, x, y) => {
                path.cubic_bezier_to(at(x, y), at(c1x, c1y), at(c2x, c2y))
            }
            Z => path.close(),
            Circle(cx, cy, r) => {
                // Four cubic curves, the usual 0.5523 of the radius for the control points.
                let k = 0.5523 * r;
                path.move_to(at(cx + r, cy));
                path.cubic_bezier_to(at(cx, cy + r), at(cx + r, cy + k), at(cx + k, cy + r));
                path.cubic_bezier_to(at(cx - r, cy), at(cx - k, cy + r), at(cx - r, cy + k));
                path.cubic_bezier_to(at(cx, cy - r), at(cx - r, cy - k), at(cx - k, cy - r));
                path.cubic_bezier_to(at(cx + r, cy), at(cx + k, cy - r), at(cx + r, cy - k));
                path.close();
            }
        }
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}
