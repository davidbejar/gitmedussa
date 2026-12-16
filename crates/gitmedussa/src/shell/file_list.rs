//! The keys of the lists of changed files (DES-0141): the list of a commit or a comparison, of a
//! stash and of the uncommitted changes share them.
//!
//! A list that has the keyboard (a click in it gave it, or the window did) takes Up, Down, J and
//! K to move the mark between files, Enter to open the marked file's diff, Right and Tab to hand
//! the keys to the open diff, Page Up, Page Down, Home and End to scroll the open diff (the list
//! keeps the keys), Left to go back to the graph, and Escape to close the open diff and
//! go back to the graph. With a diff open, moving to another file opens that file's diff, and
//! the list keeps the keys; that is [`FileListUsed`] with `marked` set, which the window answers.
//! The moves that need the window (the diff, the graph) are one action the window handles,
//! [`HandOver`]; the diff's Left key is one of them.
//!
//! A panel implements [`FileList`] (what a move and an open are for its rows) and calls
//! [`attach`] on the element of its list.

use crate::diff::{Scroll, KEY_CONTEXT as DIFF_CONTEXT};
use gpui::{
    actions, App, Context, EventEmitter, FocusHandle, InteractiveElement, KeyBinding, Window,
};

actions!(
    file_list,
    [
        /// The file before the marked one.
        PreviousFile,
        /// The file after the marked one.
        NextFile,
        /// Open the marked file's diff.
        OpenFile
    ]
);

/// Where a key of a list or of the diff sends the keyboard. One action with data, handled by the
/// window: every listener is an allocation in every frame of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, gpui::Action)]
#[action(namespace = file_list, no_json)]
pub struct HandOver(pub To);

/// The place a [`HandOver`] goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To {
    /// From a list to the open diff (Right, Tab).
    Diff,
    /// From a list to the graph (Left); the diff stays open.
    Graph,
    /// From a list to the graph, closing the open diff (Escape).
    GraphClosingDiff,
    /// From the diff back to the list that opened it (Left).
    List,
    /// From a list to the open diff's scrolling (Page Up, Page Down, Home, End); the list keeps
    /// the keys, and with no diff open nothing happens.
    ScrollDiff(Scroll),
}

/// The key context of a file list.
pub const KEY_CONTEXT: &str = "FileList";

/// Binds the keys of the file lists, and the diff's Left. Call once at start-up (and in tests).
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", PreviousFile, Some(KEY_CONTEXT)),
        KeyBinding::new("k", PreviousFile, Some(KEY_CONTEXT)),
        KeyBinding::new("down", NextFile, Some(KEY_CONTEXT)),
        KeyBinding::new("j", NextFile, Some(KEY_CONTEXT)),
        KeyBinding::new("enter", OpenFile, Some(KEY_CONTEXT)),
        KeyBinding::new("right", HandOver(To::Diff), Some(KEY_CONTEXT)),
        KeyBinding::new("tab", HandOver(To::Diff), Some(KEY_CONTEXT)),
        KeyBinding::new("left", HandOver(To::Graph), Some(KEY_CONTEXT)),
        KeyBinding::new("escape", HandOver(To::GraphClosingDiff), Some(KEY_CONTEXT)),
        KeyBinding::new(
            "pageup",
            HandOver(To::ScrollDiff(Scroll::PageUp)),
            Some(KEY_CONTEXT),
        ),
        KeyBinding::new(
            "pagedown",
            HandOver(To::ScrollDiff(Scroll::PageDown)),
            Some(KEY_CONTEXT),
        ),
        KeyBinding::new(
            "home",
            HandOver(To::ScrollDiff(Scroll::Start)),
            Some(KEY_CONTEXT),
        ),
        KeyBinding::new(
            "end",
            HandOver(To::ScrollDiff(Scroll::End)),
            Some(KEY_CONTEXT),
        ),
        KeyBinding::new("left", HandOver(To::List), Some(DIFF_CONTEXT)),
    ]);
}

