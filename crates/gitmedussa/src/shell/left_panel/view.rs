//! The left panel view: what it holds and how it changes. How it is drawn is in [`super::draw`].
//!
//! # The data
//!
//! The refs come from the graph's loader (nobody lists them a second time). [`PanelView::set_refs`]
//! is the one entry point: the window calls it when a repository's refs are known, and a later
//! refresh calls it again with the new refs. It rebuilds the model, keeps what the user folded,
//! applies the filter, and flattens the result into the rows the list draws. The rows are rebuilt
//! only when the refs, a fold, the filter or the ahead and behind numbers change, never in a frame.
//!
//! # The work that is not drawing
//!
//! - The remote names need the repository opened. That happens once per repository, on a
//!   background thread, after the first refs; the model is built at once without them and built
//!   again when they arrive, unless they change none of its remote groups (the usual case).
//! - The ahead and behind step starts after the panel has been drawn with the refs (the frame that
//!   draws them asks for it, and it runs after that frame) and runs on its own threads. It sends
//!   the counts batch by batch; each arrival is shown at once, and the outcome is settled by the
//!   last. A result is used only when no newer model was built meanwhile. A step that fell back
//!   to the checked-out branch (the 3 s safety net) is not remembered: the next refresh tries
//!   every count again, and the counts the repository's session kept make it go further.
//! - While a step runs, the panel tells it which local branches are in view (when it starts, then
//!   from the frames whose rows in view changed), so they are counted next. That never starts the
//!   step again.

use super::backend::{PanelBackend, RealBackend};
use super::icons::Icon;
use crate::graph::GraphView;
use crate::shell::text_input::{TextInput as FilterInput, TextInputEvent};
use futures::StreamExt as _;
use gitmedussa_core::panel::{
    filter_model, flatten_into, FilterResult, FoldKey, FoldState, NodeKind, PanelCounts,
    PanelEntry, PanelModel, PanelRow, RowKind, Tracking, TrackingPolicy,
};
use gitmedussa_core::{GitRef, ObjectId, RefKind, Result, RunOrigin};
use gpui::{
    AppContext as _, ClickEvent, Context, Entity, EventEmitter, Subscription, Task,
    UniformListScrollHandle, WeakEntity,
};
use std::any::Any;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use crate::graph::scrollbar_view::ScrollbarState;

/// What the panel tells its owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelEvent {
    /// The user clicked a branch, tag, stash or detached HEAD: show this commit.
    Jump(ObjectId),
    /// Escape was pressed in the empty filter box: give the keyboard back to the graph.
    ReleaseFocus,
}

/// What the ahead and behind step has come to for the model the panel shows now. The bench reads
/// it (`bench/ahead.rs`) to tell a step still running from one that ended with no counts to show,
/// one that failed and one that has counts. Counts that arrive batch by batch are shown while
/// the outcome is still `Waiting`; it changes with the step's last result only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackingOutcome {
    /// No step has ended for this model: none started yet, or it is running.
    Waiting,
    /// The step ended and its result is in [`PanelView::tracking`] (it may hold no branch at all).
    Counted,
    /// The step ended with an error; the panel shows the counts that arrived before it.
    Failed,
}

/// How far the opening of the repository (remotes) has got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Opened {
    /// Not asked for yet.
    No,
    /// Running on a background thread.
    Running,
    /// Done; the repository could be opened or not.
    Done { ok: bool },
}

/// The work of the opening thread: opens the repository for `folder` and, when the panel has
/// moved on to another repository by the time that is done, lets it go again at once, so that a
/// repository nobody shows is not kept.
fn open_for(
    backend: &dyn PanelBackend,
    wanted: &Mutex<Option<PathBuf>>,
    folder: &Path,
) -> Option<Vec<String>> {
    let remotes = backend.open(folder);
    let still_shown = wanted
        .lock()
        .map_or(true, |wanted| wanted.as_deref() == Some(folder));
    if !still_shown {
        backend.close(folder);
    }
    remotes
}

/// What was folded in each repository folder closed since the program started.
pub(crate) type SharedFolds = Rc<RefCell<HashMap<PathBuf, FoldState>>>;

