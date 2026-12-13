# ADR-0024: Build in four milestones, starting with a read-only viewer

| | |
|---|---|
| Status | Accepted |
| Date | 2026-12-03 |
| Decided by | The maintainer |
| Area | Process |
| Applies from | Milestone 1 |

This record splits the product into four milestones and fixes the content of the first: a read-only viewer.

## Context

The early GitKraken feature set is large: the graph, details, diffs, staging, branches, remote work, right-click and drag-and-drop actions, a merge tool and interactive rebase. Building it in one go would delay any usable result and mix the read paths with the risky write paths. The roadmap of 2026-12-03 came out of an interview with the maintainer.

## Options considered

The record names no alternatives. One change is recorded: file history and blame were first placed in milestone 4 and moved into milestone 1, because they only read.

## Decision

> Four milestones. 1: a read-only viewer (graph, commit details, diff views, left panel, uncommitted changes read-only, automatic refresh, search, fuzzy finder, repository tabs, file history and blame). 2: stage, commit, branches, fetch, pull, push. 3: right-click and drag-and-drop actions. 4: merge conflict tool and interactive rebase. File history and blame moved from 4 into 1. Milestone 1 is built in iterations 0 to 5. See the [roadmap](../../roadmap.md).

## Consequences

- Milestone 1 never writes into a repository ([ADR-0041](0041-never-write-into-a-repository-in-milestone-1.md)), which keeps the first version free of destructive operations.
- Code review and documentation iterations close milestone 1 ([ADR-0075](0075-hold-review-and-documentation-iterations-before-milestone-1-ends.md)).
- Milestone 1 will be version 1.0.0 ([ADR-0106](0106-version-the-product-from-0-4-0.md)).

## As built

Iterations 0 to 5 and their fix rounds are built (version 0.5.1). The plan and outcomes are in the [roadmap](../../roadmap.md).

## Related

- [ADR-0041](0041-never-write-into-a-repository-in-milestone-1.md), [ADR-0075](0075-hold-review-and-documentation-iterations-before-milestone-1-ends.md).

Moved from the old decisions file: Decided table, row "Milestones and milestone 1 scope". The [source map](source-map.md) lists where every part of that file went.
