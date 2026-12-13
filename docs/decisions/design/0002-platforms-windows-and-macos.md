# DES-0002: gitMedussa is built for Windows and macOS; Linux carries no weight

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Features |
| Applies from | The design round, before iteration 0 |

## Context

A desktop application has to choose which systems it serves, because every look, key and behaviour is tested and tuned on those systems. The project's priorities put one codebase for Windows and macOS third, after speed and a beautiful interface.

## Options considered

The record names no alternatives.

## Decision

Platforms: Windows and macOS. Linux carries no weight in decisions.

## Consequences

Keys are defined in pairs: Cmd on the Mac, Ctrl on Windows (see [DES-0085: Cmd/Ctrl+P opens the finder, Cmd/Ctrl+Shift+P its commands, Cmd/Ctrl+F the search, Cmd/Ctrl+1..9 and Ctrl+Tab switch tabs](0085-keys-finder-search-tabs.md)). Where the two systems differ, both are designed for: for example Windows has no native menu bar in the pinned toolkit ([DES-0044: On Windows, Ctrl+O and the tab "+" open a repository, because there is no native menu bar](0044-opening-on-windows-no-menu-bar.md)) and gets a dark title bar by a Windows call ([DES-0109: On Windows the native title bar is forced dark to match the app](0109-windows-title-bar-dark.md)). A choice that would help only Linux is not a reason to change a design.

## As built

Version 0.5.1 is released for Apple Silicon Macs and for Windows on x64 and ARM64. Nothing of 0.5.1 has been tried on Windows beyond CI, except the dark title bar, which the maintainer saw. See [installing gitMedussa](../../guide/install.md).

## Related

- [DES-0109: On Windows the native title bar is forced dark to match the app](0109-windows-title-bar-dark.md)
- [DES-0044: On Windows, Ctrl+O and the tab "+" open a repository, because there is no native menu bar](0044-opening-on-windows-no-menu-bar.md)

Source: the former design decisions file, section "Product", row "Platforms". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
