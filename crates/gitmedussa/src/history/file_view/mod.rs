//! The File view of the file history screen: the file as it is at the selected commit (or on
//! disk), with the blame gutter. The screen asks for it through the seams of
//! [`HistoryView`](super::HistoryView) (`set_file_view`, `set_header_extra`, `add_stop_hook`) and
//! tells it what is selected through [`HistoryEvent::SelectionChanged`](super::HistoryEvent).
//!
//! Pieces, from the pure ones up:
//!
//! - [`index`]: where the lines of the text start, and how wide the widest is.
//! - [`words`]: every sentence and short text of the view, as pure functions.
//! - [`source`]: what the view asks of Git (the text of the file, the blame run) and how a run is
//!   stopped. A hand takes its place in tests.

pub mod index;
pub mod source;
pub mod words;
