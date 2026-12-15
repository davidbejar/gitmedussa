//! The uncommitted-changes row of the graph: what the view keeps of the work tree's state (a few
//! numbers, never the file lists), the words of the row, and where the tail to `HEAD` runs.
//!
//! Everything here is plain data and pure functions, so that it can be tested without a window.

use gitmedussa_core::{ObjectId, Operation, RowIndex, StatusCounts};

/// What the graph view knows of the work tree's uncommitted state: enough to draw the row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UncommittedSummary {
    /// The exact counts of the three lists.
    pub counts: StatusCounts,
    /// The merge, rebase, cherry-pick or revert in progress, if any.
    pub operation: Option<Operation>,
    /// The commit `HEAD` pointed at when the state was read; `None` before the first commit.
    pub head: Option<ObjectId>,
}

impl UncommittedSummary {
    /// True when nothing is staged, unstaged or untracked: there is no row then.
    pub fn is_clean(&self) -> bool {
        self.counts.staged == 0 && self.counts.unstaged == 0 && self.counts.untracked == 0
    }
}

/// The kind of one count of the row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountKind {
    /// Files in the index that differ from `HEAD`.
    Staged,
    /// Tracked files that differ from the index, conflicted ones included.
    Unstaged,
    /// Files Git does not track.
    Untracked,
}

/// One count of the row, as text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CountPart {
    /// Which count.
    pub kind: CountKind,
    /// "3 staged".
    pub text: String,
}

/// The words of the row after its label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowParts {
    /// "Merge in progress" and so on, in front of the label.
    pub notice: Option<&'static str>,
    /// The counts that are not zero, in the order staged, unstaged, untracked.
    pub counts: Vec<CountPart>,
}

/// The label of the row.
pub const ROW_LABEL: &str = "Uncommitted changes";

/// The words for an operation in progress.
pub fn operation_notice(operation: Operation) -> &'static str {
    match operation {
        Operation::Merge => "Merge in progress",
        Operation::Rebase => "Rebase in progress",
        Operation::ApplyMailbox => "Patch apply in progress",
        Operation::CherryPick => "Cherry-pick in progress",
        Operation::Revert => "Revert in progress",
    }
}

/// The notice and the counts of the row for `summary`; a zero count is left out.
pub fn row_parts(summary: &UncommittedSummary) -> RowParts {
    let counts = summary.counts;
    let mut parts = Vec::new();
    for (kind, n, word) in [
        (CountKind::Staged, counts.staged, "staged"),
        (CountKind::Unstaged, counts.unstaged, "unstaged"),
        (CountKind::Untracked, counts.untracked, "untracked"),
    ] {
        if n > 0 {
            parts.push(CountPart {
                kind,
                text: format!("{n} {word}"),
            });
        }
    }
    RowParts {
        notice: summary.operation.map(operation_notice),
        counts: parts,
    }
}

/// Where the uncommitted row's snake head and its tail are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UncommittedPlace {
    /// The lane of the snake head and of the tail down to `HEAD`: `HEAD`'s own lane when
    /// `HEAD` is the first commit row, otherwise a lane no line of the rows above `HEAD` uses.
    pub column: u16,
    /// `HEAD`'s commit, once it is among the loaded rows.
    pub head: Option<HeadPos>,
    /// `HEAD` is named but its commit is not loaded yet: the link runs down out of view.
    pub pending: bool,
}

/// What is drawn of the snake head and the join to `HEAD`'s node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drawn {
    /// The lane of the snake head and of the tail down to `HEAD`'s row.
    pub marker: u16,
    /// In `HEAD`'s row: the lanes the tail runs between (marker lane, `HEAD`'s lane); `None`
    /// when they are the same lane, or when there is no `HEAD` row.
    pub across: Option<(u16, u16)>,
}

/// The snake and its tail in their real lane, wherever the graph cell ends: a lane beyond the
/// cell is clipped like every other one, and the user reveals it by dragging the column wider.
pub fn drawn_place(place: &UncommittedPlace) -> Drawn {
    Drawn {
        marker: place.column,
        across: place
            .head
            .filter(|head| head.lane != place.column)
            .map(|head| (place.column, head.lane)),
    }
}

/// Where `HEAD`'s commit is in the graph: its row, the lane of its node and that lane's colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeadPos {
    /// The commit row.
    pub row: RowIndex,
    /// The lane of the node.
    pub lane: u16,
    /// The colour index of the node.
    pub color: u8,
}

/// Which halves of a row the tail to `HEAD` crosses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Link {
    /// The half above the node.
    pub up: bool,
    /// The half below the node.
    pub down: bool,
}

