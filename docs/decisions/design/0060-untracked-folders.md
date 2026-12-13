# DES-0060: An untracked folder is one row that opens with a chevron

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Panels |
| Applies from | Iteration 3 |

## Context

Git reports a new folder that holds only untracked files as one entry. Listing every file inside it up front could mean thousands of rows (a build folder, for example).

## Options considered

The record names no alternatives.

## Decision

Untracked folders: An untracked folder is one row. It opens and closes with a chevron like the folder rows of the Tree view, and its files are listed only when it is opened.

## Consequences

The contents of an untracked folder are read only when asked for.

## As built

An untracked folder counts as one in the row's counts, and the 1,000 limit also applies inside it ([DES-0062: Conflicted files go in Unstaged, counts stay exact, and the three lists get the Path/Tree switch](0062-uncommitted-lists-details.md)).

## Related

- [DES-0059: The right panel lists uncommitted changes as Staged, Unstaged and Untracked, at most 1,000 files each](0059-three-lists.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Untracked folders". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
