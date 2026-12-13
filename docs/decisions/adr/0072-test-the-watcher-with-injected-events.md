# ADR-0072: Test the watcher's logic with injected events, plus a few real-file tests

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Testing |
| Applies from | Iteration 3 |

This record decides how the watcher is tested: its logic test-first with injected events, and a few end-to-end tests with real files on the three platforms.

## Context

The watcher's logic (filtering events, grouping a burst, incremental update) can be fed made-up events; real events come from a different system call on each platform ([ADR-0073](0073-use-our-own-calls-to-the-os-for-file-watching.md)). The reasoning is not recorded beyond the decision's text.

## Options considered

The record names no alternatives.

## Decision

From the iteration 3 table, row "Watcher tests":

> The logic (filtering events, grouping a burst, incremental update) is test-first with injected events. A few end-to-end tests use real files on macOS arm64, Windows x64 and Windows ARM64, with generous timeouts. No new test exception.

## Consequences

- The Windows path is exercised in CI only.

## As built

[`crates/gitmedussa-core/src/watch/tests.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/watch/tests.rs); see [Testing](../../development/testing.md).

## Related

- [ADR-0009](0009-develop-test-first.md), [ADR-0073](0073-use-our-own-calls-to-the-os-for-file-watching.md).

Moved from the old decisions file: Iteration 3 table, row "Watcher tests". The [source map](source-map.md) lists where every part of that file went.