/// The view.
pub struct PanelView {
    backend: Arc<dyn PanelBackend>,
    /// The repository folder the panel shows, and a number that changes with it.
    folder: Option<PathBuf>,
    /// The same folder, for the opening thread, which has to know whether it is still wanted.
    wanted: Arc<Mutex<Option<PathBuf>>>,
    epoch: u64,
    /// Changes with every model that is built, so that late results can be told from current ones.
    generation: u64,
    /// The generation a frame was last drawn for.
    drawn_generation: u64,
    opened: Opened,
    /// The refs of a build that is waiting for the remote names.
    pending_refs: Option<Vec<GitRef>>,
    remotes: Vec<String>,
    stashes: Vec<PanelEntry>,
    model: PanelModel,
    checked_out: Option<String>,
    fold: FoldState,
    /// The name the folds of the folder shown are kept under: the folder itself, until
    /// [`PanelView::set_fold_key`] names the repository it is in.
    fold_key: Option<PathBuf>,
    /// What was folded in the repositories closed since the program started; shared by the
    /// left panels of a window's pages.
    folds: SharedFolds,
    filter_text: String,
    filter: FilterResult,
    tracking: Tracking,
    tracking_outcome: TrackingOutcome,
    rows: Vec<PanelRow>,
    /// Which rows are hidden branches (or remotes whose branches are all hidden); one flag per
    /// row, taken again whenever the rows or the hidden set change, never in a frame.
    hidden_rows: Vec<bool>,
    /// The local and the remote-tracking branches the graph hides, by full name.
    hidden_local: HashSet<String>,
    hidden_remote: HashSet<String>,
    /// The row the pointer is over; its eye shows.
    hover: Option<usize>,
    selected: Option<ObjectId>,
    /// The graph to read refs from once a frame has been drawn (see [`PanelView::refs_available`]).
    refs_from: Option<WeakEntity<GraphView>>,
    /// The version of the graph's refs that was asked for last.
    refs_seen: u32,
    tracking_due: bool,
    /// Who started the refresh that brought the refs the next ahead and behind step counts for:
    /// the user (a first open, a manual refresh) or the automatic refresh. Each new version of
    /// the refs sets it, and so does each re-read of the remote names, which may start a second
    /// step in the same refresh.
    tracking_origin: RunOrigin,
    /// How many models were built since the program started (tests read it).
    model_builds: u32,
    /// How many times the panel was built for a frame (tests read it: a frame that draws the
    /// panel from GPUI's cache does not count).
    pub(super) renders: u64,
    tracking_log: Vec<(TrackingPolicy, bool)>,
    tracking_guard: Option<Box<dyn Any>>,
    tracking_task: Option<Task<()>>,
    /// The rows in view and the rows version the running step was last told about.
    focus_told: Option<(Range<usize>, u64)>,
    /// The local branches in view that the running step was last told about.
    focus_names: Vec<String>,
    /// Changes whenever the rows are flattened again.
    rows_version: u64,
    open_task: Option<Task<()>>,
    /// The graph that last offered refs: a change of remote names builds again from its refs.
    refs_graph: Option<WeakEntity<GraphView>>,
    /// The second read of the remote names in flight.
    remotes_task: Option<Task<()>>,
    input: Entity<FilterInput>,
    pub(super) scroll: UniformListScrollHandle,
    pub(super) scrollbar: Rc<ScrollbarState>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<PanelEvent> for PanelView {}
impl EventEmitter<crate::shell::branch_visibility::BranchCommand> for PanelView {}
impl EventEmitter<crate::shell::branch_visibility::BranchMenuRequested> for PanelView {}

impl PanelView {
    /// A panel with no repository and the real Git.
    pub fn new(cx: &mut Context<Self>) -> PanelView {
        let input = cx.new(|cx| {
            FilterInput::new(cx)
                .placeholder("Filter")
                .icon(Icon::Filter)
                .debug_name("lp-filter")
        });
        let subscriptions =
            vec![
                cx.subscribe(&input, |this, _, event: &TextInputEvent, cx| match event {
                    TextInputEvent::Changed(_) => this.filter_changed(cx),
                    TextInputEvent::Released => cx.emit(PanelEvent::ReleaseFocus),
                    _ => {}
                }),
            ];
        let mut view = PanelView {
            backend: Arc::new(RealBackend::default()),
            folder: None,
            wanted: Arc::new(Mutex::new(None)),
            epoch: 0,
            generation: 0,
            drawn_generation: 0,
            opened: Opened::No,
            pending_refs: None,
            remotes: Vec::new(),
            stashes: Vec::new(),
            model: PanelModel::default(),
            checked_out: None,
            fold: FoldState::new(),
            fold_key: None,
            folds: SharedFolds::default(),
            filter_text: String::new(),
            filter: FilterResult::inactive(),
            tracking: Tracking::empty(),
            tracking_outcome: TrackingOutcome::Waiting,
            rows: Vec::new(),
            hidden_rows: Vec::new(),
            hidden_local: HashSet::new(),
            hidden_remote: HashSet::new(),
            hover: None,
            selected: None,
            refs_from: None,
            refs_seen: 0,
            tracking_due: false,
            tracking_origin: RunOrigin::User,
            model_builds: 0,
            renders: 0,
            tracking_log: Vec::new(),
            tracking_guard: None,
            tracking_task: None,
            focus_told: None,
            focus_names: Vec::new(),
            rows_version: 0,
            open_task: None,
            refs_graph: None,
            remotes_task: None,
            input,
            scroll: UniformListScrollHandle::new(),
            scrollbar: Rc::default(),
            _subscriptions: subscriptions,
        };
        view.reflatten();
        view
    }

    /// A panel with no repository that remembers what was folded in `folds`, shared with the
    /// other panels of the window.
    pub(crate) fn with_folds(folds: SharedFolds, cx: &mut Context<Self>) -> PanelView {
        PanelView {
            folds,
            ..PanelView::new(cx)
        }
    }

    /// Replaces the Git work (tests).
    pub fn set_backend(&mut self, backend: Arc<dyn PanelBackend>) {
        self.backend = backend;
    }

