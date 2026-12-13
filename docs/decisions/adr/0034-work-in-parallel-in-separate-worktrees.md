# ADR-0034: Work in parallel in separate worktrees, at most two builds at once

| | |
|---|---|
| Status | Accepted |
| Date | 2026-12-03 |
| Decided by | The maintainer |
| Area | Process |
| Applies from | Iteration 0 |

This record puts each parallel subagent in its own git worktree with its own build folder, with at most two builds at once.

## Context

On 2026-12-01 two actors shared one checkout and a commit landed on the wrong branch. A branch is a property of a checkout, so two actors in one checkout cannot both be on the branch they think they are on. Rust builds are also heavy on one machine.

## Options considered

Iteration 0's package b measured whether worktrees should share one cargo build cache or keep separate ones, with build time and disk use; separate ones were chosen.

## Decision

> Parallel subagents work in separate git worktrees under `.worktrees/`, each with its own build folder, at most two builds at once. See [parallel-work.md](../../development/parallel-work.md).

## Consequences

- At most two builds or test runs at once stayed the rule when it was looked at again on 2026-12-10 ([ADR-0100](0100-lift-the-gates-to-350-ms-and-120-mb.md)).
- Disk use grows with the number of worktrees.

## As built

See [Parallel work in git worktrees](../../development/parallel-work.md).

## Related

- [ADR-0005](0005-the-main-session-orchestrates-subagents-make-changes.md), [ADR-0025](0025-run-each-iteration-on-its-own-branch.md).

Moved from the old decisions file: Decided table, row "Parallel work". The [source map](source-map.md) lists where every part of that file went.
