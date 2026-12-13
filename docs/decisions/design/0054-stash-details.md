# DES-0054: Selecting a stash shows its message, date, branch and one list of everything it holds

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Panels |
| Applies from | Iteration 3 |

## Context

A stash holds changes to the index, changes to working files and, optionally, untracked files, in separate internal commits. The right panel has to show what a stash contains.

## Options considered

The record names no alternatives.

## Decision

Stash details: Selecting a stash shows its message, date and branch, and one file list with everything the stash holds, the untracked files it saved included. Each file opens its diff against the commit the stash was made on.

## Consequences

The panel shows one list, not Git's internal split.

## As built

The panel is [`shell/stash_details/view.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/stash_details/view.rs). The list is capped at 1,000 files (accepted on 2026-12-08, roadmap). A stash file's right-click menu has only "Copy file path", because a stash file has no history of its own ([file menu note](../../design/notes/file-context-menu.md)). See [commit details and the diff](../../guide/commit-details-and-diff.md).

## Related

- [DES-0053: Each stash is its own row in the graph, attached to the commit it was made on](0053-stash-rows-in-graph.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Stash details". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
