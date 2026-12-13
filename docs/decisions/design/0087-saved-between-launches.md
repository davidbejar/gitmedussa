# DES-0087: Open tabs, recent repositories and view choices are saved between launches

| Field | Value |
|---|---|
| Status | Amended by [DES-0121](0121-sizes-saved-one-set.md) |
| Date | 2026-12-10 |
| Decided by | The maintainer |
| Area | Tabs |
| Applies from | Iteration 4 (version 0.4.0) |

## Context

Until iteration 4 nothing survived a restart: view choices and folds lasted until the program quit ([DES-0028](0028-view-choices-remembered-until-quit.md), [DES-0049](0049-left-panel-folding.md)). The goal of iteration 4 was to "come back to the same place".

## Options considered

The record names no alternatives.

## Decision

Saved between launches: The open tabs, the active tab, 10 recent repositories, and the view choices (diff mode, word diff, ignore whitespace, Path/Tree, column widths, panel folding). At launch only the active tab loads; the others show their name and load when first selected. A tab whose folder is gone, or is no longer a Git repository, keeps its tab and shows the existing message page with Close and Choose folder. The file and its format are in [ADR-0102](../adr/0102-save-the-session-in-one-small-text-file.md).

## Consequences

At launch only the active tab loads. A settings file is written to the per-user application folder, never inside a repository.

## As built

The working choices of the build are in [DES-0088](0088-view-choices-saved-once.md) and [DES-0092](0092-saving-restoring-working-choices.md). Restoring is in [`session/restore.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/session/restore.rs). Fix round 0.5.1 added the sizes of the dividers and the left panel's collapsed state ([DES-0121](0121-sizes-saved-one-set.md)). The decision's words "Close and Choose folder" no longer match the page: in 0.5.1 this page offers Retry, Show the rows loaded (only when part of the history is loaded) and Open another folder; the tab is closed with its own close control or Cmd/Ctrl+W ([`shell/notices.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/notices.rs)). Every key of the file is described in [the settings file](../../development/settings-file.md); see also [settings](../../guide/settings.md).

## Related

- [DES-0028: Diff and file-list view choices are remembered until the program quits](0028-view-choices-remembered-until-quit.md)
- [DES-0092: Settings are written 0.4 s after a change, off the main thread, and an unreadable file is kept, not replaced](0092-saving-restoring-working-choices.md)
- [DES-0121: Panel sizes and collapsed states are saved, one set for all tabs, across restarts](0121-sizes-saved-one-set.md)

Source: the former design decisions file, section "Iteration 4: search, finder, command palette, tabs", row "Saved between launches". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
