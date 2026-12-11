//! Timing points of the screen, for the benchmark.
//!
//! The benchmark arms a sink with [`HistoryView`](super::HistoryView) made (see
//! `MainView::set_history_points`). The screen then tells the sink the moment of three points. With
//! no sink armed nothing is read: no clock, no allocation, one `Option` test where a point is
//! reached.

use std::rc::Rc;
use std::time::Instant;

/// A moment of the screen's life that the benchmark times.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryPoint {
    /// The screen was opened (made, with its runs started).
    Opened,
    /// The first entry of the history was drawn and presented.
    FirstEntryShown,
    /// The earlier history ended and the frame that shows it was presented.
    ListComplete,
}

/// Where the points go.
pub type PointSink = Rc<dyn Fn(HistoryPoint, Instant)>;
