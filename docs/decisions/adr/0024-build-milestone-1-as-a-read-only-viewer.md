# ADR-0024: Build in four milestones, starting with a read-only viewer

| Field | Value |
|---|---|
| Status | Amended by [ADR-0125](0125-add-feature-iterations-to-milestone-1-before-its-reviews.md) |
| Date | 2026-12-03 |
| Decided by | The maintainer |
| Area | Process |
| Applies from | Milestone 1 |

This record splits the product into four milestones and fixes the content of the first: a read-only viewer.

## Context

The early GitKraken research ([early GitKraken research](../../research/early-gitkraken-features-and-design.md)) lists a feature set that runs from the commit graph to drag-and-drop merge, rebase and push, and an in-app conflict tool. The roadmap of 2026-12-03 came out of an interview with the maintainer and orders that set into milestones. The reasoning for the order is not recorded, except for the one move below.

## Options considered

The record names no alternatives. One change is recorded: file history and blame were first placed in milestone 4 and moved into milestone 1, because they only read.

## Decision

> Four milestones. 1: a read-only viewer (graph, commit details, diff views, left panel, uncommitted changes read-only, automatic refresh, search, fuzzy finder, repository tabs, file history and blame). 2: stage, commit, branches, fetch, pull, push. 3: right-click and drag-and-drop actions. 4: merge conflict tool and interactive rebase. File history and blame moved from 4 into 1. Milestone 1 is built in iterations 0 to 5. See the [roadmap](../../roadmap.md).

## Consequences

- Milestone 1 never writes into a repository ([ADR-0041](0041-never-write-into-a-repository-in-milestone-1.md)).
- Code review and documentation iterations close milestone 1 ([ADR-0075](0075-hold-review-and-documentation-iterations-before-milestone-1-ends.md)).
- Milestone 1 will be version 1.0.0 ([ADR-0106](0106-version-the-product-from-0-4-0.md)).

## As built

Iterations 0 to 5 and their fix rounds are built (version 0.5.1). The plan is in the [roadmap](../../project/roadmap.md); the outcomes are in the [iteration pages](../../project/iterations/index.md).

## Related

- [ADR-0041](0041-never-write-into-a-repository-in-milestone-1.md), [ADR-0075](0075-hold-review-and-documentation-iterations-before-milestone-1-ends.md).

Moved from the old decisions file: Decided table, row "Milestones and milestone 1 scope". The [source map](source-map.md) lists where every part of that file went.
