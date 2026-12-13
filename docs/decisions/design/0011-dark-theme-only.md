# DES-0011: gitMedussa has a dark theme only

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Theme and logo |
| Applies from | The design round, before iteration 0 |

## Context

Early GitKraken defaulted to a dark theme and offered dark and light themes from 2016 ([research](../../research/early-gitkraken-features-and-design.md)). A second theme doubles the colour work and the checks of every screen.

## Options considered

The record names no alternatives.

## Decision

Themes: Dark only.

## Consequences

Every screen, icon and the logo is drawn for a dark background. The logo's eyes are filled with the dark background colour, which only works on dark ([DES-0016: The logo is concept D, a Medusa whose snakes rise like the branches of a graph](0016-logo-concept-d.md)). On Windows the title bar is made dark to match ([DES-0109: On Windows the native title bar is forced dark to match the app](0109-windows-title-bar-dark.md)).

## As built

There is no light theme and no theme setting. See [settings](../../guide/settings.md).

## Related

- [DES-0010: The visual style is faithful in spirit to early GitKraken, modernised](0010-visual-style-faithful-modernised.md)
- [DES-0109: On Windows the native title bar is forced dark to match the app](0109-windows-title-bar-dark.md)

Source: the former design decisions file, section "Look and feel", row "Themes". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
