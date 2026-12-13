# ADR-0025: Run each iteration on its own branch, with one go and one pull request

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-03 |
| Decided by | The maintainer |
| Area | Process |
| Applies from | Iteration 0 |

This record sets the flow of an iteration: one go, one iteration branch, small branches merged into it after review, and one pull request into main.

## Context

Many subagents work at once ([ADR-0005](0005-the-main-session-orchestrates-subagents-make-changes.md)), and main receives only what the maintainer merges ([ADR-0011](0011-never-commit-to-main.md)). This record sets how their work comes together. The reasoning is not recorded beyond the decision's text.

## Options considered

The record names no alternatives.

## Decision

> One go covers one whole iteration. Subagents work in parallel on small branches, each in its own worktree; reviewed work is merged into `iteration/<n>-<name>`, never into main. The maintainer gets one pull request into main, with a summary and builds to try.

`CLAUDE.md` adds: "Each iteration has its own branch, `iteration/<n>-<name>`, cut from main. ... Reviewed work is merged into the iteration branch by a subagent. The finished iteration reaches main through one pull request." and "Merging reviewed work into an iteration branch is the only merge Claude performs."

## Consequences

- The pull request that ends an iteration is the only one opened without asking ([ADR-0007](0007-only-the-maintainer-merges-tags-and-publishes.md)).
- Each pull request carries the end-of-iteration report: summary, demo checklist, installers, benchmark figures, parked questions, a table of subagents.
- Parallel branches need separate worktrees ([ADR-0034](0034-work-in-parallel-in-separate-worktrees.md)).

## As built

The steps are in [How an iteration runs](../../project/iteration-process.md#how-an-iteration-runs); see [How the project is built](../../method/overview.md).

## Related

- Amends [ADR-0004](0004-explain-the-work-then-wait-for-a-go.md) and [ADR-0007](0007-only-the-maintainer-merges-tags-and-publishes.md); [ADR-0026](0026-review-every-piece-of-work-independently.md), [ADR-0034](0034-work-in-parallel-in-separate-worktrees.md).

Moved from the old decisions file: Decided table, row "Iteration branch flow". The [source map](source-map.md) lists where every part of that file went.
