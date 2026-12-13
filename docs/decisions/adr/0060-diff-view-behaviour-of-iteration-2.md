# ADR-0060: Ignore whitespace as Git's `-w` does, close a diff on a new selection, and bound word-level marks

| | |
|---|---|
| Status | Working choice, not confirmed (a proposal in use) |
| Date | 2026-12-05 |
| Decided by | Working choice of the orchestrator or a package author, not yet confirmed by the maintainer |
| Area | Architecture |
| Applies from | Iteration 2 |

This record groups three behaviours of the iteration 2 diff view: what ignore-whitespace ignores, when a diff closes, and where word-level marks stop. Built in iteration 2, awaiting the maintainer's confirmation.

## Context

The diff engine computes ignore-whitespace and word-level changes itself ([ADR-0044](0044-compute-line-diffs-in-rust.md)), so their exact rules and limits had to be chosen. Word-level marks pair similar lines, which is costly on long blocks and lines.

## Options considered

The iteration 2 table records no alternatives for these rows.

## Decision

From the iteration 2 table:

> **Ignore whitespace.** Ignores space, tab, CR and LF, as Git's `-w` does for these.

> **Closing a diff.** Selecting another commit, the work-tree row or nothing closes it.

> **Word-level marks.** Words inside strings and comments are marked. Lines are paired by similarity above 40% within a window of 16. Blocks over 64 lines, and lines over 4,096 bytes or 1,024 tokens, get no marks.

Where the quoted text says "above" or "below", it means the old decisions file. The [source map](source-map.md) shows where each of its sections went, and Related below links the records it points to.

## Consequences

- Word-level marking has a bounded cost per block and per line.

## As built

[`crates/gitmedussa-core/src/diff/pairing.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/diff/pairing.rs), [`crates/gitmedussa-core/src/diff/words.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/diff/words.rs); see [The diff engine](../../architecture/diff.md).

## Related

- [ADR-0044](0044-compute-line-diffs-in-rust.md).

Moved from the old decisions file: PROPOSAL table, rows "Ignore whitespace", "Closing a diff", "Word-level marks". The [source map](source-map.md) lists where every part of that file went.
