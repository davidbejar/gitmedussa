# DES-0134: Open: should the graph choose its layout from the room it really has when the left panel is collapsed?

| Field | Value |
|---|---|
| Status | Open |
| Date | 2026-12-13 |
| Decided by | Nobody yet; the maintainer decides |
| Area | Layout |
| Applies from | Not decided |

## Context

Package 4 recorded: The graph's layout (the wide or the compact form) follows the centre both panels would leave when open, as it did for the right panel, so collapsing the left panel gives the message column more room and switches no layout. The same rule for the right panel has been open since 2026-12-10 ([DES-0077: Open: should collapsing the right panel switch the graph to its wide layout?](0077-open-layout-when-right-panel-collapses.md)).

## The question

As the roadmap words it (item 7): *With the left panel collapsed the graph stays in the compact layout however wide the centre is,* because the layout is chosen as if both panels were open. Should it choose from the room it really has?

## Options considered: what each answer would change

From the roadmap: "That would switch layout when a panel is collapsed." Keeping the rule means no header comes or goes and the rows stay under the pointer when a panel is collapsed.

## Decision

Not decided. Nobody but the maintainer decides this.

## Related

- [DES-0077: Open: should collapsing the right panel switch the graph to its wide layout?](0077-open-layout-when-right-panel-collapses.md)
- [DES-0122: Both side panels collapse to a thin strip with their name, marked by our own side-bar glyph](0122-collapsible-side-panels.md)

Source: the former design decisions file, section "Fix round 0.5.1 (package 4): the side panels, as built", working choice on the graph's layout; and item 7 of the roadmap's open points of fix round 0.5.1. Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
