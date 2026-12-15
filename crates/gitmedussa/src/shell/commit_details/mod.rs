//! The commit details panel: what the right panel shows when a commit is selected.
//!
//! [`CommitDetailsPanel`] is one entity per repository page (see `crate::page::PagePanels`); the
//! window keeps its choices across repositories (`crate::page::PanelChoices`). With nothing
//! selected, or the work-tree row, it draws what the right panel always drew
//! ([`super::right_panel::idle_content`]). With a commit, it draws the mockup's details: what the
//! commit store knows at once (author, date, subject, parents, id), then the message body, the
//! changed files and their line counts as the details worker
//! ([`gitmedussa_core::DetailsWorker`]) answers.
//!
//! The panel never talks to the worker: whoever owns the repository (see
//! [`crate::graph::RepositoryScope`]) sends the request, hands the panel the generation with
//! [`CommitDetailsPanel::show`] and passes every reply to [`CommitDetailsPanel::apply`], which
//! drops the stale ones. The panel tells its owner what the user did with typed events:
//! [`ParentSelected`] and [`FileSelected`].

mod choices;
pub mod format;
pub(crate) mod glyph;
mod history_button;
mod menu;
pub mod model;
pub mod rows;
pub mod text;
pub(crate) mod tooltip;
mod view;

use super::file_list::{next_file_row, FileList, FileListUsed};
use super::file_menu::FileMenuRequested;
use super::right_panel::idle_content;
use crate::graph::CommitSummary;
pub use choices::{DetailsChoices, FileLayout};
use gitmedussa_core::GitRef;
use gitmedussa_core::{
    ChangeStatus, CoAuthors, DetailsEvent, Generation, ObjectId, PeekAnswer, RowIndex,
};
use gpui::{
    Context, EventEmitter, FocusHandle, IntoElement, Render, ScrollStrategy, SharedString,
    UniformListScrollHandle, Window,
};
use model::{Files, Shown};
use text::{Derived, HeaderText};

/// The user clicked a parent that is in the graph: select it there and scroll to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParentSelected {
    /// The parent commit.
    pub id: ObjectId,
    /// Its row in the commit list.
    pub row: RowIndex,
}

/// The user clicked a file of the list. Everything the diff pipeline needs to open it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileSelected {
    /// The file's index in the commit's changed-file list (Git's order).
    pub index: usize,
    /// The commit that is shown.
    pub commit: ObjectId,
    /// What the file was compared with: the commit's first parent (`None` for a root commit),
    /// or, for a comparison of several commits, its oldest end (`commit` is then the newest). For
    /// the caller's bookkeeping: the two sides of the diff are read from `old_blob` and
    /// `new_blob`.
    pub first_parent: Option<ObjectId>,
    /// The path after the commit (for a deleted file, before it), as bytes.
    pub path: Vec<u8>,
    /// For a rename, the path before.
    pub old_path: Option<Vec<u8>>,
    /// How the file changed.
    pub status: ChangeStatus,
    /// The blob before the commit; `None` for an added file.
    pub old_blob: Option<ObjectId>,
    /// The blob after the commit; `None` for a deleted file.
    pub new_blob: Option<ObjectId>,
    /// The mode before; 0 for an added file.
    pub old_mode: u32,
    /// The mode after; 0 for a deleted file.
    pub new_mode: u32,
    /// The generation of the request the list belongs to.
    pub generation: Generation,
}

/// The user asked for the history of a file of the list (the icon of its row). The file history
/// opens at this commit, in Diff view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileHistoryRequested {
    /// The commit that is shown.
    pub commit: ObjectId,
    /// The path after the commit (for a deleted file, before it), as bytes.
    pub path: Vec<u8>,
}

/// The changed-file list of the commit shown has arrived (or failed): emitted once for each commit
/// shown, when the list leaves the loading state. The line counts that follow do not emit it. The
/// owner uses it to open the same file of the next commit while a diff is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FilesArrived;

/// The user pressed the mouse in the panel, on anything. A click on a part that cannot take the
/// keyboard still takes it from the graph, so the owner gives it back: the arrow keys go on from
/// the selected commit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelPressed;

