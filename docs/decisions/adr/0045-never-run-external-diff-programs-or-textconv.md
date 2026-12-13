# ADR-0045: Never run external diff programs or textconv filters

| | |
|---|---|
| Status | Accepted |
| Date | 2026-12-04 |
| Decided by | The maintainer |
| Area | Security |
| Applies from | Iteration 2 |

This record makes sure no diff-related `git` run ever starts an external diff program or a textconv filter.

## Context

A repository's configuration and attributes can name programs that Git runs while diffing: an external diff driver or a textconv filter. A repository someone else made could name any program, which gitMedussa would then run on the user's machine just by showing a diff.

## Options considered

The record names no alternatives.

## Decision

> External diff programs and textconv filters are never run. Every diff-related `git` run passes `--no-ext-diff --no-textconv`.

## Consequences

- Diffs of files that need a textconv filter to be readable show their raw content.
- It is one part of the wider rule that no repository-configured program runs ([ADR-0070](0070-never-run-programs-a-repository-names.md)).

## As built

The typed runs place `--no-ext-diff --no-textconv --submodule=short` right after `log` and `diff-tree` ([`crates/gitmedussa-core/src/git/run.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run.rs)); see [The Git engine's safe reads and typed runs](../../architecture/notes/git-engine-safety.md) and [The Git process](../../architecture/git-process.md).

## Related

- [ADR-0070](0070-never-run-programs-a-repository-names.md), [ADR-0079](0079-allow-only-typed-git-runs.md).

Moved from the old decisions file: Decided table, row "Diff safety". The [source map](source-map.md) lists where every part of that file went.
