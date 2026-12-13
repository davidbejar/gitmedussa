# DES-0121: Panel sizes and collapsed states are saved, one set for all tabs, across restarts

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-12 |
| Decided by | The maintainer |
| Area | Layout |
| Applies from | Fix round 0.5.1 |

## Context

Since iteration 4 the view choices and the graph's column widths are saved once for the app ([DES-0087: Open tabs, recent repositories and view choices are saved between launches](0087-saved-between-launches.md), [DES-0088: View choices and column widths are saved once for the app, not per repository](0088-view-choices-saved-once.md)). Fix round 0.5.1 added more sizes and a collapsible left panel.

## Options considered

The record names no alternatives.

## Decision

Saved state: Sizes and collapsed states are saved in the settings file, one set for all tabs, and kept across restarts.

## Consequences

A size set in one tab holds in all tabs and after a restart.

## As built

A size is saved once at the end of a drag, not while it moves, and a size equal to its default is saved as nothing. The left panel's collapsed state is saved (`layout.left_collapsed`). The right panel's collapse is not saved: its state follows the selection, which conflicts with the words of this decision; that is open for the maintainer ([DES-0128: Open: should a details panel closed or opened by hand stay so across selection changes and restarts?](0128-open-manual-details-choice-persists.md)). The graph keeps its own `columns.*` keys; the history list and the gutter use `layout.history_list` and `layout.blame_gutter`. See [the settings file](../../development/settings-file.md) and [settings](../../guide/settings.md).

## Related

- [DES-0087: Open tabs, recent repositories and view choices are saved between launches](0087-saved-between-launches.md)
- [DES-0128: Open: should a details panel closed or opened by hand stay so across selection changes and restarts?](0128-open-manual-details-choice-persists.md)
- [DES-0120: Each divider has a minimum and a maximum, a double-click resets it, and a narrow window shrinks panels without overwriting saved sizes](0120-divider-limits.md)

Source: the former design decisions file, section "Fix round 0.5.1: decisions of 2026-12-12", row "Saved state". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