/// The right panel's content. See the module documentation.
pub struct CommitDetailsPanel {
    shown: Option<Shown>,
    /// The strings of the top of the panel, made when the commit was selected.
    header: Option<HeaderText>,
    /// The strings that follow the worker's answers.
    derived: Option<Derived>,
    /// "Grace Hopper on Tuesday, Nov 14, 2023 at 14:13", made when the commit object arrives and
    /// the committer is somebody else than the author; `None` otherwise.
    committer_text: Option<SharedString>,
    choices: DetailsChoices,
    /// The scroll position of the file list.
    files_scroll: UniformListScrollHandle,
    /// The keyboard focus of the file list (a click in the list gives it the keys).
    files_focus: FocusHandle,
    /// A note above the commit shown ("This commit no longer exists." after a refresh that
    /// selected `HEAD`'s commit in its place), until the user selects something.
    note: Option<&'static str>,
    /// The file row the open right-click menu is about (see [`menu`]).
    menu_mark: Option<usize>,
    /// The file row under the pointer: it shows the history icon.
    hovered_row: Option<usize>,
    /// The strings of the oldest end's line while a comparison is shown (the newest end's are
    /// `header`).
    oldest_header: Option<HeaderText>,
    /// The branches and tags of the commit shown, and whether each is hidden in the graph.
    labels: Vec<(GitRef, bool)>,
    /// The names of the commit shown's co-authors, once the co-author reader has answered, and
    /// the line that shows them.
    co_authors: Vec<String>,
    co_authors_more: usize,
    co_authors_text: Option<SharedString>,
}

/// How many co-authors the line names: a message can carry thousands of trailers, and the line is
/// one row of the panel. The rest is counted ("and 70 more").
const MAX_CO_AUTHORS_SHOWN: usize = 30;

impl EventEmitter<FileHistoryRequested> for CommitDetailsPanel {}
impl EventEmitter<ParentSelected> for CommitDetailsPanel {}
impl EventEmitter<FileSelected> for CommitDetailsPanel {}
impl EventEmitter<PanelPressed> for CommitDetailsPanel {}
impl EventEmitter<FilesArrived> for CommitDetailsPanel {}
impl EventEmitter<FileMenuRequested> for CommitDetailsPanel {}
impl EventEmitter<FileListUsed> for CommitDetailsPanel {}

impl FileList for CommitDetailsPanel {
    fn files_focus(&self) -> &FocusHandle {
        &self.files_focus
    }

    fn mark_step(&mut self, delta: isize, cx: &mut Context<Self>) -> bool {
        let layout = self.choices.file_layout;
        let Some(shown) = &mut self.shown else {
            return false;
        };
        let Files::Listed { listing, .. } = &shown.files else {
            return false;
        };
        let from = shown
            .selected_file
            .and_then(|index| rows::row_of_file(layout, listing, index));
        let is_file = |row: usize| rows::file_of_row(layout, listing, row).is_some();
        let Some(row) = next_file_row(rows::row_count(layout, listing), from, delta, is_file)
        else {
            return false;
        };
        let Some(index) = rows::file_of_row(layout, listing, row) else {
            return false;
        };
        let moved = shown.selected_file != Some(index);
        shown.selected_file = Some(index);
        self.files_scroll
            .scroll_to_item(row, ScrollStrategy::Nearest);
        cx.notify();
        moved
    }

    fn open_marked(&mut self, cx: &mut Context<Self>) {
        if let Some(index) = self.shown.as_ref().and_then(|shown| shown.selected_file) {
            self.select_file(index, cx);
        }
    }
}
impl EventEmitter<crate::shell::branch_visibility::BranchCommand> for CommitDetailsPanel {}

impl CommitDetailsPanel {
    /// A panel with nothing selected. Cheap: it is made when the window is.
    pub fn new(cx: &mut Context<Self>) -> CommitDetailsPanel {
        CommitDetailsPanel {
            files_focus: cx.focus_handle(),
            shown: None,
            header: None,
            derived: None,
            committer_text: None,
            choices: DetailsChoices::default(),
            files_scroll: UniformListScrollHandle::new(),
            note: None,
            menu_mark: None,
            hovered_row: None,
            oldest_header: None,
            labels: Vec::new(),
            co_authors: Vec::new(),
            co_authors_more: 0,
            co_authors_text: None,
        }
    }

    /// Shows a commit just selected, with what the store knows; the worker's replies for
    /// `generation` fill in the rest. `now` is the time for "3 hours ago".
    pub fn show(
        &mut self,
        summary: CommitSummary,
        generation: Generation,
        now: i64,
        cx: &mut Context<Self>,
    ) {
        self.menu_mark = None;
        self.co_authors.clear();
        self.co_authors_more = 0;
        self.co_authors_text = None;
        self.header = Some(HeaderText::new(&summary, now));
        self.committer_text = None;
        self.hovered_row = None;
        self.files_scroll
            .scroll_to_item_strict(0, ScrollStrategy::Top);
        let shown = Shown::new(summary, generation);
        self.derived = Some(Derived::new(&shown));
        self.shown = Some(shown);
        cx.notify();
    }

