# ADR-0042: Build the long-lived `git` process in iteration 2, with its first user

| | |
|---|---|
| Status | Accepted |
| Date | 2026-12-04 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 1 |

This record times the long-lived `git` process: it is built in iteration 2, together with its first user, while iteration 1 reads the history with one streaming run per load.

## Context

The read path decision ([ADR-0023](0023-read-through-long-lived-git-processes.md)) called for long-lived `git` processes. Iteration 1 only needed the history, which is one long streamed read per load; the many small reads come with commit details and diffs in iteration 2. Building the process before it had a user would mean designing it without a real caller.

## Options considered

The record names no alternatives.

## Decision

> The long-lived `git` process for single-object reads is built in iteration 2, together with its first user (commit details and diffs). Iteration 1 reads the history with one streaming `git` run per load. This refines the "Git read path" row above, which stays as decided.

## Consequences

- The history load stays a streamed one-shot run, also after iteration 2.

## As built

[`crates/gitmedussa-core/src/git/object_reader.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/object_reader.rs) (the reader) and [`crates/gitmedussa-core/src/load`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/load) (the history load). See [The Git process](../../architecture/git-process.md) and [Loading the history](../../architecture/loading-history.md).

## Related

- Amends [ADR-0023](0023-read-through-long-lived-git-processes.md); [ADR-0046](0046-serve-file-contents-through-one-cat-file-per-repository.md).

Moved from the old decisions file: Decided table, row "When the long-lived `git` process is built". The [source map](source-map.md) lists where every part of that file went.
