# DES-0042: The diff's too-large, unchanged, missing, failed and MD5-failure states use wording the package's author wrote

| Field | Value |
|---|---|
| Status | Working choice, not confirmed |
| Date | 2026-12-05 |
| Decided by | The package's author (a PROPOSAL, for the maintainer to confirm) |
| Area | Wording |
| Applies from | Iteration 2 |

## Context

A diff is not always two texts to compare. It can be too large to load, show no change, miss a side, fail to read, or fail to compute an MD5. The mockup draws only the text diff.

## Options considered

The record names no alternatives.

## Decision

Words of the diff states: PROPOSAL: the authors wrote the text of the too-large, unchanged, missing, failed and MD5-failure states, because the mockup draws only the text diff. The failed state is a red box, possibly louder than wanted. The strings are in `crates/gitmedussa/src/diff/messages.rs`.

## Consequences

The wording can be changed in one file.

## As built

The strings are in [`diff/messages.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/diff/messages.rs). See [commit details and the diff](../../guide/commit-details-and-diff.md).

## Related

- [DES-0025: A binary file shows its sizes and hashes, and MD5 is computed on a click](0025-binary-files-sizes-and-hashes.md)
- [DES-0026: A very large diff is not loaded until the user chooses "Load anyway"](0026-large-diffs-load-anyway.md)

Source: the former design decisions file, section "Built in iteration 2: proposals the maintainer confirms", row "Words of the diff states". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
