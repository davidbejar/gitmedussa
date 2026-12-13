# DES-0094: About is reached from the Mac's application menu and from a finder command on both systems

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-11 |
| Decided by | The maintainer |
| Area | Interaction |
| Applies from | Fix round after iteration 4 (version 0.4.1) |

## Context

On the Mac, About traditionally sits in the application menu. Windows has no menu bar in the pinned toolkit ([DES-0044](0044-opening-on-windows-no-menu-bar.md)).

## Options considered

The record names no alternatives.

## Decision

Reaching About: From "About gitMedussa" above Quit in the Mac's application menu, and from an "About gitMedussa" finder command on both systems.

Reaching About, reason: Note, not a decision: Windows has no menu bar, which is why the finder command exists; the maintainer chose it knowing this.

## Consequences

On Windows the only way to the About card is the finder.

## As built

No key is bound to About ([DES-0098](0098-about-dialog-working-choices.md)). The menu is set up in [`main_window.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/main_window.rs) and the command in [`finder/commands.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/finder/commands.rs). See [search and the finder](../../guide/search-and-finder.md).

## Related

- [DES-0093: The version is shown in an About card with the logo, the name, the version line and a link](0093-about-dialog.md)
- [DES-0044: On Windows, Ctrl+O and the tab "+" open a repository, because there is no native menu bar](0044-opening-on-windows-no-menu-bar.md)

Source: the former design decisions file, section "Fix round after iteration 4 (0.4.1): About, search arrows, saved root", rows "Reaching About" and "Reaching About, reason". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
