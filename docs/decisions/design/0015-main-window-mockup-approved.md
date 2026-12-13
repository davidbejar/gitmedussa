# DES-0015: The main window mockup is approved as the look and feel

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Layout |
| Applies from | The design round, before iteration 0 |

## Context

The main window is where the user spends most of the time: repository tabs at the top, a toolbar, the left panel with branches, the commit graph in the centre and the right panel with commit details. Its mockup also set the palette and the typeface for every other screen.

## Options considered

The record names no alternatives.

## Decision

Main window: The main window mockup (tabs, toolbar, left panel, commit graph, right panel, palette and typeface) is approved as the look and feel.

## Consequences

Iteration 1 drew every part of this mockup, with the parts that did not work yet shown disabled ([DES-0022: The iteration 1 window draws every part of the Main mockup, with unfinished parts disabled](0022-iteration-1-window-draws-whole-mockup.md)). Later changes to the drawn design are recorded as decisions: the snake head in place of the work-in-progress circle ([DES-0071: The uncommitted-changes row is a snake: the logo's head on a banded, tapering tail in the lane colour](0071-wip-snake-head-and-tail.md)), the collapsible panels ([DES-0076: The right panel collapses to a thin "Details" strip when nothing is selected](0076-right-panel-collapsible.md), [DES-0122: Both side panels collapse to a thin strip with their name, marked by our own side-bar glyph](0122-collapsible-side-panels.md)). The mockup file itself is not changed when the product moves on.

## As built

The mockup is [`Main.dc.html`](https://github.com/davidbejar/gitmedussa/blob/main/docs/design/mockup/Main.dc.html). See the [tour](../../guide/tour.md) and [panels and layout](../../guide/panels-and-layout.md).

## Related

- [DES-0010: The visual style is faithful in spirit to early GitKraken, modernised](0010-visual-style-faithful-modernised.md)
- [DES-0022: The iteration 1 window draws every part of the Main mockup, with unfinished parts disabled](0022-iteration-1-window-draws-whole-mockup.md)

Source: the former design decisions file, section "Look and feel", row "Main window". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
