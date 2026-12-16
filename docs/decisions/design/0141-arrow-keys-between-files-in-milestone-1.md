# DES-0141: Arrow keys that move between the files of a commit are placed in milestone 1

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-13 (design decided 2026-12-15) |
| Decided by | The maintainer (the design: interview for iteration 6, 2026-12-15) |
| Area | Interaction |
| Applies from | Iteration 6 (version 0.6.0) |

## Context

In early GitKraken, arrow keys switched files within a commit from 1.3.0 (9 May 2016) ([research](../../research/early-gitkraken-features-and-design.md)). In gitMedussa 0.5.1 the file lists have no keyboard movement ([Commit details and diffs](../../guide/commit-details-and-diff.md)). The maintainer placed it in milestone 1 because it only reads, the same reason that moved file history and blame into milestone 1 ([ADR-0024](../adr/0024-build-milestone-1-as-a-read-only-viewer.md)).

## Options considered

The record names no alternatives.

## Decision

In the file list of a commit, a stash, the uncommitted changes and a comparison, Up and Down (and J and K) move between the files, and Enter opens a file. The file list keeps the keys after Enter, so Up and Down also switch the open diff. Right or Tab hands the keys to the diff, and Left hands them back to the file list. Left or Esc in the file list goes back to the graph.

## Consequences

Built in iteration 6 (version 0.6.0); the design was decided in the interview of 2026-12-15 and is stated under Decision.

## As built

Built in iteration 6 (version 0.6.0). The shared part is `crates/gitmedussa/src/shell/file_list.rs`; the window's part is `crates/gitmedussa/src/main_window/file_list_keys.rs`:

- The three panels that list files (the commit details, which also shows a comparison; the stash; the uncommitted changes with its three lists) implement `FileList` and give the element of their list `file_list::attach`: key context `FileList`, a focus handle (`files_focus`), and the actions Up, Down, J, K (`PreviousFile`, `NextFile`) and Enter (`OpenFile`). A move marks the file (the mark is the panel's selected file) and keeps it in view; it opens nothing by itself. The uncommitted panel's three lists are one sequence (Staged, Unstaged, Untracked); directory rows, an untracked folder and the "and N more" notes are passed over.
- A move or an open tells the window with `FileListUsed`. The window remembers the list (for the diff's Left key) and, when the mark moved and a diff is open, opens the marked file: the diff follows.
- A click on a file row opens its diff as before and then gives its list the keyboard (`keep_keys`, after the effects of the click have run). Enter does the same: the list keeps the keys. A press anywhere else in the panel still gives the keys to the open diff or the graph, as before.
- Right and Tab give the keys to the open diff, Left in the list gives them to the graph (the diff stays open), Escape in the list closes the open diff and gives the keys to the graph (its Escape then clears the selection), and Left in the diff gives the keys back to the list that opened it. These are one action with data, `HandOver(To)`, handled once by the window.
- Page Up, Page Down, Home and End in a list (decided 2026-12-16) scroll the open diff exactly as they do when the diff has the keys, and the list keeps the keys; with no diff open they do nothing. They are bound in the `FileList` context to `HandOver(To::ScrollDiff(Scroll))`, so the same one action carries them (no new listener per frame), and the window calls `DiffView::scroll_key`, which the diff's own four actions call too.
- A list that has the keys while the right panel is collapsed gives them to the diff or the graph at the next draw, so that the window's keys keep working.

## Related

- [ADR-0125: Add further feature iterations to milestone 1 before its code review and documentation iterations](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)
- [DES-0006: The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements](0006-base-scope-early-gitkraken.md)

Source: the maintainer's decisions of 2026-12-13, taken in conversation with the orchestrator, and recorded on the [roadmap](../../project/roadmap.md). The maintainer's exact words were not written down; the decision is given here as the orchestrator relayed it.
