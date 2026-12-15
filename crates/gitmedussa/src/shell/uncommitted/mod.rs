//! The right panel while the uncommitted-changes row is selected: three lists (Staged, Unstaged,
//! Untracked) with their exact counts, a notice for an operation in progress, and a quiet line
//! for the files whose filter could not be checked.
//!
//! [`UncommittedPanel`] is one entity per repository page (see `crate::page::PagePanels`). It
//! holds a capped copy of the work tree's state ([`Snapshot`]: at most 1,000 entries per list)
//! and draws only the rows in view. Git is read in the background through a [`WorkTreePort`]: the
//! owner gives the panel its port ([`UncommittedPanel::set_port`]) and asks for a read
//! ([`UncommittedPanel::refresh`]) or hands it a fresh status
//! ([`UncommittedPanel::apply_status`]); those two are the entry points of a later refresh
//! package. A refresh keeps the selected file, the opened untracked folders and the scroll
//! positions. The panel tells its owner what the user did with typed events: [`FileChosen`].

mod history;
mod menu;
mod model;
mod port;
mod view;

#[cfg(test)]
pub use model::UntrackedItem;
pub use model::{
    build_rows, FolderState, Folders, List, Mark, Row, Snapshot, TrackedEntry, LIST_LIMIT,
};
pub use port::{real_work_tree, RealWorkTree, StartWorkTree, WorkTreePort};

use crate::graph::UncommittedSummary;
use crate::shell::commit_details::FileLayout;
use crate::shell::file_list::{next_file_row, FileList, FileListUsed};
use crate::shell::file_menu::FileMenuRequested;
use gitmedussa_core::{ChangeStatus, RunOrigin, WorkTreeFileRequest, WorkTreeStatus};
use gpui::{Context, EventEmitter, FocusHandle, ScrollStrategy, Task, UniformListScrollHandle};
use std::sync::Arc;

/// The user chose a file of one of the lists: its diff should open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileChosen {
    /// The list it is in.
    pub list: List,
    /// What its diff is asked with.
    pub request: WorkTreeFileRequest,
    /// How the file changed, for the diff's header.
    pub status: ChangeStatus,
    /// For a rename, the path before.
    pub old_path: Option<Box<[u8]>>,
}

/// The user asked for the history of a working file (the icon of its row). The file history opens
/// at `HEAD`, in Diff view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkFileHistoryRequested {
    /// The path to ask for: for a renamed file the name it has at `HEAD`.
    pub path: Vec<u8>,
}

/// A new state was installed (a read finished, or a status was handed in). The owner reads the
/// summary for the graph's row and checks that the open diff's file is still listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatusApplied {
    /// False when the state read is the one shown: nothing was redrawn.
    pub changed: bool,
    /// Who started the read: what it causes to be read again (the open diff) runs as theirs.
    pub origin: RunOrigin,
}

/// The user pressed the mouse in the panel, on anything: the owner gives the keys back to the
/// graph (or to the open diff).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UncommittedPressed;

/// A read of the status failed; what is shown stays as it was. For the owner to say so.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusFailed(pub gitmedussa_core::Error);

/// A file as the diff needs it: the request and the header's facts.
#[derive(Clone, Debug)]
pub struct FileFound {
    /// The request for its diff, with the blob ids of the current state.
    pub request: WorkTreeFileRequest,
    /// How it changed.
    pub status: ChangeStatus,
    /// For a rename, the path before.
    pub old_path: Option<Box<[u8]>>,
}

