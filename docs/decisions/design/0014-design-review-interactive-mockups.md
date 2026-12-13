# DES-0014: Designs are reviewed as interactive HTML mockups, iterated until approved

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Theme and logo |
| Applies from | The design round, before iteration 0 |

## Context

In the project's process the design round came before the architecture and framework decisions. The record does not give further reasoning.

## Options considered

The record names no alternatives.

## Decision

Design review format: Interactive HTML mockup, iterated until approved. It is a design prototype and implies nothing about the final technology.

## Consequences

The approved screens are kept as mockup sources in the repository and are the reference for every build brief. The technology was chosen afterwards, separately (a Rust core with the GPUI toolkit). Later design questions were also settled on mock-up sheets, for example the snake head ([DES-0071](0071-wip-snake-head-and-tail.md)) and the stash head ([DES-0112](0112-stash-rows-lesser-snake-head.md)).

## As built

The mockup sources are in [`docs/design/mockup`](../../design/mockup/README.md). They are written for a design canvas tool and do not render when opened directly; the live canvas is a private page kept by the maintainer.

## Related

- [DES-0015: The main window mockup is approved as the look and feel](0015-main-window-mockup-approved.md)
- [DES-0017: The mockups of the menus, diff, history and blame, merge tool, rebase and finder are approved as designed](0017-screen-mockups-approved.md)

Source: the former design decisions file, section "Look and feel", row "Design review format". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
