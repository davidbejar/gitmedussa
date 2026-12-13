# DES-0088: View choices and column widths are saved once for the app, not per repository

| Field | Value |
|---|---|
| Status | Working choice, not confirmed |
| Date | 2026-12-10 |
| Decided by | Working choice of the interview's record (not asked, not a decision) |
| Area | Tabs |
| Applies from | Iteration 4 (version 0.4.0) |

## Context

Saved view choices could belong to the whole application or to each repository.

## Options considered

The record names no alternatives.

## Decision

Saving working choice (not asked, not a decision): View choices and column widths are saved once for the app, not per repository.

## Consequences

A diff mode chosen in one repository applies to all. The left panel's folds are the exception: they are saved per repository ([DES-0092](0092-saving-restoring-working-choices.md)).

## As built

In fix round 0.5.1 the maintainer decided the same for the panel sizes: one set for all tabs ([DES-0121](0121-sizes-saved-one-set.md)). The saved state is gathered in [`session/snapshot.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/session/snapshot.rs). See [settings](../../guide/settings.md).

## Related

- [DES-0087: Open tabs, recent repositories and view choices are saved between launches](0087-saved-between-launches.md)
- [DES-0121: Panel sizes and collapsed states are saved, one set for all tabs, across restarts](0121-sizes-saved-one-set.md)

Source: the former design decisions file, section "Iteration 4: search, finder, command palette, tabs", row "Saving working choice (not asked, not a decision)". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