/// The right panel's content for the uncommitted-changes row. See the module documentation.
pub struct UncommittedPanel {
    port: Option<Arc<dyn WorkTreePort>>,
    snapshot: Option<Snapshot>,
    layout: FileLayout,
    rows: [Vec<Row>; 3],
    folders: Folders,
    selected: Option<(List, Box<[u8]>)>,
    scrolls: [UniformListScrollHandle; 3],
    /// The read of the status in flight, and whether another was asked for meanwhile.
    reading: Option<Task<()>>,
    read_again: Option<RunOrigin>,
    /// The number of the last read started, and of the last read that ended: a caller can tell
    /// the read that answers it ([`Self::refresh_as`]) from an earlier one.
    reads_started: u64,
    reads_ended: u64,
    /// The listings of opened folders in flight: at most one per folder.
    listings: std::collections::HashMap<Box<[u8]>, Task<()>>,
    /// The folders asked to be listed again while their listing was in flight: they are listed
    /// once more when it ends, however many times they were asked, as the user's when any of
    /// the requests was.
    relist: std::collections::HashMap<Box<[u8]>, RunOrigin>,
    /// Set when a read of the status was stopped because Git did not answer; what is shown is
    /// the state before. Cleared by the next state that is applied.
    stopped: bool,
    /// The file row the open right-click menu is about (see [`menu`]).
    menu_mark: Option<(List, Box<[u8]>)>,
    /// Whether the rows show the history icon: the owner says so while `HEAD` is known.
    history: bool,
    /// The tracked row under the pointer: it shows the history icon.
    hovered: Option<(List, usize)>,
    /// The keyboard focus of the three lists.
    files_focus: FocusHandle,
}

impl EventEmitter<FileChosen> for UncommittedPanel {}
impl EventEmitter<WorkFileHistoryRequested> for UncommittedPanel {}
impl EventEmitter<StatusApplied> for UncommittedPanel {}
impl EventEmitter<StatusFailed> for UncommittedPanel {}
impl EventEmitter<UncommittedPressed> for UncommittedPanel {}
impl EventEmitter<FileMenuRequested> for UncommittedPanel {}
impl EventEmitter<FileListUsed> for UncommittedPanel {}

