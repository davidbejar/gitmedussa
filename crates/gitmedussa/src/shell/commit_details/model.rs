//! What the details panel holds about the commit that is selected, and how the worker's replies
//! change it. No GPUI: the panel view reads this and draws it.

use crate::graph::CommitSummary;
use gitmedussa_core::{
    CommitObject, CompareEnds, DetailsEvent, DetailsReply, Error, FileListing, Generation,
    Signature,
};
use gpui::SharedString;

/// What the file list says when Git did not answer and the run was stopped.
pub const FILES_STOPPED: &str = "Git did not answer, so the changed files were not read. Select the commit again to try once more.";

/// A part of the answer that comes from the worker.
#[derive(Clone, Debug, PartialEq)]
pub enum Part<T> {
    /// Asked for, not here yet.
    Loading,
    /// Here.
    Ready(T),
    /// Could not be read; the text says why, quietly.
    Failed(SharedString),
}

/// Whether the line counts of a listed file list are known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Counts {
    /// Still being computed: the rows show an ellipsis, never a zero.
    Pending,
    /// Known.
    Known,
    /// They will not come (the run failed); the rows show nothing.
    Unavailable,
}

/// The changed files part.
#[derive(Clone, Debug)]
pub enum Files {
    /// Asked for, not here yet.
    Loading,
    /// The list is here.
    Listed {
        /// The files and the tree index.
        listing: FileListing,
        /// Whether their line counts are known.
        counts: Counts,
    },
    /// The list could not be made; the text says why.
    Failed(SharedString),
    /// Git did not answer and the run was stopped: the panel says so and how to try again.
    Stopped,
    /// A comparison whose two ends have the same tree: nothing to list.
    NoDifferences,
}

/// What a comparison of several selected commits adds to [`Shown`], whose summary is then the
/// newest end's: the file list, its diffs, and the file history and blame go by that commit.
#[derive(Clone, Debug)]
pub struct Compared {
    /// How many commits are selected.
    pub count: u32,
    /// What the store knew of the oldest end at the click.
    pub oldest: CommitSummary,
    /// Both ends as the worker read them: the summary lines and a stash's untracked files.
    pub ends: Part<Box<CompareEnds>>,
}

/// The note under the header of a comparison when an end is a stash row that saved untracked
/// files, which a comparison of the stash commit's tree does not include.
pub const STASH_UNTRACKED_NOTE: &str = "Untracked files of the stash are not compared.";

impl Compared {
    /// "Comparing 3 commits".
    pub fn heading(&self) -> String {
        format!("Comparing {} commits", self.count)
    }
}

/// The selected commit as the panel shows it.
#[derive(Clone, Debug)]
pub struct Shown {
    /// What the store knew at the click.
    pub summary: CommitSummary,
    /// The generation of the worker request for it; replies of another generation are stale.
    pub generation: Generation,
    /// The commit object: the whole message and the committer.
    pub commit: Part<Box<CommitObject>>,
    /// The changed files.
    pub files: Files,
    /// The file the user clicked, as an index into the list; it survives the arrival of the
    /// line counts, which keep the order.
    pub selected_file: Option<usize>,
    /// Set when this is a comparison of several commits; `summary` is then the newest end.
    pub comparison: Option<Box<Compared>>,
}

fn quiet(error: &Error) -> SharedString {
    error.to_string().into()
}

impl Shown {
    /// A commit just selected, with nothing from the worker yet.
    pub fn new(summary: CommitSummary, generation: Generation) -> Shown {
        Shown {
            summary,
            generation,
            commit: Part::Loading,
            files: Files::Loading,
            selected_file: None,
            comparison: None,
        }
    }

    /// A comparison just selected, from `oldest` to `newest`, of `count` selected commits, with
    /// nothing from the worker yet.
    pub fn compare(
        newest: CommitSummary,
        oldest: CommitSummary,
        count: u32,
        generation: Generation,
    ) -> Shown {
        Shown {
            comparison: Some(Box::new(Compared {
                count,
                oldest,
                ends: Part::Loading,
            })),
            ..Shown::new(newest, generation)
        }
    }

