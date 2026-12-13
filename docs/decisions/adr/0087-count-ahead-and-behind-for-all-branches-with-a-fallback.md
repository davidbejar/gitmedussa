# ADR-0087: Count ahead and behind for all branches, falling back after 500 ms

| | |
|---|---|
| Status | Superseded by [ADR-0097](0097-count-ahead-and-behind-in-batches.md) |
| Date | 2026-12-08 |
| Decided by | The maintainer |
| Area | Performance |
| Applies from | Iteration 3 |

This record, from 2026-12-08, made the ahead and behind counts default to counting every branch and fall back to the checked-out branch for the session after 500 ms. It was replaced on 2026-12-10.

## Context

The left panel shows, for each branch with an upstream, how many commits it is ahead and behind. Counting every branch costs one Git walk per branch, which grows with "hundreds of branches" ([ADR-0002](0002-design-for-100000-commits-and-hundreds-of-branches.md)). This was an answer of the interview of 2026-12-08, under "Earlier packages".

## Options considered

The record names no alternatives.

## Decision

**Earlier packages**

- **29.** Ahead/behind default is Auto: count for all branches; past 500 ms, show counts only for the
    checked-out branch for the rest of the session. Replaced on 2026-12-10: the count runs in
    batches with a 3 s safety net, and a fallback is tried again on the next refresh (see
    "Decisions of 2026-12-10 (fix round after iteration 3, ahead and behind)").

## Consequences

- On the refs data set the 500 ms budget was reached at 400 tracking branches and the product fell back to the checked-out branch (item 13 of [ADR-0096](0096-answer-iteration-3s-open-questions.md)), which led to the batched count.

## As built

Replaced; see [ADR-0097](0097-count-ahead-and-behind-in-batches.md).

## Related

- Superseded by [ADR-0097](0097-count-ahead-and-behind-in-batches.md).

Moved from the old decisions file: Decisions of 2026-12-08, item 29. The [source map](source-map.md) lists where every part of that file went.
