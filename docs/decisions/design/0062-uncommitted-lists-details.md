# DES-0062: Conflicted files go in Unstaged, counts stay exact, and the three lists get the Path/Tree switch

| Field | Value |
|---|---|
| Status | Working choice, not confirmed |
| Date | 2026-12-06 |
| Decided by | A PROPOSAL of the interview's record, the working choice until the maintainer confirms it |
| Area | Panels |
| Applies from | Iteration 3 |

## Context

The three lists of uncommitted changes ([DES-0059: The right panel lists uncommitted changes as Staged, Unstaged and Untracked, at most 1,000 files each](0059-three-lists.md)) left some details open: where a conflicted file goes, what the counts mean when a list is cut, and whether the lists get the commit panel's Path/Tree switch.

## Options considered

The record names no alternatives.

## Decision

Details of the lists: PROPOSAL: conflicted files appear in the Unstaged list. The counts on the row are exact even when a list is cut at 1,000, and an untracked folder counts as one. The 1,000 limit also applies inside an opened untracked folder. The three lists get the same Path/Tree switch as the commit file list.

## Consequences

The graph row's counts can be larger than what the lists show.

## As built

In use in 0.5.1. The Path or Tree choice of the uncommitted lists is saved between launches ([DES-0092: What is saved, when it is written, and how a settings file is restored](0092-saving-restoring-working-choices.md)).

## Related

- [DES-0059: The right panel lists uncommitted changes as Staged, Unstaged and Untracked, at most 1,000 files each](0059-three-lists.md)
- [DES-0024: The file list has both Path and Tree views, with a switch](0024-path-and-tree-file-list.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Details of the lists". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
