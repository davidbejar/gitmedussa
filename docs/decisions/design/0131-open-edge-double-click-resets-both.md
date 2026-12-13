# DES-0131: Open: should a double-click on a graph column edge reset both columns it moves, or only the one on the left?

| Field | Value |
|---|---|
| Status | Open |
| Date | 2026-12-13 |
| Decided by | Nobody yet; the maintainer decides |
| Area | Graph |
| Applies from | Not decided |

## Context

The maintainer decided that a double-click puts a divider back to its default ([DES-0120: Each divider has a minimum and a maximum, a double-click resets it, and a narrow window shrinks panels without overwriting saved sizes](0120-divider-limits.md)). A graph column edge sits between two columns. Package 6 recorded its reading: "Reading, not a decision: \"that column\" was read as \"the columns the edge moves\", so that the SHA column can be put back too. The alternative is the column to the left of the edge only."

## The question

As the roadmap words it (item 4): *A double-click on a graph column edge resets both columns that edge moves (so resetting the labels edge also returns the lanes to automatic). Keep, or reset only the column on the left?*

## Options considered: what each answer would change

From the roadmap: "Keep: one action puts every column that edge moves back. Left only: a reset touches one column, and the SHA column, which has no edge of its own on its right, could not be reset by an edge."

## Decision

Not decided. Nobody but the maintainer decides this.

## Related

- [DES-0120: Each divider has a minimum and a maximum, a double-click resets it, and a narrow window shrinks panels without overwriting saved sizes](0120-divider-limits.md)
- [DES-0119: The side panels, the history list, the blame gutter and the graph's columns have draggable edges](0119-draggable-dividers.md)

Source: the former design decisions file, section "Fix round 0.5.1 (package 6): the graph's column edges, as built", the reading of "that column"; and item 4 of the roadmap's open points of fix round 0.5.1. Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
