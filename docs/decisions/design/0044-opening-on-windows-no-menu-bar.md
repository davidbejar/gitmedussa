# DES-0044: On Windows, Ctrl+O and the tab "+" open a repository, because there is no native menu bar

| Field | Value |
|---|---|
| Status | Working choice, not confirmed |
| Date | 2026-12-05 |
| Decided by | The package's author (a PROPOSAL the maintainer confirms) |
| Area | Interaction |
| Applies from | Iteration 2 |

## Context

The maintainer decided that another repository is opened from File > Open Repository, Cmd+O / Ctrl+O, the "+" beside the tab, or "Close repository" ([DES-0030: Another repository is opened from File > Open Repository, Cmd+O / Ctrl+O or the "+" beside the tab](0030-opening-another-repository.md)). The version of the GPUI toolkit the product pins draws no menu bar on Windows.

## Options considered

The record names no alternatives.

## Decision

Opening on Windows: PROPOSAL: no native menu bar in the pinned GPUI; Ctrl+O and the tab "+" open, the tab "×" closes.

## Consequences

On Windows every menu item needs another way in. The same gap later led to an "About gitMedussa" finder command ([DES-0094: About is reached from the Mac's application menu and from a finder command on both systems](0094-reaching-about.md)).

## As built

Windows still has no menu bar in 0.5.1: shortcuts, the tab "+", the toolbar and the finder do that work. See [keyboard shortcuts](../../guide/shortcuts.md).

## Related

- [DES-0030: Another repository is opened from File > Open Repository, Cmd+O / Ctrl+O or the "+" beside the tab](0030-opening-another-repository.md)
- [DES-0094: About is reached from the Mac's application menu and from a finder command on both systems](0094-reaching-about.md)
- [DES-0002: gitMedussa is built for Windows and macOS; Linux carries no weight](0002-platforms-windows-and-macos.md)

Source: the former design decisions file, section "Built in iteration 2: proposals the maintainer confirms", row "Opening on Windows". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
