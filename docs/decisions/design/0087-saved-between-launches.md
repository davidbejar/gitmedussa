# DES-0087: Open tabs, recent repositories and view choices are saved between launches

| Field | Value |
|---|---|
| Status | Amended by [DES-0121](0121-sizes-saved-one-set.md) |
| Date | 2026-12-10 |
| Decided by | The maintainer |
| Area | Tabs |
| Applies from | Iteration 4 (version 0.4.0) |

## Context

Until iteration 4 nothing survived a restart: view choices and folds lasted until the program quit ([DES-0028: Diff and file-list view choices are remembered until the program quits](0028-view-choices-remembered-until-quit.md), [DES-0049: On first open only Local is unfolded, and folds are kept until the program quits](0049-left-panel-folding.md)). The goal of iteration 4 was to "come back to the same place".

## Options considered

The record names no alternatives.

## Decision

Saved between launches: The open tabs, the active tab, 10 recent repositories, and the view choices (diff mode, word diff, ignore whitespace, Path/Tree, column widths, panel folding). At launch only the active tab loads; the others show their name and load when first selected. A tab whose folder is gone, or is no longer a Git repository, keeps its tab and shows the existing message page with Close and Choose folder. The file and its format are in the [architecture decisions](../../architecture/decisions.md).

## Consequences

A start with many saved tabs costs only the active one. A settings file is written to the per-user application folder, never inside a repository.

## As built

The working choices of the build are in [DES-0088: View choices and column widths are saved once for the app, not per repository](0088-view-choices-saved-once.md) and [DES-0092: What is saved, when it is written, and how a settings file is restored](0092-saving-restoring-working-choices.md). Fix round 0.5.1 added the sizes of the dividers and the left panel's collapsed state ([DES-0121: Panel sizes and collapsed states are saved, one set for all tabs, across restarts](0121-sizes-saved-one-set.md)). Every key of the file is described in [the settings file](../../development/settings-file.md); see also [settings](../../guide/settings.md).

## Related

- [DES-0028: Diff and file-list view choices are remembered until the program quits](0028-view-choices-remembered-until-quit.md)
- [DES-0092: What is saved, when it is written, and how a settings file is restored](0092-saving-restoring-working-choices.md)
- [DES-0121: Panel sizes and collapsed states are saved, one set for all tabs, across restarts](0121-sizes-saved-one-set.md)

Source: the former design decisions file, section "Iteration 4: search, finder, command palette, tabs", row "Saved between launches". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
