//! The diff of one file of a stash in the centre of the window: what the stash panel's
//! [`StashFileChosen`] starts. It runs through the same worker slot as a commit's file (the one
//! open file of [`DetailsScope`](super::wiring::DetailsScope)), so the replies, the diff view's
//! controls ("Load anyway", "Ignore whitespace") and the release of the file need nothing new.
//!
//! A tracked file is asked of the stash commit against the commit the stash was made on: the
//! total change of the file, one entry per file, whatever part of it was staged. A saved
//! untracked file is asked of the stash's commit of untracked files, where it is a whole added
//! file. Another selection closes the diff (it does not follow to another commit's list).

use super::file_diff;
use crate::diff::header_for;
use crate::main_window::MainView;
use crate::page::PageId;
use crate::shell::stash_details::StashFileChosen;
use gpui::{Context, Window};

/// The user chose a file in the stash panel: its diff opens in the centre, loading. The file that
/// is shown already is not loaded again.
pub(super) fn open(
    main: &mut MainView,
    id: PageId,
    chosen: &StashFileChosen,
    window: &mut Window,
    cx: &mut Context<MainView>,
) {
    file_diff::release_wip_file(main, id, cx);
    if file_diff::is_shown(main, id, chosen.commit, chosen.entry) {
        return;
    }
    let request = &chosen.request;
    let header = header_for(&request.path, chosen.old_path.as_deref(), request.status);
    file_diff::open_request(
        main,
        id,
        chosen.commit,
        chosen.entry,
        request.clone(),
        header,
        window,
        cx,
    );
    if let Some(open) = main
        .scope_mut(id)
        .and_then(|scope| scope.details_mut())
        .and_then(|details| details.file.as_mut())
    {
        open.stash = true;
    }
    // A stash file has no history to show from here.
    file_diff::set_history_button(main, id, false, cx);
}
