# DES-0059: The right panel lists uncommitted changes as Staged, Unstaged and Untracked, at most 1,000 files each

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Panels |
| Applies from | Iteration 3 |

## Context

When the user selects the work-in-progress row, the right panel shows what is uncommitted. Early GitKraken's staging panel had "Unstaged Files (n)" above "Staged Files (n)" ([research](../../research/early-gitkraken-features-and-design.md)).

## Options considered

The record names no alternatives.

## Decision

The three lists: The right panel has three lists, Staged, Unstaged and Untracked. Ignored files are never shown. Each list shows at most 1,000 files, then "and N more".

## Consequences

A file past the first 1,000 entries has no row in the file history's uncommitted row either ([history uncommitted row note](../../design/notes/history-uncommitted-row.md)).

## As built

The lists are [`shell/uncommitted/view.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/uncommitted/view.rs). See [commit details and the diff](../../guide/commit-details-and-diff.md).

## Related

- [DES-0060: An untracked folder is one row that opens with a chevron](0060-untracked-folders.md)
- [DES-0062: Conflicted files go in Unstaged, counts stay exact, and the three lists get the Path/Tree switch](0062-uncommitted-lists-details.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "The three lists". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
