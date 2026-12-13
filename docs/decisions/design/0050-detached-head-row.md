# DES-0050: A detached HEAD is a row "HEAD (detached at &lt;short hash&gt;)" at the top of Local

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Panels |
| Applies from | Iteration 3 |

## Context

When no branch is checked out (a detached `HEAD`), the tick that marks the checked-out branch has nowhere to go.

## Options considered

The record names no alternatives.

## Decision

Detached HEAD: A row "HEAD (detached at &lt;short hash&gt;)" with the tick, at the top of Local, not counted in the Local count.

## Consequences

The user always sees what is checked out. The finder lists it as "Detached HEAD" ([DES-0090](0090-finder-sources-package-13.md)).

## As built

The row is made in the core ([`panel/model.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/panel/model.rs)). See [panels and layout](../../guide/panels-and-layout.md).

## Related

- [DES-0045: The left panel shows Local, Remote, Stashes and Tags with real counts, folders, a filter and a tick on the checked-out branch](0045-left-panel-content.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Detached HEAD". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