    /// Shows a comparison just selected: `count` commits, from `oldest` to `newest`; the worker's
    /// replies for `generation` fill in the ends and the files. `now` is the time for the dates.
    pub fn show_comparison(
        &mut self,
        newest: CommitSummary,
        oldest: CommitSummary,
        count: u32,
        generation: Generation,
        now: i64,
        cx: &mut Context<Self>,
    ) {
        self.show(newest, generation, now, cx);
        self.oldest_header = Some(HeaderText::new(&oldest, now));
        if let Some(shown) = self.shown.take() {
            self.shown = Some(Shown::compare(shown.summary, oldest, count, generation));
        }
    }

    /// The comparison shown has the same ends and now `count` commits: only the header changes.
    pub fn set_comparison_count(&mut self, count: u32, cx: &mut Context<Self>) {
        let compared = self.shown.as_mut().and_then(|s| s.comparison.as_mut());
        if let Some(compared) = compared.filter(|c| c.count != count) {
            compared.count = count;
            cx.notify();
        }
    }

    /// Takes in a reply of the worker; replies of other generations are dropped.
    pub fn apply(&mut self, event: DetailsEvent, cx: &mut Context<Self>) {
        if let Some(shown) = &mut self.shown {
            let was_loading = matches!(shown.files, Files::Loading);
            if shown.apply(event) {
                self.committer_text = shown.distinct_committer().map(|c| {
                    format!(
                        "{} on {}",
                        c.name,
                        format::long_date(c.time, c.utc_offset_minutes)
                    )
                    .into()
                });
                self.derived = Some(Derived::new(shown));
                let arrived = was_loading && !matches!(shown.files, Files::Loading);
                cx.notify();
                if arrived {
                    cx.emit(FilesArrived);
                }
            }
        }
    }

    /// Lets `change` update the summary of the commit that is shown (the owner found a parent
    /// that was not loaded before); redraws when it says it changed something.
    pub fn update_parents(
        &mut self,
        change: impl FnOnce(&mut CommitSummary) -> bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(shown) = &mut self.shown {
            if change(&mut shown.summary) {
                cx.notify();
            }
        }
    }

