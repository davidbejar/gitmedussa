//! Which note the status bar shows when more than one applies.
//!
//! The status bar shows one note at a time: the most important one. The notes that are hidden
//! are not dropped: they show again as soon as the more important notes are gone, because the
//! window picks the note anew at every frame from what applies at that moment.

/// A note the status bar can show, in order of importance: the first variant wins.
///
/// To add a note, add a variant at the place that matches its importance, report it from
/// `MainView::applying_notes`, and give it a text where the window draws it. The order of the
/// variants is the only place that says which note wins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NoteKind {
    /// "History is incomplete.": the partial graph is shown.
    HistoryIncomplete,
    /// Git did not answer and the refresh was stopped.
    GitSilent,
    /// The last refresh failed, or the repository is gone.
    RefreshStopped,
    /// The catch-up refresh after a lost watch runs: "Refreshing\u{2026}". It takes the place
    /// of the off note while it runs, so the two never apply together.
    Refreshing,
    /// Nothing watches the repository: "Automatic refresh is off".
    WatchOff,
    /// The stash the user selected is not in the rows loaded. It is about one item, not the
    /// whole view, so it comes last.
    StashUnplaced,
}

/// The note to show out of the notes that apply now, or `None` when none applies.
pub fn chosen(applying: impl IntoIterator<Item = NoteKind>) -> Option<NoteKind> {
    applying.into_iter().min()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_note_applying_shows_none() {
        assert_eq!(chosen([]), None);
    }

    #[test]
    fn one_note_applying_is_shown() {
        assert_eq!(chosen([NoteKind::WatchOff]), Some(NoteKind::WatchOff));
    }

    #[test]
    fn incomplete_history_wins_over_every_other_note() {
        let all = [
            NoteKind::WatchOff,
            NoteKind::RefreshStopped,
            NoteKind::GitSilent,
            NoteKind::HistoryIncomplete,
        ];
        assert_eq!(chosen(all), Some(NoteKind::HistoryIncomplete));
    }

    #[test]
    fn the_others_win_in_the_order_of_importance() {
        assert_eq!(
            chosen([NoteKind::WatchOff, NoteKind::RefreshStopped]),
            Some(NoteKind::RefreshStopped)
        );
        assert_eq!(
            chosen([NoteKind::RefreshStopped, NoteKind::GitSilent]),
            Some(NoteKind::GitSilent)
        );
    }

    #[test]
    fn the_stash_note_gives_way_to_every_other_note() {
        assert_eq!(
            chosen([NoteKind::StashUnplaced, NoteKind::WatchOff]),
            Some(NoteKind::WatchOff)
        );
        assert_eq!(
            chosen([NoteKind::StashUnplaced]),
            Some(NoteKind::StashUnplaced)
        );
    }

    #[test]
    fn the_refreshing_note_ranks_with_the_off_note_it_replaces() {
        assert_eq!(
            chosen([NoteKind::StashUnplaced, NoteKind::Refreshing]),
            Some(NoteKind::Refreshing)
        );
        assert_eq!(
            chosen([NoteKind::Refreshing, NoteKind::RefreshStopped]),
            Some(NoteKind::RefreshStopped)
        );
        assert_eq!(
            chosen([NoteKind::Refreshing, NoteKind::GitSilent]),
            Some(NoteKind::GitSilent)
        );
        assert_eq!(
            chosen([NoteKind::Refreshing, NoteKind::HistoryIncomplete]),
            Some(NoteKind::HistoryIncomplete)
        );
    }

    #[test]
    fn the_order_of_the_input_does_not_matter() {
        assert_eq!(
            chosen([NoteKind::GitSilent, NoteKind::WatchOff]),
            chosen([NoteKind::WatchOff, NoteKind::GitSilent])
        );
    }
}
