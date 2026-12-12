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
    status_of, work_tree_document, DiffBody, DiffDocument, DiffEvent, DiffHeader, DiffView,
    Md5State,
};
use crate::main_window::MainView;
use crate::page::PageId;
use crate::shell::uncommitted::{FileChosen, List};
use gitmedussa_core::{RunOrigin, WorkTreeFileRequest};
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
    /// For a rename, where it came from.
    old_path: Option<Box<[u8]>>,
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

/// The header of the diff of the file at `path`.
fn header_of(
    path: &[u8],
    status: gitmedussa_core::ChangeStatus,
    old_path: &Option<Box<[u8]>>,
) -> DiffHeader {
    let header = DiffHeader::new(lossy(path), status_of(status));
    match old_path {
        Some(old) => header.with_old_path(lossy(old)),
        None => header,
    }
}

/// The user chose a file in the panel: its diff opens in the centre, loading. The file that is
/// shown already is not loaded again.
pub(super) fn open(
    main: &mut MainView,
    id: PageId,
    chosen: &FileChosen,
    window: &mut Window,
    cx: &mut Context<MainView>,
) {
    let choices = main.diff_choices();
    let path: Box<[u8]> = chosen.request.path.clone();
    {
        let Some(work_tree) = main.scope_mut(id).and_then(|scope| scope.work_tree_mut()) else {
            return;
        };
        if let Some(open) = &work_tree.file {
            if open.list == chosen.list && open.path == path {
                return;
            }
        }
    }
    // A commit's file is closed: one diff at a time.
    super::file_diff::release_commit_file(main, id, cx);
    let mut request = chosen.request.clone();
    request.ignore_whitespace = choices.get().ignore_whitespace;
    let header = header_of(&path, chosen.status, &chosen.old_path);
    let Some(work_tree) = main.scope_mut(id).and_then(|scope| scope.work_tree_mut()) else {
        return;
    };
    let (view, events, new_view) = match work_tree.file.take() {
        Some(open) => (open.view, open._events, false),
        None => {
            let view = cx.new(|cx| DiffView::new(choices, cx));
            let events =
                cx.subscribe_in(&view, window, move |main, _, event: &DiffEvent, _, cx| {
                    on_diff_event(main, id, event, cx)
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
        old_path: chosen.old_path.clone(),
        header,
        view: view.clone(),
        task: None,
        _events: events,
    });
    load(main, id, RunOrigin::User, cx);
    // An uncommitted file shows its history from HEAD, where it has one.
    sync_history_button(main, id, cx);
    if new_view {
        main.show_page_diff(id, view, window, cx);
    }
}

/// Starts reading the diff of the open file, as its request now stands, with Git's runs started
/// by `origin`.
fn load(main: &mut MainView, id: PageId, origin: RunOrigin, cx: &mut Context<MainView>) {
    let Some(work_tree) = main.scope_mut(id).and_then(|scope| scope.work_tree_mut()) else {
        return;
    };
    let WorkTreeScope { port, file, .. } = work_tree;
    let Some(open) = file else {
        return;
    };
    let (port, request) = (port.clone(), open.request.clone());
    let (header, status) = (open.header.clone(), open.status);
    // The texts are shared, so this copy is cheap; the comparison runs with the read.
    let shown = open.view.read(cx).document().cloned();
    open.task = Some(cx.spawn(async move |main, cx| {
        let document = cx
            .background_executor()
            .spawn(async move {
                let diff = port.diff(&request, origin);
                let document = work_tree_document(header, &request, status, diff);
                // A read that finds exactly what is shown leaves the document, and so the
                // reading position, as it is: a refresh on every file change does not rebuild it.
                let same = shown.is_some_and(|shown| same_document(&shown, &document));
                (!same).then_some(document)
            })
            .await;
        main.update(cx, |main, cx| apply(main, id, document, cx))
            .ok();
    }));
}

/// The answer arrived: it becomes the view's document, unless it is what is shown (`None`).
fn apply(
    main: &mut MainView,
    id: PageId,
    document: Option<DiffDocument>,
    cx: &mut Context<MainView>,
) {
    let Some(open) = main
        .scope_mut(id)
        .and_then(|scope| scope.work_tree_mut())
        .and_then(|work_tree| work_tree.file.as_mut())
    else {
        return;
    };
    open.task = None;
    let Some(document) = document else {
        return;
    };
    let held = hold_large_text(&open.view, cx);
    open.view
        .update(cx, |view, cx| view.set_document(document, cx));
    free_in_background(held, cx);
}

/// Whether `new` shows exactly what `shown` shows: the same header, and the same two texts read
/// with the same options (the lengths are compared first, then the bytes), or the same line of
/// "not available". Any other kind of body is always replaced. Runs on the background thread
/// with the read, never on the UI thread.
pub(crate) fn same_document(shown: &DiffDocument, new: &DiffDocument) -> bool {
    if shown.header != new.header {
        return false;
    }
    match (&shown.body, &new.body) {
        (DiffBody::Text(a), DiffBody::Text(b)) => {
            a.options() == b.options() && a.old() == b.old() && a.new_bytes() == b.new_bytes()
        }
        (DiffBody::Unavailable(a), DiffBody::Unavailable(b)) => a == b,
        _ => false,
    }
}

/// What the diff view's controls ask: "Load anyway" and "Ignore whitespace" read the diff again
/// with the flag. There is no object reader for the MD5 of a working file, so it says so.
fn on_diff_event(main: &mut MainView, id: PageId, event: &DiffEvent, cx: &mut Context<MainView>) {
    let Some(open) = main
        .scope_mut(id)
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
        | DiffEvent::CloseRequested
        | DiffEvent::HistoryRequested => return,
    }
    // The view shows the file loading, keeping the reading position for when the lines come back.
    let loading = DiffDocument::loading(open.header.clone());
    let held = hold_large_text(&open.view, cx);
    open.view
        .update(cx, |view, cx| view.set_document(loading, cx));
    free_in_background(held, cx);
    load(main, id, RunOrigin::User, cx);
}

/// What decides whether the diff shown still tells the truth after a refresh.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Seen {
    list: List,
    request: WorkTreeFileRequest,
    status: gitmedussa_core::ChangeStatus,
    old_path: Option<Box<[u8]>>,
}