    /// The repository shown, as its folds are named, and what is folded in it, when anything is.
    pub(crate) fn fold_snapshot(&self) -> Option<(PathBuf, FoldState)> {
        let key = self.fold_key.clone().or_else(|| self.folder.clone())?;
        (!self.fold.is_empty()).then(|| (key, self.fold.clone()))
    }

    /// Names the folds of the folder shown by `key`, the top of its repository's work tree: a
    /// folder opened inside a repository and the repository's top are one repository, so what
    /// was folded is found under the top whichever of them was opened. What is folded now stays;
    /// when nothing is, what was kept under `key` (a closed tab of the same repository) comes
    /// back. Nothing happens with no folder shown.
    pub(crate) fn set_fold_key(&mut self, key: &Path, cx: &mut Context<Self>) {
        if self.folder.is_none() || self.fold_key.as_deref() == Some(key) {
            return;
        }
        if self.fold.is_empty() {
            let kept = self.folds.borrow_mut().remove(key);
            if let Some(kept) = kept {
                self.fold = kept;
                self.reflatten();
                cx.notify();
            }
        }
        self.fold_key = Some(key.to_path_buf());
    }

    /// Switches to the repository at `folder` (`None`: no repository). Everything of the one
    /// before stops and is forgotten, except what was folded, which comes back if the same
    /// folder is opened again.
    pub fn set_repository(&mut self, folder: Option<PathBuf>, cx: &mut Context<Self>) {
        // The opening thread learns first that the old folder is no longer wanted; then the
        // backend lets go of what it kept. Either order of the two leaves nothing behind.
        if let Ok(mut wanted) = self.wanted.lock() {
            wanted.clone_from(&folder);
        }
        if let Some(old) = self.folder.take() {
            self.backend.close(&old);
            let key = self.fold_key.take().unwrap_or(old);
            self.folds
                .borrow_mut()
                .insert(key, std::mem::take(&mut self.fold));
        }
        self.fold = folder
            .as_ref()
            .and_then(|folder| self.folds.borrow_mut().remove(folder))
            .unwrap_or_default();
        self.folder = folder;
        self.epoch += 1;
        self.generation += 1;
        self.opened = Opened::No;
        self.pending_refs = None;
        self.refs_from = None;
        self.refs_seen = 0;
        self.remotes.clear();
        self.stashes.clear();
        self.model = PanelModel::default();
        self.checked_out = None;
        self.tracking = Tracking::empty();
        self.tracking_outcome = TrackingOutcome::Waiting;
        self.tracking_due = false;
        self.tracking_origin = RunOrigin::User;
        self.tracking_guard = None;
        self.tracking_task = None;
        self.open_task = None;
        self.refs_graph = None;
        self.remotes_task = None;
        self.selected = None;
        self.filter_text.clear();
        self.filter = FilterResult::inactive();
        self.input.update(cx, |input, cx| input.clear(cx));
        self.reflatten();
        self.scroll_to_top();
        cx.notify();
    }

    /// Reads the remote names again in the background (a refresh heard a change of refs), with
    /// Git's runs started by `origin`. When they changed, the panel is built again from the
    /// graph's refs after the next frame.
    pub fn read_remotes_again(&mut self, origin: RunOrigin, cx: &mut Context<Self>) {
        let Some(folder) = self.folder.clone() else {
            return;
        };
        self.tracking_origin = origin;
        let backend = Arc::clone(&self.backend);
        let epoch = self.epoch;
        let work = cx.background_spawn(async move { backend.remotes(&folder, origin) });
        self.remotes_task = Some(cx.spawn(async move |this, cx| {
            let remotes = work.await;
            this.update(cx, |this, cx| this.remotes_read(epoch, remotes, cx))
                .ok();
        }));
    }

    /// The second read of the remote names ended.
    fn remotes_read(&mut self, epoch: u64, remotes: Option<Vec<String>>, cx: &mut Context<Self>) {
        self.remotes_task = None;
        let Some(remotes) = remotes else {
            return;
        };
        if epoch != self.epoch || remotes == self.remotes {
            return;
        }
        self.remotes = remotes;
        // Built again from the graph's refs after the next frame, like any change of refs.
        self.refs_from = self.refs_graph.clone();
        cx.notify();
    }

    /// Says that the graph has refs to show, as `version` of them (see
    /// [`GraphView::refs_version`]); the same version twice is one request. `origin` is who
    /// started the load or refresh that brought them: the ahead and behind step that follows
    /// runs with it (an automatic refresh's counts stop by themselves when Git is silent). They
    /// are read after
    /// the next frame has been drawn, so that the panel's work never comes between the graph's
    /// first rows and the screen.
    pub fn refs_available(
        &mut self,
        graph: &Entity<GraphView>,
        version: u32,
        origin: RunOrigin,
        cx: &mut Context<Self>,
    ) {
        if version == self.refs_seen {
            return;
        }
        self.refs_seen = version;
        self.tracking_origin = origin;
        self.refs_from = Some(graph.downgrade());
        self.refs_graph = Some(graph.downgrade());
        cx.notify();
    }

