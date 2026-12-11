//! The gitMedussa mark (`docs/design/logo/gitmedussa-mark.svg`) painted as paths, shape by shape,
//! on the mark's own 120 by 120 grid. No image is decoded and nothing is held: the table is
//! constant data and the paths are built in the frame that paints them.
//!
//! The mark is drawn for a dark ground: its eyes, the gaps where two snakes cross and the centres
//! of its three nodes are painted in the ground's colour. That colour is a parameter
//! ([`Ink::Knockout`]) so the mark sits on any card without a tile behind it.
//!
//! The pixels it paints are not observable on the test platform (the standing exception for
//! painting). What is checked is the table: a small parser in the tests reads every element of the
//! SVG file and compares its steps, coordinates, radius, colours, stroke width and order with
//! [`SHAPES`] exactly; it fails on any command or attribute it does not know. How the paths look
//! once painted (anti-aliasing, the fill rule) is checked by eye only.

use crate::shell::left_panel::icons::{trace, Op, Op::Circle, Op::C, Op::L, Op::M, Op::Q, Op::Z};
use gpui::{
    canvas, point, px, Bounds, IntoElement, LineCap, LineJoin, PathBuilder, PathStyle, Pixels,
    Rgba, StrokeOptions, Styled, Window,
};

/// A colour of the mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ink {
    /// A fixed colour, `0xrrggbb`.
    Rgb(u32),
    /// The colour of whatever the mark is painted on.
    Knockout,
}

/// One element of the SVG: a path or a circle, filled, stroked or both (fill first).
pub(crate) struct Shape {
    pub(crate) ops: &'static [Op],
    pub(crate) fill: Option<Ink>,
    /// The line's colour and width, in grid units.
    pub(crate) stroke: Option<(Ink, f32)>,
}

