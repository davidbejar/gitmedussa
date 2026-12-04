//! The lane layout of the commit graph.

mod check;
mod lanes;

pub use check::{check_layout, check_window, LayoutViolation};
pub use lanes::{LaneLayout, LANE_COLORS};
