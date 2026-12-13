# DES-0133: Open: should dividers stay invisible at rest, or show an always-visible line?

| Field | Value |
|---|---|
| Status | Open |
| Date | 2026-12-13 |
| Decided by | Nobody yet; the current look is a working choice of the orchestrator |
| Area | Layout |
| Applies from | Not decided; the working choice is in use since 0.5.1 |

## Context

The maintainer decided which edges are draggable ([DES-0119: The side panels, the history list, the blame gutter and the graph's columns have draggable edges](0119-draggable-dividers.md)); how a divider looks was not asked. Package 4 recorded: Dividers can be found. The 6 point strip stays invisible at rest. Under the pointer a line of 2 points shows in the middle of it, in the accent colour at 60 %; while the divider is dragged the line is the accent, solid, wherever the pointer is. This is the orchestrator's rule for every divider; the graph's own edges use the same two colours (`hover_line()`, `held_line()`, `LINE_WIDTH`).

## The question

As the roadmap words it (item 6): *The divider look is a working choice of the orchestrator:* nothing at rest, a 2 px accent line at 60 % under the pointer, full accent while dragged.

## Options considered: what each answer would change

From the roadmap: "The alternative is an always-visible line. It would change every edge and cost a quad per divider at rest."

## Decision

Not decided. Nobody but the maintainer decides this.

## Related

- [DES-0119: The side panels, the history list, the blame gutter and the graph's columns have draggable edges](0119-draggable-dividers.md)
- [DES-0132: Open: should the compact graph layout get a header or a visible resting mark for its edges?](0132-open-compact-layout-header.md)

Source: the former design decisions file, section "Fix round 0.5.1 (package 4): the side panels, as built", "Dividers can be found"; and item 6 of the roadmap's open points of fix round 0.5.1. Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