    /// Shows nothing selected again (the work-tree row, or no selection, or the repository
    /// closed).
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.note = None;
        self.menu_mark = None;
        self.hovered_row = None;
        self.header = None;
        self.derived = None;
        self.committer_text = None;
        self.co_authors.clear();
        self.co_authors_more = 0;
        self.co_authors_text = None;
        if self.shown.take().is_some() {
            cx.notify();
        }
    }

    /// Unmarks the file of the list that was clicked (its diff was closed).
    pub fn clear_file_mark(&mut self, cx: &mut Context<Self>) {
        if let Some(shown) = &mut self.shown {
            if shown.selected_file.take().is_some() {
                cx.notify();
            }
        }
    }

    /// Sets the labels of the commit shown: the branches and tags that point at it, each with
    /// whether it is hidden in the graph. Branch labels get a hide and a solo icon in the row
    /// under the message; tags get none.
    pub fn set_labels(&mut self, labels: Vec<(GitRef, bool)>, cx: &mut Context<Self>) {
        if self.labels != labels {
            self.labels = labels;
            cx.notify();
        }
    }

    /// The co-author reader answered for `commit`: if it is the commit shown, its co-authors are
    /// shown in a line of their own (nothing when there are none, when the message was cut, or
    /// when the answer is absent). A comparison shows none.
    pub fn set_co_authors(&mut self, commit: ObjectId, answer: PeekAnswer, cx: &mut Context<Self>) {
        let shown = self
            .shown
            .as_ref()
            .is_some_and(|s| s.summary.id == commit && s.comparison.is_none());
        if !shown {
            return;
        }
        let (names, more): (Vec<String>, usize) = match answer {
            PeekAnswer::CoAuthors(CoAuthors::Known(people)) => {
                let more = people.len().saturating_sub(MAX_CO_AUTHORS_SHOWN);
                let names = people
                    .into_iter()
                    .take(MAX_CO_AUTHORS_SHOWN)
                    .map(|p| p.name)
                    .collect();
                (names, more)
            }
            PeekAnswer::CoAuthors(CoAuthors::MessageTruncated) | PeekAnswer::Absent => {
                (Vec::new(), 0)
            }
        };
        if names != self.co_authors || more != self.co_authors_more {
            self.co_authors_text = (!names.is_empty()).then(|| {
                let mut text = names.join(", ");
                if more > 0 {
                    text.push_str(&format!(", and {more} more"));
                }
                text.into()
            });
            self.co_authors = names;
            self.co_authors_more = more;
            cx.notify();
        }
    }

    /// The names of the co-authors of the commit shown, once read; empty otherwise.
    pub fn co_authors(&self) -> &[String] {
        &self.co_authors
    }

    /// The text of the "Co-authors" line, when there is one.
    pub fn co_authors_text(&self) -> Option<&str> {
        self.co_authors_text.as_deref()
    }

    /// The labels of the commit shown, with whether each is hidden.
    pub fn labels(&self) -> &[(GitRef, bool)] {
        &self.labels
    }

    /// The keyboard focus of the file list.
    pub fn files_focus(&self) -> &FocusHandle {
        &self.files_focus
    }

    /// The scroll position of the file list (for tests).
    pub fn files_scroll(&self) -> &UniformListScrollHandle {
        &self.files_scroll
    }

    /// The note above the commit shown, if any.
    pub fn note(&self) -> Option<&str> {
        self.note
    }

    /// Puts `note` above the commit shown (`None`: takes it away).
    pub(crate) fn set_note(&mut self, note: Option<&'static str>, cx: &mut Context<Self>) {
        if self.note != note {
            self.note = note;
            cx.notify();
        }
    }

    /// The commit that is shown, with the worker's replies so far.
    pub fn shown(&self) -> Option<&Shown> {
        self.shown.as_ref()
    }

    /// Clicks file `index` of the commit's changed-file list (Git's order), as the user would: the
    /// file is marked and [`FileSelected`] is emitted. Nothing happens while the list is not
    /// there or has no such file. For tests and the benchmark, which cannot click in a release
    /// build.
    pub fn select_file_at(&mut self, index: usize, cx: &mut Context<Self>) {
        self.select_file(index, cx);
    }

    /// Marks file `index` of the list and tells the owner, so the diff opens it.
    fn select_file(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(shown) = &mut self.shown else {
            return;
        };
        let Files::Listed { listing, .. } = &shown.files else {
            return;
        };
        let Some(file) = listing.files().get(index) else {
            return;
        };
        let event = FileSelected {
            index,
            commit: shown.summary.id,
            // A comparison's files are compared with its oldest end.
            first_parent: match &shown.comparison {
                Some(compared) => Some(compared.oldest.id),
                None => shown.summary.parents.first().map(|p| p.id),
            },
            path: file.path().to_vec(),
            old_path: file.old_path().map(<[u8]>::to_vec),
            status: file.status(),
            old_blob: file.old_blob(),
            new_blob: file.new_blob(),
            old_mode: file.old_mode(),
            new_mode: file.new_mode(),
            generation: shown.generation,
        };
        shown.selected_file = Some(index);
        cx.emit(event);
        cx.notify();
    }

    /// Switches the file list between Path and Tree, keeping the marked file in view.
    pub(crate) fn set_layout(&mut self, layout: FileLayout, cx: &mut Context<Self>) {
        if self.choices.file_layout == layout {
            return;
        }
        self.choices.file_layout = layout;
        let row = self.shown.as_ref().and_then(|shown| {
            let Files::Listed { listing, .. } = &shown.files else {
                return None;
            };
            rows::row_of_file(layout, listing, shown.selected_file?)
        });
        self.files_scroll
            .scroll_to_item_strict(row.unwrap_or(0), ScrollStrategy::Top);
        cx.notify();
    }

    /// The strings of the top of the panel; `None` with no commit selected.
    pub fn texts(&self) -> Option<&HeaderText> {
        self.header.as_ref()
    }

    /// The remembered choices.
    pub fn choices(&self) -> DetailsChoices {
        self.choices
    }
}

impl Render for CommitDetailsPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The state is taken out for the call and put back: drawing reads it while building
        // handlers that borrow the panel.
        match (self.shown.take(), self.header.take(), self.derived.take()) {
            (Some(shown), Some(header), Some(derived)) => {
                let element = match (&shown.comparison, self.oldest_header.take()) {
                    (Some(compared), Some(oldest)) => {
                        let element =
                            self.compare_view(&shown, compared, [&header, &oldest], &derived, cx);
                        self.oldest_header = Some(oldest);
                        element
                    }
                    (_, oldest) => {
                        self.oldest_header = oldest;
                        self.details_view(&shown, &header, &derived, window, cx)
                    }
                };
                self.shown = Some(shown);
                self.header = Some(header);
                self.derived = Some(derived);
                element
            }
            (shown, header, derived) => {
                self.shown = shown;
                self.header = header;
                self.derived = derived;
                idle_content().into_any_element()
            }
        }
    }
}
