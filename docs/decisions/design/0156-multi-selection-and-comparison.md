# DES-0156: Selecting several commits: keys, Esc and what the comparison shows

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-15 |
| Decided by | The maintainer |
| Area | Interaction |
| Applies from | Iteration 6 (version 0.6.0) |

This record holds the behaviour of a selection of several commits, the keys that change it, and the details panel of a comparison. The diff rule itself is in [DES-0137](0137-multi-commit-diff-in-milestone-1.md).

## Context

Gitmedussa 0.5.1 selects one commit at a time. [DES-0137](0137-multi-commit-diff-in-milestone-1.md) places the diff between selected commits in milestone 1.

## Options considered

The record names no alternatives.

## Decision

- **Selecting.** Cmd/Ctrl-click adds or removes a commit; Shift-click selects a range. A Shift range skips the "Uncommitted changes" row. Plain click, and Up and Down (J and K), go back to one commit. Esc clears the whole selection.
- **The ends.** The ends of a selection are found by position in the graph: the lowest row is the oldest.
- **Comparison details.** The details panel shows a header and the two ends in compact lines, then the files.
- **Actions.** "File history" and "Show blame" stay available, at the newest end. A stash is accepted as an end, with a note only when it has untracked files.
- **File keys.** The file list keeps the keys after Enter ([DES-0141](0141-arrow-keys-between-files-in-milestone-1.md)), in the commit, stash, uncommitted and comparison lists.
- **Not in 0.6.0.** Only commits and stash rows can be selected; the "Uncommitted changes" row as the newest end, for pairs and consecutive runs, is for version 0.7.0 ([ADR-0127](../adr/0127-number-the-second-further-feature-iteration-0-7-0.md)).

## Later decision (2027-01-01)

From version 0.7.0 the "Uncommitted changes" row can be the newest end of a selection, with gaps allowed, not only in pairs and consecutive runs ([DES-0137](0137-multi-commit-diff-in-milestone-1.md)). It is not built. The selection behaviour listed as parked stays as built ([DES-0168](0168-parked-points-kept-as-built.md)).

Asked later the same day about Shift-click, the maintainer chose "Still skipped by Shift": a Shift range never includes the "Uncommitted changes" row. The row joins a selection only by Cmd/Ctrl-click. It is not built.

## Consequences

Staffing: the multi-selection is written by Opus at high effort and reviewed by a second Opus.

## As built

Built in package 3 of iteration 6 (`graph/view.rs` and `graph/view/picked.rs` for the selection, `graph/wiring.rs` for the request, `shell/commit_details` for the panel, the comparison in gitmedussa-core `details/mod.rs`). Tests: `tests/graph_multi_select.rs`, `tests/compare_wiring.rs`, `tests/compare_panel.rs`, `tests/file_menu_commit.rs` and gitmedussa-core `tests/details_compare.rs`.

- **Selecting.** Cmd-click (Ctrl-click on Windows) adds a commit row or takes it out; with one commit selected it joins the set. Shift-click selects the commit rows from the anchor to the row clicked, one range whatever its length, rows out of view included; the anchor is the one selected commit, wherever a rebuild or a hide moved it, or else the row last clicked without Shift. A Cmd-click or a Shift-click with nothing selected selects that commit. Two rows or more are one selection of several, `Selection::Several`, whose ends are its highest row (the newest) and its lowest row (the oldest); fewer than two left is one commit or none. Every selected row is washed, in both graphs.
- **The uncommitted row.** A Cmd-click on it does nothing; a Shift range to it ends at the first commit row.
- **Back to one.** A plain click selects that row alone. Up and Down select one commit next to the row last clicked. Escape clears the whole selection; in the one-column graph it closes the diff first, as for one commit. J and K belong to [DES-0139](0139-graph-keys-in-milestone-1.md) (package 5).
- **The request.** One comparison from the oldest end to the newest: the details worker reads both commit objects, then runs the same `git diff-tree` runs as for a commit's file list, given the two ids, so the list goes from the oldest end's tree to the newest's and the oldest commit's own changes are not in it. Identical trees run nothing more. A commit added or removed between the same ends changes only the count in the header and asks nothing again; a late answer for an earlier selection is dropped.
- **The panel.** A heading "Comparing N commits"; then the newest end, an up arrow and the oldest end, each one line with the short hash, a small initials avatar, the subject and the relative date; then the counts and the file list as for a commit. Identical trees say "No differences". No message, no author and date grid, no copy button and no label chips. An end that is a stash row and saved untracked files adds the note "Untracked files of the stash are not compared."
- **Actions.** A file opens its diff at the newest end compared with the oldest end's blob. File history, File blame and a file's history icon start at the newest end. An open diff follows to the new list as it does for another commit. The finder's Copy the commit hash is off while several are selected.
- **Hide and rebuild.** Hiding takes hidden commits out of the selection and keeps the rest at their new rows; a rebuild keeps the selection by commit id and selects it again when the load ends; a click or a jump while the rows are frozen wins over it.
- **File keys** ([DES-0141](0141-arrow-keys-between-files-in-milestone-1.md)) are package 5 and not part of this package.

## Related

- [DES-0137: A diff between two or more commits selected in the graph is placed in milestone 1](0137-multi-commit-diff-in-milestone-1.md)
- [DES-0141: Arrow keys that move between the files of a commit are placed in milestone 1](0141-arrow-keys-between-files-in-milestone-1.md)

Source: the maintainer's answers of 2026-12-15 in the interview for iteration 6 (question dialog), as the orchestrator wrote them down. The maintainer's exact words were not all kept; where the text below is the orchestrator's reading, it says so.

The later decision is from the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.
