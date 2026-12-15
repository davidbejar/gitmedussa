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

pub mod body;
pub mod controls;
pub mod gutter;
pub mod index;
pub mod lanes;
pub mod pin;
pub mod points;
pub mod source;
pub mod view;
pub mod words;

use crate::history::HistoryView;
use controls::BlameControls;
use gpui::{App, AppContext as _, Entity};
use view::{FileView, FileViewEnv};

/// Gives `history` a File view: registers it as the File side, puts the blame controls in the
/// header, and has the screen's stop reach the view's source. Returns the view; the window feeds
/// it the refresh (`FileView::work_tree_changed`).
pub fn attach(history: &Entity<HistoryView>, env: FileViewEnv, cx: &mut App) -> Entity<FileView> {
    let view = cx.new(|cx| FileView::new(history, env, cx));
    let controls = cx.new(|cx| BlameControls::new(view.clone(), cx));
    let stopper = view.read(cx).stopper();
    history.update(cx, |history, cx| {
        history.set_file_view(Some(view.clone().into()), cx);
        history.set_header_extra(Some(controls.into()), cx);
        history.add_stop_hook(stopper);
    });
    view.update(cx, |view, cx| view.sync_with_history(cx));
    // Opened for blame (the menu's "File blame"): "Show blame" is on from the start; the run waits
    // for the text. It is not saved: the next screen starts with blame off.
    if history.read(cx).blame_wanted() {
        view.update(cx, |view, cx| view.set_blame(true, cx));
    }
    view
}
