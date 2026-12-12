//! The diff of one changed file in the centre of the window: what the commit details panel's
//! [`FileSelected`] starts, how the worker's file replies become the diff view's documents, and
//! what the diff view's controls ask of the worker.
//!
//! The state lives in the repository's [`DetailsScope`]: at most one [`OpenFile`], present exactly
//! while its diff view is shown in the centre. Everything runs on the UI thread and does only
//! constant work there: a reply is moved into a document (no copy of the contents, see
//! [`document_for`]), and the view builds large layouts in the background by itself.

use super::wip_diff;
use super::wiring::DetailsScope;
use crate::diff::{
    document_for, header_for, md5_not_queued, md5_state, DiffBody, DiffDocument, DiffEvent,
    DiffHeader, DiffView, Md5State, Side, TextDiff, FOREGROUND_BUILD_LINES,
};
use crate::main_window::MainView;
use crate::page::PageId;
use crate::shell::commit_details::model::Files;
use crate::shell::commit_details::FileSelected;
use gitmedussa_core::diff::FileDiff;
use gitmedussa_core::{DiffOutcome, FileEvent, FileReply, FileRequest, Generation, ObjectId};
use gpui::{App, AppContext, Context, Entity, Subscription, Window};

/// The file whose diff is shown.
pub(crate) struct OpenFile {
    /// The commit and the index of the file in its changed-file list.
    pub(crate) commit: ObjectId,
    pub(crate) index: usize,
    /// The request as it was last sent (with the whitespace choice and "Load anyway").
    pub(crate) request: FileRequest,
    /// The header of every document of this file.
    pub(crate) header: DiffHeader,
    /// The generation of the last request: only its reply is taken.
    pub(crate) generation: Generation,
    /// The diff view in the centre.
    pub(crate) view: Entity<DiffView>,
    /// Another commit was selected while the diff was open: the view waits, loading, for that
    /// commit's file list, to open the same path in it (see [`follow`]).
    pub(crate) following: bool,
    /// The file is one of a stash (see [`super::stash_diff`]): another selection closes it
    /// instead of making it follow.
    pub(crate) stash: bool,
    /// What the view's controls ask: kept as long as the view is.
    _events: Subscription,
}

/// The user clicked a file in the panel: its diff opens in the centre, loading, and the worker is
/// asked for it. The file that is shown already is not loaded again.
pub(super) fn open_file(
    main: &mut MainView,
    id: PageId,
    event: &FileSelected,
    window: &mut Window,
    cx: &mut Context<MainView>,
) {
    release_wip_file(main, id, cx);
    if is_shown(main, id, event.commit, event.index) {
        return;
    }
    let Some(details) = main.scope_mut(id).and_then(|scope| scope.details_mut()) else {
        return;
    };
    let Some(request) = request_for(details, event, cx) else {
        return;
    };
    let header = header_for(&event.path, event.old_path.as_deref(), event.status);
    open_request(
        main,
        id,
        event.commit,
        event.index,
        request,
        header,
        window,
        cx,
    );
    // A commit's file can show its history, from this commit.
    set_history_button(main, id, true, cx);
}

/// Turns the History button of the open commit file's diff view on or off.
pub(super) fn set_history_button(
    main: &mut MainView,
    id: PageId,
    on: bool,
    cx: &mut Context<MainView>,
) {
    let view = main
        .scope_mut(id)
        .and_then(|scope| scope.details_mut())
        .and_then(|details| details.file.as_ref())
        .map(|open| open.view.clone());
    if let Some(view) = view {
        view.update(cx, |view, cx| view.set_history_button(on, cx));
    }
}

/// A working file's diff gives way: one diff at a time.
pub(super) fn release_wip_file(main: &mut MainView, id: PageId, cx: &mut Context<MainView>) {
    let wip = main
        .scope_mut(id)
        .and_then(|scope| scope.work_tree_mut())
        .and_then(|work_tree| work_tree.file.take());
    if let Some(open) = wip {
        wip_diff::closed(open, cx);
        if let Some(panels) = main.panels(id) {
            panels
                .uncommitted
                .update(cx, |panel, cx| panel.clear_selection(cx));
        }
    }
}

