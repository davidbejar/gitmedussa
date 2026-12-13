# DES-0060: An untracked folder is one row that opens with a chevron

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Panels |
| Applies from | Iteration 3 |

## Context

Git reports a new folder that holds only untracked files as one entry.

## Options considered

The record names no alternatives.

## Decision

Untracked folders: An untracked folder is one row. It opens and closes with a chevron like the folder rows of the Tree view, and its files are listed only when it is opened.

## Consequences

The files of an untracked folder are listed only when it is opened.

## As built

An untracked folder counts as one in the row's counts, and the 1,000 limit also applies inside it ([DES-0062](0062-uncommitted-lists-details.md)). Its files are read in the core ([`work_tree/folder.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/work_tree/folder.rs)). See [commit details and the diff](../../guide/commit-details-and-diff.md).

## Related

- [DES-0059: The right panel lists uncommitted changes as Staged, Unstaged and Untracked, at most 1,000 files each](0059-three-lists.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Untracked folders". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
