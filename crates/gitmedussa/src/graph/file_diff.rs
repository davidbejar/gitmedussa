//! The diff of one changed file in the centre of the window: what the commit details panel's
//! [`FileSelected`] starts, how the worker's file replies become the diff view's documents, and
//! what the diff view's controls ask of the worker.
//!
//! The state lives in the repository's [`DetailsScope`]: at most one [`OpenFile`], present exactly
//! while its diff view is shown in the centre. Everything runs on the UI thread and does only
//! constant work there: a reply is moved into a document (no copy of the contents, see
//! [`document_for`]), and the view builds large layouts in the background by itself.

use super::wiring::DetailsScope;
use crate::diff::{document_for, header_for, DiffDocument, DiffHeader, DiffView};
use crate::main_window::MainView;
use crate::shell::commit_details::model::Files;
use crate::shell::commit_details::FileSelected;
use gitmedussa_core::{FileEvent, FileReply, FileRequest, Generation, ObjectId};
use gpui::{AppContext, Context, Entity, Window};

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
}

/// The user clicked a file in the panel: its diff opens in the centre, loading, and the worker is
/// asked for it. The file that is shown already is not loaded again.
pub(super) fn open_file(
    main: &mut MainView,
    event: &FileSelected,
    window: &mut Window,
    cx: &mut Context<MainView>,
) {
    let choices = main.diff_choices();
    let shown_view = main.diff_view();
    let Some(details) = main.scope_mut().and_then(|scope| scope.details_mut()) else {
        return;
    };
    if !details.worker.serves_files() {
        return;
    }
    if let Some(open) = &details.file {
        let shown = shown_view
            .as_ref()
            .is_some_and(|view| view.entity_id() == open.view.entity_id());
        if shown && open.commit == event.commit && open.index == event.index {
            return;
        }
    }
    let Some(mut request) = request_for(details, event, cx) else {
        return;
    };
    request.ignore_whitespace = choices.get().ignore_whitespace;
    let header = header_for(&event.path, event.old_path.as_deref(), event.status);
    let (view, new_view) = match details.file.take() {
        Some(open) => (open.view, false),
        None => (cx.new(|cx| DiffView::new(choices, cx)), true),
    };
    view.update(cx, |view, cx| {
        view.set_document(DiffDocument::loading(header.clone()), cx)
    });
    let generation = details.worker.request_file(request.clone());
    details.file = Some(OpenFile {
        commit: event.commit,
        index: event.index,
        request,
        header,
        generation,
        view: view.clone(),
    });
    if new_view {
        main.set_diff(view, window, cx);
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
/// anything else is dropped.
pub(super) fn apply_file_event(main: &mut MainView, event: FileEvent, cx: &mut Context<MainView>) {
    let Some(details) = main.scope_mut().and_then(|scope| scope.details_mut()) else {
        return;
    };
    let Some(open) = &details.file else {
        return;
    };
    if event.generation != open.generation || details.worker.file_generation() != event.generation {
        return;
    }
    match event.reply {
        FileReply::Diff(outcome) => {
            let document = document_for(open.header.clone(), &open.request, outcome);
            open.view
                .update(cx, |view, cx| view.set_document(document, cx));
        }
        FileReply::Md5 { .. } => {}
    }
}
