# DES-0033: The diff uses Menlo on macOS and Consolas on Windows, not JetBrains Mono

| Field | Value |
|---|---|
| Status | Working choice, not confirmed |
| Date | 2026-12-05 |
| Decided by | The package's author (a PROPOSAL, for the maintainer to confirm) |
| Area | Diff |
| Applies from | Iteration 2 |

## Context

The approved diff mockup sets code in JetBrains Mono.

## Options considered

- JetBrains Mono, as the mockup draws it.
- The system's own monospace fonts, Menlo and Consolas, as built.

The record gives no reason for the choice.

## Decision

Diff fonts: PROPOSAL: Menlo (macOS) and Consolas (Windows), not JetBrains Mono.

## Consequences

The File view of the file history uses the same monospace fonts ([file view note](../../design/notes/file-view-and-blame.md)).

## As built

In use in 0.5.1 ([`theme.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/theme.rs)). The roadmap still lists it as a proposal for the maintainer. See [commit details and the diff](../../guide/commit-details-and-diff.md).

## Related

- [DES-0032: Long lines in the diff scroll sideways instead of wrapping](0032-diff-long-lines-scroll.md)

Source: the former design decisions file, section "Built in iteration 2: proposals the maintainer confirms", row "Diff fonts". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
