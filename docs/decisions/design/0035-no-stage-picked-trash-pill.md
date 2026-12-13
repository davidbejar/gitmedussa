# DES-0035: The disabled diff controls leave out "Stage picked", the trash icon and the hunk header pill

| Field | Value |
|---|---|
| Status | Working choice, not confirmed |
| Date | 2026-12-05 |
| Decided by | The package's author (a PROPOSAL, for the maintainer to confirm) |
| Area | Diff |
| Applies from | Iteration 2 |

## Context

The write controls of the diff are drawn disabled in milestone 1 ([DES-0023](0023-write-controls-drawn-disabled.md)). The mockup has more of them than were drawn.

## Options considered

The record names no alternatives.

## Decision

Disabled controls: PROPOSAL: no "Stage picked", no trash icon and no pill on the hunk header.

## Consequences

These controls are absent rather than disabled.

## As built

In use in 0.5.1, in the diff view ([`diff/view.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/diff/view.rs)). See [commit details and the diff](../../guide/commit-details-and-diff.md).

## Related

- [DES-0023: Stage, Discard, hunk and line controls on a commit's diff are drawn disabled](0023-write-controls-drawn-disabled.md)

Source: the former design decisions file, section "Built in iteration 2: proposals the maintainer confirms", row "Disabled controls". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