    /// [`STASH_UNTRACKED_NOTE`] when this is a comparison with an end that is a stash row (the
    /// graph's flag, not the third parent, which an octopus merge has too) and that end, as the
    /// worker read it, saved untracked files; `None` otherwise.
    pub fn stash_note(&self) -> Option<&'static str> {
        let compared = self.comparison.as_ref()?;
        let Part::Ready(ends) = &compared.ends else {
            return None;
        };
        let untracked = |is_stash: bool, end: &gitmedussa_core::Result<_>| {
            is_stash
                && end
                    .as_ref()
                    .is_ok_and(|end: &gitmedussa_core::CompareEnd| end.third_parent.is_some())
        };
        (untracked(self.summary.is_stash, &ends.newest)
            || untracked(compared.oldest.is_stash, &ends.oldest))
        .then_some(STASH_UNTRACKED_NOTE)
    }

    /// Takes in one reply of the worker. True when something changed. A reply of another
    /// generation and a cancellation change nothing.
    pub fn apply(&mut self, event: DetailsEvent) -> bool {
        if event.generation != self.generation {
            return false;
        }
        match event.reply {
            DetailsReply::Commit(Ok(object)) => self.commit = Part::Ready(Box::new(object)),
            DetailsReply::Commit(Err(error)) => {
                if is_cancel(&error) {
                    return false;
                }
                self.commit = Part::Failed(quiet(&error));
            }
            DetailsReply::Files(listing) => {
                self.files = Files::Listed {
                    listing,
                    counts: Counts::Pending,
                }
            }
            DetailsReply::FilesFinal(listing) => {
                self.files = Files::Listed {
                    listing,
                    counts: Counts::Known,
                }
            }
            DetailsReply::CountsFailed(error) => {
                if is_cancel(&error) {
                    return false;
                }
                match &mut self.files {
                    Files::Listed { counts, .. } => *counts = Counts::Unavailable,
                    _ => return false,
                }
            }
            DetailsReply::FilesFailed(error) => {
                if is_cancel(&error) {
                    return false;
                }
                self.files = if matches!(error, Error::GitStopped { .. }) {
                    Files::Stopped
                } else {
                    Files::Failed(quiet(&error))
                };
            }
            // The replies of a comparison: a view of one commit never asks for one.
            DetailsReply::Ends(ends) => match &mut self.comparison {
                Some(compared) => compared.ends = Part::Ready(ends),
                None => return false,
            },
            DetailsReply::NoDifferences if self.comparison.is_some() => {
                self.files = Files::NoDifferences;
            }
            DetailsReply::NoDifferences => return false,
        }
        true
    }

    /// The committer, when it is somebody else than the author or at another time: the panel
    /// shows a row for it only then.
    pub fn distinct_committer(&self) -> Option<&Signature> {
        let Part::Ready(object) = &self.commit else {
            return None;
        };
        let committer = object.committer.as_ref()?;
        match &object.author {
            Some(author) if author == committer => None,
            _ => Some(committer),
        }
    }
}

