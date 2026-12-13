# DES-0040: The commit file list gets a Path/Tree switch, and its tree is flat with one row per folder

| Field | Value |
|---|---|
| Status | Working choice, not confirmed |
| Date | 2026-12-05 |
| Decided by | The package's author (a PROPOSAL, for the maintainer to confirm) |
| Area | Panels |
| Applies from | Iteration 2 |

## Context

The maintainer decided that the file list has Path and Tree views with a switch ([DES-0024](0024-path-and-tree-file-list.md)). The mockup draws the switch only on the staging panel, so its form on the commit panel had to be chosen.

## Options considered

The record names no alternatives.

## Decision

Path/Tree switch: PROPOSAL: the mockup's commit panel has none (only staging has). The Tree view follows the staging tree, flat, one row per folder with its full path.

## Consequences

The tree is one level deep: each folder is a row with its full path, and its files are listed under it.

## As built

In use in 0.5.1, also for stashes and the uncommitted lists ([`file_list.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/file_list.rs)). See [commit details and the diff](../../guide/commit-details-and-diff.md).

## Related

- [DES-0024: The file list has both Path and Tree views, with a switch](0024-path-and-tree-file-list.md)

Source: the former design decisions file, section "Built in iteration 2: proposals the maintainer confirms", row "Path/Tree switch". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
