# DES-0123: Cmd+B / Ctrl+B toggles the left panel and Cmd+Alt+B / Ctrl+Alt+B the right panel

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-12 |
| Decided by | The maintainer |
| Area | Interaction |
| Applies from | Fix round 0.5.1 |

## Context

With both panels collapsible ([DES-0122: Both side panels collapse to a thin strip with their name, marked by our own side-bar glyph](0122-collapsible-side-panels.md)), each needs a key. Early GitKraken toggled its left panel with Cmd+\ ([research](../../research/early-gitkraken-features-and-design.md)).

## Options considered

The record names no alternatives.

## Decision

Shortcuts: Cmd+B (macOS) or Ctrl+B (Windows) toggles the left panel. Cmd+Alt+B or Ctrl+Alt+B toggles the right panel. Both are checked against the shortcuts the product already uses, and both are commands in the finder's command list.

## Consequences

A test asks the key map of the host and finds exactly one binding for each key. None of the product's other keys is B.

## As built

The finder lists "Hide branches panel" or "Show branches panel" and "Hide details panel" or "Show details panel"; the View menu on macOS has "Toggle Branches Panel" and "Toggle Details Panel". On Windows Ctrl+Alt+B is bound outside text boxes only, because Ctrl+Alt is how AltGr arrives ([DES-0135: Open: where should Ctrl+Alt+B work on Windows?](0135-open-ctrl-alt-b-on-windows.md)). See the [side panels note](../../design/notes/side-panels.md) and [keyboard shortcuts](../../guide/shortcuts.md).

## Not seen on a screen

The keys were not tried on a real keyboard nor on Windows.

## Related

- [DES-0122: Both side panels collapse to a thin strip with their name, marked by our own side-bar glyph](0122-collapsible-side-panels.md)
- [DES-0135: Open: where should Ctrl+Alt+B work on Windows?](0135-open-ctrl-alt-b-on-windows.md)
- [DES-0085: Cmd/Ctrl+P opens the finder, Cmd/Ctrl+Shift+P its commands, Cmd/Ctrl+F the search, Cmd/Ctrl+1..9 and Ctrl+Tab switch tabs](0085-keys-finder-search-tabs.md)

Source: the former design decisions file, section "Fix round 0.5.1: decisions of 2026-12-12", row "Shortcuts". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