    /// Takes in at once the refs that were announced and not read yet (the panel reads them after
    /// the next drawn frame, and a collapsed panel draws none). The window calls it as it opens
    /// the panel, so that the first frame shows the current refs, not the ones from before it
    /// closed. It builds the model and starts nothing else: the ahead and behind step waits for
    /// the frame that draws the panel, as always.
    pub fn read_refs_now(&mut self, cx: &mut Context<Self>) {
        let Some(graph) = self.refs_from.take().and_then(|graph| graph.upgrade()) else {
            return;
        };
        let refs = graph.read(cx).refs().to_vec();
        self.set_refs(&refs, cx);
    }

    /// The entry point for refs: builds the model for `refs`, keeping what the user folded and
    /// the filter text, and starts what the new model needs (the repository's remote names the
    /// first time, then the ahead and behind step once the model has been drawn). A refresh
    /// calls this with the new refs.
    pub fn set_refs(&mut self, refs: &[GitRef], cx: &mut Context<Self>) {
        self.tracking_guard = None;
        self.tracking_task = None;
        self.tracking_due = false;
        // The outcome goes back to Waiting in `rebuild`, which this calls at once.
        match (self.opened, self.folder.clone()) {
            (Opened::No, Some(folder)) => {
                self.opened = Opened::Running;
                self.pending_refs = Some(refs.to_vec());
                self.start_opening(folder, cx);
            }
            (Opened::Running, _) => self.pending_refs = Some(refs.to_vec()),
            _ => {}
        }
        self.rebuild(refs, cx);
    }

    /// Sets the stashes, newest first. They stay across a change of refs.
    pub fn set_stashes(&mut self, stashes: Vec<PanelEntry>, cx: &mut Context<Self>) {
        self.stashes = stashes;
        self.model.set_stashes(self.stashes.clone());
        self.filter = filter_model(&self.model, &self.filter_text);
        self.reflatten();
        cx.notify();
    }

    /// The commit the graph has selected, whose rows are marked.
    pub fn set_selected_commit(&mut self, id: Option<ObjectId>, cx: &mut Context<Self>) {
        if self.selected != id {
            self.selected = id;
            cx.notify();
        }
    }

    /// Tells the panel which branches the graph hides, as kind and name. Rows of hidden
    /// branches are drawn dimmed with a closed eye.
    pub fn set_hidden(&mut self, hidden: &[(RefKind, String)], cx: &mut Context<Self>) {
        let of_kind = |kind: RefKind| -> HashSet<String> {
            hidden
                .iter()
                .filter(|(k, _)| *k == kind)
                .map(|(_, name)| name.clone())
                .collect()
        };
        let (local, remote) = (
            of_kind(RefKind::LocalBranch),
            of_kind(RefKind::RemoteBranch),
        );
        if local == self.hidden_local && remote == self.hidden_remote {
            return;
        }
        self.hidden_local = local;
        self.hidden_remote = remote;
        self.flag_hidden_rows();
        cx.notify();
    }

    /// True when row `ix` is a hidden branch (or a remote whose branches are all hidden).
    pub fn row_hidden(&self, ix: usize) -> bool {
        self.hidden_rows.get(ix).copied().unwrap_or(false)
    }

    /// How many branches are hidden, as the graph last said.
    pub fn hidden_count(&self) -> usize {
        self.hidden_local.len() + self.hidden_remote.len()
    }

    /// What the row under the filter box says while something is hidden: "1 branch hidden",
    /// "3 branches hidden"; `None` while nothing is.
    pub fn hidden_note(&self) -> Option<String> {
        crate::shell::branch_visibility::hidden_text(self.hidden_count())
    }

    /// Takes the flags of the rows again from the hidden set.
    fn flag_hidden_rows(&mut self) {
        let mut flags = std::mem::take(&mut self.hidden_rows);
        flags.clear();
        flags.extend(self.rows.iter().map(|row| {
            match row.kind {
                RowKind::Branch => row
                    .full_name
                    .as_ref()
                    .is_some_and(|name| self.hidden_local.contains(name)),
                RowKind::RemoteBranch => row
                    .full_name
                    .as_ref()
                    .is_some_and(|name| self.hidden_remote.contains(name)),
                // Nothing hidden (the usual case): no group is looked into, and nothing is built.
                RowKind::RemoteGroup => {
                    !self.hidden_remote.is_empty() && self.remote_all_hidden(&row.label)
                }
                _ => false,
            }
        }));
        self.hidden_rows = flags;
    }

    /// True when the remote `name` has branches and every one is hidden. Builds nothing.
    fn remote_all_hidden(&self, name: &str) -> bool {
        let Some(group) = self.model.remotes.iter().find(|group| group.name == name) else {
            return false;
        };
        let mut branches = group
            .tree
            .nodes()
            .iter()
            .filter_map(|node| match &node.kind {
                NodeKind::Ref(entry) => Some(&entry.full_name),
                NodeKind::Folder(_) => None,
            });
        let mut any = false;
        branches.all(|branch| {
            any = true;
            self.hidden_remote.contains(branch)
        }) && any
    }

