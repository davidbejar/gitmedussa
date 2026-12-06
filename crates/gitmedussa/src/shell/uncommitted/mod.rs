//! The right panel while the uncommitted-changes row is selected: three lists (Staged, Unstaged,
//! Untracked) with their exact counts, a notice for an operation in progress, and a quiet line
//! for the files whose filter could not be checked.
//!
//! [`UncommittedPanel`] is one entity that the main window owns for its whole life. It holds a
//! capped copy of the work tree's state ([`Snapshot`]: at most 1,000 entries per list) and draws
//! only the rows in view. Git is read in the background through a [`WorkTreePort`]: the owner
//! gives the panel its port ([`UncommittedPanel::set_port`]) and asks for a read
//! ([`UncommittedPanel::refresh`]) or hands it a fresh status
//! ([`UncommittedPanel::apply_status`]); those two are the entry points of a later refresh
//! package. A refresh keeps the selected file, the opened untracked folders and the scroll
//! positions. The panel tells its owner what the user did with typed events: [`FileChosen`].

mod model;
mod port;
mod view;

pub use model::{build_rows, FolderState, Folders, List, Mark, Row, Snapshot, LIST_LIMIT};
pub use port::{real_work_tree, RealWorkTree, StartWorkTree, WorkTreePort};

use crate::graph::UncommittedSummary;
use crate::shell::commit_details::FileLayout;
use gitmedussa_core::{ChangeStatus, WorkTreeFileRequest, WorkTreeStatus};
use gpui::{Context, EventEmitter, Task, UniformListScrollHandle};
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

/// A new state was installed (a read finished, or a status was handed in). The owner reads the
/// summary for the graph's row and checks that the open diff's file is still listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatusApplied;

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
    read_again: bool,
    /// The listings of opened folders in flight.
    listings: std::collections::HashMap<Box<[u8]>, Task<()>>,
}

impl EventEmitter<FileChosen> for UncommittedPanel {}
impl EventEmitter<StatusApplied> for UncommittedPanel {}
impl EventEmitter<StatusFailed> for UncommittedPanel {}
impl EventEmitter<UncommittedPressed> for UncommittedPanel {}

impl UncommittedPanel {
    /// A panel with nothing to show. Cheap: it is made when the window is.
    pub fn new(_cx: &mut Context<Self>) -> UncommittedPanel {
        UncommittedPanel {
            port: None,
            snapshot: None,
            layout: FileLayout::default(),
            rows: Default::default(),
            folders: Folders::new(),
            selected: None,
            scrolls: Default::default(),
            reading: None,
            read_again: false,
            listings: Default::default(),
        }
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
        self.read_again = false;
        self.listings.clear();
        self.scrolls = Default::default();
        cx.notify();
    }

    /// Reads the status in the background and applies it when it arrives. At most one read runs:
    /// one asked for meanwhile runs when it is done. Does nothing without a port.
    ///
    /// This is the entry point a refresh calls.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let Some(port) = self.port.clone() else {
            return;
        };
        if self.reading.is_some() {
            self.read_again = true;
            return;
        }
        self.reading = Some(cx.spawn(async move |this, cx| {
            let read = cx
                .background_executor()
                .spawn(async move {
                    port.read_status()
                        .map(|status| status.map(|status| Snapshot::from_status(&status)))
                })
                .await;
            this.update(cx, |this, cx| {
                this.reading = None;
                // A failed read leaves what is shown as it is.
                if let Ok(snapshot) = read {
                    this.apply_snapshot(snapshot, cx);
                }
                if std::mem::take(&mut this.read_again) {
                    this.refresh(cx);
                }
            })
            .ok();
        }));
    }

    /// Installs a status that was read elsewhere (`None`: no work tree is readable).
    ///
    /// The other entry point of a refresh: the lists, the counts and the graph's row follow.
    pub fn apply_status(&mut self, status: Option<WorkTreeStatus>, cx: &mut Context<Self>) {
        self.apply_snapshot(status.as_ref().map(Snapshot::from_status), cx);
    }

    fn apply_snapshot(&mut self, snapshot: Option<Snapshot>, cx: &mut Context<Self>) {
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
        if let Some((list, path)) = self.selected.clone() {
            if !Self::lists_file(snapshot.as_ref(), &self.folders, list, &path) {
                self.selected = None;
            }
        }
        self.snapshot = snapshot;
        for path in still_there {
            self.list_folder(path, cx);
        }
        self.rebuild_rows();
        cx.emit(StatusApplied);
        cx.notify();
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
        for list in List::ALL {
            self.rows[list.index()] = match &self.snapshot {
                Some(snapshot) => build_rows(snapshot, list, self.layout, &self.folders),
                None => Vec::new(),
            };
        }
    }

    /// Starts listing the files of the untracked folder `path` in the background; the answer
    /// replaces the folder's state if the folder is still opened.
    fn list_folder(&mut self, path: Box<[u8]>, cx: &mut Context<Self>) {
        let Some(port) = self.port.clone() else {
            return;
        };
        self.folders
            .entry(path.clone())
            .or_insert(FolderState::Loading);
        let key = path.clone();
        let task = cx.spawn(async move |this, cx| {
            let folder = path.clone();
            let read = cx
                .background_executor()
                .spawn(async move { port.untracked_files(&folder, LIST_LIMIT) })
                .await;
            this.update(cx, |this, cx| {
                this.listings.remove(&path);
                if !this.folders.contains_key(&path) {
                    return;
                }
                let state = match read {
                    Ok(Some(listing)) => FolderState::Listed(listing),
                    _ => FolderState::Failed,
                };
                this.folders.insert(path, state);
                this.rebuild_rows();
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
        } else {
            let is_folder = self
                .snapshot
                .as_ref()
                .is_some_and(|s| s.untracked.iter().any(|u| u.is_folder && &*u.path == path));
            if !is_folder {
                return;
            }
            self.list_folder(path.into(), cx);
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
    /// files could not be listed."); `None` for any other row.
    ///
    /// Red stub.
    pub fn note_text(&self, _list: List, _index: usize) -> Option<String> {
        None
    }

    /// "3 changes".
    ///
    /// Red stub.
    pub fn total_text(&self) -> String {
        String::new()
    }

    /// The quiet line about the files that could not be checked; `None` when there are none.
    ///
    /// Red stub.
    pub fn filtered_text(&self) -> Option<String> {
        None
    }

    /// The label at the end of the file row at `index` of `list`.
    ///
    /// Red stub.
    pub fn row_note(&self, _list: List, _index: usize) -> Option<&'static str> {
        None
    }

    /// The glyph of the file row at `index` of `list`.
    ///
    /// Red stub.
    pub fn row_mark(&self, _list: List, _index: usize) -> Option<Mark> {
        None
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
