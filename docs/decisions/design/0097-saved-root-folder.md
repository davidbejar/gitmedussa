# DES-0097: A loaded tab is saved with the repository's root folder, not the folder that was opened

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-11 |
| Decided by | The maintainer |
| Area | Tabs |
| Applies from | Fix round after iteration 4 (version 0.4.1) |

## Context

A user can open a subfolder of a repository; it opens the repository ([DES-0086](0086-tabs-background-loaded.md)). Before 0.4.1 the saved tab kept the subfolder.

## Options considered

The record names no alternatives.

## Decision

Saved root: Once a tab has loaded, the saved tab and the recent-repositories entry hold the repository's root folder, not the folder that was opened. The bug this fixes: a restored tab that was opened from a subfolder showed the subfolder's name until it loaded.

## Consequences

A restored tab shows the repository's name from the start.

## As built

The record does not name the code that does this. See [tabs](../../guide/tabs.md).

## Related

- [DES-0086: A background tab stays loaded, and opening an open folder switches to its tab](0086-tabs-background-loaded.md)
- [DES-0091: New tabs go last, closing shows the right neighbour, and tabs shrink to 100 px before the strip scrolls](0091-tabs-working-choices.md)

Source: the former design decisions file, section "Fix round after iteration 4 (0.4.1): About, search arrows, saved root", row "Saved root". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