    /// The branches of the remote `name`, from the model (a folded or filtered group has no rows
    /// of its own for them).
    fn remote_branches(&self, name: &str) -> Vec<GitRef> {
        let Some(group) = self.model.remotes.iter().find(|group| group.name == name) else {
            return Vec::new();
        };
        group
            .tree
            .nodes()
            .iter()
            .filter_map(|node| match &node.kind {
                NodeKind::Ref(entry) => Some(GitRef {
                    kind: RefKind::RemoteBranch,
                    name: entry.full_name.clone(),
                    target: entry.target,
                    is_checked_out: false,
                }),
                NodeKind::Folder(_) => None,
            })
            .collect()
    }

    /// The branch row `row` stands for, as the graph names it; `None` for rows that are no
    /// local or remote-tracking branch.
    pub(super) fn branch_of(row: &PanelRow) -> Option<GitRef> {
        let kind = match row.kind {
            RowKind::Branch => RefKind::LocalBranch,
            RowKind::RemoteBranch => RefKind::RemoteBranch,
            _ => return None,
        };
        Some(GitRef {
            kind,
            name: row.full_name.clone()?,
            target: row.target?,
            is_checked_out: row.is_checked_out,
        })
    }

    /// Whether row `ix` can carry an eye: a local or remote branch, or a remote with branches.
    pub(super) fn has_eye(&self, ix: usize) -> bool {
        self.rows.get(ix).is_some_and(|row| match row.kind {
            RowKind::Branch | RowKind::RemoteBranch => true,
            RowKind::RemoteGroup => row.count.unwrap_or(0) > 0,
            _ => false,
        })
    }

    /// The row under the pointer changed.
    pub(super) fn set_hover(&mut self, ix: usize, over: bool, cx: &mut Context<Self>) {
        let hover = if over {
            Some(ix)
        } else if self.hover == Some(ix) {
            None
        } else {
            return;
        };
        if self.hover != hover {
            self.hover = hover;
            cx.notify();
        }
    }

    /// The row the pointer is over.
    pub(super) fn hovered_row(&self) -> Option<usize> {
        self.hover
    }

    /// A right-click on the branch row `ix`: asks the window for the menu.
    pub(super) fn menu_requested(
        &mut self,
        ix: usize,
        position: gpui::Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) {
        if let Some(branch) = self.rows.get(ix).and_then(Self::branch_of) {
            cx.emit(crate::shell::branch_visibility::BranchMenuRequested { position, branch });
        }
    }

    /// A click on the eye of row `ix`: hide the branch, or show it when it is hidden; a remote's
    /// row does the same for all its branches.
    pub(super) fn eye_clicked(&mut self, ix: usize, cx: &mut Context<Self>) {
        use crate::shell::branch_visibility::BranchCommand;
        let Some(row) = self.rows.get(ix) else {
            return;
        };
        let hidden = self.row_hidden(ix);
        let command = match row.kind {
            RowKind::RemoteGroup => {
                let branches = self.remote_branches(&row.label);
                if branches.is_empty() {
                    return;
                }
                if hidden {
                    BranchCommand::ShowAllOf(branches)
                } else {
                    BranchCommand::HideAll(branches)
                }
            }
            _ => match Self::branch_of(row) {
                Some(branch) if hidden => BranchCommand::Show(branch),
                Some(branch) => BranchCommand::Hide(branch),
                None => return,
            },
        };
        cx.emit(command);
    }

    /// The rows as the list draws them.
    pub fn rows(&self) -> &[PanelRow] {
        &self.rows
    }

    /// The totals of the four sections.
    pub fn counts(&self) -> PanelCounts {
        self.model.counts()
    }

    /// The scroll position of the list (for tests).
    pub fn scroll_handle(&self) -> &UniformListScrollHandle {
        &self.scroll
    }

    /// The filter text.
    pub fn filter_text(&self) -> &str {
        &self.filter_text
    }

    /// The filter box.
    pub fn input(&self) -> Entity<FilterInput> {
        self.input.clone()
    }

    /// The ahead and behind steps started so far: the policy, and whether the panel had been
    /// drawn with the refs when it started.
    pub fn tracking_log(&self) -> &[(TrackingPolicy, bool)] {
        &self.tracking_log
    }

    /// What the ahead and behind step has come to for the model shown now.
    pub fn tracking_outcome(&self) -> TrackingOutcome {
        self.tracking_outcome
    }

    /// The result of the last ahead and behind step that was used (empty before one).
    pub fn tracking(&self) -> &Tracking {
        &self.tracking
    }

    /// How many times the model was built from refs. A change of refs builds it once; the
    /// opening of the repository builds it again only when the remote names change the groups.
    pub fn model_builds(&self) -> u32 {
        self.model_builds
    }

    /// How many times the panel was built for a frame since it was made: a frame that draws it
    /// from GPUI's cache does not count.
    pub fn renders(&self) -> u64 {
        self.renders
    }

    /// The commit marked as selected.
    pub fn selected_commit(&self) -> Option<ObjectId> {
        self.selected
    }

