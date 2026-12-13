# ADR-0069: Stop a silent automatic-refresh run after 45 seconds and retry once after 3 minutes

| Field | Value |
|---|---|
| Status | Accepted (amended 2026-12-08) |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 3 |

This record stops a `git` run started by the automatic refresh after 45 seconds without output, retries once after 3 minutes, and then waits for the next change or a manual Refresh.

## Context

A command started by the automatic refresh has no user waiting on it. The reasoning for the retry is not recorded beyond the decision's text.

## Options considered

The first proposal stopped the run with a note and nothing more; on 2026-12-08 the maintainer added one retry. No other alternatives are recorded.

## Decision

From the iteration 3 table, row "Git time-out, automatic refresh":

> A command started by the automatic refresh is stopped by itself after 45 seconds without output, with a note in the status bar. Decided 2026-12-08, changed from the first proposal: it is retried once by itself after a pause of 3 minutes (a parameter in code, 3 minutes for now); if that retry is stopped too, nothing more is tried until the next change on disk or a manual Refresh.

## Consequences

- Ahead and behind counts started by an automatic refresh follow the same origin and stop after 45 s (item 8 of 2026-12-08, [ADR-0082](0082-keep-iteration-3s-refresh-behaviour-with-two-fixes.md)).
- The behaviour of a stopped read of the ignored folders was confirmed on 2026-12-09 (item 6 of [ADR-0096](0096-answer-iteration-3s-open-questions.md)).

## As built

[`crates/gitmedussa-core/src/git/silence.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/silence.rs) and [`crates/gitmedussa-core/src/refresh/schedule.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/refresh/schedule.rs); see [The file watcher](../../architecture/watcher.md).

## Related

- [ADR-0068](0068-ask-the-user-after-30-seconds-of-git-silence.md), [ADR-0082](0082-keep-iteration-3s-refresh-behaviour-with-two-fixes.md).

Moved from the old decisions file: Iteration 3 table, row "Git time-out, automatic refresh". The [source map](source-map.md) lists where every part of that file went.
