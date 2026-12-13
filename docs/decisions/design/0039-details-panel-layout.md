# DES-0039: The details panel has a fixed header, a scrolling message and a separately scrolling file list

| Field | Value |
|---|---|
| Status | Working choice, not confirmed |
| Date | 2026-12-05 |
| Decided by | The package's author (a PROPOSAL, for the maintainer to confirm) |
| Area | Panels |
| Applies from | Iteration 2 |

## Context

The right panel shows a commit's header (author, date, hash, parents), its message and its changed files. In the mockup the whole column scrolls as one.

## Options considered

The mockup's single scrolling column and the built split. The record gives no reason.

## Decision

Details panel layout: PROPOSAL: fixed header, scrolling message block, separately scrolling file list (the mockup scrolls one column). Folder rows are 28 px (mockup 26).

## Consequences

The header stays in view while the user scrolls a long file list.

## As built

In use in 0.5.1 ([`shell/commit_details/view.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/commit_details/view.rs)). See [commit details and the diff](../../guide/commit-details-and-diff.md).

## Related

- [DES-0027: Commit details let you jump to a parent, copy the hash and see lines added and removed per file](0027-commit-details-extras.md)
- [DES-0041: The details panel adds a Committer row, the UTC offset, line counts and notes for special changes](0041-details-panel-additions.md)

Source: the former design decisions file, section "Built in iteration 2: proposals the maintainer confirms", row "Details panel layout". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
