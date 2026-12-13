# ADR-0046: Serve file contents through one `git cat-file --batch` per open repository

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-04 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 2 |

This record serves file contents through one `git cat-file --batch` process per open repository, shut down when the repository is closed.

## Context

The read path keeps long-lived `git` processes ([ADR-0023](0023-read-through-long-lived-git-processes.md)). A diff needs the old and new contents of each file.

## Options considered

The record names no alternatives.

## Decision

> One `git cat-file --batch` per open repository serves file contents (measured 0.01 to 0.07 ms per request in `spikes/git-cost/README.md`). It is shut down when the repository is closed.

## Consequences

- A request answers in well under a millisecond once the process runs.
- While a diff is open two more readers run ([ADR-0058](0058-open-two-more-readers-while-a-diff-is-open.md)); the file history screen and File view have their own readers.

## As built

`ObjectReader` in [`crates/gitmedussa-core/src/git/object_reader.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/object_reader.rs); see [The Git process](../../architecture/git-process.md).

The code differs from the decision's words. An `ObjectReader` owns up to two lazy processes, `git cat-file --batch` and `git cat-file --batch-check`, each started by the first request that needs it. The commit-details thread ([`crates/gitmedussa-core/src/details/mod.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/details/mod.rs)) and the file-content thread ([`crates/gitmedussa-core/src/details/file.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/details/file.rs)) each own a reader. Other readers exist for the file history ([`crates/gitmedussa/src/history/source.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/history/source.rs)), the File view ([`crates/gitmedussa/src/history/file_view/source.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/history/file_view/source.rs)), each uncommitted-file diff ([`crates/gitmedussa/src/shell/uncommitted/port.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/uncommitted/port.rs)) and the blame's file text ([`crates/gitmedussa-core/src/blame/file.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/blame/file.rs)). The benchmark's count, one `git` child process before any diff and three with a diff open (0.5.1 run, [summary](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md)), is a measured result, not a design limit.

## Related

- [ADR-0023](0023-read-through-long-lived-git-processes.md), [ADR-0042](0042-build-the-long-lived-git-process-in-iteration-2.md), [ADR-0058](0058-open-two-more-readers-while-a-diff-is-open.md).

Moved from the old decisions file: Decided table, row "Long-lived `git` process". The [source map](source-map.md) lists where every part of that file went.