/// A list was used with the keyboard or the mouse: the window remembers it as the list the
/// diff's Left key goes back to, and, when `marked`, opens the marked file if a diff is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileListUsed {
    /// The mark moved (the keys), as opposed to a file being opened.
    pub marked: bool,
}

/// What a panel does for the keys of its file list.
pub trait FileList: EventEmitter<FileListUsed> + Sized + 'static {
    /// The focus handle of the list.
    fn files_focus(&self) -> &FocusHandle;

    /// Marks the file `delta` files (1 or -1) from the marked one, skipping rows that are not
    /// files, and keeps it in view. With none marked, the first file. True when the mark moved.
    fn mark_step(&mut self, delta: isize, cx: &mut Context<Self>) -> bool;

    /// Opens the diff of the marked file, as a click on it would.
    fn open_marked(&mut self, cx: &mut Context<Self>);
}

/// Gives `element` the keys of a file list: its key context, its focus and the actions. A press
/// anywhere in the panel, the list's blank space and directory rows included, still gives the
/// keys to the graph or the open diff (the panel's own press runs after the list's focus); a click
/// on a file row gives them to the list, through [`keep_keys`], once the click has opened its
/// diff.
pub fn attach<P: FileList, E: InteractiveElement>(
    element: E,
    focus: &FocusHandle,
    cx: &mut Context<P>,
) -> E {
    element
        .key_context(KEY_CONTEXT)
        .track_focus(focus)
        .on_action(cx.listener(|this: &mut P, _: &PreviousFile, _, cx| step(this, -1, cx)))
        .on_action(cx.listener(|this: &mut P, _: &NextFile, _, cx| step(this, 1, cx)))
        .on_action(cx.listener(|this: &mut P, _: &OpenFile, window, cx| {
            this.open_marked(cx);
            keep_keys(window, cx);
        }))
}

fn step<P: FileList>(this: &mut P, delta: isize, cx: &mut Context<P>) {
    if this.mark_step(delta, cx) {
        cx.emit(FileListUsed { marked: true });
        cx.notify();
    }
}

/// Gives the keys back to the list once what a click or Enter started has run: opening a diff
/// takes the keyboard for the diff, and the list keeps it.
pub fn keep_keys<P: FileList>(window: &mut Window, cx: &mut Context<P>) {
    cx.defer_in(window, |this, window, cx| {
        window.focus(this.files_focus(), cx);
        cx.emit(FileListUsed { marked: false });
    });
}

/// The row after (`delta` 1) or before (-1) row `from` that is a file; `from` itself when there
/// is none. With no row marked, the first file row. `None` when no row is a file. Looks at the
/// rows between the two files only: a directory row in the tree, an "and N more" note.
pub fn next_file_row(
    len: usize,
    from: Option<usize>,
    delta: isize,
    is_file: impl Fn(usize) -> bool,
) -> Option<usize> {
    let Some(from) = from else {
        return (0..len).find(|&row| is_file(row));
    };
    let mut row = from as isize;
    loop {
        row += delta;
        if row < 0 || row as usize >= len {
            return Some(from).filter(|&row| row < len);
        }
        if is_file(row as usize) {
            return Some(row as usize);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::next_file_row;

    #[test]
    fn the_next_file_row_skips_what_is_not_a_file_and_stops_at_the_ends() {
        // rows: folder, file, file, folder, file, note
        let is_file = |row: usize| matches!(row, 1 | 2 | 4);
        assert_eq!(next_file_row(6, None, 1, is_file), Some(1));
        assert_eq!(next_file_row(6, None, -1, is_file), Some(1));
        assert_eq!(next_file_row(6, Some(1), 1, is_file), Some(2));
        assert_eq!(next_file_row(6, Some(2), 1, is_file), Some(4));
        assert_eq!(next_file_row(6, Some(4), 1, is_file), Some(4));
        assert_eq!(next_file_row(6, Some(4), -1, is_file), Some(2));
        assert_eq!(next_file_row(6, Some(1), -1, is_file), Some(1));
        assert_eq!(next_file_row(3, None, 1, |_| false), None);
        assert_eq!(next_file_row(0, None, 1, |_| true), None);
    }
}