/// The mark's elements, in the order of the SVG file (later ones are painted over earlier ones).
pub(crate) const SHAPES: &[Shape] = &[
    Shape {
        ops: &[
            M(46., 82.),
            L(46., 80.),
            Q(46., 72., 38., 72.),
            L(34., 72.),
            Q(26., 72., 26., 64.),
            L(26., 41.),
        ],
        fill: None,
        stroke: Some((Ink::Rgb(0xff9a3d), 6.0)),
    },
    Shape {
        ops: &[
            M(74., 82.),
            L(74., 80.),
            Q(74., 72., 82., 72.),
            L(86., 72.),
            Q(94., 72., 94., 64.),
            L(94., 41.),
        ],
        fill: None,
        stroke: Some((Ink::Rgb(0x2bc4e0), 6.0)),
    },
    Shape {
        ops: &[M(60., 82.), L(60., 16.)],
        fill: None,
        stroke: Some((Ink::Rgb(0xa56bff), 6.0)),
    },
    Shape {
        ops: &[M(70., 62.), L(50., 47.)],
        fill: None,
        stroke: Some((Ink::Knockout, 9.0)),
    },
    Shape {
        ops: &[
            M(74., 82.),
            L(74., 70.),
            Q(74., 65., 70., 62.),
            L(50., 47.),
            Q(46., 44., 46., 39.),
            L(46., 28.),
        ],
        fill: None,
        stroke: Some((Ink::Rgb(0x4c8dff), 6.0)),
    },
    Shape {
        ops: &[M(50., 62.), L(70., 47.)],
        fill: None,
        stroke: Some((Ink::Knockout, 9.0)),
    },
    Shape {
        ops: &[
            M(46., 82.),
            L(46., 70.),
            Q(46., 65., 50., 62.),
            L(70., 47.),
            Q(74., 44., 74., 39.),
            L(74., 28.),
        ],
        fill: None,
        stroke: Some((Ink::Rgb(0xf062b5), 6.0)),
    },
    Shape {
        ops: &[Circle(26., 54., 4.5)],
        fill: Some(Ink::Knockout),
        stroke: Some((Ink::Rgb(0xff9a3d), 3.0)),
    },
    Shape {
        ops: &[Circle(60., 36., 4.5)],
        fill: Some(Ink::Knockout),
        stroke: Some((Ink::Rgb(0xa56bff), 3.0)),
    },
    Shape {
        ops: &[Circle(94., 54., 4.5)],
        fill: Some(Ink::Knockout),
        stroke: Some((Ink::Rgb(0x2bc4e0), 3.0)),
    },
    Shape {
        ops: &[
            M(26., 33.),
            Q(30., 33., 30.5, 38.),
            Q(31.5, 43., 26., 45.),
            Q(20.5, 43., 21.5, 38.),
            Q(22., 33., 26., 33.),
            Z,
        ],
        fill: Some(Ink::Rgb(0xff9a3d)),
        stroke: None,
    },
    Shape {
        ops: &[
            M(46., 20.),
            Q(50., 20., 50.5, 25.),
            Q(51.5, 30., 46., 32.),
            Q(40.5, 30., 41.5, 25.),
            Q(42., 20., 46., 20.),
            Z,
        ],
        fill: Some(Ink::Rgb(0x4c8dff)),
        stroke: None,
    },
    Shape {
        ops: &[
            M(60., 8.),
            Q(64., 8., 64.5, 13.),
            Q(65.5, 18., 60., 20.),
            Q(54.5, 18., 55.5, 13.),
            Q(56., 8., 60., 8.),
            Z,
        ],
        fill: Some(Ink::Rgb(0xa56bff)),
        stroke: None,
    },
    Shape {
        ops: &[
            M(74., 20.),
            Q(78., 20., 78.5, 25.),
            Q(79.5, 30., 74., 32.),
            Q(68.5, 30., 69.5, 25.),
            Q(70., 20., 74., 20.),
            Z,
        ],
        fill: Some(Ink::Rgb(0xf062b5)),
        stroke: None,
    },
    Shape {
        ops: &[
            M(94., 33.),
            Q(98., 33., 98.5, 38.),
            Q(99.5, 43., 94., 45.),
            Q(88.5, 43., 89.5, 38.),
            Q(90., 33., 94., 33.),
            Z,
        ],
        fill: Some(Ink::Rgb(0x2bc4e0)),
        stroke: None,
    },
    Shape {
        ops: &[
            M(26., 33.),
            L(26., 29.5),
            M(26., 29.5),
            L(24., 27.0),
            M(26., 29.5),
            L(28., 27.0),
        ],
        fill: None,
        stroke: Some((Ink::Rgb(0xff9a3d), 1.5)),
    },
    Shape {
        ops: &[
            M(46., 20.),
            L(46., 16.5),
            M(46., 16.5),
            L(44., 14.0),
            M(46., 16.5),
            L(48., 14.0),
        ],
        fill: None,
        stroke: Some((Ink::Rgb(0x4c8dff), 1.5)),
    },
    Shape {
        ops: &[
            M(60., 8.),
            L(60., 4.5),
            M(60., 4.5),
            L(58., 2.0),
            M(60., 4.5),
            L(62., 2.0),
        ],
        fill: None,
        stroke: Some((Ink::Rgb(0xa56bff), 1.5)),
    },
    Shape {
        ops: &[
            M(74., 20.),
            L(74., 16.5),
            M(74., 16.5),
            L(72., 14.0),
            M(74., 16.5),
            L(76., 14.0),
        ],
        fill: None,
        stroke: Some((Ink::Rgb(0xf062b5), 1.5)),
    },
    Shape {
        ops: &[
            M(94., 33.),
            L(94., 29.5),
            M(94., 29.5),
            L(92., 27.0),
            M(94., 29.5),
            L(96., 27.0),
        ],
        fill: None,
        stroke: Some((Ink::Rgb(0x2bc4e0), 1.5)),
    },
    Shape {
        ops: &[Circle(24., 38.5, 1.0)],
        fill: Some(Ink::Knockout),
        stroke: None,
    },
    Shape {
        ops: &[Circle(28., 38.5, 1.0)],
        fill: Some(Ink::Knockout),
        stroke: None,
    },
    Shape {
        ops: &[Circle(44., 25.5, 1.0)],
        fill: Some(Ink::Knockout),
        stroke: None,
    },
    Shape {
        ops: &[Circle(48., 25.5, 1.0)],
        fill: Some(Ink::Knockout),
        stroke: None,
    },
    Shape {
        ops: &[Circle(58., 13.5, 1.0)],
        fill: Some(Ink::Knockout),
        stroke: None,
    },
    Shape {
        ops: &[Circle(62., 13.5, 1.0)],
        fill: Some(Ink::Knockout),
        stroke: None,
    },
    Shape {
        ops: &[Circle(72., 25.5, 1.0)],
        fill: Some(Ink::Knockout),
        stroke: None,
    },
    Shape {
        ops: &[Circle(76., 25.5, 1.0)],
        fill: Some(Ink::Knockout),
        stroke: None,
    },
    Shape {
        ops: &[Circle(92., 38.5, 1.0)],
        fill: Some(Ink::Knockout),
        stroke: None,
    },
    Shape {
        ops: &[Circle(96., 38.5, 1.0)],
        fill: Some(Ink::Knockout),
        stroke: None,
    },
    Shape {
        ops: &[
            M(60., 76.),
            C(72., 76., 82.5, 77., 82.5, 84.),
            C(82.5, 96., 71.5, 106.5, 60., 113.),
            C(48.5, 106.5, 37.5, 96., 37.5, 84.),
            C(37.5, 77., 48., 76., 60., 76.),
            Z,
        ],
        fill: Some(Ink::Rgb(0x35d39a)),
        stroke: None,
    },
    Shape {
        ops: &[
            M(43.5, 92.),
            Q(49., 87., 54.5, 92.),
            Q(49., 97., 43.5, 92.),
            Z,
        ],
        fill: Some(Ink::Knockout),
        stroke: None,
    },
    Shape {
        ops: &[
            M(65.5, 92.),
            Q(71., 87., 76.5, 92.),
            Q(71., 97., 65.5, 92.),
            Z,
        ],
        fill: Some(Ink::Knockout),
        stroke: None,
    },
    Shape {
        ops: &[M(49., 90.), L(49., 94.)],
        fill: None,
        stroke: Some((Ink::Rgb(0x35d39a), 1.5)),
    },
    Shape {
        ops: &[M(71., 90.), L(71., 94.)],
        fill: None,
        stroke: Some((Ink::Rgb(0x35d39a), 1.5)),
    },
];