impl UncommittedPanel {
    /// The path of the file that row `row` of `list` shows; `None` for a row that is not a file
    /// (a directory of the Tree layout, an untracked folder, a note).
    fn file_at(&self, list: List, row: usize) -> Option<&[u8]> {
        let snapshot = self.snapshot.as_ref()?;
        match *self.rows[list.index()].get(row)? {
            Row::Entry(i) => match list {
                List::Staged => snapshot.staged.get(i as usize).map(|e| e.path()),
                List::Unstaged => snapshot.unstaged.get(i as usize).map(|e| e.path()),
                List::Untracked => snapshot
                    .untracked
                    .get(i as usize)
                    .filter(|item| !item.is_folder)
                    .map(|item| &*item.path),
            },
            Row::Child { folder, file } => {
                let item = snapshot.untracked.get(folder as usize)?;
                match self.folders.get(&item.path)? {
                    FolderState::Listed(listing) => {
                        listing.files().nth(file as usize).map(|e| e.path)
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

impl FileList for UncommittedPanel {
    fn files_focus(&self) -> &FocusHandle {
        &self.files_focus
    }

    /// The files of the three lists are one sequence: Staged, Unstaged, Untracked.
    fn mark_step(&mut self, delta: isize, cx: &mut Context<Self>) -> bool {
        let here = self.selected.as_ref().and_then(|(list, path)| {
            let len = self.rows[list.index()].len();
            (0..len)
                .find(|&row| self.file_at(*list, row) == Some(&**path))
                .map(|row| (list.index(), row))
        });
        let first_in = |list: List, last: bool| {
            let len = self.rows[list.index()].len();
            let is_file = |row: usize| self.file_at(list, row).is_some();
            let mut rows = 0..len;
            if last {
                rows.rfind(|&row| is_file(row))
            } else {
                rows.find(|&row| is_file(row))
            }
            .map(|row| (list, row))
        };
        let target = match here {
            Some((at, row)) => {
                let list = List::ALL[at];
                let len = self.rows[at].len();
                let is_file = |row: usize| self.file_at(list, row).is_some();
                match next_file_row(len, Some(row), delta, is_file).filter(|&next| next != row) {
                    Some(next) => Some((list, next)),
                    None if delta > 0 => {
                        List::ALL[at + 1..].iter().find_map(|&l| first_in(l, false))
                    }
                    None => List::ALL[..at]
                        .iter()
                        .rev()
                        .find_map(|&l| first_in(l, true)),
                }
            }
            None => List::ALL.iter().find_map(|&l| first_in(l, false)),
        };
        let Some((list, row)) = target else {
            return false;
        };
        let Some(path) = self.file_at(list, row).map(Box::<[u8]>::from) else {
            return false;
        };
        let moved = self.selected.as_ref().map(|(l, p)| (*l, &**p)) != Some((list, &*path));
        self.selected = Some((list, path));
        self.scrolls[list.index()].scroll_to_item(row, ScrollStrategy::Nearest);
        cx.notify();
        moved
    }

    fn open_marked(&mut self, cx: &mut Context<Self>) {
        if let Some((list, path)) = self.selected.clone() {
            self.choose_file(list, &path, cx);
        }
    }
}

impl UncommittedPanel {
    /// A panel with nothing to show. Cheap: it is made when the window is.
    pub fn new(cx: &mut Context<Self>) -> UncommittedPanel {
        UncommittedPanel {
            files_focus: cx.focus_handle(),
            port: None,
            snapshot: None,
            layout: FileLayout::default(),
            rows: Default::default(),
            folders: Folders::new(),
            selected: None,
            scrolls: Default::default(),
            reading: None,
            read_again: None,
            reads_started: 0,
            reads_ended: 0,
            listings: Default::default(),
            relist: Default::default(),
            stopped: false,
            menu_mark: None,
            history: false,
            hovered: None,
        }
    }

    /// The keyboard focus of the three lists.
    pub fn files_focus(&self) -> &FocusHandle {
        &self.files_focus
    }

    /// Whether the last read of the status was stopped because Git did not answer. The panel then
    /// says so above the lists and keeps what it showed before.
    pub fn stopped(&self) -> bool {
        self.stopped
    }

    /// Gives the panel the port of the repository now open (or `None` when none is): everything
    /// of the repository before is forgotten, and what its reads still send is dropped.
    pub fn set_port(&mut self, port: Option<Arc<dyn WorkTreePort>>, cx: &mut Context<Self>) {
        self.port = port;
        self.snapshot = None;
        self.rows = Default::default();
        self.folders.clear();
        self.selected = None;
        self.reading = None;
        self.read_again = None;
        self.listings.clear();
        self.relist.clear();
        self.scrolls = Default::default();
        self.stopped = false;
        cx.notify();
    }

    /// Reads the status for the user in the background and applies it when it arrives. At most
    /// one read runs: one asked for meanwhile runs when it is done. Does nothing without a port.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.refresh_as(RunOrigin::User, cx);
    }

    /// [`Self::refresh`] with Git's runs started by `origin`: the entry point of a refresh. A read
    /// asked for meanwhile is the user's when any of the requests was. Returns the number of the
    /// read that answers this request: its result is applied when [`Self::reads_ended`] reaches
    /// it.
    pub fn refresh_as(&mut self, origin: RunOrigin, cx: &mut Context<Self>) -> u64 {
        let Some(port) = self.port.clone() else {
            return self.reads_ended;
        };
        if self.reading.is_some() {
            self.read_again = Some(match self.read_again {
                Some(RunOrigin::User) => RunOrigin::User,
                _ => origin,
            });
            return self.reads_started + 1;
        }
        self.reads_started += 1;
        let number = self.reads_started;
        self.reading = Some(cx.spawn(async move |this, cx| {
            let read = cx
                .background_executor()
                .spawn(async move {
                    port.read_status(origin)
                        .map(|status| status.map(|status| Snapshot::from_status(&status)))
                })
                .await;
            this.update(cx, |this, cx| {
                this.reading = None;
                this.reads_ended = number;
                // A failed read leaves what is shown as it is, and says so.
                match read {
                    Ok(snapshot) => this.apply_snapshot(snapshot, origin, cx),
                    Err(error) => {
                        // A read that Git did not answer stays on the panel until the next one.
                        this.stopped = matches!(error, gitmedussa_core::Error::GitStopped { .. });
                        cx.emit(StatusFailed(error));
                        cx.notify();
                    }
                }
                if let Some(origin) = this.read_again.take() {
                    this.refresh_as(origin, cx);
                }
            })
            .ok();
        }));
        number
    }

    /// The number of the last read that ended (see [`Self::refresh_as`]).
    pub fn reads_ended(&self) -> u64 {
        self.reads_ended
    }

    /// Installs a status that was read elsewhere (`None`: no work tree is readable), by
    /// `origin`.
    ///
    /// The other entry point of a refresh: the lists, the counts and the graph's row follow.
    pub fn apply_status(
        &mut self,
        status: Option<WorkTreeStatus>,
        origin: RunOrigin,
        cx: &mut Context<Self>,
    ) {
        self.apply_snapshot(status.as_ref().map(Snapshot::from_status), origin, cx);
    }

    /// Installs `snapshot`, read by `origin`: the opened folders are listed again as its reads.
    fn apply_snapshot(
        &mut self,
        snapshot: Option<Snapshot>,
        origin: RunOrigin,
        cx: &mut Context<Self>,
    ) {
        if snapshot == self.snapshot && !self.stopped {
            // What is shown is what was read: nothing to redraw. Opened untracked folders are
            // listed again (their files do not show in the status), and the owner is told, so an
            // open working-file diff is read again too.
            let opened: Vec<Box<[u8]>> = self.folders.keys().cloned().collect();
            for path in opened {
                self.list_folder(path, origin, cx);
            }
            cx.emit(StatusApplied {
                changed: false,
                origin,
            });
            return;
        }
        // Opened folders stay opened when they are still untracked folders; their files are
        // listed again, and the old listing stays on screen until the new one arrives.
        let still_there: Vec<Box<[u8]>> = match &snapshot {
            Some(snapshot) => snapshot
                .untracked
                .iter()
                .filter(|item| item.is_folder && self.folders.contains_key(&item.path))
                .map(|item| item.path.clone())
                .collect(),
            None => Vec::new(),
        };
        self.folders.retain(|path, _| still_there.contains(path));
        self.listings.retain(|path, _| still_there.contains(path));
        self.relist.retain(|path, _| still_there.contains(path));
        // The marked file stays marked, in the list it is in now (the one it was in first).
        if let Some((list, path)) = self.selected.take() {
            self.selected = Self::locate(snapshot.as_ref(), &self.folders, list, &path)
                .map(|list| (list, path));
        }
        self.snapshot = snapshot;
        self.stopped = false;
        for path in still_there {
            self.list_folder(path, origin, cx);
        }
        self.rebuild_rows();
        cx.emit(StatusApplied {
            changed: true,
            origin,
        });
        cx.notify();
    }

    /// The list that has the file at `path` now: `list` when it is still there, else another one
    /// the file moved to (staged, unstaged, untracked, in that order).
    fn locate(
        snapshot: Option<&Snapshot>,
        folders: &Folders,
        list: List,
        path: &[u8],
    ) -> Option<List> {
        std::iter::once(list)
            .chain(List::ALL.into_iter().filter(|other| *other != list))
            .find(|candidate| Self::lists_file(snapshot, folders, *candidate, path))
    }

    /// Whether `list` of `snapshot` has the file at `path`, directly or inside an opened folder.
    fn lists_file(snapshot: Option<&Snapshot>, folders: &Folders, list: List, path: &[u8]) -> bool {
        let Some(snapshot) = snapshot else {
            return false;
        };
        match list {
            List::Staged | List::Unstaged => snapshot.tracked_at(list, path).is_some(),
            List::Untracked => {
                snapshot.untracked.iter().any(|u| &*u.path == path)
                    || folders.iter().any(|(folder, state)| {
                        snapshot
                            .untracked
                            .iter()
                            .any(|u| u.is_folder && u.path == *folder)
                            && matches!(state, FolderState::Listed(listing)
                                if listing.files().any(|f| f.path == path))
                    })
            }
        }
    }

    fn rebuild_rows(&mut self) {
        // The rows are other rows now: the one under the pointer is not known any more.
        self.hovered = None;
        for list in List::ALL {
            self.rows[list.index()] = match &self.snapshot {
                Some(snapshot) => build_rows(snapshot, list, self.layout, &self.folders),
                None => Vec::new(),
            };
        }
    }

    /// Starts listing the files of the untracked folder `path` in the background, with Git's
    /// runs started by `origin`; the answer replaces the folder's state if the folder is still
    /// opened.
    fn list_folder(&mut self, path: Box<[u8]>, origin: RunOrigin, cx: &mut Context<Self>) {
        let Some(port) = self.port.clone() else {
            return;
        };
        self.folders
            .entry(path.clone())
            .or_insert(FolderState::Loading);
        if self.listings.contains_key(&path) {
            // One listing per folder at a time: this one runs when the one in flight ends.
            let again = self.relist.entry(path).or_insert(origin);
            if origin == RunOrigin::User {
                *again = RunOrigin::User;
            }
            return;
        }
        let key = path.clone();
        let task = cx.spawn(async move |this, cx| {
            let folder = path.clone();
            let read = cx
                .background_executor()
                .spawn(async move { port.untracked_files(&folder, LIST_LIMIT, origin) })
                .await;
            this.update(cx, |this, cx| {
                this.listings.remove(&path);
                if !this.folders.contains_key(&path) {
                    this.relist.remove(&path);
                    return;
                }
                let state = match read {
                    Ok(Some(listing)) => FolderState::Listed(listing),
                    _ => FolderState::Failed,
                };
                this.folders.insert(path.clone(), state);
                this.rebuild_rows();
                if let Some(origin) = this.relist.remove(&path) {
                    this.list_folder(path, origin, cx);
                }
                cx.notify();
            })
            .ok();
        });
        self.listings.insert(key, task);
    }

    /// Opens or closes the untracked folder at `path`.
    pub fn toggle_folder(&mut self, path: &[u8], cx: &mut Context<Self>) {
        if self.folders.remove(path).is_some() {
            self.listings.remove(path);
            self.relist.remove(path);
        } else {
            let is_folder = self
                .snapshot
                .as_ref()
                .is_some_and(|s| s.untracked.iter().any(|u| u.is_folder && &*u.path == path));
            if !is_folder {
                return;
            }
            self.list_folder(path.into(), RunOrigin::User, cx);
        }
        self.rebuild_rows();
        cx.notify();
    }

    /// Whether the untracked folder at `path` is opened.
    pub fn is_open(&self, path: &[u8]) -> bool {
        self.folders.contains_key(path)
    }

    /// The state of the opened untracked folder at `path`, if it is opened.
    pub fn folder_state(&self, path: &[u8]) -> Option<&FolderState> {
        self.folders.get(path)
    }

    /// The scroll handle of the list `list`.
    pub fn scroll_handle(&self, list: List) -> &UniformListScrollHandle {
        &self.scrolls[list.index()]
    }

    /// The text of the note row at `index` of `list` ("and N more", "Reading the files...", "The
    /// files could not be listed."); `None` for any other row. The view draws this text.
    pub fn note_text(&self, list: List, index: usize) -> Option<String> {
        let snapshot = self.snapshot.as_ref()?;
        match *self.rows[list.index()].get(index)? {
            Row::More { folder: None } => Some(format!("and {} more", snapshot.more(list))),
            Row::More {
                folder: Some(folder),
            } => {
                let more = snapshot
                    .untracked
                    .get(folder as usize)
                    .and_then(|item| self.folders.get(&item.path))
                    .map_or(0, |state| match state {
                        FolderState::Listed(listing) => listing.more(),
                        _ => 0,
                    });
                Some(format!("and {more} more"))
            }
            Row::ChildLoading { .. } => Some("Reading the files\u{2026}".to_string()),
            Row::ChildFailed { .. } => Some("The files could not be listed.".to_string()),
            _ => None,
        }
    }

    /// "3 changes".
    pub fn total_text(&self) -> String {
        let total = self.snapshot.as_ref().map_or(0, |s| {
            s.counts.staged + s.counts.unstaged + s.counts.untracked
        });
        match total {
            0 => "No changes".to_string(),
            1 => "1 change".to_string(),
            n => format!("{n} changes"),
        }
    }

    /// The quiet line about the files that could not be checked; `None` when there are none.
    pub fn filtered_text(&self) -> Option<String> {
        match self.snapshot.as_ref()?.filtered_unknown {
            0 => None,
            1 => Some("1 filtered file could not be checked".to_string()),
            n => Some(format!("{n} filtered files could not be checked")),
        }
    }

    /// The label at the end of the file row at `index` of `list`.
    pub fn row_note(&self, list: List, index: usize) -> Option<&'static str> {
        self.tracked_entry(list, index)?.note()
    }

    /// The glyph of the file row at `index` of `list`; `None` for a row that is not a file.
    pub fn row_mark(&self, list: List, index: usize) -> Option<Mark> {
        let snapshot = self.snapshot.as_ref()?;
        match *self.rows[list.index()].get(index)? {
            Row::Entry(i) => match list {
                List::Staged | List::Unstaged => Some(self.tracked_entry(list, index)?.mark()),
                List::Untracked => {
                    let item = snapshot.untracked.get(i as usize)?;
                    (!item.is_folder).then_some(Mark::Untracked)
                }
            },
            Row::Child { .. } => Some(Mark::Untracked),
            _ => None,
        }
    }

    /// The staged or unstaged entry that the row at `index` of `list` shows.
    fn tracked_entry(&self, list: List, index: usize) -> Option<&model::TrackedEntry> {
        let snapshot = self.snapshot.as_ref()?;
        let Row::Entry(i) = *self.rows[list.index()].get(index)? else {
            return None;
        };
        match list {
            List::Staged => snapshot.staged.get(i as usize),
            List::Unstaged => snapshot.unstaged.get(i as usize),
            List::Untracked => None,
        }
    }

    /// Switches between the Path and the Tree layout of the three lists.
    pub fn set_layout(&mut self, layout: FileLayout, cx: &mut Context<Self>) {
        if self.layout != layout {
            self.layout = layout;
            self.rebuild_rows();
            cx.notify();
        }
    }

    /// The layout of the lists.
    pub fn layout(&self) -> FileLayout {
        self.layout
    }

    /// The state the panel shows; `None` before the first read and with no readable work tree.
    pub fn snapshot(&self) -> Option<&Snapshot> {
        self.snapshot.as_ref()
    }

    /// What the graph's row is drawn from; `None` when there is nothing to show (clean, not
    /// read, or no work tree).
    pub fn summary(&self) -> Option<UncommittedSummary> {
        self.snapshot
            .as_ref()
            .map(Snapshot::summary)
            .filter(|summary| !summary.is_clean())
    }

    /// The rows of `list` as they stand.
    pub fn rows(&self, list: List) -> &[Row] {
        &self.rows[list.index()]
    }

    /// The file marked as the one whose diff is open.
    pub fn selected(&self) -> Option<(List, &[u8])> {
        self.selected.as_ref().map(|(list, path)| (*list, &**path))
    }

    /// Marks no file: the diff was closed.
    pub fn clear_selection(&mut self, cx: &mut Context<Self>) {
        if self.selected.take().is_some() {
            cx.notify();
        }
    }

    /// The file at `path` in `list` as the current state has it, if it is listed there (also
    /// inside an opened untracked folder). Used to open its diff again after a refresh.
    pub fn find_file(&self, list: List, path: &[u8]) -> Option<FileFound> {
        let snapshot = self.snapshot.as_ref()?;
        match list {
            List::Staged | List::Unstaged => {
                let entry = snapshot.tracked_at(list, path)?;
                Some(FileFound {
                    request: entry.request.clone(),
                    status: entry.status(),
                    old_path: entry.old_path.clone(),
                })
            }
            List::Untracked => Self::lists_file(Some(snapshot), &self.folders, list, path)
                .then(|| FileFound {
                    request: WorkTreeFileRequest::untracked(path),
                    status: ChangeStatus::Added,
                    old_path: None,
                })
                .filter(|_| {
                    // An untracked folder has no diff.
                    !snapshot
                        .untracked
                        .iter()
                        .any(|u| u.is_folder && &*u.path == path)
                }),
        }
    }

    /// Where the file at `path` is now, and how: `list` when it is still in it, else the list it
    /// moved to. For the owner of an open diff to follow the file after a refresh.
    pub fn locate_file(&self, list: List, path: &[u8]) -> Option<(List, FileFound)> {
        let now = Self::locate(self.snapshot.as_ref(), &self.folders, list, path)?;
        self.find_file(now, path).map(|found| (now, found))
    }

    /// Chooses the file at `path` of `list`: it is marked and [`FileChosen`] is emitted.
    pub fn choose_file(&mut self, list: List, path: &[u8], cx: &mut Context<Self>) {
        let Some(found) = self.find_file(list, path) else {
            return;
        };
        self.selected = Some((list, path.into()));
        cx.emit(FileChosen {
            list,
            request: found.request,
            status: found.status,
            old_path: found.old_path,
        });
        cx.notify();
    }
}
