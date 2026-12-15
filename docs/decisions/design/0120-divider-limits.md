# DES-0120: Each divider has limits and resets on a double-click, and a narrow window shrinks panels without changing saved sizes

| Field | Value |
|---|---|
| Status | Amended by [DES-0130](0130-open-blame-gutter-default-width.md), [DES-0131](0131-open-edge-double-click-resets-both.md) and [DES-0148](0148-open-default-window-layout.md) |
| Date | 2026-12-12 |
| Decided by | The maintainer |
| Area | Layout |
| Applies from | Fix round 0.5.1 |

## Context

Draggable edges ([DES-0119](0119-draggable-dividers.md)) need bounds, a way back to the default, and a rule for a window too small for the sizes the user chose.

## Options considered

The record names no alternatives.

## Decision

Limits: Each divider has a minimum and a maximum. A double-click puts it back to its default. When the window is narrower than the saved widths allow, the panels shrink to fit and the saved widths are not overwritten.

## Consequences

Making the window small for a moment does not lose the user's sizes.

## As built

The numbers, in points: left panel default 240, minimum 180, maximum 480; right panel 380, 280, 640; the centre keeps at least 360. History list 304, 220, 560; blame gutter 216, 140, 400. Graph labels default 184; author 132; date 104 (wide) and 108 (compact); SHA 68; the lanes column is chosen from the history. When the row is too short the right panel gives way first, then the left panel. On a graph edge a double-click resets the columns that edge moves ([DES-0131](0131-open-edge-double-click-resets-both.md)). The numbers are in [`shell/panels.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/panels.rs). The details are in the [shared divider](../../design/notes/shared-divider.md), [graph column edges](../../design/notes/graph-column-edges.md) and [history dividers](../../design/notes/history-dividers.md) notes.

## Related

- Amended on 2026-12-15 by [DES-0130](0130-open-blame-gutter-default-width.md) (gutter default 248), [DES-0131](0131-open-edge-double-click-resets-both.md) (a double click on a graph edge resets only the left column) and [DES-0148](0148-open-default-window-layout.md) (default panels 210 and 330).
- [DES-0119: The side panels, the history list, the blame gutter and the graph's columns have draggable edges](0119-draggable-dividers.md)
- [DES-0121: Panel sizes and collapsed states are saved, one set for all tabs, across restarts](0121-sizes-saved-one-set.md)
- [DES-0131: Should a double-click on a graph column edge reset both columns it moves, or only the one on the left?](0131-open-edge-double-click-resets-both.md)
- [DES-0130: Should the blame gutter's default width (216) grow?](0130-open-blame-gutter-default-width.md)

Source: the former design decisions file, section "Fix round 0.5.1: decisions of 2026-12-12", row "Limits". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
