# DES-0043: A click in the panel while a diff is shown gives the keyboard to the diff

| Field | Value |
|---|---|
| Status | Working choice, not confirmed |
| Date | 2026-12-05 |
| Decided by | The package's author (a PROPOSAL, for the maintainer to confirm) |
| Area | Interaction |
| Applies from | Iteration 2 |

## Context

The user opens a diff by clicking a file in the right panel. Escape closes the diff, but only if the diff has the keyboard.

## Options considered

The record names no alternatives.

## Decision

Keys: PROPOSAL: a click in the panel while a diff is shown gives the keys to the diff, so that Escape closes it.

## Consequences

Escape works right after a click on a file, without a click on the diff first.

## As built

In use in 0.5.1 ([`diff/view.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/diff/view.rs)). See [keyboard shortcuts](../../guide/shortcuts.md).

## Related

- [DES-0036: A one-column graph sits beside an open diff](0036-one-column-graph-beside-diff.md)

Source: the former design decisions file, section "Built in iteration 2: proposals the maintainer confirms", row "Keys". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
