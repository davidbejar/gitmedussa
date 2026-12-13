# ADR-0044: Compute line diffs in Rust; Git only lists files and hands over contents

| | |
|---|---|
| Status | Accepted; amended by [ADR-0053](0053-use-gix-imara-diff.md) |
| Date | 2026-12-04 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 2 |

This record splits the diff work: Git lists the changed files and hands over the file contents, and Rust computes the line diff, the word-level changes and ignore-whitespace.

## Context

A diff view needs line pairs, word-level marks and an ignore-whitespace mode. `git diff` can produce text patches, but it would then also apply the repository's diff configuration (external diff programs, textconv) and would need a process per request. Computing in process allows a diff on already-read contents and fine control over limits.

## Options considered

The record names no alternatives.

## Decision

> Git lists the changed files and hands over file contents. Rust computes the line diff with `imara-diff` (the library gitoxide uses; as built, its maintained copy `gix-imara-diff` 0.3.4, see the iteration 2 proposals below), plus word-level changes and ignore-whitespace in Rust.

## Consequences

- No repository diff configuration runs ([ADR-0045](0045-never-run-external-diff-programs-or-textconv.md)).
- Limits for large inputs are ours to set ([ADR-0048](0048-do-not-load-very-large-diffs-until-asked.md), [ADR-0054](0054-limit-large-diffs-and-refuse-load-anyway-above-a-ceiling.md), [ADR-0055](0055-use-myers-above-100000-lines.md)).
- A running diff cannot be cancelled, because the library has no hook ([ADR-0056](0056-run-each-diff-on-its-own-thread.md)).

## As built

[`crates/gitmedussa-core/src/diff`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/diff); see [The diff engine](../../architecture/diff.md).

## Related

- Amended by [ADR-0053](0053-use-gix-imara-diff.md) (the library as built); [ADR-0045](0045-never-run-external-diff-programs-or-textconv.md), [ADR-0046](0046-serve-file-contents-through-one-cat-file-per-repository.md).

Moved from the old decisions file: Decided table, row "Diff engine". The [source map](source-map.md) lists where every part of that file went.
