# DES-0139: J and K, and keys to jump to the first and the last commit, are placed in milestone 1

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-13 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Milestone 1; the iteration is not decided |

## Context

The January 2017 shortcut list of early GitKraken has J or Down and K or Up for the next and previous commit, and Cmd+Up / Cmd+Down (Ctrl+Home / Ctrl+End on Windows) for the first and last commit; the research gives no version in which they arrived ([research](../../research/early-gitkraken-features-and-design.md)). In gitMedussa 0.5.1, Up and Down select the row above or below, and the graph has no Page Up, Page Down, Home or End keys ([The commit graph](../../guide/graph.md#select-a-commit-and-move-around)). The maintainer placed it in milestone 1 because it only reads, the same reason that moved file history and blame into milestone 1 ([ADR-0024](../adr/0024-build-milestone-1-as-a-read-only-viewer.md)).

## Options considered

The record names no alternatives.

## Decision

Milestone 1 gets J and K to move through the graph, and keys to jump to the first and the last commit. Which keys exactly jump is not decided.

## Consequences

The feature is built in one of the further feature iterations of milestone 1 ([ADR-0125](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)); which iteration, and the details of its design, are settled in the interview that precedes that iteration.

## As built

Not built. Up and Down move the selection.

## Related

- [ADR-0125: Add further feature iterations to milestone 1 before its code review and documentation iterations](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)
- [DES-0006: The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements](0006-base-scope-early-gitkraken.md)

Source: the maintainer's decisions of 2026-12-13, taken in conversation with the orchestrator after the documentation push, and recorded on the [roadmap](../../project/roadmap.md). The maintainer's exact words were not written down; the decision is given here as the orchestrator relayed it.
