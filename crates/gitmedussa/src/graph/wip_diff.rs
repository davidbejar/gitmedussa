//! The diff of one working-tree file in the centre of the window: what the uncommitted-changes
//! panel's [`FileChosen`] starts. The diff is read in the background through the work-tree port
//! ([`work_tree_diff`](gitmedussa_core::work_tree_diff)) and shown by the same diff view as a
//! commit's file; a file that needs a program the repository names shows a quiet "not available"
//! line instead.
//!
//! The state lives in the repository's [`WorkTreeScope`]: at most one [`OpenWipFile`], present
//! exactly while its diff view is shown in the centre. Its load is a foreground task that awaits
//! the background read: a newer request, a close or a new repository replaces the task, which
//! cancels it, so a stale answer is never applied.

use super::file_diff::{free_in_background, hold_large_text};
use super::wiring::WorkTreeScope;
use crate::diff::{
    status_of, work_tree_document, DiffDocument, DiffEvent, DiffHeader, DiffView, Md5State,
};
use crate::main_window::MainView;
use crate::shell::uncommitted::{FileChosen, List};
use gitmedussa_core::WorkTreeFileRequest;
use gpui::{AppContext, Context, Entity, Subscription, Task, Window};

/// The working-tree file whose diff is shown.
pub(crate) struct OpenWipFile {
    /// The list it is in and its path: what identifies it across refreshes.
    pub(crate) list: List,
    pub(crate) path: Box<[u8]>,
    /// The request as it was last sent (with the whitespace choice and "Load anyway").
    pub(crate) request: WorkTreeFileRequest,
    /// How it changed, as the header says.
    status: gitmedussa_core::ChangeStatus,
    /// The header of every document of this file.
    header: DiffHeader,
    /// The diff view in the centre.
    pub(crate) view: Entity<DiffView>,
    /// The load in flight; replacing it cancels the load before.
    task: Option<Task<()>>,
    /// What the view's controls ask: kept as long as the view is.
    _events: Subscription,
}

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// The user chose a file in the panel: its diff opens in the centre, loading. The file that is
/// shown already is not loaded again.
pub(super) fn open(
    main: &mut MainView,
    chosen: &FileChosen,
    window: &mut Window,
    cx: &mut Context<MainView>,
) {
    let choices = main.diff_choices();
    let path: Box<[u8]> = chosen.request.path.clone();
    {
        let Some(work_tree) = main.scope_mut().and_then(|scope| scope.work_tree_mut()) else {
            return;
        };
        if let Some(open) = &work_tree.file {
            if open.list == chosen.list && open.path == path {
                return;
            }
        }
    }
    // A commit's file is closed: one diff at a time.
    super::file_diff::release_commit_file(main, cx);
    let mut request = chosen.request.clone();
    request.ignore_whitespace = choices.get().ignore_whitespace;
    let mut header = DiffHeader::new(lossy(&path), status_of(chosen.status));
    if let Some(old) = &chosen.old_path {
        header = header.with_old_path(lossy(old));
    }
    let Some(work_tree) = main.scope_mut().and_then(|scope| scope.work_tree_mut()) else {
        return;
    };
    let (view, events, new_view) = match work_tree.file.take() {
        Some(open) => (open.view, open._events, false),
        None => {
            let view = cx.new(|cx| DiffView::new(choices, cx));
            let events = cx.subscribe_in(&view, window, |main, _, event: &DiffEvent, _, cx| {
                on_diff_event(main, event, cx)
            });
            (view, events, true)
        }
    };
    let held = hold_large_text(&view, cx);
    view.update(cx, |view, cx| {
        view.set_document(DiffDocument::loading(header.clone()), cx)
    });
    free_in_background(held, cx);
    work_tree.file = Some(OpenWipFile {
        list: chosen.list,
        path,
        request,
        status: chosen.status,
        header,
        view: view.clone(),
        task: None,
        _events: events,
    });
    load(main, cx);
    if new_view {
        main.set_diff(view, window, cx);
    }
}