    /// Builds the model from `refs` and everything that depends on it.
    fn rebuild(&mut self, refs: &[GitRef], cx: &mut Context<Self>) {
        self.model_builds += 1;
        let mut model = PanelModel::build(refs, &self.remotes);
        model.set_stashes(self.stashes.clone());
        self.checked_out = refs
            .iter()
            .find(|r| r.kind == RefKind::LocalBranch && r.is_checked_out)
            .map(|r| r.name.clone());
        // While the remote names are unknown the remote groups may be wrong, and so may the
        // folder keys under them: forget nothing yet.
        if self.opened != Opened::Running {
            self.fold.retain_existing(&model);
        }
        self.model = model;
        self.filter = filter_model(&self.model, &self.filter_text);
        self.generation += 1;
        // A result is for one model: a new model waits for its own.
        self.tracking_outcome = TrackingOutcome::Waiting;
        self.tracking_due = matches!(self.opened, Opened::Done { ok: true });
        self.reflatten();
        cx.notify();
    }

    fn reflatten(&mut self) {
        self.rows_version += 1;
        flatten_into(
            &self.model,
            &self.fold,
            &self.filter,
            &self.tracking,
            &mut self.rows,
        );
        self.flag_hidden_rows();
        // The hover is the row's slot under the pointer, and the rows' ids are their indexes: a
        // pointer that has not moved is over the same slot, whatever row it holds now. Only a slot
        // that is gone is let go. (Clearing it would leave the eye gone until the pointer left
        // the slot and came back: the slot's own hover state does not change, so it is not told
        // again.)
        if self.hover.is_some_and(|ix| ix >= self.rows.len()) {
            self.hover = None;
        }
    }

    fn scroll_to_top(&self) {
        let base = self.scroll.0.borrow().base_handle.clone();
        base.set_offset(gpui::point(base.offset().x, gpui::px(0.)));
    }

    /// Opens the repository on a background thread and, when that is done, builds again with the
    /// remote names.
    fn start_opening(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        let backend = Arc::clone(&self.backend);
        let epoch = self.epoch;
        let wanted = Arc::clone(&self.wanted);
        let work = cx.background_spawn(async move { open_for(&*backend, &wanted, &folder) });
        self.open_task = Some(cx.spawn(async move |this, cx| {
            let remotes = work.await;
            this.update(cx, |this, cx| this.opened_with(epoch, remotes, cx))
                .ok();
        }));
    }

    fn opened_with(&mut self, epoch: u64, remotes: Option<Vec<String>>, cx: &mut Context<Self>) {
        if epoch != self.epoch {
            return;
        }
        self.opened = Opened::Done {
            ok: remotes.is_some(),
        };
        self.remotes = remotes.unwrap_or_default();
        if let Some(refs) = self.pending_refs.take() {
            if self.groups_are(&self.remotes) {
                self.finish_opening(cx);
            } else {
                self.rebuild(&refs, cx);
            }
        }
    }

    /// True when the model's remote groups are exactly `remotes`, so that building it again with
    /// them would give the same model (the first build grouped by the part before the first `/`,
    /// which is the whole name for a remote without a slash).
    fn groups_are(&self, remotes: &[String]) -> bool {
        self.model.remotes.len() == remotes.len()
            && remotes
                .iter()
                .all(|name| self.model.remotes.iter().any(|group| &group.name == name))
    }

    /// What a build does after the remote names are known, for a model that stays as it is.
    fn finish_opening(&mut self, cx: &mut Context<Self>) {
        self.fold.retain_existing(&self.model);
        self.tracking_due = matches!(self.opened, Opened::Done { ok: true });
        cx.notify();
    }

    /// Called by the frame that draws the panel: does what has to wait for a drawn frame. The work
    /// is deferred, so it runs after the frame has been presented; it needs no window, so it is
    /// deferred on the app (a deferral through the window can be skipped when the window is busy
    /// being drawn).
    pub(super) fn after_draw_work(&mut self, cx: &mut Context<Self>) {
        self.drawn_generation = self.generation;
        if let Some(graph) = self.refs_from.take() {
            let this = cx.weak_entity();
            cx.defer(move |cx| {
                let Some(graph) = graph.upgrade() else {
                    return;
                };
                let refs = graph.read(cx).refs().to_vec();
                this.update(cx, |this, cx| this.set_refs(&refs, cx)).ok();
            });
        }
        // The branches in view are read after the frame: the list is laid out after the panel is
        // built, so a build sees the size and the scroll position of the frame before it. A frame
        // that draws the panel from GPUI's cache does not build it, so it could not be told
        // again at all before the next change of the panel.
        if self.tracking_running() {
            let this = cx.weak_entity();
            cx.defer(move |cx| {
                this.update(cx, |this, _| this.tell_focus()).ok();
            });
        }
        if std::mem::take(&mut self.tracking_due) {
            let generation = self.generation;
            let this = cx.weak_entity();
            cx.defer(move |cx| {
                this.update(cx, |this, cx| {
                    if this.generation == generation {
                        this.start_tracking(cx);
                    }
                })
                .ok();
            });
        }
    }

