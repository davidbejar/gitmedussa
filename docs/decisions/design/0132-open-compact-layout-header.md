# DES-0132: Open: should the compact graph layout get a header or a visible resting mark for its edges?

| Field | Value |
|---|---|
| Status | Open |
| Date | 2026-12-13 |
| Decided by | Nobody yet; the maintainer decides |
| Area | Graph |
| Applies from | Not decided |

## Context

The maintainer asked for draggable edges in the graph in a window that did not seem to have them. They existed since 0.5.0, but the default window is the compact layout, which has no header ([DES-0012: A graph row shows labels, graph, message and relative date; author, date and SHA columns can be switched on](0012-graph-row-early-style.md)). Package 6 recorded: **Not changed, and open for the maintainer.** The compact layout, which is the default window, has no header, so the edges there are findable only by the hover line. Whether the compact layout should get a header or a visible resting mark is a design decision that is not made.

## The question

As the roadmap words it (item 5): *The compact graph layout has no column header, so its edges are found only by the hover line.* Should it get a header or a visible resting mark? Today it has neither.

## Options considered: what each answer would change

The roadmap names the two answers, a header or a visible resting mark, and states that today there is neither; it does not say what each would change. A visible resting mark is the same question as the divider look for every edge ([DES-0133: Open: should dividers stay invisible at rest, or show an always-visible line?](0133-open-divider-look.md)).

## Decision

Not decided. Nobody but the maintainer decides this.

## Related

- [DES-0133: Open: should dividers stay invisible at rest, or show an always-visible line?](0133-open-divider-look.md)
- [DES-0012: A graph row shows labels, graph, message and relative date; author, date and SHA columns can be switched on](0012-graph-row-early-style.md)
- [DES-0077: Open: should collapsing the right panel switch the graph to its wide layout?](0077-open-layout-when-right-panel-collapses.md)

Source: the former design decisions file, section "Fix round 0.5.1 (package 6): the graph's column edges, as built", "Not changed, and open for the maintainer"; and item 5 of the roadmap's open points of fix round 0.5.1. Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