/// Whether the diff of entry `index` of `commit`'s list is the one shown (and not waiting for
/// another commit's list).
pub(super) fn is_shown(main: &mut MainView, id: PageId, commit: ObjectId, index: usize) -> bool {
    let shown_view = main.page(id).and_then(|page| page.diff_view());
    let Some(open) = main
        .scope_mut(id)
        .and_then(|scope| scope.details_mut())
        .and_then(|details| details.file.as_ref())
    else {
        return false;
    };
    let shown = shown_view
        .as_ref()
        .is_some_and(|view| view.entity_id() == open.view.entity_id());
    shown && !open.following && open.commit == commit && open.index == index
}

/// Opens the diff of `request` in the centre, loading, and asks the worker for it. `commit` and
/// `index` say which file of which list it is (what [`is_shown`] compares). Used for a file of a
/// commit, and for a file of a stash (see [`super::stash_diff`]).
#[allow(clippy::too_many_arguments)]
pub(super) fn open_request(
    main: &mut MainView,
    id: PageId,
    commit: ObjectId,
    index: usize,
    mut request: FileRequest,
    header: DiffHeader,
    window: &mut Window,
    cx: &mut Context<MainView>,
) {
    let choices = main.diff_choices();
    let Some(details) = main.scope_mut(id).and_then(|scope| scope.details_mut()) else {
        return;
    };
    request.ignore_whitespace = choices.get().ignore_whitespace;
    let (view, events, new_view) = match details.file.take() {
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
    let generation = details.worker.request_file(request.clone());
    details.file = Some(OpenFile {
        commit,
        index,
        request,
        header,
        generation,
        view: view.clone(),
        following: false,
        stash: false,
        _events: events,
    });
    if new_view {
        main.show_page_diff(id, view, window, cx);
    }
}

/// Closes the diff of a commit's file, if one is open, without closing the view: the worker lets
/// go of the file and the panel no longer marks it. A working file's diff takes the view over.
pub(super) fn release_commit_file(main: &mut MainView, id: PageId, cx: &mut Context<MainView>) {
    let Some(details) = main.scope_mut(id).and_then(|scope| scope.details_mut()) else {
        return;
    };
    if let Some(open) = details.file.take() {
        empty_view(&open, cx);
        details.worker.release_file();
        details
            .panel
            .update(cx, |panel, cx| panel.clear_file_mark(cx));
        if let Some(panels) = main.panels(id) {
            panels
                .stash
                .update(cx, |panel, cx| panel.clear_selection(cx));
        }
    }
}

/// Another commit was selected while a diff is open (the one-column graph beside it): the diff
/// stays, loading and empty, and waits for the new commit's file list ([`files_arrived`]). False
/// when no diff is open (the caller closes it as before).
pub(super) fn follow(main: &mut MainView, id: PageId, cx: &mut Context<MainView>) -> bool {
    let Some(open) = main
        .scope_mut(id)
        .and_then(|scope| scope.details_mut())
        .and_then(|details| details.file.as_mut())
        .filter(|open| !open.stash)
    else {
        return false;
    };
    open.following = true;
    empty_view(open, cx);
    true
}

/// Makes `generation`, the worker's generation of the new commit's request, the one the open file
/// belongs to: no file reply of the old commit carries it, so a late one is dropped. Does nothing
/// when the diff is not following.
pub(super) fn park(main: &mut MainView, id: PageId, generation: Generation) {
    let open = main
        .scope_mut(id)
        .and_then(|scope| scope.details_mut())
        .and_then(|details| details.file.as_mut())
        .filter(|open| open.following);
    if let Some(open) = open {
        open.generation = generation;
    }
}

/// The file list of the commit now shown has arrived. When the diff waits for it: the file of the
/// same path is opened, or, with no such file or no list, the diff closes. It happens once for a
/// commit: the line counts that follow the list do not come here. The diff keeps waiting until
/// `open_file` replaces the open file, so the file that was shown before is not taken for it.
pub(super) fn files_arrived(
    main: &mut MainView,
    id: PageId,
    window: &mut Window,
    cx: &mut Context<MainView>,
) {
    let target = {
        let Some(details) = main.scope_mut(id).and_then(|scope| scope.details_mut()) else {
            return;
        };
        let Some(open) = details.file.as_mut().filter(|open| open.following) else {
            return;
        };
        let found = match details.panel.read(cx).shown().map(|shown| &shown.files) {
            Some(Files::Listed { listing, .. }) => {
                let files = listing.files();
                (0..files.len()).find(|&i| {
                    files
                        .get(i)
                        .is_some_and(|file| file.path() == &*open.request.path)
                })
            }
            _ => None,
        };
        found.map(|index| (details.panel.clone(), index))
    };
    match target {
        Some((panel, index)) => panel.update(cx, |panel, cx| panel.select_file_at(index, cx)),
        None => main.clear_page_diff(id, window, cx),
    }
}

/// The request for the file of `event`, from the list the panel shows (which has the line counts
/// the worker takes as a hint); `None` when the panel has moved on.
fn request_for(
    details: &DetailsScope,
    event: &FileSelected,
    cx: &mut Context<MainView>,
) -> Option<FileRequest> {
    let shown = details.panel.read(cx).shown()?;
    if shown.generation != event.generation || shown.summary.id != event.commit {
        return None;
    }
    let Files::Listed { listing, .. } = &shown.files else {
        return None;
    };
    let file = listing.files().get(event.index)?;
    Some(FileRequest::new(event.commit, &file))
}

/// One reply of the worker's file slot. Taken only when it answers the request of the file shown;
/// anything else is dropped (a large text off the UI thread, see [`discard`]).
pub(crate) fn apply_file_event(
    main: &mut MainView,
    id: PageId,
    event: FileEvent,
    cx: &mut Context<MainView>,
) {
    // The generation of the open file is the only check needed. The window moves it by asking for
    // a file (`open_file` and `reload` store the new generation in the open file), by releasing
    // it (`diff_closed`, which takes the open file away first) and by parking it on the worker's
    // generation of another commit's request (`park`), which no file reply carries; with no open
    // file nothing is taken.
    let open = main
        .scope_mut(id)
        .and_then(|scope| scope.details_mut())
        .and_then(|details| details.file.as_ref())
        .filter(|open| open.generation == event.generation);
    let Some(open) = open else {
        discard(event.reply, cx);
        return;
    };
    show_reply(&open.view, &open.header, &open.request, event.reply, cx);
}

/// Shows one reply of the worker's file slot in `view`: a diff becomes its document, the MD5 of a
/// binary side becomes the state of the side that waits for it. Shared with the history screen,
/// which has a diff view and a worker of its own.
pub(crate) fn show_reply(
    view: &Entity<DiffView>,
    header: &DiffHeader,
    request: &FileRequest,
    reply: FileReply,
    cx: &mut App,
) {
    match reply {
        FileReply::Diff(outcome) => {
            let document = document_for(header.clone(), request, outcome);
            view.update(cx, |view, cx| view.set_document(document, cx));
        }
        FileReply::Md5 { blob, digest } => {
            let state = md5_state(digest);
            view.update(cx, |view, cx| {
                let waiting = waiting_sides(view, blob);
                for side in waiting.into_iter().flatten() {
                    view.set_md5(side, state.clone(), cx);
                }
            });
        }
    }
}

/// The sides of the binary file shown whose blob is `blob` and whose MD5 is being computed.
fn waiting_sides(view: &DiffView, blob: ObjectId) -> [Option<Side>; 2] {
    let Some(DiffBody::Binary(binary)) = view.document().map(|document| &document.body) else {
        return [None, None];
    };
    [Side::Old, Side::New].map(|side| {
        binary
            .side(side)
            .filter(|found| found.blob == Some(blob) && found.md5 == Md5State::Computing)
            .map(|_| side)
    })
}

/// What the diff view's controls ask. Only "Load anyway", "Ignore whitespace" and "Compute MD5"
/// need the worker: the layout, word diff and "Whole file" are the view's own business (the view
/// applies "Whole file" to the text it has, without a new diff).
fn on_diff_event(main: &mut MainView, id: PageId, event: &DiffEvent, cx: &mut Context<MainView>) {
    let Some(details) = main.scope_mut(id).and_then(|scope| scope.details_mut()) else {
        return;
    };
    let DetailsScope { worker, file, .. } = details;
    let Some(open) = file else {
        return;
    };
    // While the diff waits for another commit's list, its request is the old commit's: the
    // choices are in the window's shared choices, and `open_file` reads them fresh.
    if open.following {
        return;
    }
    answer_event(
        &open.view,
        &open.header,
        &mut open.request,
        &mut open.generation,
        worker.as_ref(),
        event,
        cx,
    );
}

/// Answers a control of the diff view `view` that shows the file of `request`: the request
/// changes and the worker is asked again (`generation` is the new one), or the MD5 of a side is
/// asked for. Shared with the history screen.
pub(crate) fn answer_event(
    view: &Entity<DiffView>,
    header: &DiffHeader,
    request: &mut FileRequest,
    generation: &mut Generation,
    worker: &dyn super::wiring::DetailsPort,
    event: &DiffEvent,
    cx: &mut App,
) {
    match event {
        DiffEvent::LoadAnyway => {
            request.force = true;
            *generation = reload(view, header, request, worker, cx);
        }
        DiffEvent::IgnoreWhitespaceChanged(on) => {
            request.ignore_whitespace = *on;
            *generation = reload(view, header, request, worker, cx);
        }
        DiffEvent::ComputeMd5(side) => {
            let blob = view
                .read(cx)
                .document()
                .and_then(|document| match &document.body {
                    DiffBody::Binary(binary) => binary.side(*side).and_then(|found| found.blob),
                    _ => None,
                });
            let refused = match blob {
                Some(blob) => worker.request_md5(blob).is_none().then(md5_not_queued),
                None => Some(Md5State::Failed(
                    "This side has no Git object to read.".into(),
                )),
            };
            if let Some(state) = refused {
                view.update(cx, |view, cx| view.set_md5(*side, state, cx));
            }
        }
        DiffEvent::ModeChanged(_)
        | DiffEvent::WordDiffChanged(_)
        | DiffEvent::WholeFileChanged(_)
        | DiffEvent::CloseRequested
        | DiffEvent::HistoryRequested => {}
    }
}

/// Asks for `request` again; the view shows it loading (and keeps the reading position for when
/// the lines come back). The new generation.
fn reload(
    view: &Entity<DiffView>,
    header: &DiffHeader,
    request: &FileRequest,
    worker: &dyn super::wiring::DetailsPort,
    cx: &mut App,
) -> Generation {
    empty_view_of(view, header, cx);
    worker.request_file(request.clone())
}

/// The content size (both sides) from which a text is freed off the UI thread.
pub(crate) const DROP_OFF_THREAD_BYTES: usize = 1 << 20;

/// Whether the text of a document is freed on a background thread when it is replaced or closed,
/// rather than on the UI thread.
///
/// The threshold mirrors the view's own: from [`FOREGROUND_BUILD_LINES`] lines the view builds
/// its layouts in the background, and from [`DROP_OFF_THREAD_BYTES`] of content (a few long lines)
/// the text is as large as such a file. Freeing is cheap where it was measured: at most 5 µs for a
/// 21 MB text with 400,000 lines on an Apple Silicon Mac (`tests/diff_wiring_cost.rs`), because
/// the contents and the line tables are a handful of large allocations. So this buys little on
/// macOS; it is a guard for allocators where handing large blocks back costs more (Windows was not
/// measured), and the background task costs one spawn.
pub(crate) fn drops_off_thread(text: &TextDiff) -> bool {
    is_large(text.old().len() + text.new_bytes().len(), text.diff())
}

/// [`drops_off_thread`] for a text as the worker sends it.
fn reply_drops_off_thread(text: &gitmedussa_core::TextDiff) -> bool {
    is_large(text.old.len() + text.new.len(), &text.diff)
}

fn is_large(bytes: usize, diff: &FileDiff) -> bool {
    let lines = diff.old_line_count() + diff.new_line_count();
    bytes >= DROP_OFF_THREAD_BYTES || lines >= FOREGROUND_BUILD_LINES
}

/// Drops a reply the window does not take: a large text on a background thread, as when a text
/// that was shown is replaced, anything else here.
pub(crate) fn discard(reply: FileReply, cx: &App) {
    if let FileReply::Diff(DiffOutcome::Text(text)) = reply {
        if reply_drops_off_thread(&text) {
            cx.background_spawn(async move { drop(text) }).detach();
        }
    }
}

/// A share of the text `view` shows, when it is one to free off the UI thread: hold it while the
/// view lets go of its own, then hand it to [`free_in_background`].
pub(super) fn hold_large_text(view: &Entity<DiffView>, cx: &App) -> Option<TextDiff> {
    match view.read(cx).document().map(|document| &document.body) {
        Some(DiffBody::Text(text)) if drops_off_thread(text) => Some(text.clone()),
        _ => None,
    }
}

/// Frees `held` on a background thread (it is the last reference by then).
pub(super) fn free_in_background(held: Option<TextDiff>, cx: &App) {
    if let Some(text) = held {
        cx.background_spawn(async move { drop(text) }).detach();
    }
}

/// Empties `view` of its document (a loading state of the same file) and frees a large text off
/// the UI thread: the view's own references go now, in this update, so the one held here is the
/// last.
pub(crate) fn empty_view(open: &OpenFile, cx: &mut App) {
    empty_view_of(&open.view, &open.header, cx);
}

/// [`empty_view`] for a view and the header of its file.
pub(crate) fn empty_view_of(view: &Entity<DiffView>, header: &DiffHeader, cx: &mut App) {
    let held = hold_large_text(view, cx);
    let loading = DiffDocument::loading(header.clone());
    view.update(cx, |view, cx| view.set_document(loading, cx));
    free_in_background(held, cx);
}

/// Where the history of the commit file shown starts: its path and the commit. `None` when no
/// commit file is open; `Some(None)` when the open file is a stash's or waits for another
/// commit's list (no history from there).
pub(crate) fn commit_file_history_target(
    main: &mut MainView,
    id: PageId,
) -> Option<Option<(Vec<u8>, ObjectId)>> {
    let open = main
        .scope_mut(id)
        .and_then(|scope| scope.details_mut())
        .and_then(|details| details.file.as_ref())?;
    Some((!open.stash && !open.following).then(|| (open.request.path.to_vec(), open.commit)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitmedussa_core::diff::DiffOptions;

    fn text(old: &[u8], new: &[u8]) -> TextDiff {
        TextDiff::compute(
            Some(old.to_vec()),
            Some(new.to_vec()),
            DiffOptions::default(),
        )
        .unwrap()
    }

    #[test]
    fn a_small_text_is_freed_where_it_is_and_a_large_one_off_the_ui_thread() {
        assert!(!drops_off_thread(&text(b"a\n", b"b\n")));
        // A megabyte of content, in few lines.
        let half = vec![b'x'; DROP_OFF_THREAD_BYTES / 2];
        assert!(drops_off_thread(&text(&half, &[&half[..], b"y"].concat())));
        // Many short lines.
        let lines: String = (0..(FOREGROUND_BUILD_LINES / 2 + 1))
            .map(|i| format!("{i}\n"))
            .collect();
        assert!(drops_off_thread(&text(lines.as_bytes(), lines.as_bytes())));
        let few: String = (0..100).map(|i| format!("{i}\n")).collect();
        assert!(!drops_off_thread(&text(few.as_bytes(), few.as_bytes())));
    }
}
