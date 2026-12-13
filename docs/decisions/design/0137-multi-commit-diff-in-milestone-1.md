# DES-0137: A diff between two or more commits selected in the graph is placed in milestone 1

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-13 |
| Decided by | The maintainer |
| Area | Diff |
| Applies from | Milestone 1; the iteration is not decided |

## Context

In early GitKraken, 1.3.0 (9 May 2016) brought multi-select of commits with Cmd/Ctrl-click and Shift-click to diff ranges; the research adds that Shift-clicking two commits diffs between them, and three or more give a combined diff ([research](../../research/early-gitkraken-features-and-design.md)). gitMedussa 0.5.1 selects one commit at a time. The maintainer placed it in milestone 1 because it only reads, the same reason that moved file history and blame into milestone 1 ([ADR-0024](../adr/0024-build-milestone-1-as-a-read-only-viewer.md)).

## Options considered

The record names no alternatives.

## Decision

Milestone 1 gets a diff between two or more commits selected in the graph. The way of selecting them is not decided; early GitKraken used Cmd/Ctrl-click and Shift-click ([research](../../research/early-gitkraken-features-and-design.md)). How the selection and the diff look and behave is not decided either.

## Consequences

The feature is built in one of the further feature iterations of milestone 1 ([ADR-0125](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)); which iteration, and the details of its design, are settled in the interview that precedes that iteration.

## As built

Not built. In 0.5.1 a click selects one commit ([The commit graph](../../guide/graph.md#select-a-commit-and-move-around)).

## Related

- [ADR-0125: Add further feature iterations to milestone 1 before its code review and documentation iterations](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)
- [DES-0006: The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements](0006-base-scope-early-gitkraken.md)

Source: the maintainer's decisions of 2026-12-13, taken in conversation with the orchestrator, and recorded on the [roadmap](../../project/roadmap.md). The maintainer's exact words were not written down; the decision is given here as the orchestrator relayed it.
