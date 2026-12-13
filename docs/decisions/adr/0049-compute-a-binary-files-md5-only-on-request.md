# ADR-0049: Compute a binary file's MD5 only on request

| | |
|---|---|
| Status | Accepted |
| Date | 2026-12-04 |
| Decided by | The maintainer |
| Area | Performance |
| Applies from | Iteration 2 |

This record computes the MD5 of a binary file only when the user asks for it.

## Context

A binary file has no line diff; a hash lets the user tell versions apart. Hashing large binaries on every selection would read whole files for nothing.

## Options considered

The record names no alternatives.

## Decision

> The MD5 of a binary file is computed only on request (a click).

## Consequences

- Selecting a commit with large binaries stays cheap.
- The MD5 stream is cancelled at once by a newer request ([ADR-0059](0059-cancel-a-git-read-only-after-it-stalls.md)). The `md-5` crate is a dependency ([ADR-0053](0053-use-gix-imara-diff.md)).

## As built

[`crates/gitmedussa-core/src/diff/md5.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/diff/md5.rs).

## Related

- [ADR-0053](0053-use-gix-imara-diff.md), [ADR-0059](0059-cancel-a-git-read-only-after-it-stalls.md).

Moved from the old decisions file: Decided table, row "Binary file hashes". The [source map](source-map.md) lists where every part of that file went.
