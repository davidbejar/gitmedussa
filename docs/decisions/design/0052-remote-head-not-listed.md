# DES-0052: The remote's own HEAD pointer (origin/HEAD) is not listed

| Field | Value |
|---|---|
| Status | Working choice, not confirmed |
| Date | 2026-12-06 |
| Decided by | A PROPOSAL of the interview's record, the working choice until the maintainer confirms it |
| Area | Panels |
| Applies from | Iteration 3 |

## Context

A clone usually has `origin/HEAD`, a pointer that names the remote's default branch. It is not a branch of its own.

## Options considered

The record names no alternatives.

## Decision

Remote `HEAD` pointer: PROPOSAL: the remote's own `HEAD` pointer (`origin/HEAD`) is not listed.

## Consequences

The Remote section lists only real remote branches.

## As built

`origin/HEAD` is not shown in the left panel nor as a label in the graph ([`load/refs.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/load/refs.rs)). See [panels and layout](../../guide/panels-and-layout.md).

## Related

- [DES-0045: The left panel shows Local, Remote, Stashes and Tags with real counts, folders, a filter and a tick on the checked-out branch](0045-left-panel-content.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Remote `HEAD` pointer". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
