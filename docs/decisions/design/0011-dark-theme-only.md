# DES-0011: gitMedussa has a dark theme only

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Theme and logo |
| Applies from | The design round, before iteration 0 |

## Context

Early GitKraken defaulted to a dark theme and offered dark and light themes from 2016 ([research](../../research/early-gitkraken-features-and-design.md)). The record does not give the reasoning for one theme.

## Options considered

The record names no alternatives.

## Decision

Themes: Dark only.

## Consequences

The logo's marks are drawn for a dark background, with the eyes filled in the background colour ([DES-0016](0016-logo-concept-d.md)). On Windows the title bar is made dark to match ([DES-0109](0109-windows-title-bar-dark.md)).

## As built

There is no light theme and no theme setting; the colours are in [`theme.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/theme.rs). See [settings](../../guide/settings.md).

## Related

- [DES-0010: The visual style is faithful in spirit to early GitKraken, modernised](0010-visual-style-faithful-modernised.md)
- [DES-0109: On Windows the native title bar is forced dark to match the app](0109-windows-title-bar-dark.md)

Source: the former design decisions file, section "Look and feel", row "Themes". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
