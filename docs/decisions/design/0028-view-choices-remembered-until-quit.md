# DES-0028: Diff and file-list view choices are remembered until the program quits

| Field | Value |
|---|---|
| Status | Superseded by [DES-0087](0087-saved-between-launches.md) |
| Date | 2026-12-04 |
| Decided by | The maintainer |
| Area | Diff |
| Applies from | Iteration 2; saved between launches from iteration 4 |

## Context

The diff view has choices: the diff mode (unified, split or inline), word diff, ignore whitespace, and Path or Tree for the file list. Iteration 2 had no settings file.

## Options considered

The record names no alternatives.

## Decision

View choices: Diff mode, word diff, ignore whitespace and Path/Tree are remembered until the program quits. Remembering across restarts comes in a later iteration.

## Consequences

A choice made on one commit holds for the next commit, until the program quits.

## As built

Replaced in iteration 4: the view choices are saved between launches ([DES-0087](0087-saved-between-launches.md), [DES-0092](0092-saving-restoring-working-choices.md)); they are held in [`diff/choices.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/diff/choices.rs). See [settings](../../guide/settings.md).

## Related

- [DES-0087: Open tabs, recent repositories and view choices are saved between launches](0087-saved-between-launches.md)
- [DES-0024: The file list has both Path and Tree views, with a switch](0024-path-and-tree-file-list.md)

Source: the former design decisions file, section "Iteration 2: commit details and the diff views", row "View choices". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
