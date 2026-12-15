# DES-0139: J and K, and keys to jump to the first and the last commit, are placed in milestone 1

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-13 (design decided 2026-12-15) |
| Decided by | The maintainer (the design: interview for iteration 6, 2026-12-15) |
| Area | Graph |
| Applies from | Iteration 6 (version 0.6.0) |

## Context

The January 2017 shortcut list of early GitKraken has J or Down and K or Up for the next and previous commit, and Cmd+Up / Cmd+Down (Ctrl+Home / Ctrl+End on Windows) for the first and last commit; the research gives no version in which they arrived ([research](../../research/early-gitkraken-features-and-design.md)). In gitMedussa 0.5.1, Up and Down select the row above or below, and the graph has no Page Up, Page Down, Home or End keys ([The commit graph](../../guide/graph.md#select-a-commit-and-move-around)). The maintainer placed it in milestone 1 because it only reads, the same reason that moved file history and blame into milestone 1 ([ADR-0024](../adr/0024-build-milestone-1-as-a-read-only-viewer.md)).

## Options considered

The record names no alternatives.

## Decision

Milestone 1 gets these keys in the graph: J and K for the next and the previous commit (as Down and Up); Cmd+Up and Cmd+Down on the Mac, and Ctrl+Home and Ctrl+End on Windows, for the first and the last commit; and plain Home and End, Page Up and Page Down.

## Consequences

Built in iteration 6 (version 0.6.0); the design was decided in the interview of 2026-12-15 and is stated under Decision.

## As built

Built in iteration 6 (version 0.6.0), in the graph view (`crates/gitmedussa/src/graph/view.rs`):

- One action with data, `MoveSelection(Jump)`, bound in the key context `GraphView`: **J** and **K**, Down and Up (`Jump::Next` and `Jump::Previous`), Home and Cmd+Up on macOS or Ctrl+Home elsewhere (`First`), End and Cmd+Down on macOS or Ctrl+End elsewhere (`Last`), Page Up and Page Down (`PageUp`, `PageDown`). One action instead of six, so that the view registers one listener per frame (the allocation bounds of `tests/graph_alloc.rs` are unchanged).
- Every key goes through `move_selection_to`: the selection moves over the list rows (the uncommitted row, when shown, is list row 0), keeps the row in view, and a selection of several commits becomes one commit, stepping from the row last clicked. It works on the list map, not on a scan: a key costs a constant amount of work at 100,000 rows. With branches hidden the rows are the rows shown. First and Last also work with nothing selected.
- A page is the rows in view less one (at least one), read from the scroll handle's viewport height and the row height.
- The keys act only when the graph has the keyboard; a typed j or k in the search box or the finder goes into the box (tested).

## Related

- [ADR-0125: Add further feature iterations to milestone 1 before its code review and documentation iterations](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)
- [DES-0006: The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements](0006-base-scope-early-gitkraken.md)

Source: the maintainer's decisions of 2026-12-13, taken in conversation with the orchestrator, and recorded on the [roadmap](../../project/roadmap.md). The maintainer's exact words were not written down; the decision is given here as the orchestrator relayed it.
