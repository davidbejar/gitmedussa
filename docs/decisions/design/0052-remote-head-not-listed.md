# DES-0052: The remote's own HEAD pointer (origin/HEAD) is not listed

| Field | Value |
|---|---|
| Status | Working choice, not confirmed |
| Date | 2026-12-06 |
| Decided by | A PROPOSAL of the interview's record, the working choice until the maintainer confirms it |
| Area | Panels |
| Applies from | Iteration 3 |

## Context

The record gives no context beyond the decision.

## Options considered

The record names no alternatives.

## Decision

Remote `HEAD` pointer: PROPOSAL: the remote's own `HEAD` pointer (`origin/HEAD`) is not listed.

## Consequences

The Remote section lists only real remote branches.

## As built

`origin/HEAD` is not shown in the left panel nor as a label in the graph ([`load/refs.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/load/refs.rs)). See [panels and layout](../../guide/panels-and-layout.md).

## Related

- [DES-0045: The left panel is built whole: four sections with counts, folding, remote groups, branch folders, a filter and a tick](0045-left-panel-content.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Remote `HEAD` pointer". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
