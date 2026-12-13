# ADR-0067: Pick the file watcher by measurement: lower idle memory wins, within 1 MB fewer dependencies

| Field | Value |
|---|---|
| Status | Accepted (rule confirmed 2026-12-09) |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Technology |
| Applies from | Iteration 3 |

This record chooses the file watcher's implementation by measurement, under a fixed rule: lower idle memory wins; within 1 MB, the option with fewer dependencies wins.

## Context

Two ways to watch files were open: the Rust `notify` crate, or the product's own calls to FSEvents on macOS and `ReadDirectoryChangesW` on Windows. Idle memory was gated at 100 MB at the time ([ADR-0029](0029-gate-each-iteration-on-three-speed-figures.md)). The maintainer's rule of 2026-12-06 for the package was "you measure, you pick, you report".

## Options considered

The two candidates are [ADR-0073](0073-use-our-own-calls-to-the-os-for-file-watching.md)'s options. For the rule itself, the record names no alternatives.

## Decision

From the iteration 3 table:

> **Watcher library comparison.** A first package measures the Rust `notify` crate against calling macOS and Windows directly, for memory and threads, on the benchmark repository against the 100 MB idle-memory gate. The subagent picks and reports.

> **Pick rule.** PROPOSAL: lower idle memory wins; within 1 MB, the option with fewer dependencies.

On 2026-12-09 the maintainer confirmed both the rule and the pick: "Rule and pick stand" (item 1 of [ADR-0096](0096-answer-iteration-3s-open-questions.md)). The rule is no longer a proposal.

## Consequences

- The pick went to the native calls by the tie-break ([ADR-0073](0073-use-our-own-calls-to-the-os-for-file-watching.md)).

## As built

The method and figures are in the [watcher comparison](../../architecture/watcher-comparison.md).

## Related

- [ADR-0073](0073-use-our-own-calls-to-the-os-for-file-watching.md), [ADR-0096](0096-answer-iteration-3s-open-questions.md).

Moved from the old decisions file: Iteration 3 table, rows "Watcher library comparison" and "Pick rule". The [source map](source-map.md) lists where every part of that file went.
