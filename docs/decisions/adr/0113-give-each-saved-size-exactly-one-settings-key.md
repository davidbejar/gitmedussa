# ADR-0113: Give each saved size exactly one settings key

| Field | Value |
|---|---|
| Status | Working choice, not confirmed (in use) |
| Date | 2026-12-13 (first written down) |
| Decided by | Working choice of the orchestrator or a package author, not yet confirmed by the maintainer |
| Area | Architecture |
| Applies from | 0.5.1 |

This record gives each saved size exactly one key in the settings file: a divider that existed in 0.5.0 keeps its 0.5.0 key, and only a new divider gets a new key. It is the orchestrator's instruction, a working choice, not a decision of the maintainer.

## Context

Fix round 0.5.1 made the panels and panes resizable with one shared divider, and saved the sizes. Some sizes were already saved in 0.5.0 (`panel.left`, `panel.right`, the graph's `columns.*`). The rule decides which settings key each saved size uses. The maintainer's decisions for the fix round (resizable dividers, a collapsible left panel, saved sizes) are design decisions.

## Options considered

The record names no alternatives.

## Decision

From "Fix round 0.5.1 (package 3)":

- **Storage rule** (the orchestrator's instruction, a working choice, not a decision of the
  maintainer): a saved size has exactly one key. A divider that exists in 0.5.0 keeps its 0.5.0
  key (`panel.left`, `panel.right`, and the graph's `columns.*`); only a new divider gets a
  `layout.*` key. So there are no `layout.graph_*` keys: nothing released writes them, and the
  graph package wires the save of its own columns. The right panel's collapsed flag has one key,
  `panel.details_collapsed`, and one field in the model (`right_collapsed`). Today the right
  panel's collapse follows the selection and the window does not use the stored flag; the
  side-panels package decides its use. (Package 4: unused, see below.)

Where the quoted text says "above" or "below", it means the old decisions file. The [source map](source-map.md) shows where each of its sections went, and Related below links the records it points to.

## Consequences

- There are no `layout.graph_*` keys.
- A file of 0.5.0 loads with its panel widths and the defaults for the rest; a file of 0.5.1 is read by 0.5.0 without trouble, and going back to 0.5.0 loses the new sizes and the collapsed left panel.

## As built

The divider, the settings keys and the compatibility rule: [The shared divider and the saved layout](../../architecture/notes/divider-and-saved-layout.md). The side panels: [The side panels](../../architecture/notes/side-panels.md). Code: [`crates/gitmedussa/src/shell/divider`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa/src/shell/divider), [`crates/gitmedussa-core/src/settings`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/settings). See [Settings and saved state](../../architecture/settings-and-state.md) and [The settings file](../../development/settings-file.md).

## Related

- [ADR-0102](0102-save-the-session-in-one-small-text-file.md), [ADR-0110](0110-keep-an-unreadable-settings-file-as-a-backup.md).

Moved from the old decisions file: Fix round 0.5.1 (package 3), storage rule. The [source map](source-map.md) lists where every part of that file went.
