# DES-0037: The whole-file switch converts large files in the background

| Field | Value |
|---|---|
| Status | Working choice, not confirmed |
| Date | 2026-12-05 |
| Decided by | The package's author (a PROPOSAL; the reviewer recommends otherwise) |
| Area | Diff |
| Applies from | Iteration 2 |

## Context

The diff can show only the changed hunks or the whole file. For a large file, switching to the whole file means converting many lines.

## Options considered

- Convert in the background, as built.
- Convert synchronously, which the reviewer recommends because it takes about 1 ms at 1,000,000 lines.

## Decision

Whole-file switch: PROPOSAL: converts in the background for large files. The reviewer recommends a synchronous conversion (about 1 ms at 1,000,000 lines).

## Consequences

The roadmap lists this as open for the maintainer.

## As built

In use in 0.5.1. The "whole file" choice is saved with the other diff choices ([`diff/rows.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/diff/rows.rs), [`diff/choices.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/diff/choices.rs)). See [commit details and the diff](../../guide/commit-details-and-diff.md).

## Related

- [DES-0026: A very large diff is not loaded until the user chooses "Load anyway"](0026-large-diffs-load-anyway.md)

Source: the former design decisions file, section "Built in iteration 2: proposals the maintainer confirms", row "Whole-file switch". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
