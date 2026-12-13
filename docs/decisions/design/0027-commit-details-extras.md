# DES-0027: Commit details let you jump to a parent, copy the hash and see lines added and removed per file

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-04 |
| Decided by | The maintainer |
| Area | Panels |
| Applies from | Iteration 2 |

## Context

The right panel shows the selected commit's author, date, message, parents and changed files. The interview asked which small extras to add to it.

## Options considered

Keyboard up and down in the file list was offered and not chosen. The record gives no reason.

## Decision

Commit details extras: Click a parent to jump to it; copy the hash; lines added and removed per file. Keyboard up/down in the file list was not chosen.

## Consequences

The file list is used with the mouse. A copy button was built once and used here and on the commit-graph hint ([DES-0029: The commit-graph hint has a copy button only; gitMedussa does not run the command](0029-commit-graph-hint-copy-only.md)).

## As built

The copy button shows "✓ Copied" for 1.5 seconds ([`shell/copy_button.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/copy_button.rs)); the working choice of iteration 2 had been no feedback ([DES-0041: The details panel adds a Committer row, the UTC offset, line counts and notes for special changes](0041-details-panel-additions.md)). See [commit details and the diff](../../guide/commit-details-and-diff.md).

## Related

- [DES-0041: The details panel adds a Committer row, the UTC offset, line counts and notes for special changes](0041-details-panel-additions.md)
- [DES-0039: The details panel has a fixed header, a scrolling message and a separately scrolling file list](0039-details-panel-layout.md)

Source: the former design decisions file, section "Iteration 2: commit details and the diff views", row "Commit details extras". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
