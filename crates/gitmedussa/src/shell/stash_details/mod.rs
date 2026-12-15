//! The right panel while a stash row is selected: the stash's message, date and branch, and one
//! list of every file it holds, the tracked ones first and then the untracked ones it saved.
//!
//! The files are read in the background through the work-tree port (the one read of a repository
//! that is not a commit), one read at a time: showing another stash drops the read of the one
//! before. The list is capped (see [`model::LIST_LIMIT`]) and drawn as a `uniform_list`, so a
//! stash of 50,000 files costs 1,000 small entries and the rows in view.

mod menu;
pub mod model;
mod view;

use crate::shell::commit_details::FileLayout;
use crate::shell::file_list::{next_file_row, FileList, FileListUsed};
use crate::shell::file_menu::FileMenuRequested;
use crate::shell::uncommitted::WorkTreePort;
use gitmedussa_core::{FileRequest, ObjectId, Stash};
use gpui::{
    Context, EventEmitter, FocusHandle, ScrollStrategy, SharedString, Task, UniformListScrollHandle,
};
use model::{build_rows, header, Header, Listing, Row};
use std::sync::Arc;

/// The user chose a file of the list: its diff should open.
#[derive(Clone, Debug)]
pub struct StashFileChosen {
    /// The entry's place in the list.
    pub entry: usize,
    /// The commit the file is asked of: the stash, or its commit of untracked files.
    pub commit: ObjectId,
    /// What its diff is asked with.
    pub request: FileRequest,
    /// For a rename, the path before.
    pub old_path: Option<Box<[u8]>>,
}

/// The user pressed the mouse in the panel, on anything: the owner gives the keys back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StashPressed;

/// What the list holds.
enum Files {
    /// The read is running.
    Loading,
    /// The read failed.
    Failed,
    /// The files, and the rows they make in the layout chosen.
    Listed {
        listing: Box<Listing>,
        rows: Vec<Row>,
    },
}

/// The stash on show.
struct Shown {
    stash: Stash,
    header: Header,
    /// The zone of the date in the header.
    utc_offset_minutes: i16,
    files: Files,
    /// The entry whose diff is open.
    selected: Option<usize>,
}

/// The right panel's content for a selected stash.
pub struct StashPanel {
    port: Option<Arc<dyn WorkTreePort>>,
    shown: Option<Shown>,
    layout: FileLayout,
    scroll: UniformListScrollHandle,
    /// The read in flight; replacing it cancels it.
    reading: Option<Task<()>>,
    /// The entry the open right-click menu is about (see [`menu`]).
    menu_mark: Option<usize>,
    /// The keyboard focus of the file list.
    files_focus: FocusHandle,
}

impl EventEmitter<StashFileChosen> for StashPanel {}
impl EventEmitter<StashPressed> for StashPanel {}
impl EventEmitter<FileMenuRequested> for StashPanel {}
impl EventEmitter<FileListUsed> for StashPanel {}

impl FileList for StashPanel {
    fn files_focus(&self) -> &FocusHandle {
        &self.files_focus
    }

    fn mark_step(&mut self, delta: isize, cx: &mut Context<Self>) -> bool {
        let Some(Shown {
            files: Files::Listed { rows, .. },
            selected,
            ..
        }) = self.shown.as_mut()
        else {
            return false;
        };
        let from =
            selected.and_then(|entry| rows.iter().position(|row| *row == Row::Entry(entry as u32)));
        let is_file = |row: usize| matches!(rows.get(row), Some(Row::Entry(_)));
        let Some(row) = next_file_row(rows.len(), from, delta, is_file) else {
            return false;
        };
        let Some(Row::Entry(entry)) = rows.get(row).copied() else {
            return false;
        };
        let moved = *selected != Some(entry as usize);
        *selected = Some(entry as usize);
        self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
        cx.notify();
        moved
    }

    fn open_marked(&mut self, cx: &mut Context<Self>) {
        if let Some(entry) = self.shown.as_ref().and_then(|shown| shown.selected) {
            self.select_entry(entry, cx);
        }
    }
}

impl StashPanel {
    /// A panel with nothing to show.
    pub fn new(cx: &mut Context<Self>) -> StashPanel {
        StashPanel {
            files_focus: cx.focus_handle(),
            port: None,
            shown: None,
            layout: FileLayout::Path,
            scroll: UniformListScrollHandle::new(),
            reading: None,
            menu_mark: None,
        }
    }

