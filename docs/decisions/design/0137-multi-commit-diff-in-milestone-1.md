# DES-0137: A diff between two or more commits selected in the graph is placed in milestone 1

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-13 (design decided 2026-12-15) |
| Decided by | The maintainer (the design: interview for iteration 6, 2026-12-15) |
| Area | Diff |
| Applies from | Iteration 6 (version 0.6.0) |

## Context

In early GitKraken, 1.3.0 (9 May 2016) brought multi-select of commits with Cmd/Ctrl-click and Shift-click to diff ranges; the research adds that Shift-clicking two commits diffs between them, and three or more give a combined diff ([research](../../research/early-gitkraken-features-and-design.md)). gitMedussa 0.5.1 selects one commit at a time. The maintainer placed it in milestone 1 because it only reads, the same reason that moved file history and blame into milestone 1 ([ADR-0024](../adr/0024-build-milestone-1-as-a-read-only-viewer.md)).

## Options considered

Two rules were given on 2026-12-15. The first said the diff is combined from the parent of the oldest commit, with a notice for gaps; the maintainer corrected it the same day, and that answer is void. The rule under Decision stands. The record names no other alternatives.

## Decision

Milestone 1 gets a diff between selected commits. Cmd/Ctrl-click adds or removes a commit from the selection, and Shift-click selects a range. Any selection of two or more commits shows one diff from the oldest selected commit to the newest, with the oldest commit's own changes not included, whether there are gaps or not and whether the commits are on one branch or not. The header names the two ends. There is no notice and no check for consecutive commits. The ends are found by position in the graph: the lowest row is the oldest. Only commits and stash rows can be selected in version 0.6.0; the "Uncommitted changes" row as the newest end (pairs and consecutive runs) comes in version 0.7.0 ([ADR-0127](../adr/0127-number-the-second-further-feature-iteration-0-7-0.md)). The keys, Esc and the details of the comparison are in [DES-0156](0156-multi-selection-and-comparison.md).

## Later decision (2027-01-01)

The "Uncommitted changes" row can be the newest end of a multi-selection from version 0.7.0:

- The maintainer chose "From the oldest commit to the working folder": one diff from the oldest selected commit to the working folder, staged and unstaged changes together, untracked files listed as added, refreshed when the working folder changes.
- Asked which selections may include the row, the maintainer chose "Like any row: gaps allowed". This widens "pairs and consecutive runs" above.
- Asked about Shift-click, the maintainer chose "Still skipped by Shift": a Shift range never includes the row, which joins a selection only by Cmd/Ctrl-click ([DES-0156](0156-multi-selection-and-comparison.md#later-decision-2027-01-01)).

## Consequences

Built in iteration 6 (version 0.6.0) for commits and stash rows. The "Uncommitted changes" end is planned for [iteration 7](../../project/iterations/iteration-7.md) and is not built.

## As built

Built in iteration 6 (version 0.6.0). The selection, the request, the panel and the actions are described under "As built" in [DES-0156](0156-multi-selection-and-comparison.md). In short: Cmd-click (Ctrl-click on Windows) and Shift-click select two or more commits or stash rows; the details panel shows one comparison from the oldest selected commit to the newest, found by row, with the oldest commit's own changes left out, gaps and branches ignored, and no notice. The panel's heading is "Comparing N commits" and it shows both ends. The "Uncommitted changes" row cannot be selected with others. Tests: `tests/graph_multi_select.rs`, `tests/compare_wiring.rs`, `tests/compare_panel.rs`.

## Related

- [ADR-0125: Add further feature iterations to milestone 1 before its code review and documentation iterations](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)
- [DES-0006: The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements](0006-base-scope-early-gitkraken.md)

Source: the maintainer's decisions of 2026-12-13, taken in conversation with the orchestrator, and recorded on the [roadmap](../../project/roadmap.md). The maintainer's exact words were not written down; the decision is given here as the orchestrator relayed it.

The later decision is from the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.
