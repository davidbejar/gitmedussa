# DES-0140: The author's name shown on hovering an avatar is placed in milestone 1

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-13 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Milestone 1; the iteration is not decided |

## Context

From 3.3.0 (in the 3.1.0 to 3.3.2 releases, October to December 2017), hovering an avatar in early GitKraken showed the author's name ([research](../../research/early-gitkraken-features-and-design.md)). gitMedussa draws avatars as initials in a coloured circle ([DES-0020](0020-avatars-initials-in-circle.md)). The maintainer placed it in milestone 1 because it only reads, the same reason that moved file history and blame into milestone 1 ([ADR-0024](../adr/0024-build-milestone-1-as-a-read-only-viewer.md)).

## Options considered

The record names no alternatives.

## Decision

Milestone 1 shows the author's name when the pointer is over an avatar in the graph.

## Consequences

The feature is built in one of the further feature iterations of milestone 1 ([ADR-0125](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)); which iteration, and the details of its design, are settled in the interview that precedes that iteration.

## As built

Not built.

## Related

- [ADR-0125: Add further feature iterations to milestone 1 before its code review and documentation iterations](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)
- [DES-0006: The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements](0006-base-scope-early-gitkraken.md)

Source: the maintainer's decisions of 2026-12-13, taken in conversation with the orchestrator after the documentation push, and recorded on the [roadmap](../../project/roadmap.md). The maintainer's exact words were not written down; the decision is given here as the orchestrator relayed it.
