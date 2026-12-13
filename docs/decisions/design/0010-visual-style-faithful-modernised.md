# DES-0010: The visual style is faithful in spirit to early GitKraken, modernised

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Theme and logo |
| Applies from | The design round, before iteration 0 |

## Context

The project's second priority is a beautiful interface. Early GitKraken was a dark, three-column window: a ref panel on the left, a coloured-lane commit graph with author avatars as nodes in the centre, and a commit or staging panel on the right. The research found no source for its colour values or fonts ([research](../../research/early-gitkraken-features-and-design.md)).

## Options considered

The record names no alternatives.

## Decision

Visual style: Faithful in spirit to early GitKraken, modernised: same layout, graph style and mood, redrawn with a present-day finish and our own palette, typeface and icon set.

## Consequences

The layout and the graph's look follow the original; every colour, font and icon is gitMedussa's own ([DES-0013](0013-own-brand-assets.md)). The main window mockup fixed the palette and typeface ([DES-0015](0015-main-window-mockup-approved.md)).

## As built

The colours are defined once in [`theme.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/theme.rs). The toolbar and panel icons are drawn in code ([`shell/left_panel/icons.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/left_panel/icons.rs)). See the [tour](../../guide/tour.md).

<!-- picture: overview | the main window of 0.5.1 on a demo repository: left panel, commit graph with several lanes, details panel | alt: The main window of gitMedussa with the left panel, the commit graph and the details panel | caption: The main window in version 0.5.1. -->

## Related

- [DES-0011: gitMedussa has a dark theme only](0011-dark-theme-only.md)
- [DES-0013: gitMedussa uses only its own brand assets, never GitKraken's](0013-own-brand-assets.md)
- [DES-0015: The main window mockup is approved as the look and feel](0015-main-window-mockup-approved.md)

Source: the former design decisions file, section "Look and feel", row "Visual style". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
