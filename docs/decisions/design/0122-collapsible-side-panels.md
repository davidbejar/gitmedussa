# DES-0122: Both side panels collapse to a thin strip with their name, marked by our own side-bar glyph

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-12 |
| Decided by | The maintainer |
| Area | Panels |
| Applies from | Fix round 0.5.1 |

## Context

Since the fix round after iteration 3 the right panel collapses to a "Details" strip when nothing is selected, with an arrow to open and close it by hand ([DES-0076: The right panel collapses to a thin "Details" strip when nothing is selected](0076-right-panel-collapsible.md)). The left panel could not collapse.

## Options considered

The record names no alternatives.

## Decision

Collapsing: A collapsed side panel leaves a thin vertical strip with its name, as the right panel does today ("Details"). The left panel becomes collapsible the same way; its strip says "Branches". The arrow on the strip is replaced by our own drawing of a window with a side bar: near the left edge for the left panel, near the right edge for the right panel. It is not a copy of another product's artwork.

## Consequences

The two panels behave alike. The glyph is gitMedussa's own, in line with [DES-0013: gitMedussa uses only its own brand assets, never GitKraken's](0013-own-brand-assets.md).

## As built

The left strip is 28 points wide, like the right one, with the glyph at the top and "Branches" written down it, one letter under the other. The glyph is a rounded rectangle and a vertical bar, stroked on a 24 by 24 grid. The control that collapses the left panel sits at the right end of the filter box's row, which gave up 36 points for it ([DES-0136: Open: should the left panel's collapse control stay in the filter row?](0136-open-left-panel-control-place.md)). Tooltips read "Hide branches" / "Show branches" and "Hide details" / "Show details", followed by the shortcut. While the left panel is collapsed its content is not built. The full account is in the [side panels note](../../design/notes/side-panels.md); the icons are cached since the allocation trim ([icon cache note](../../design/notes/icon-cache-and-panel-controls.md)). The code is in [`shell/panel_strip.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/panel_strip.rs) and [`shell/panels.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/panels.rs). See [panels and layout](../../guide/panels-and-layout.md).

## Not seen on a screen

The look of the glyph, the strips and the tooltips was tested on the headless test platform only.

## Related

- [DES-0076: The right panel collapses to a thin "Details" strip when nothing is selected](0076-right-panel-collapsible.md)
- [DES-0123: Cmd+B / Ctrl+B toggles the left panel and Cmd+Alt+B / Ctrl+Alt+B the right panel](0123-panel-shortcuts.md)
- [DES-0136: Open: should the left panel's collapse control stay in the filter row?](0136-open-left-panel-control-place.md)
- [DES-0134: Open: should the graph choose its layout from the room it really has when the left panel is collapsed?](0134-open-layout-with-left-panel-collapsed.md)

Source: the former design decisions file, section "Fix round 0.5.1: decisions of 2026-12-12", row "Collapsing". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