    /// The keyboard focus of the file list.
    pub fn files_focus(&self) -> &FocusHandle {
        &self.files_focus
    }

    /// Gives the panel the port of the repository now open (or `None`): what was shown is
    /// forgotten and what its read still sends is dropped.
    pub fn set_port(&mut self, port: Option<Arc<dyn WorkTreePort>>, cx: &mut Context<Self>) {
        self.port = port;
        self.clear(cx);
    }

    /// Shows `stash`, reading its files in the background; the date is in the zone of
    /// `utc_offset_minutes`.
    pub fn show(&mut self, stash: Stash, utc_offset_minutes: i16, cx: &mut Context<Self>) {
        let id = stash.id;
        self.menu_mark = None;
        self.shown = Some(Shown {
            header: header(&stash, utc_offset_minutes),
            utc_offset_minutes,
            stash: stash.clone(),
            files: Files::Loading,
            selected: None,
        });
        self.scroll
            .scroll_to_item_strict(0, gpui::ScrollStrategy::Top);
        self.reading = match self.port.clone() {
            Some(port) => Some(cx.spawn(async move |this, cx| {
                let read = cx
                    .background_executor()
                    .spawn(async move {
                        port.stash_files(&stash)
                            .map(|files| Listing::new(&stash, files))
                    })
                    .await;
                this.update(cx, |this, cx| this.apply(id, read.ok(), cx))
                    .ok();
            })),
            None => {
                self.apply(id, None, cx);
                None
            }
        };
        cx.notify();
    }

    /// The read of the files of stash `id` is done (`None`: it failed).
    fn apply(&mut self, id: ObjectId, listing: Option<Listing>, cx: &mut Context<Self>) {
        let layout = self.layout;
        let Some(shown) = self.shown.as_mut().filter(|shown| shown.stash.id == id) else {
            return;
        };
        shown.files = match listing {
            Some(listing) => {
                let rows = build_rows(&listing, layout);
                Files::Listed {
                    listing: Box::new(listing),
                    rows,
                }
            }
            None => Files::Failed,
        };
        cx.notify();
    }

