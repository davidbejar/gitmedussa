# ADR-0124: Open question: draw the collapsed strips' letters with fewer elements

| Field | Value |
|---|---|
| Status | Open |
| Date | 2026-12-13 |
| Decided by | Not decided: an open question for the maintainer |
| Area | Performance |
| Applies from | Fix round 0.5.1 |

This record holds an open question of fix round 0.5.1: whether the stacked letters of a collapsed panel's strip should stop being one element per letter. Nothing is decided; the round kept the form it built.

## Context

Fix round 0.5.1 made both side panels collapsible to a thin strip that writes the panel's name ("Branches", "Details") down its length. GPUI paints text glyphs unrotated, so the letters are stacked, one element per letter (comment in `panel_strip.rs`). The round's close-out listed the question below among the open points for the maintainer.

## Options considered

From the open point: do the change, or leave the strips as they are. The record names no other alternatives.

## Decision

Not decided. Open point 11 of fix round 0.5.1:

> 11. *The stacked letters of the collapsed strips are one element per letter.* About 30 allocations per redraw (an estimate, not measured) could be saved by a change that alters what the tests read. Do it or not.

## Consequences

- Until the maintainer answers, the strips keep one element per letter.
- The saving is an estimate; it was not measured.

## As built

[`crates/gitmedussa/src/shell/panel_strip.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/panel_strip.rs), `strip`. The round's report: [Fix round 0.5.1](../../project/iterations/fix-round-0-5-1.md).

## Related

- [ADR-0001](0001-put-speed-first-then-the-interface-then-one-codebase.md), [ADR-0123](0123-keep-or-free-the-icon-cache.md).

Source: Roadmap, fix round 0.5.1, open point 11. This was not in the old decisions file; it is taken from the roadmap. That section is now the page [Fix round 0.5.1](../../project/iterations/fix-round-0-5-1.md#open-points-for-the-maintainer-fix-round-051).
