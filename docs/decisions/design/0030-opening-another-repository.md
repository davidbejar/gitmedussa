# DES-0030: Another repository is opened from File > Open Repository, Cmd+O / Ctrl+O or the "+" beside the tab

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-04 |
| Decided by | The maintainer |
| Area | Interaction |
| Applies from | Iteration 2 |

## Context

After trying iteration 1 the maintainer found that an open repository could not be swapped for another: the folder picker was reachable only from the welcome screen and from the error messages, so he had to quit and start again (roadmap, open points).

## Options considered

The record names no alternatives.

## Decision

Opening another repository: File > Open Repository, Cmd+O / Ctrl+O, the "+" beside the tab, and "Close repository", which returns to the welcome screen. Tabs come in iteration 4 (decisions of 2026-12-10 below).

## Consequences

Until iteration 4 there was one repository at a time. On Windows there is no native menu bar in the pinned toolkit, so the keys and the tab "+" do the work ([DES-0044: On Windows, Ctrl+O and the tab "+" open a repository, because there is no native menu bar](0044-opening-on-windows-no-menu-bar.md)).

## As built

Since tabs came in iteration 4, the macOS File menu has "Open Repository…" and "Close Tab" ([DES-0086: A background tab stays loaded, and opening an open folder switches to its tab](0086-tabs-background-loaded.md), [DES-0091: How tabs are added, closed, sized, scrolled and matched to repositories](0091-tabs-working-choices.md)). See [tabs](../../guide/tabs.md).

## Related

- [DES-0021: A repository is opened with the system folder picker, from a welcome screen, or by a path on the command line](0021-opening-a-repository.md)
- [DES-0044: On Windows, Ctrl+O and the tab "+" open a repository, because there is no native menu bar](0044-opening-on-windows-no-menu-bar.md)
- [DES-0086: A background tab stays loaded, and opening an open folder switches to its tab](0086-tabs-background-loaded.md)

Source: the former design decisions file, section "Iteration 2: commit details and the diff views", row "Opening another repository". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
