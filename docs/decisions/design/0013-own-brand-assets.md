# DES-0013: gitMedussa uses only its own brand assets, never GitKraken's

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Theme and logo |
| Applies from | The design round, before iteration 0 |

## Context

gitMedussa is inspired by early GitKraken and follows its layout and mood ([DES-0010: The visual style is faithful in spirit to early GitKraken, modernised](0010-visual-style-faithful-modernised.md)). Copying its brand would mislead users and take another company's work.

## Options considered

The record names no alternatives.

## Decision

Brand assets: gitMedussa's own. GitKraken's name, logo, mascot, icons and images are never used.

## Consequences

The logo, the icons and the glyphs are drawn for gitMedussa. The same care holds later: the side-bar glyph of fix round 0.5.1 is "our own drawing", "not a copy of another product's artwork" ([DES-0122: Both side panels collapse to a thin strip with their name, marked by our own side-bar glyph](0122-collapsible-side-panels.md)).

## As built

The logo files are in [`docs/design/logo`](../../design/logo/README.md); the icons are drawn in code.

## Related

- [DES-0016: The logo is concept D, a Medusa whose snakes rise like the branches of a graph](0016-logo-concept-d.md)
- [DES-0122: Both side panels collapse to a thin strip with their name, marked by our own side-bar glyph](0122-collapsible-side-panels.md)

Source: the former design decisions file, section "Look and feel", row "Brand assets". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
