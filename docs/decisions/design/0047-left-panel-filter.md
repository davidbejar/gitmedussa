# DES-0047: The left-panel filter is a case-insensitive "contains" across all four sections

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Search and finder |
| Applies from | Iteration 3 |

## Context

A repository can have hundreds of branches. The filter box at the top of the left panel narrows the list as the user types.

## Options considered

The record names no alternatives.

## Decision

Filter: Case-insensitive "contains" on the full name, across all four sections. Folders holding a match open by themselves, a section with no match says "No matches", and the counts keep showing totals.

## Consequences

A match inside a folder is never hidden by a fold. The counts do not change while filtering, so they always describe the repository.

## As built

The filter is [`panel/filter.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/panel/filter.rs). See [search and the finder](../../guide/search-and-finder.md). Since fix round 0.5.1 the filter's row also holds the control that collapses the panel ([DES-0122](0122-collapsible-side-panels.md)).

## Related

- [DES-0045: The left panel shows Local, Remote, Stashes and Tags with real counts, folders, a filter and a tick on the checked-out branch](0045-left-panel-content.md)
- [DES-0136: Open: should the left panel's collapse control stay in the filter row?](0136-open-left-panel-control-place.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Filter". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