/// A cancelled request is the user moving on, not a failure: it is never shown.
fn is_cancel(error: &Error) -> bool {
    matches!(error, Error::Cancelled { .. })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitmedussa_core::{ObjectId, changed_files_from_output};

    fn summary() -> CommitSummary {
        CommitSummary {
            row: 3,
            id: ObjectId::from_bytes([3; 20]),
            parents: Vec::new(),
            author_name: "Ada".into(),
            author_email: "ada@example.org".into(),
            author_time: 1_700_000_000,
            author_utc_offset_minutes: 60,
            subject: "Subject".into(),
            is_stash: false,
            lane_color: 0,
            scanned_rows: 4,
        }
    }

    fn event(generation: Generation, reply: DetailsReply) -> DetailsEvent {
        DetailsEvent { generation, reply }
    }

    fn raw() -> Vec<u8> {
        format!(
            ":100644 100644 {} {} M\0a.txt\0:100644 100644 {} {} M\0b.txt\0",
            "1".repeat(40),
            "2".repeat(40),
            "3".repeat(40),
            "4".repeat(40)
        )
        .into_bytes()
    }

    fn listing(counts: bool) -> FileListing {
        let numstat = counts.then_some(&b"1\t0\ta.txt\x002\t1\tb.txt\x00"[..]);
        FileListing::new(changed_files_from_output(&raw(), numstat).unwrap())
    }

    fn cancelled() -> Error {
        Error::cancelled("git diff-tree")
    }

    fn failure() -> Error {
        Error::git_failed("git diff-tree", Some(128), "fatal: bad object")
    }

    #[test]
    fn a_new_selection_waits_for_everything() {
        let shown = Shown::new(summary(), 7);
        assert_eq!(shown.commit, Part::Loading);
        assert!(matches!(shown.files, Files::Loading));
        assert_eq!(shown.selected_file, None);
    }

    #[test]
    fn the_commit_object_fills_in() {
        let mut shown = Shown::new(summary(), 7);
        let object = CommitObject {
            subject: "Subject".into(),
            body: "Body".into(),
            ..CommitObject::default()
        };
        assert!(shown.apply(event(7, DetailsReply::Commit(Ok(object.clone())))));
        assert_eq!(shown.commit, Part::Ready(Box::new(object)));
    }

    #[test]
    fn a_reply_of_another_generation_is_dropped() {
        let mut shown = Shown::new(summary(), 7);
        assert!(!shown.apply(event(6, DetailsReply::Commit(Ok(CommitObject::default())))));
        assert!(!shown.apply(event(8, DetailsReply::Files(listing(false)))));
        assert_eq!(shown.commit, Part::Loading);
        assert!(matches!(shown.files, Files::Loading));
    }

    #[test]
    fn the_list_comes_first_and_the_counts_replace_it_keeping_the_selected_file() {
        let mut shown = Shown::new(summary(), 7);
        assert!(shown.apply(event(7, DetailsReply::Files(listing(false)))));
        let Files::Listed {
            counts,
            listing: first,
        } = &shown.files
        else {
            panic!("a list")
        };
        assert_eq!(*counts, Counts::Pending);
        assert!(!first.files().counts_known());
        shown.selected_file = Some(1);
        assert!(shown.apply(event(7, DetailsReply::FilesFinal(listing(true)))));
        let Files::Listed {
            counts,
            listing: last,
        } = &shown.files
        else {
            panic!("a list")
        };
        assert_eq!(*counts, Counts::Known);
        assert!(last.files().counts_known());
        assert_eq!(shown.selected_file, Some(1));
    }

    #[test]
    fn failed_counts_keep_the_list_and_say_the_counts_are_unavailable() {
        let mut shown = Shown::new(summary(), 7);
        shown.apply(event(7, DetailsReply::Files(listing(false))));
        assert!(shown.apply(event(7, DetailsReply::CountsFailed(failure()))));
        let Files::Listed { counts, listing } = &shown.files else {
            panic!("the list stays")
        };
        assert_eq!(*counts, Counts::Unavailable);
        assert_eq!(listing.files().len(), 2);
    }

    #[test]
    fn a_failure_is_kept_as_a_quiet_text() {
        let mut shown = Shown::new(summary(), 7);
        assert!(shown.apply(event(7, DetailsReply::Commit(Err(failure())))));
        assert!(shown.apply(event(7, DetailsReply::FilesFailed(failure()))));
        let Part::Failed(text) = &shown.commit else {
            panic!("failed")
        };
        assert!(text.contains("fatal: bad object"));
        assert!(matches!(shown.files, Files::Failed(_)));
    }

    #[test]
    fn a_cancellation_is_never_shown() {
        let mut shown = Shown::new(summary(), 7);
        assert!(!shown.apply(event(7, DetailsReply::Commit(Err(cancelled())))));
        assert!(!shown.apply(event(7, DetailsReply::FilesFailed(cancelled()))));
        shown.apply(event(7, DetailsReply::Files(listing(false))));
        assert!(!shown.apply(event(7, DetailsReply::CountsFailed(cancelled()))));
        assert_eq!(shown.commit, Part::Loading);
        assert!(matches!(
            shown.files,
            Files::Listed {
                counts: Counts::Pending,
                ..
            }
        ));
    }

    fn oldest() -> CommitSummary {
        CommitSummary {
            row: 9,
            id: ObjectId::from_bytes([9; 20]),
            ..summary()
        }
    }

    fn ends() -> gitmedussa_core::CompareEnds {
        gitmedussa_core::CompareEnds {
            oldest: Err(failure()),
            newest: Err(failure()),
        }
    }

    #[test]
    fn a_comparison_takes_its_ends_and_its_files() {
        let mut shown = Shown::compare(summary(), oldest(), 4, 7);
        assert!(shown.apply(event(7, DetailsReply::Ends(Box::new(ends())))));
        let compared = shown.comparison.as_ref().expect("a comparison");
        assert_eq!((compared.count, compared.oldest.row), (4, 9));
        assert!(matches!(compared.ends, Part::Ready(_)));
        assert!(shown.apply(event(7, DetailsReply::FilesFinal(listing(true)))));
        assert!(matches!(
            shown.files,
            Files::Listed {
                counts: Counts::Known,
                ..
            }
        ));
    }

    fn end(id: ObjectId, third_parent: Option<ObjectId>) -> gitmedussa_core::CompareEnd {
        gitmedussa_core::CompareEnd {
            id,
            author: None,
            subject: String::new(),
            third_parent,
        }
    }

    fn with_ends(
        newest_stash: bool,
        oldest_stash: bool,
        newest_third: bool,
        oldest_third: bool,
    ) -> Shown {
        let newest = CommitSummary {
            is_stash: newest_stash,
            ..summary()
        };
        let older = CommitSummary {
            is_stash: oldest_stash,
            ..oldest()
        };
        let third = |on: bool| on.then(|| ObjectId::from_bytes([1; 20]));
        let mut shown = Shown::compare(newest.clone(), older.clone(), 2, 7);
        shown.apply(event(
            7,
            DetailsReply::Ends(Box::new(gitmedussa_core::CompareEnds {
                oldest: Ok(end(older.id, third(oldest_third))),
                newest: Ok(end(newest.id, third(newest_third))),
            })),
        ));
        shown
    }

    #[test]
    fn the_heading_counts_the_selected_commits() {
        let shown = Shown::compare(summary(), oldest(), 3, 7);
        let compared = shown.comparison.as_ref().expect("a comparison");
        assert_eq!(compared.heading(), "Comparing 3 commits");
    }

    #[test]
    fn the_stash_note_shows_only_for_a_stash_end_with_untracked_files() {
        assert_eq!(
            with_ends(true, false, true, false).stash_note(),
            Some(STASH_UNTRACKED_NOTE)
        );
        assert_eq!(
            with_ends(false, true, false, true).stash_note(),
            Some(STASH_UNTRACKED_NOTE)
        );
        // A stash without untracked files, and an octopus merge (a third parent, no stash).
        assert_eq!(with_ends(true, true, false, false).stash_note(), None);
        assert_eq!(with_ends(false, false, true, true).stash_note(), None);
        // Before the ends are read, and for one commit: nothing.
        assert_eq!(Shown::compare(summary(), oldest(), 2, 7).stash_note(), None);
        assert_eq!(Shown::new(summary(), 7).stash_note(), None);
    }

    #[test]
    fn a_comparison_of_identical_trees_has_no_differences() {
        let mut shown = Shown::compare(summary(), oldest(), 2, 7);
        assert!(shown.apply(event(7, DetailsReply::NoDifferences)));
        assert!(matches!(shown.files, Files::NoDifferences));
    }

    #[test]
    fn a_comparison_drops_the_replies_of_another_generation() {
        let mut shown = Shown::compare(summary(), oldest(), 2, 7);
        assert!(!shown.apply(event(6, DetailsReply::Ends(Box::new(ends())))));
        assert!(!shown.apply(event(6, DetailsReply::NoDifferences)));
        let compared = shown.comparison.as_ref().expect("a comparison");
        assert!(matches!(compared.ends, Part::Loading));
        assert!(matches!(shown.files, Files::Loading));
    }

    #[test]
    fn the_replies_of_a_comparison_change_nothing_here() {
        let mut shown = Shown::new(summary(), 7);
        let ends = gitmedussa_core::CompareEnds {
            oldest: Err(failure()),
            newest: Err(failure()),
        };
        assert!(!shown.apply(event(7, DetailsReply::Ends(Box::new(ends)))));
        assert!(!shown.apply(event(7, DetailsReply::NoDifferences)));
        assert_eq!(shown.commit, Part::Loading);
        assert!(matches!(shown.files, Files::Loading));
    }

    fn with_committer(name: &str, time: i64) -> Shown {
        let mut shown = Shown::new(summary(), 1);
        let who = |name: &str, time| Signature {
            name: name.into(),
            email: "ada@example.org".into(),
            time,
            utc_offset_minutes: 60,
        };
        shown.apply(event(
            1,
            DetailsReply::Commit(Ok(CommitObject {
                author: Some(who("Ada", 1_700_000_000)),
                committer: Some(who(name, time)),
                ..CommitObject::default()
            })),
        ));
        shown
    }

    #[test]
    fn the_committer_has_a_row_only_when_it_differs_from_the_author() {
        assert!(
            with_committer("Ada", 1_700_000_000)
                .distinct_committer()
                .is_none()
        );
        assert_eq!(
            with_committer("Grace", 1_700_000_000)
                .distinct_committer()
                .map(|c| c.name.as_str()),
            Some("Grace")
        );
        assert!(
            with_committer("Ada", 1_700_000_900)
                .distinct_committer()
                .is_some(),
            "the same person, committed later (an amend or a rebase)"
        );
        assert!(Shown::new(summary(), 1).distinct_committer().is_none());
    }

    #[test]
    fn a_stopped_file_list_is_its_own_state_and_not_a_cancel() {
        let mut shown = Shown::new(summary(), 7);
        let stopped = Error::git_stopped("git diff-tree", gitmedussa_core::RunOrigin::User);
        assert!(shown.apply(event(7, DetailsReply::FilesFailed(stopped))));
        assert!(matches!(shown.files, Files::Stopped), "{:?}", shown.files);
        // A cancel is still the user moving on: nothing changes.
        let mut other = Shown::new(summary(), 7);
        assert!(!other.apply(event(7, DetailsReply::FilesFailed(cancelled()))));
        assert!(matches!(other.files, Files::Loading));
    }
}
