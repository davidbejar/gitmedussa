# DES-0017: The mockups of the menus, diff, history and blame, merge tool, rebase and finder are approved as designed

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Layout |
| Applies from | The design round, before iteration 0 |

## Context

After the main window, the design round drew the screens for the rest of the feature vision ([DES-0006: The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements](0006-base-scope-early-gitkraken.md), [DES-0007: Repository tabs, split and inline diffs, word-level diff and interactive rebase are added from later eras](0007-later-era-extras.md)), so that each iteration could be built against an approved picture.

## Options considered

The record names no alternatives.

## Decision

Screens and interactions: The mockups of the right-click and drag-and-drop menus, the diff view (unified, split, inline, word-level), file history and blame, the merge conflict tool, interactive rebase, and the fuzzy finder and command palette are approved as designed. The blame file view is left as drawn; panel widths are tuned in the real application. Sources: [docs/design/mockup](../../design/mockup/README.md).

## Consequences

Each iteration names its mockup screen and records where the build differs from it. Panel widths are not fixed by the mockups: they were tuned in the application, and since fix round 0.5.1 the user can drag them ([DES-0119: The side panels, the history list, the blame gutter and the graph's columns have draggable edges](0119-draggable-dividers.md)).

## As built

The approved mockups are [`Menus.dc.html`](https://github.com/davidbejar/gitmedussa/blob/main/docs/design/mockup/Menus.dc.html), [`Diff.dc.html`](https://github.com/davidbejar/gitmedussa/blob/main/docs/design/mockup/Diff.dc.html), [`History.dc.html`](https://github.com/davidbejar/gitmedussa/blob/main/docs/design/mockup/History.dc.html), [`MergeTool.dc.html`](https://github.com/davidbejar/gitmedussa/blob/main/docs/design/mockup/MergeTool.dc.html), [`Rebase.dc.html`](https://github.com/davidbejar/gitmedussa/blob/main/docs/design/mockup/Rebase.dc.html) and [`Finder.dc.html`](https://github.com/davidbejar/gitmedussa/blob/main/docs/design/mockup/Finder.dc.html). The diff, history and blame, and finder screens are built; the menus are built only for files ([DES-0099: A file's history is opened from the diff header, a row icon or a three-item right-click menu](0099-history-ways-in.md)); the merge tool and rebase change the repository and wait for a later milestone.

## Related

- [DES-0015: The main window mockup is approved as the look and feel](0015-main-window-mockup-approved.md)
- [DES-0014: Designs are reviewed as interactive HTML mockups, iterated until approved](0014-design-review-interactive-mockups.md)

Source: the former design decisions file, section "Look and feel", row "Screens and interactions". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
