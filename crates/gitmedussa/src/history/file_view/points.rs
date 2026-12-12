//! Timing points of the File view, for the benchmark, in the way of the screen's own
//! ([`crate::history::points`]): the benchmark arms a sink (`MainView::set_file_view_points`), the
//! view tells it the moment of each point once, and with no sink armed nothing is read: no clock,
//! no allocation, one `Option` test where a point is reached.

use std::rc::Rc;
use std::time::Instant;

/// A moment of the File view's life that the benchmark times.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilePoint {
    /// The text of the file was drawn and presented.
    TextShown,
    /// The first result of the blame was drawn and presented.
    FirstBlameShown,
    /// The blame ended, every line is blamed, and the frame that shows it was presented.
    BlameComplete,
}

/// Where the points go.
pub type FileSink = Rc<dyn Fn(FilePoint, Instant)>;
