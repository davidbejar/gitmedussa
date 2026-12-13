# ADR-0054: Hold back diffs over 20,000 lines or 5 MiB, and refuse "Load anyway" above a ceiling

| Field | Value |
|---|---|
| Status | Working choice, not confirmed (a proposal in use) |
| Date | 2026-12-05 (first written down) |
| Decided by | Working choice of the orchestrator or a package author, not yet confirmed by the maintainer |
| Area | Performance |
| Applies from | Iteration 2 |

This record sets the size above which a diff is held back (20,000 lines or 5 MiB) and the ceiling above which "Load anyway" is refused. Built in iteration 2, awaiting the maintainer's confirmation.

## Context

Large diffs are not loaded until the user asks ([ADR-0048](0048-do-not-load-very-large-diffs-until-asked.md)), which needs a limit. Forcing a load is not free either: the line diff on one pathological input can take seconds ([ADR-0055](0055-use-myers-above-100000-lines.md)).

## Options considered

- The limits below (taken).
- "A different limit" and "A larger limit": the alternatives the iteration 2 table records, without figures.

## Decision

From the old "Open" list:

> PROPOSAL: large diffs are not loaded above 20,000 lines or 5 MB until the user asks. See the [roadmap](../../roadmap.md), iteration 2 assumptions. *As built:* 5 MiB (5,242,880 bytes), and "Load anyway" is refused above 500,000 lines in total and above 1 GiB a side.

From the iteration 2 table, row "Large-diff limit":

> 20,000 lines or 5 MiB (5,242,880 bytes), old plus new. "Load anyway" loads it.

Row "Refusing "Load anyway"":

> Above 500,000 lines in total (`MAX_FORCED_LINES`) and above 1 GiB a side, because Myers is slow on one input: both sides drawn from 16 repeated lines took 1.17 s at 250,000 lines a side and 9.2 s at 1,000,000.

Where the quoted text says "above" or "below", it means the old decisions file. The [source map](source-map.md) shows where each of its sections went, and Related below links the records it points to.

## Consequences

- A diff over 500,000 lines or 1 GiB a side cannot be shown at all.
- The same limits bound the text of the File view and blame (see [Blame in the core](../../architecture/notes/blame-core.md)).

## As built

[`crates/gitmedussa-core/src/diff/limit.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/diff/limit.rs); `MAX_FORCED_LINES` in [`crates/gitmedussa-core/src/details/file.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/details/file.rs). See [The diff engine](../../architecture/diff.md).

## Related

- Implements [ADR-0048](0048-do-not-load-very-large-diffs-until-asked.md); [ADR-0055](0055-use-myers-above-100000-lines.md).

Moved from the old decisions file: Open list (large diffs); PROPOSAL table, rows "Large-diff limit" and "Refusing Load anyway". The [source map](source-map.md) lists where every part of that file went.
