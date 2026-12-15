# DES-0131: Should a double-click on a graph column edge reset both columns it moves, or only the one on the left?

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-15 (question opened 2026-12-13) |
| Decided by | The maintainer, in the interview for iteration 6 (question dialog, 2026-12-15) |
| Area | Graph |
| Applies from | Iteration 6 (version 0.6.0) |

## Context

The maintainer decided that a double-click puts a divider back to its default ([DES-0120](0120-divider-limits.md)). A graph column edge sits between two columns. Package 6 recorded its reading: "Reading, not a decision: \"that column\" was read as \"the columns the edge moves\", so that the SHA column can be put back too. The alternative is the column to the left of the edge only."

## The question

As the roadmap words it (item 4): *A double-click on a graph column edge resets both columns that edge moves (so resetting the labels edge also returns the lanes to automatic). Keep, or reset only the column on the left?*

## Options considered: what each answer would change

From the roadmap: "Keep: one action puts every column that edge moves back. Left only: a reset touches one column, and the SHA column, which has no edge of its own on its right, could not be reset by an edge."

## Decision

A double click on a graph edge resets only the column to its left. The orchestrator's reading, not the maintainer's words: with this rule the SHA column, which has no edge on its right, cannot be reset from an edge. This amends the reset rule of [DES-0120](0120-divider-limits.md).

## As built

Not built yet. In 0.5.1 a double click resets every column the edge moves.

## Related

- [DES-0120: Each divider has limits and resets on a double-click, and a narrow window shrinks panels without changing saved sizes](0120-divider-limits.md)
- [DES-0119: The side panels, the history list, the blame gutter and the graph's columns have draggable edges](0119-draggable-dividers.md)

Source: the former design decisions file, section "Fix round 0.5.1 (package 6): the graph's column edges, as built", the reading of "that column"; and item 4 of the [roadmap's open points of fix round 0.5.1](../../project/iterations/fix-round-0-5-1.md#open-points-for-the-maintainer-fix-round-051). Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
