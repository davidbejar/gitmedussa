# DES-0152: Hovering the "+1" chip of a label list shows all the labels, in both graphs

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-15 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Iteration 6 (version 0.6.0) |

This record gives the label list's "+N" chip a hover that lists every label of the commit.

## Context

A commit can carry more labels than the labels column shows; the surplus is a chip such as "+1". The tooltip style was chosen from the mockups ([DES-0140](0140-author-name-on-avatar-hover-in-milestone-1.md)).

## Options considered

The mockups drew two tooltip styles (picture 4): A, with the graph's own label chips inside today's tooltip box, and B, plain text lines with a colour swatch. The maintainer chose A. The record names no other alternatives.

## Decision

Hovering the "+1" chip lists all the labels of the commit, in both the full graph and the one-column graph. The tooltip is drawn in style A. In the one-column graph, where the node is the avatar, one tooltip shows the authors and then the labels. The engine is in [ADR-0129](../adr/0129-one-tracked-tooltip-and-a-separate-coauthor-reader.md).

## Consequences

The labels of a commit are listed on hover.

## As built

Built in iteration 6 (version 0.6.0), package 6.

- Hovering the "+N" chip (the full graph's labels column, and the one-column graph's labels column once
  the edge has been dragged open) shows, after the usual delay, a tooltip with all the labels of
  the commit drawn as chips, one under the other and with no caption (in the one-column graph the same
  tooltip also holds the author line and the co-authors, as an avatar's does), in the look of the graph's own (the `chip` function of
  `crates/gitmedussa/src/graph/view.rs`, shared with the row's chips).
- Labels of hidden branches are not listed.
- The chip's place is worked out from geometry (`graph/hover_zone.rs`: `more_chip_span`, `on_chips`), so the
  pointer over the chips themselves, or beside the "+N" chip, shows nothing.
- Tests: `tests/graph_hover.rs` (the list, hidden branches, the zone matching the drawn chip) and
  `tests/graph_hover_narrow.rs`.

## Related

- [DES-0140: The author's name shown on hovering an avatar is placed in milestone 1](0140-author-name-on-avatar-hover-in-milestone-1.md)
- [DES-0153: Co-authors are shown in the avatar's tooltip and in the details panel](0153-co-authors-in-tooltip-and-details.md)
- [ADR-0129: One tracked tooltip drawn by the graph, and a separate small reader for co-authors](../adr/0129-one-tracked-tooltip-and-a-separate-coauthor-reader.md)
- [the iteration 6 mockups](../../design/mockup-iteration-6/README.md)

Source: the maintainer's answers of 2026-12-15 in the interview for iteration 6 (question dialog), as the orchestrator wrote them down. The maintainer's exact words were not all kept; where the text below is the orchestrator's reading, it says so.