/// The grid of the SVG: its view box is 120 by 120.
const GRID: f32 = 120.;

/// The mark, `size` pixels square, over a ground of colour `ground`.
pub(crate) fn mark(size: f32, ground: Rgba) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| paint(bounds, ground, window),
    )
    .flex_none()
    .size(px(size))
}

fn paint(bounds: Bounds<Pixels>, ground: Rgba, window: &mut Window) {
    let scale = f32::from(bounds.size.width) / GRID;
    let at = |x: f32, y: f32| point(bounds.left() + px(x * scale), bounds.top() + px(y * scale));
    let colour = |ink: Ink| match ink {
        Ink::Rgb(rgb) => gpui::rgb(rgb),
        Ink::Knockout => ground,
    };
    for shape in SHAPES {
        if let Some(ink) = shape.fill {
            let mut path = PathBuilder::fill();
            trace(&mut path, shape.ops, at);
            if let Ok(path) = path.build() {
                window.paint_path(path, colour(ink));
            }
        }
        if let Some((ink, width)) = shape.stroke {
            // The SVG's `stroke-linecap` and `stroke-linejoin` are round.
            let mut path = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
                line_width: width * scale,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Default::default()
            }));
            trace(&mut path, shape.ops, at);
            if let Ok(path) = path.build() {
                window.paint_path(path, colour(ink));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = include_str!("../../../docs/design/logo/gitmedussa-mark.svg");

    #[test]
    fn there_is_one_shape_for_each_path_and_circle_of_the_svg() {
        let elements = SOURCE.matches("<path ").count() + SOURCE.matches("<circle ").count();
        assert_eq!(elements, 35);
        assert_eq!(SHAPES.len(), elements);
    }

    #[test]
    fn every_colour_of_the_svg_is_in_the_table_and_the_ground_colour_is_the_knockout() {
        let mut in_svg: Vec<&str> = SOURCE
            .match_indices('#')
            .map(|(at, _)| &SOURCE[at..at + 7])
            .collect();
        in_svg.sort_unstable();
        in_svg.dedup();
        assert_eq!(in_svg.len(), 7, "{in_svg:?}");
        let inks = SHAPES.iter().flat_map(|shape| {
            shape
                .fill
                .into_iter()
                .chain(shape.stroke.map(|(ink, _)| ink))
        });
        let inks: Vec<Ink> = inks.collect();
        for hex in in_svg {
            let ink = if hex == "#16181d" {
                Ink::Knockout
            } else {
                Ink::Rgb(u32::from_str_radix(&hex[1..], 16).unwrap())
            };
            assert!(inks.contains(&ink), "{hex} is used by a shape");
        }
    }

    /// The attributes of one element, in the file's order.
    fn attributes(line: &str) -> Vec<(&str, &str)> {
        let mut found = Vec::new();
        let mut rest = line;
        while let Some(eq) = rest.find("=\"") {
            let name = rest[..eq].rsplit(' ').next().unwrap();
            let value_start = eq + 2;
            let value_len = rest[value_start..].find('"').expect("a closed value");
            found.push((name, &rest[value_start..value_start + value_len]));
            rest = &rest[value_start + value_len + 1..];
        }
        found
    }

    /// The steps of a path's `d`: absolute M, L, H, V, Q, C and Z only; anything else panics.
    fn steps(d: &str) -> Vec<Op> {
        let mut ops = Vec::new();
        let (mut x, mut y) = (0f32, 0f32);
        let mut tokens: Vec<String> = Vec::new();
        for ch in d.chars() {
            if ch.is_ascii_alphabetic() {
                tokens.push(ch.to_string());
                tokens.push(String::new());
            } else if ch == ' ' || ch == ',' {
                tokens.push(String::new());
            } else {
                assert!(
                    ch.is_ascii_digit() || ch == '.' || ch == '-',
                    "odd {ch:?} in {d}"
                );
                tokens.last_mut().expect("a command first").push(ch);
            }
        }
        let mut tokens = tokens
            .into_iter()
            .filter(|token| !token.is_empty())
            .peekable();
        while let Some(command) = tokens.next() {
            let mut numbers = Vec::new();
            while let Some(next) = tokens.peek() {
                if next.chars().next().unwrap().is_ascii_alphabetic() {
                    break;
                }
                numbers.push(tokens.next().unwrap().parse::<f32>().expect("a number"));
            }
            let n = numbers.as_slice();
            match (command.as_str(), n.len()) {
                ("M", 2) => ops.push(M(n[0], n[1])),
                ("L", 2) => ops.push(L(n[0], n[1])),
                ("H", 1) => ops.push(L(n[0], y)),
                ("V", 1) => ops.push(L(x, n[0])),
                ("Q", 4) => ops.push(Q(n[0], n[1], n[2], n[3])),
                ("C", 6) => ops.push(C(n[0], n[1], n[2], n[3], n[4], n[5])),
                ("Z", 0) => ops.push(Z),
                other => panic!("a command this test does not accept: {other:?} in {d}"),
            }
            match command.as_str() {
                "H" => x = n[0],
                "V" => y = n[0],
                "Z" => {}
                _ => (x, y) = (n[n.len() - 2], n[n.len() - 1]),
            }
        }
        ops
    }

    fn ink(value: &str) -> Ink {
        assert!(value.starts_with('#') && value.len() == 7, "{value}");
        if value == "#16181d" {
            Ink::Knockout
        } else {
            Ink::Rgb(u32::from_str_radix(&value[1..], 16).unwrap())
        }
    }

    #[test]
    fn every_shape_is_its_element_of_the_svg_exactly() {
        let elements: Vec<&str> = SOURCE
            .lines()
            .map(str::trim)
            .filter(|line| line.starts_with("<path ") || line.starts_with("<circle "))
            .collect();
        assert_eq!(elements.len(), SHAPES.len());
        for (at, (line, shape)) in elements.iter().zip(SHAPES).enumerate() {
            let (mut ops, mut fill, mut stroke, mut width) = (None, None, None, None);
            let (mut cx, mut cy, mut r) = (None, None, None);
            for (name, value) in attributes(line) {
                match name {
                    "d" => ops = Some(steps(value)),
                    "cx" => cx = Some(value.parse::<f32>().unwrap()),
                    "cy" => cy = Some(value.parse::<f32>().unwrap()),
                    "r" => r = Some(value.parse::<f32>().unwrap()),
                    "fill" => fill = Some(ink(value)),
                    "stroke" => stroke = Some(ink(value)),
                    "stroke-width" => width = Some(value.parse::<f32>().unwrap()),
                    other => panic!("element {at}: an attribute this test does not know: {other}"),
                }
            }
            let ops = match (ops, cx, cy, r) {
                (Some(ops), None, None, None) => ops,
                (None, Some(cx), Some(cy), Some(r)) => vec![Circle(cx, cy, r)],
                _ => panic!("element {at} is neither a path nor a circle: {line}"),
            };
            assert_eq!(shape.ops, ops.as_slice(), "element {at}: steps");
            assert_eq!(shape.fill, fill, "element {at}: fill");
            assert_eq!(
                shape.stroke,
                stroke.map(|ink| (ink, width.expect("a width"))),
                "element {at}: stroke"
            );
            assert!(
                stroke.is_some() || width.is_none(),
                "element {at}: a width with no stroke"
            );
        }
    }

    #[test]
    fn the_order_of_the_shapes_follows_the_file() {
        // The first and the last strokes and fills, read off the file.
        let first = &SHAPES[0];
        assert_eq!(first.stroke, Some((Ink::Rgb(0xff9a3d), 6.)));
        let last = &SHAPES[SHAPES.len() - 1];
        assert_eq!(last.stroke, Some((Ink::Rgb(0x35d39a), 1.5)));
        assert_eq!(SHAPES[30].fill, Some(Ink::Rgb(0x35d39a)), "the big head");
    }
}