    /// Shows nothing and forgets the stash.
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.reading = None;
        self.menu_mark = None;
        if self.shown.take().is_some() {
            cx.notify();
        }
    }

    /// Marks no file: the diff was closed.
    pub fn clear_selection(&mut self, cx: &mut Context<Self>) {
        if let Some(shown) = self.shown.as_mut().filter(|shown| shown.selected.is_some()) {
            shown.selected = None;
            cx.notify();
        }
    }

    /// Chooses entry `entry` of the list: it is marked and its diff is asked for.
    pub fn select_entry(&mut self, entry: usize, cx: &mut Context<Self>) {
        let Some(shown) = self.shown.as_mut() else {
            return;
        };
        let Files::Listed { listing, .. } = &shown.files else {
            return;
        };
        let Some((commit, request)) = listing.request(entry) else {
            return;
        };
        let old_path = listing.entries()[entry].old_path.clone();
        shown.selected = Some(entry);
        cx.emit(StashFileChosen {
            entry,
            commit,
            request,
            old_path,
        });
        cx.notify();
    }

    /// Chooses the Path or the Tree layout of the list.
    pub fn set_layout(&mut self, layout: FileLayout, cx: &mut Context<Self>) {
        if self.layout == layout {
            return;
        }
        self.layout = layout;
        if let Some(Shown {
            files: Files::Listed { listing, rows },
            ..
        }) = self.shown.as_mut()
        {
            *rows = build_rows(listing, layout);
            self.scroll
                .scroll_to_item_strict(0, gpui::ScrollStrategy::Top);
        }
        cx.notify();
    }

    /// The stash shown has a new number or message (the record changed, its files did not):
    /// the header follows, the files and the selection stay.
    pub fn retitle(&mut self, stash: &Stash, cx: &mut Context<Self>) {
        let Some(shown) = self.shown.as_mut() else {
            return;
        };
        if shown.stash.id != stash.id || shown.stash == *stash {
            return;
        }
        shown.header = header(stash, shown.utc_offset_minutes);
        shown.stash = stash.clone();
        cx.notify();
    }

    /// The stash shown, if any.
    pub fn shown_stash(&self) -> Option<&Stash> {
        self.shown.as_ref().map(|shown| &shown.stash)
    }

    /// The message, the date and the branch shown.
    pub fn header_text(&self) -> Option<(String, String, String)> {
        self.shown.as_ref().map(|shown| {
            let h = &shown.header;
            (
                h.message.to_string(),
                h.date.to_string(),
                h.branch.to_string(),
            )
        })
    }

    fn listing(&self) -> Option<&Listing> {
        match &self.shown.as_ref()?.files {
            Files::Listed { listing, .. } => Some(listing),
            _ => None,
        }
    }

    /// "3 files"; empty while the list is not there.
    pub fn total_text(&self) -> String {
        match self.listing().map(Listing::total) {
            Some(1) => "1 file".to_string(),
            Some(n) => format!("{n} files"),
            None => String::new(),
        }
    }

    /// The entries listed, in order (no copy: the finder reads the paths and statuses from here).
    pub(crate) fn listed_entries(&self) -> &[model::Entry] {
        self.listing().map_or(&[], Listing::entries)
    }

    /// The paths of the entries listed, in order.
    pub fn entry_paths(&self) -> Vec<String> {
        self.listing().map_or_else(Vec::new, |listing| {
            listing
                .entries()
                .iter()
                .map(|e| String::from_utf8_lossy(&e.path).into_owned())
                .collect()
        })
    }

    /// What stands in place of the list: it is being read, could not be, or is empty.
    pub fn files_note(&self) -> Option<&'static str> {
        match &self.shown.as_ref()?.files {
            Files::Loading => Some("Reading the files of this stash\u{2026}"),
            Files::Failed => Some("The files of this stash could not be listed."),
            Files::Listed { listing, .. } if listing.total() == 0 => {
                Some("This stash holds no files.")
            }
            Files::Listed { .. } => None,
        }
    }

    /// "and N more", when the list is cut.
    pub fn more_text(&self) -> Option<String> {
        self.listing()
            .map(Listing::more)
            .filter(|&more| more > 0)
            .map(|more| format!("and {more} more"))
    }

    /// The entry whose diff is open.
    pub fn selected_entry(&self) -> Option<usize> {
        self.shown.as_ref()?.selected
    }

    /// The rows of the list.
    pub fn row_count(&self) -> usize {
        match self.shown.as_ref().map(|shown| &shown.files) {
            Some(Files::Listed { rows, .. }) => rows.len(),
            _ => 0,
        }
    }

    /// The layout of the list.
    pub fn layout(&self) -> FileLayout {
        self.layout
    }

    pub(crate) fn short(text: &str) -> SharedString {
        text.chars().take(7).collect::<String>().into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitmedussa_core::{changed_files_from_output, StashFiles};
    use gpui::{AppContext as _, TestAppContext};

    fn id(n: u8) -> ObjectId {
        ObjectId::from_bytes([n; 20])
    }

    fn stash(n: u8) -> Stash {
        Stash {
            id: id(n),
            index: 0,
            message: b"WIP on main: x"[..].into(),
            time: 1_700_000_000,
            branch: Some(b"main"[..].into()),
            base: id(9),
            index_commit: id(10),
            untracked_commit: None,
        }
    }

    fn listing(of: &Stash) -> Listing {
        let blob = "3".repeat(40);
        let raw = format!(":100644 100644 {blob} {blob} M\0a.txt\0");
        let tracked = changed_files_from_output(raw.as_bytes(), None).unwrap();
        Listing::new(
            of,
            StashFiles {
                tracked,
                untracked: None,
            },
        )
    }

    /// An answer that is for another stash than the one shown (a read that was not stopped in
    /// time) is not taken for the shown one's.
    #[gpui::test]
    fn an_answer_for_another_stash_than_the_one_shown_is_dropped(cx: &mut TestAppContext) {
        let panel = cx.new(StashPanel::new);
        panel.update(cx, |panel, cx| panel.show(stash(1), 0, cx));
        // Without a port the read fails at once: nothing is listed.
        assert!(panel.read_with(cx, |p, _| p.entry_paths().is_empty()));
        panel.update(cx, |panel, cx| {
            panel.apply(id(2), Some(listing(&stash(2))), cx)
        });
        assert!(
            panel.read_with(cx, |p, _| p.entry_paths().is_empty()),
            "the answer of stash 2 is not the list of stash 1"
        );
        panel.update(cx, |panel, cx| {
            panel.apply(id(1), Some(listing(&stash(1))), cx)
        });
        assert_eq!(
            panel.read_with(cx, |p, _| p.entry_paths()),
            ["a.txt".to_string()]
        );
    }
}
