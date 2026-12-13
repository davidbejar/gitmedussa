# DES-0026: A very large diff is not loaded until the user chooses "Load anyway"

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-04 |
| Decided by | The maintainer |
| Area | Diff |
| Applies from | Iteration 2 |

## Context

Lag on large files and large commits was a documented complaint about early GitKraken ([research](../../research/early-gitkraken-features-and-design.md)). A diff of hundreds of thousands of lines takes time and memory that the user may not want to spend by accident.

## Options considered

The record names no alternatives.

## Decision

Very large diffs: Not loaded until the user chooses "Load anyway".

## Consequences

Opening a huge file costs nothing until the user confirms. The same limit and notice later serve the File view of the file history ([DES-0108: The File view uses the diff view's size limit, and blame starts after the text is shown and can be stopped](0108-history-large-files.md)).

## As built

The limit is 20,000 lines or 5 MiB (old plus new); "Load anyway" is itself refused above 500,000 lines in total or 1 GiB a side ([`diff/limit.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/diff/limit.rs)). The numbers are recorded in the architecture decisions. See [commit details and the diff](../../guide/commit-details-and-diff.md).

## Related

- [DES-0108: The File view uses the diff view's size limit, and blame starts after the text is shown and can be stopped](0108-history-large-files.md)
- [DES-0004: gitMedussa stays lightning fast at about 100,000 commits and hundreds of branches](0004-performance-target.md)

Source: the former design decisions file, section "Iteration 2: commit details and the diff views", row "Very large diffs". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
