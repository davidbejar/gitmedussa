# DES-0133: Should dividers stay invisible at rest, or show an always-visible line?

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-15 (question opened 2026-12-13) |
| Decided by | The maintainer, in the interview for iteration 6 (question dialog, 2026-12-15) |
| Area | Layout |
| Applies from | Iteration 6 (version 0.6.0) |

## Context

The maintainer decided which edges are draggable ([DES-0119](0119-draggable-dividers.md)); how a divider looks was not asked. Package 4 recorded: Dividers can be found. The 6 point strip stays invisible at rest. Under the pointer a line of 2 points shows in the middle of it, in the accent colour at 60 %; while the divider is dragged the line is the accent, solid, wherever the pointer is. This is the orchestrator's rule for every divider; the graph's own edges use the same two colours (`hover_line()`, `held_line()`, `LINE_WIDTH`).

## The question

As the roadmap words it (item 6): *The divider look is a working choice of the orchestrator:* nothing at rest, a 2 px accent line at 60 % under the pointer, full accent while dragged.

## Options considered: what each answer would change

From the roadmap: "The alternative is an always-visible line. It would change every edge and cost a quad per divider at rest."

## Decision

Dividers show an always-visible line. At rest it is 1 point wide in the border colour; under the pointer and while dragged it takes the accent (the hover and drag looks of the working choice stay). The line is drawn over the edge and takes no room. The maintainer chose the full-strength line in the mockups, and the existing collapse glyphs of both panels stay.

## As built

Built in iteration 6 (version 0.6.0), in `crates/gitmedussa/src/shell/divider/handle.rs` and the graph's `view/edges.rs`. A divider shows a line at rest: `REST_WIDTH` of 1 point in the border colour (`rest_line`), drawn over the edge without taking room (`resting_line`), where the pane has no border of its own; the side panels keep their own border as the rest line. Under the pointer the line is `LINE_WIDTH` of 2 points in the accent at 60 % (`hover_line`); while dragged it is the accent, solid (`held_line`). The grab area stays 6 points wide. The existing collapse glyphs are unchanged. From fix round 0.6.1 the three edges to the right of the message leave out the "Uncommitted changes" row, whose summary text spans their columns: the rest line, the hover line and the held line are drawn in two pieces around the row (as high as the list measured the row, so whole device pixels at any scale), and one piece in every other frame. The two edges that bound the row's text cell stay whole. The look is pixel painting, which the test platform cannot observe; the places and the states are tested in `tests/divider_host.rs`, `tests/graph_dividers.rs` and `tests/graph_edges.rs`.

## Related

- [DES-0119: The side panels, the history list, the blame gutter and the graph's columns have draggable edges](0119-draggable-dividers.md)
- [DES-0132: Should the compact graph layout get a header or a visible resting mark for its edges?](0132-open-compact-layout-header.md)

Source: the former design decisions file, section "Fix round 0.5.1 (package 4): the side panels, as built", "Dividers can be found"; and item 6 of the [roadmap's open points of fix round 0.5.1](../../project/iterations/fix-round-0-5-1.md#open-points-for-the-maintainer-fix-round-051). Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
