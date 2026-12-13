# ADR-0046: Serve file contents through one `git cat-file --batch` per open repository

| | |
|---|---|
| Status | Accepted |
| Date | 2026-12-04 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 2 |

This record serves file contents through one `git cat-file --batch` process per open repository, shut down when the repository is closed.

## Context

The read path keeps long-lived `git` processes ([ADR-0023](0023-read-through-long-lived-git-processes.md)). A diff needs the old and new contents of each file, often in quick succession as the user moves through files.

## Options considered

The record names no alternatives.

## Decision

> One `git cat-file --batch` per open repository serves file contents (measured 0.01 to 0.07 ms per request in `spikes/git-cost/README.md`). It is shut down when the repository is closed.

## Consequences

- A request answers in well under a millisecond once the process runs.
- While a diff is open two more readers run ([ADR-0058](0058-open-two-more-readers-while-a-diff-is-open.md)); the file history screen and File view have their own readers.

## As built

`ObjectReader` in [`crates/gitmedussa-core/src/git/object_reader.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/object_reader.rs); see [The Git process](../../architecture/git-process.md).

## Related

- [ADR-0023](0023-read-through-long-lived-git-processes.md), [ADR-0042](0042-build-the-long-lived-git-process-in-iteration-2.md), [ADR-0058](0058-open-two-more-readers-while-a-diff-is-open.md).

Moved from the old decisions file: Decided table, row "Long-lived `git` process". The [source map](source-map.md) lists where every part of that file went.