/// Whether the diff shown can stay as it is: only for a staged file, whose request (both blob
/// ids, both modes, the flags) says what both sides are, and only when nothing the header shows
/// changed either.
///
fn can_keep(was: &Seen, now: &Seen) -> bool {
    was.list == List::Staged && was == now
}

/// The status changed: the open file stays open while it is listed, in the list it was opened
/// from, or in the list it moved to (it is then shown with that list's diff). Its diff is read
/// again, except for a staged file whose ids, status and flags are the same: those ids say what
/// both sides are. A working file's side is read again each time, because nothing in its request
/// says whether the file on disk changed. When the file is gone the diff closes. The read runs as
/// the status read's (`origin`).
pub(super) fn status_changed(
    main: &mut MainView,
    id: PageId,
    origin: RunOrigin,
    window: &mut Window,
    cx: &mut Context<MainView>,
) {
    let Some(panel) = main.panels(id).map(|panels| panels.uncommitted) else {
        return;
    };
    let Some(open) = main
        .scope_mut(id)
        .and_then(|scope| scope.work_tree_mut())
        .and_then(|work_tree| work_tree.file.as_mut())
    else {
        return;
    };
    let found = panel.read(cx).locate_file(open.list, &open.path);
    let Some((list, found)) = found else {
        main.clear_page_diff(id, window, cx);
        return;
    };
    let mut request = found.request;
    request.ignore_whitespace = open.request.ignore_whitespace;
    request.force = open.request.force;
    let unchanged = can_keep(
        &Seen {
            list: open.list,
            request: open.request.clone(),
            status: open.status,
            old_path: open.old_path.clone(),
        },
        &Seen {
            list,
            request: request.clone(),
            status: found.status,
            old_path: found.old_path.clone(),
        },
    );
    open.list = list;
    open.request = request;
    open.status = found.status;
    open.old_path = found.old_path;
    open.header = header_of(&open.path, open.status, &open.old_path);
    if !unchanged {
        load(main, id, origin, cx);
    }
    // The file may have moved to another list, or become a rename.
    sync_history_button(main, id, cx);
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

/// The path to ask the history of the working file shown for, as the panel's rows ask it (see
/// `UncommittedPanel::history_path_of`); `None` when no working file is shown or it has no
/// history.
pub(crate) fn working_file_history_path(
    main: &mut MainView,
    id: PageId,
    cx: &Context<MainView>,
) -> Option<Vec<u8>> {
    let panel = main.panels(id)?.uncommitted;
    let open = main
        .scope_mut(id)
        .and_then(|scope| scope.work_tree_mut())
        .and_then(|work_tree| work_tree.file.as_ref())?;
    let path = panel.read(cx).history_path_of(open.list, &open.path)?;
    Some(path.to_vec())
}

/// Shows the History button of the working file's diff only where it can work: the file has a
/// history at `HEAD` and `HEAD` is known.
pub(crate) fn sync_history_button(main: &mut MainView, id: PageId, cx: &mut Context<MainView>) {
    let head_known = main.head_of_page(id, cx).is_some();
    let on = head_known && working_file_history_path(main, id, cx).is_some();
    let Some(open) = main
        .scope_mut(id)
        .and_then(|scope| scope.work_tree_mut())
        .and_then(|work_tree| work_tree.file.as_ref())
    else {
        return;
    };
    open.view
        .update(cx, |view, cx| view.set_history_button(on, cx));
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitmedussa_core::ChangeStatus;

    fn staged() -> Seen {
        Seen {
            list: List::Staged,
            request: WorkTreeFileRequest::untracked(b"a.txt"),
            status: ChangeStatus::Modified,
            old_path: None,
        }
    }

    fn text_doc(path: &str, old: &str, new: &str, ignore_whitespace: bool) -> DiffDocument {
        let options = gitmedussa_core::DiffOptions {
            ignore_whitespace,
            ..Default::default()
        };
        let text = crate::diff::TextDiff::compute(
            Some(old.as_bytes().to_vec()),
            Some(new.as_bytes().to_vec()),
            options,
        )
        .unwrap();
        DiffDocument::text(
            header_of(path.as_bytes(), ChangeStatus::Modified, &None),
            text,
        )
    }

    fn unavailable(line: &'static str) -> DiffDocument {
        DiffDocument::new(
            header_of(b"a.txt", ChangeStatus::Modified, &None),
            DiffBody::Unavailable(line.into()),
        )
    }

    #[test]
    fn the_same_texts_with_the_same_options_and_header_are_the_same_document() {
        let shown = text_doc("a.txt", "one\n", "two\n", false);
        assert!(same_document(
            &shown,
            &text_doc("a.txt", "one\n", "two\n", false)
        ));
    }

    #[test]
    fn another_header_is_another_document() {
        let shown = text_doc("a.txt", "one\n", "two\n", false);
        assert!(!same_document(
            &shown,
            &text_doc("b.txt", "one\n", "two\n", false)
        ));
    }

    #[test]
    fn other_options_make_another_document() {
        let shown = text_doc("a.txt", "one\n", "two\n", false);
        assert!(!same_document(
            &shown,
            &text_doc("a.txt", "one\n", "two\n", true)
        ));
    }

    #[test]
    fn another_old_side_or_new_side_is_another_document() {
        let shown = text_doc("a.txt", "one\n", "two\n", false);
        assert!(!same_document(
            &shown,
            &text_doc("a.txt", "uno\n", "two\n", false)
        ));
        assert!(!same_document(
            &shown,
            &text_doc("a.txt", "one\n", "dos\n", false)
        ));
    }

    #[test]
    fn unavailable_lines_are_the_same_only_when_equal() {
        let shown = unavailable("Uses a filter.");
        assert!(same_document(&shown, &unavailable("Uses a filter.")));
        assert!(!same_document(&shown, &unavailable("Not on disk.")));
        let text = text_doc("a.txt", "one\n", "two\n", false);
        assert!(!same_document(&shown, &text));
        assert!(!same_document(&text, &shown));
    }

    #[test]
    fn an_unchanged_staged_file_keeps_its_diff() {
        assert!(can_keep(&staged(), &staged()));
    }

    #[test]
    fn a_working_file_is_always_read_again() {
        for list in [List::Unstaged, List::Untracked] {
            let seen = Seen { list, ..staged() };
            assert!(!can_keep(&seen, &seen), "{list:?}");
        }
    }

    #[test]
    fn a_change_of_list_ids_flags_status_or_old_path_reads_it_again() {
        let was = staged();
        let mut now = staged();
        now.list = List::Unstaged;
        assert!(!can_keep(&was, &now), "list");
        let mut now = staged();
        now.request.force = true;
        assert!(!can_keep(&was, &now), "flags");
        let mut now = staged();
        now.request.new_mode = 0o100755;
        assert!(!can_keep(&was, &now), "mode");
        let mut now = staged();
        now.status = ChangeStatus::Renamed;
        assert!(!can_keep(&was, &now), "status");
        let mut now = staged();
        now.old_path = Some(b"b.txt".to_vec().into());
        assert!(!can_keep(&was, &now), "old path");
    }
}
