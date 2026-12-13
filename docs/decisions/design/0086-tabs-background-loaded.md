# DES-0086: A background tab stays loaded, and opening an open folder switches to its tab

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-10 |
| Decided by | The maintainer |
| Area | Tabs |
| Applies from | Iteration 4 (version 0.4.0) |

## Context

Repository tabs were added from a later era of GitKraken ([DES-0007: Repository tabs, split and inline diffs, word-level diff and interactive rebase are added from later eras](0007-later-era-extras.md)). A tab that is not shown can either keep its repository in memory or drop it and load again when selected.

## Options considered

The record names no alternatives.

## Decision

Tabs: A background tab stays loaded, so switching is instant. Opening a folder that is already open switches to its tab (a subfolder of an open repository counts as the same repository).

## Consequences

Each open tab holds its repository in memory. The memory with three tabs open is recorded by the benchmark, not gated. File watching goes on in a background tab, and its refresh runs when the tab is selected again (roadmap).

## As built

The detailed behaviour (where a new tab goes, closing, middle click, widths) is in [DES-0091: How tabs are added, closed, sized, scrolled and matched to repositories](0091-tabs-working-choices.md). See [tabs](../../guide/tabs.md).

## Related

- [DES-0091: How tabs are added, closed, sized, scrolled and matched to repositories](0091-tabs-working-choices.md)
- [DES-0087: Open tabs, recent repositories and view choices are saved between launches](0087-saved-between-launches.md)
- [DES-0097: A loaded tab is saved with the repository's root folder, not the folder that was opened](0097-saved-root-folder.md)

Source: the former design decisions file, section "Iteration 4: search, finder, command palette, tabs", row "Tabs". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