    fn start_tracking(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = self.folder.clone() else {
            return;
        };
        // A step that fell back is not remembered: each refresh tries every count again, and
        // the counts the session already holds make each try go further.
        let policy = TrackingPolicy::DEFAULT;
        // The step counts the branches in view first: it hears them before it starts.
        self.focus_told = None;
        self.focus_names.clear();
        self.tell_focus_now(&folder);
        // The sink keeps the newest result only, and wakes the panel; a wake already waiting
        // covers any number of results (the channel holds at most one).
        let latest = Arc::new(Mutex::new(Latest::default()));
        let (wake, mut woken) = futures::channel::mpsc::channel::<()>(0);
        let guard = self.backend.start_tracking_as(
            &folder,
            self.checked_out.clone(),
            policy,
            self.tracking_origin,
            Box::new({
                let latest = Arc::clone(&latest);
                let wake = Mutex::new(wake);
                move |result| {
                    if let Ok(mut latest) = latest.lock() {
                        latest.put(result);
                    }
                    if let Ok(mut wake) = wake.lock() {
                        // Full: a wake is waiting already and will find this result.
                        let _ = wake.try_send(());
                    }
                }
            }),
        );
        self.tracking_log
            .push((policy, self.drawn_generation == self.generation));
        self.tracking_guard = guard;
        let generation = self.generation;
        self.tracking_task = Some(cx.spawn(async move |this, cx| {
            while woken.next().await.is_some() {
                let (newest, failed) = match latest.lock() {
                    Ok(mut latest) => latest.take(),
                    Err(_) => return,
                };
                if newest.is_none() && !failed {
                    continue;
                }
                let used = this.update(cx, |this, cx| {
                    this.tracking_arrived(generation, newest, failed, cx)
                });
                if used.is_err() {
                    return;
                }
            }
        }));
    }

    /// The newest result of the step started for `generation` (it holds every count known so
    /// far), and whether the step failed.
    fn tracking_arrived(
        &mut self,
        generation: u64,
        newest: Option<Tracking>,
        failed: bool,
        cx: &mut Context<Self>,
    ) {
        if generation != self.generation {
            return;
        }
        if let Some(tracking) = newest {
            if tracking.is_complete() {
                self.tracking_outcome = TrackingOutcome::Counted;
            }
            self.tracking = tracking;
            self.reflatten();
        }
        // A failed step leaves the counts that arrived: the panel is complete without the rest.
        if failed {
            self.tracking_outcome = TrackingOutcome::Failed;
        }
        cx.notify();
    }

    /// Whether a step is running that has not delivered its last result.
    fn tracking_running(&self) -> bool {
        self.tracking_guard.is_some() && self.tracking_outcome == TrackingOutcome::Waiting
    }

    /// Tells the running step which local branches are in view, when the rows in view changed
    /// since it was last told.
    fn tell_focus(&mut self) {
        if !self.tracking_running() {
            return;
        }
        if let Some(folder) = self.folder.clone() {
            self.tell_focus_now(&folder);
        }
    }

    fn tell_focus_now(&mut self, folder: &Path) {
        let range = self.rows_in_view();
        let now = (range.clone(), self.rows_version);
        if self.focus_told.as_ref() == Some(&now) {
            return;
        }
        self.focus_told = Some(now);
        let names: Vec<String> = self.rows[range]
            .iter()
            .filter(|row| row.kind == RowKind::Branch)
            .filter_map(|row| row.full_name.clone())
            .collect();
        if names != self.focus_names {
            self.focus_names.clone_from(&names);
            self.backend.focus_tracking(folder, names);
        }
    }

    /// The rows the list shows now, from its scroll position and height as last laid out.
    fn rows_in_view(&self) -> Range<usize> {
        let base = &self.scroll.0.borrow().base_handle;
        rows_in_view(
            base.offset().y.into(),
            base.max_offset().y.into(),
            base.bounds().size.height.into(),
            self.rows.len(),
        )
    }

    fn filter_changed(&mut self, cx: &mut Context<Self>) {
        let text = self.input.read(cx).text().to_string();
        if text == self.filter_text {
            return;
        }
        self.filter_text = text;
        // What was opened or closed during the old filter does not carry over.
        self.fold.clear_filter();
        self.filter = filter_model(&self.model, &self.filter_text);
        self.reflatten();
        self.scroll_to_top();
        cx.notify();
    }

    /// A click on row `ix`: a section, remote group or folder folds or opens; a branch, tag,
    /// stash or the detached HEAD says which commit to show. A second click of a double-click
    /// does nothing more.
    pub(super) fn row_clicked(&mut self, ix: usize, event: &ClickEvent, cx: &mut Context<Self>) {
        if event.click_count() > 1 {
            return;
        }
        let Some(row) = self.rows.get(ix) else {
            return;
        };
        // A hidden branch is not in the graph: its row jumps nowhere and asks nothing.
        if self.row_hidden(ix) && Self::branch_of(row).is_some() {
            return;
        }
        if let (Some(key), Some(open)) = (row.fold.clone(), row.open) {
            self.toggle(key, open, cx);
        } else if matches!(
            row.kind,
            RowKind::Branch
                | RowKind::RemoteBranch
                | RowKind::Tag
                | RowKind::Stash
                | RowKind::DetachedHead
        ) {
            if let Some(target) = row.target {
                cx.emit(PanelEvent::Jump(target));
            }
        }
    }