/// The link of the commit row `row`. The tail leaves the uncommitted row, runs down
/// through every commit row above `HEAD`'s and ends in the top half of `HEAD`'s row. While
/// `HEAD` is named but not loaded yet (`pending`) it runs through every loaded row, out of view.
/// With no `HEAD` at all (no commit yet) it is not drawn.
pub fn link_of_commit_row(row: RowIndex, head_row: Option<RowIndex>, pending: bool) -> Link {
    match head_row {
        Some(head) => Link {
            up: row <= head,
            down: row < head,
        },
        None if pending => Link {
            up: true,
            down: true,
        },
        None => Link::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary(staged: usize, unstaged: usize, untracked: usize) -> UncommittedSummary {
        UncommittedSummary {
            counts: StatusCounts {
                staged,
                unstaged,
                untracked,
                conflicted: 0,
            },
            operation: None,
            head: None,
        }
    }

    #[test]
    fn a_summary_with_nothing_in_the_three_lists_is_clean() {
        assert!(summary(0, 0, 0).is_clean());
        assert!(!summary(0, 0, 1).is_clean());
        assert!(!summary(1, 0, 0).is_clean());
    }

    #[test]
    fn the_row_names_the_counts_that_are_not_zero_in_a_fixed_order() {
        let parts = row_parts(&summary(2, 0, 7));
        let texts: Vec<_> = parts.counts.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(texts, ["2 staged", "7 untracked"]);
        assert_eq!(parts.counts[1].kind, CountKind::Untracked);
        assert_eq!(parts.notice, None);
        let all = row_parts(&summary(1, 2, 3));
        assert_eq!(all.counts.len(), 3);
        assert_eq!(all.counts[1].text, "2 unstaged");
    }

    #[test]
    fn an_operation_puts_a_notice_in_front() {
        let mut s = summary(0, 1, 0);
        for (operation, words) in [
            (Operation::Merge, "Merge in progress"),
            (Operation::Rebase, "Rebase in progress"),
            (Operation::CherryPick, "Cherry-pick in progress"),
            (Operation::Revert, "Revert in progress"),
            (Operation::ApplyMailbox, "Patch apply in progress"),
        ] {
            s.operation = Some(operation);
            assert_eq!(row_parts(&s).notice, Some(words));
        }
    }

    #[test]
    fn the_link_runs_from_the_top_to_the_top_half_of_heads_row() {
        let head = Some(3);
        assert_eq!(
            link_of_commit_row(0, head, false),
            Link {
                up: true,
                down: true
            }
        );
        assert_eq!(
            link_of_commit_row(2, head, false),
            Link {
                up: true,
                down: true
            }
        );
        assert_eq!(
            link_of_commit_row(3, head, false),
            Link {
                up: true,
                down: false
            }
        );
        assert_eq!(link_of_commit_row(4, head, false), Link::default());
        assert_eq!(link_of_commit_row(0, None, false), Link::default());
    }

    #[test]
    fn while_head_is_not_loaded_the_link_runs_through_every_row() {
        assert_eq!(
            link_of_commit_row(5, None, true),
            Link {
                up: true,
                down: true
            }
        );
    }

    #[test]
    fn heads_own_row_has_no_link_below_it_when_head_is_the_first_commit() {
        assert_eq!(
            link_of_commit_row(0, Some(0), false),
            Link {
                up: true,
                down: false
            }
        );
    }

    fn place(column: u16, head_lane: Option<u16>) -> UncommittedPlace {
        UncommittedPlace {
            column,
            head: head_lane.map(|lane| HeadPos {
                row: 4,
                lane,
                color: 0,
            }),
            pending: false,
        }
    }

    #[test]
    fn a_column_that_fits_is_drawn_where_it_is() {
        let drawn = drawn_place(&place(5, Some(1)));
        assert_eq!(
            drawn,
            Drawn {
                marker: 5,
                across: Some((5, 1))
            }
        );
        let straight = drawn_place(&place(0, Some(0)));
        assert_eq!(
            straight,
            Drawn {
                marker: 0,
                across: None
            }
        );
    }

    #[test]
    fn a_column_beyond_the_cell_is_drawn_in_its_real_lane() {
        // Column 12 does not fit 7 lanes: it stays in lane 12 (the cell clips it), and the join
        // runs to HEAD's node wherever that is, visible or not.
        assert_eq!(
            drawn_place(&place(12, Some(0))),
            Drawn {
                marker: 12,
                across: Some((12, 0))
            }
        );
        assert_eq!(
            drawn_place(&place(12, Some(11))),
            Drawn {
                marker: 12,
                across: Some((12, 11))
            }
        );
        // HEAD's node in the marker's own lane: nothing to join.
        assert_eq!(
            drawn_place(&place(12, Some(12))),
            Drawn {
                marker: 12,
                across: None
            }
        );
        // No HEAD row yet: no join.
        assert_eq!(drawn_place(&place(12, None)).across, None);
        // The edge of the cell changes nothing.
        assert_eq!(drawn_place(&place(6, Some(0))).marker, 6);
        assert_eq!(drawn_place(&place(7, Some(0))).marker, 7);
    }
}