/// Starts reading the diff of the open file, as its request now stands.
fn load(main: &mut MainView, cx: &mut Context<MainView>) {
    let Some(work_tree) = main.scope_mut().and_then(|scope| scope.work_tree_mut()) else {
        return;
    };
    let WorkTreeScope { port, file, .. } = work_tree;
    let Some(open) = file else {
        return;
    };
    let (port, request) = (port.clone(), open.request.clone());
    open.task = Some(cx.spawn(async move |main, cx| {
        let diff = cx
            .background_executor()
            .spawn(async move { port.diff(&request) })
            .await;
        main.update(cx, |main, cx| apply(main, diff, cx)).ok();
    }));
}

/// The answer arrived: it becomes the view's document.
fn apply(main: &mut MainView, diff: gitmedussa_core::WorkTreeDiff, cx: &mut Context<MainView>) {
    // Red stub: the answer is not applied yet.
    if std::env::var_os("GITMEDUSSA_RED_STUB_UNSET").is_none() {
        return;
    }
    let Some(open) = main
        .scope_mut()
        .and_then(|scope| scope.work_tree_mut())
        .and_then(|work_tree| work_tree.file.as_mut())
    else {
        return;
    };
    open.task = None;
    let document = work_tree_document(open.header.clone(), &open.request, open.status, diff);
    let held = hold_large_text(&open.view, cx);
    open.view
        .update(cx, |view, cx| view.set_document(document, cx));
    free_in_background(held, cx);
}

/// What the diff view's controls ask: "Load anyway" and "Ignore whitespace" read the diff again
/// with the flag. There is no object reader for the MD5 of a working file, so it says so.
fn on_diff_event(main: &mut MainView, event: &DiffEvent, cx: &mut Context<MainView>) {
    let Some(open) = main
        .scope_mut()
        .and_then(|scope| scope.work_tree_mut())
        .and_then(|work_tree| work_tree.file.as_mut())
    else {
        return;
    };
    match event {
        DiffEvent::LoadAnyway => open.request.force = true,
        DiffEvent::IgnoreWhitespaceChanged(on) => open.request.ignore_whitespace = *on,
        DiffEvent::ComputeMd5(side) => {
            let side = *side;
            open.view.update(cx, |view, cx| {
                view.set_md5(
                    side,
                    Md5State::Failed("The MD5 of an uncommitted file is not available.".into()),
                    cx,
                )
            });
            return;
        }
        DiffEvent::ModeChanged(_)
        | DiffEvent::WordDiffChanged(_)
        | DiffEvent::WholeFileChanged(_)
        | DiffEvent::CloseRequested => return,
    }
    // The view shows the file loading, keeping the reading position for when the lines come back.
    let loading = DiffDocument::loading(open.header.clone());
    let held = hold_large_text(&open.view, cx);
    open.view
        .update(cx, |view, cx| view.set_document(loading, cx));
    free_in_background(held, cx);
    load(main, cx);
}

/// The status changed: the open file stays open, read again, when it is still in the same list;
/// otherwise the diff closes.
pub(super) fn status_changed(main: &mut MainView, window: &mut Window, cx: &mut Context<MainView>) {
    let panel = main.uncommitted();
    let Some(open) = main
        .scope_mut()
        .and_then(|scope| scope.work_tree_mut())
        .and_then(|work_tree| work_tree.file.as_mut())
    else {
        return;
    };
    let found = panel.read(cx).find_file(open.list, &open.path);
    match found {
        Some(found) => {
            let (ignore, force) = (open.request.ignore_whitespace, open.request.force);
            open.request = found.request;
            open.request.ignore_whitespace = ignore;
            open.request.force = force;
            open.status = found.status;
            load(main, cx);
        }
        None => main.clear_diff(window, cx),
    }
}

/// The diff in the centre was closed: its view is emptied (a large text freed off the UI thread)
/// and the panel no longer marks the file.
pub(super) fn closed(open: OpenWipFile, cx: &mut gpui::App) {
    let held = hold_large_text(&open.view, cx);
    let loading = DiffDocument::loading(open.header.clone());
    open.view
        .update(cx, |view, cx| view.set_document(loading, cx));
    free_in_background(held, cx);
}