    fn toggle(&mut self, key: FoldKey, open_now: bool, cx: &mut Context<Self>) {
        self.fold.toggle(key, open_now, self.filter.is_active());
        self.reflatten();
        cx.notify();
    }
}

/// The rows shown by a list of `len` rows of [`ROW_H`](super::draw::ROW_H) scrolled to `offset`
/// (zero or below, clamped to `-max_offset..=0`) in a viewport of `height`. Before the list was
/// laid out (`height` zero), the first 40 rows.
fn rows_in_view(offset: f32, max_offset: f32, height: f32, len: usize) -> Range<usize> {
    const BEFORE_LAYOUT: usize = 40;
    let row = super::draw::ROW_H;
    if height <= 0. || !height.is_finite() || !offset.is_finite() {
        return 0..len.min(BEFORE_LAYOUT);
    }
    let top = (-offset).clamp(0., max_offset.max(0.));
    let first = ((top / row).floor() as usize).min(len);
    let last = (((top + height) / row).ceil() as usize).min(len);
    first..last
}

/// What a step's sink leaves for the panel: its newest result and whether it failed. Each result
/// holds every count known so far, so an older one is of no use once a newer one is in.
#[derive(Default)]
struct Latest {
    newest: Option<Tracking>,
    failed: bool,
}

impl Latest {
    /// Keeps `result`; a result kept before is dropped.
    fn put(&mut self, result: Result<Tracking>) {
        match result {
            Ok(tracking) => self.newest = Some(tracking),
            Err(_) => self.failed = true,
        }
    }

    /// The newest result and whether the step failed, leaving nothing behind.
    fn take(&mut self) -> (Option<Tracking>, bool) {
        (self.newest.take(), std::mem::take(&mut self.failed))
    }

    /// How many results are held (tests).
    #[cfg(test)]
    fn held(&self) -> usize {
        usize::from(self.newest.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// However fast the batches arrive, the panel holds one result: the newest.
    #[test]
    fn the_sink_holds_only_the_newest_result() {
        let mut latest = Latest::default();
        for n in 0..100u32 {
            let states = [(
                format!("b{n}"),
                gitmedussa_core::panel::UpstreamState::NotCounted,
            )];
            latest.put(Ok(Tracking::from_states(
                gitmedussa_core::panel::TrackingMode::All,
                states.into_iter().collect(),
                false,
            )));
            assert!(latest.held() <= 1, "{} held", latest.held());
        }
        latest.put(Err(gitmedussa_core::Error::GitIo {
            command: "git for-each-ref".to_string(),
            detail: "fatal".to_string(),
        }));
        let (newest, failed) = latest.take();
        assert!(newest.unwrap().state("b99").is_some());
        assert!(failed);
        assert_eq!(latest.held(), 0);
        assert_eq!(latest.take().0, None);
    }

    #[test]
    fn the_rows_in_view_follow_the_offset_and_the_height() {
        // 10 rows of 28 in a viewport of 100: rows 0..4 at the top.
        assert_eq!(rows_in_view(0., 180., 100., 10), 0..4);
        // Scrolled by two and a half rows.
        assert_eq!(rows_in_view(-70., 180., 100., 10), 2..7);
        // Past the end: clamped to the last offset the list allows.
        assert_eq!(rows_in_view(-1000., 180., 100., 10), 6..10);
        // A positive offset is the top.
        assert_eq!(rows_in_view(15., 180., 100., 10), 0..4);
        // Not laid out yet: the first rows.
        assert_eq!(rows_in_view(0., 0., 0., 100), 0..40);
        assert_eq!(rows_in_view(0., 0., 0., 3), 0..3);
        assert_eq!(rows_in_view(-70., 0., 100., 0), 0..0);
    }
    use crate::shell::left_panel::backend::TrackingSink;

    /// Records which folders were opened and closed.
    #[derive(Default)]
    struct Recorder {
        closed: Mutex<Vec<PathBuf>>,
    }

    impl PanelBackend for Recorder {
        fn open(&self, _folder: &Path) -> Option<Vec<String>> {
            Some(vec!["origin".to_string()])
        }

        fn start_tracking(
            &self,
            _: &Path,
            _: Option<String>,
            _: TrackingPolicy,
            _: TrackingSink,
        ) -> Option<Box<dyn Any>> {
            None
        }

        fn close(&self, folder: &Path) {
            self.closed.lock().unwrap().push(folder.to_path_buf());
        }
    }

    #[test]
    fn an_opening_that_ends_after_the_panel_moved_on_is_closed_again() {
        let backend = Recorder::default();
        let wanted = Mutex::new(Some(PathBuf::from("/work/two")));
        let remotes = open_for(&backend, &wanted, Path::new("/work/one"));
        assert_eq!(remotes, Some(vec!["origin".to_string()]));
        assert_eq!(
            *backend.closed.lock().unwrap(),
            [PathBuf::from("/work/one")]
        );
    }

    #[test]
    fn an_opening_for_the_repository_still_shown_is_kept() {
        let backend = Recorder::default();
        let wanted = Mutex::new(Some(PathBuf::from("/work/one")));
        open_for(&backend, &wanted, Path::new("/work/one"));
        assert!(backend.closed.lock().unwrap().is_empty());
    }

    #[test]
    fn an_opening_after_the_repository_was_closed_is_closed_again() {
        let backend = Recorder::default();
        let wanted = Mutex::new(None);
        open_for(&backend, &wanted, Path::new("/work/one"));
        assert_eq!(backend.closed.lock().unwrap().len(), 1);
    }
}
