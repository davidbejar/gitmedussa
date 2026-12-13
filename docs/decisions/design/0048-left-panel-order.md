# DES-0048: The left panel lists names alphabetically with folders first, tags highest first and stashes newest first

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Panels |
| Applies from | Iteration 3 |

## Context

Each section of the left panel lists its items in an order. The record does not give the reasoning for the order chosen.

## Options considered

The record names no alternatives.

## Decision

Order: Branches and folders by name, folders before branches; tags by version number, highest first; stashes newest first. The checked-out branch keeps its alphabetical place.

## Consequences

The checked-out branch is found by its tick, not by being moved to the top.

## As built

The order is set in the core ([`panel/collate.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/panel/collate.rs), [`panel/version.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/panel/version.rs)). See [panels and layout](../../guide/panels-and-layout.md).

## Related

- [DES-0045: The left panel shows Local, Remote, Stashes and Tags with real counts, folders, a filter and a tick on the checked-out branch](0045-left-panel-content.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Order". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
