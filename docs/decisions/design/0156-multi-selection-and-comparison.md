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

## Consequences

Staffing: the multi-selection is written by Opus at high effort and reviewed by a second Opus.

## As built

Not built yet.

## Related

- [DES-0137: A diff between two or more commits selected in the graph is placed in milestone 1](0137-multi-commit-diff-in-milestone-1.md)
- [DES-0141: Arrow keys that move between the files of a commit are placed in milestone 1](0141-arrow-keys-between-files-in-milestone-1.md)

Source: the maintainer's answers of 2026-12-15 in the interview for iteration 6 (question dialog), as the orchestrator wrote them down. The maintainer's exact words were not all kept; where the text below is the orchestrator's reading, it says so.
