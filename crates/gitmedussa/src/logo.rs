//! The gitMedussa mark (`docs/design/logo/gitmedussa-mark.svg`) painted as paths, shape by shape,
//! on the mark's own 120 by 120 grid. No image is decoded and nothing is held: the table is
//! constant data and the paths are built in the frame that paints them.
//!
//! The mark is drawn for a dark ground: its eyes, the gaps where two snakes cross and the centres
//! of its three nodes are painted in the ground's colour. That colour is a parameter
//! ([`Ink::Knockout`]) so the mark sits on any card without a tile behind it.
//!
//! The pixels it paints are not observable on the test platform (the standing exception for
//! painting); the table is checked against the SVG file in the tests.

use crate::shell::left_panel::icons::Op::{self, Circle, C, L, M, Q, Z};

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
pub(crate) const SHAPES: &[Shape] = &[];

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
        assert_eq!(in_svg.len(), 8, "{in_svg:?}");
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
