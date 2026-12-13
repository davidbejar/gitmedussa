# DES-0016: The logo is concept D, a Medusa whose snakes rise like the branches of a graph

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Theme and logo |
| Applies from | The design round, before iteration 0 |

## Context

GitKraken's logo is a kraken whose legs hang down. The maintainer wanted gitMedussa's mark to answer it with a Medusa whose snakes look like the branches of a commit graph. The maintainer's brief, verbatim:

> the icon wuold be a Medussa, the greek mythological creature, so where gitkraken has a kraken
> with many legs, gitMedussa has a medussa with many snakes like the legs of the kraken... the
> snakes, yet will have to look like going upwards as oposed as in all directions as it is
> typicaly decipted, and as oposed as going downwards in the kraken of gitkraken, but the idea is
> to resemble the branches graphically, like in gitkraken

## Options considered

Several concepts were drawn as mockups. Concepts A, B, E and F and other wordmarks were not chosen and are kept for the record: [`Logo-A.dc.html`](https://github.com/davidbejar/gitmedussa/blob/main/docs/design/mockup/Logo-A.dc.html), [`Logo-B.dc.html`](https://github.com/davidbejar/gitmedussa/blob/main/docs/design/mockup/Logo-B.dc.html), [`Logo-E.dc.html`](https://github.com/davidbejar/gitmedussa/blob/main/docs/design/mockup/Logo-E.dc.html), [`Logo-F.dc.html`](https://github.com/davidbejar/gitmedussa/blob/main/docs/design/mockup/Logo-F.dc.html). The record does not say what spoke for or against each.

## Decision

Logo: Approved: concept D. A green Medusa face (curved inverted triangle, almond eyes, no mouth) with five multicolour snake-lanes rising upward, pink and blue crossing and swapping places, each ending in a small snake head in its lane colour with a forked tongue. Wordmark: "git" in green, "Medussa" in bold white (Inter). Artwork: [docs/design/logo](../../design/logo/README.md).

![The gitMedussa mark](../../design/logo/gitmedussa-mark.svg)

## Consequences

The snake head of the logo became a motif of the product: it marks the uncommitted-changes row of the graph ([DES-0071: The uncommitted-changes row is a snake: the logo's head on a banded, tapering tail in the lane colour](0071-wip-snake-head-and-tail.md)) and, in a lesser outline form, the stash rows ([DES-0112: Stash rows carry the lesser snake head "D2", an outline of the uncommitted head](0112-stash-rows-lesser-snake-head.md)). The marks are drawn for a dark background, in line with [DES-0011: gitMedussa has a dark theme only](0011-dark-theme-only.md).

## As built

The approved mockup is [`Logo-D.dc.html`](https://github.com/davidbejar/gitmedussa/blob/main/docs/design/mockup/Logo-D.dc.html). The files are the full mark and two simplified marks for 64 and 32 pixels ([logo files](../../design/logo/README.md)). The About card paints the full mark from a table of paths ([DES-0098: The About card paints the logo as paths, is 320 px wide and blocks the keys behind it](0098-about-dialog-working-choices.md), [`logo.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/logo.rs)). The tile of the app icon is still an open point of the roadmap.

## Related

- [DES-0001: The product is named gitMedussa, with a double "s"](0001-product-name.md)
- [DES-0013: gitMedussa uses only its own brand assets, never GitKraken's](0013-own-brand-assets.md)
- [DES-0071: The uncommitted-changes row is a snake: the logo's head on a banded, tapering tail in the lane colour](0071-wip-snake-head-and-tail.md)

Source: the former design decisions file, section "Look and feel", row "Logo", and the section "Logo" with the maintainer's brief. Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
