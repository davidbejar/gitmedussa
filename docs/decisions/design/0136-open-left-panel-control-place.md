# DES-0136: Should the left panel's collapse control stay in the filter row?

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-15 (question opened 2026-12-13) |
| Decided by | The maintainer, in the interview for iteration 6 (question dialog, 2026-12-15) |
| Area | Panels |
| Applies from | Version 0.5.1 (as built; unchanged) |

## Context

The control that collapses a panel is the side-bar glyph in the panel's header ([DES-0122](0122-collapsible-side-panels.md)). Package 4 placed the left panel's "at the right end of the filter box's row, which gave up 36 points of its width for it".

## The question

As the roadmap words it (item 9): *The left panel's control sits at the right end of the filter row and takes 36 px from the filter box (134 px left at the panel's minimum width).*

## Options considered: what each answer would change

From the roadmap: "Keep, or move it to a row of its own (which costs a row of height)."

## Decision

Keep as built: the control stays at the right end of the filter row.

## As built

Holds as built in 0.5.1; nothing changes.

## Related

- [DES-0122: Both side panels collapse to a thin strip with their name, marked by our own side-bar glyph](0122-collapsible-side-panels.md)
- [DES-0047: The left-panel filter is a case-insensitive "contains" across all four sections](0047-left-panel-filter.md)

Source: the former design decisions file, section "Fix round 0.5.1 (package 4): the side panels, as built", the place of the control; and item 9 of the [roadmap's open points of fix round 0.5.1](../../project/iterations/fix-round-0-5-1.md#open-points-for-the-maintainer-fix-round-051). Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
