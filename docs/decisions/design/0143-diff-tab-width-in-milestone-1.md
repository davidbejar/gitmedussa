# DES-0143: A configurable tab width in diffs is placed in milestone 1

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-13 |
| Decided by | The maintainer |
| Area | Diff |
| Applies from | The second further feature iteration (version 0.7.0, [ADR-0127](../adr/0127-number-the-second-further-feature-iteration-0-7-0.md)) |

## Context

Early GitKraken 2.7.0 (18 July 2017) added a configurable tab width in diffs ([research](../../research/early-gitkraken-features-and-design.md)). gitMedussa 0.5.1 draws a tab as up to four columns, a fixed constant (`TAB_WIDTH` in [`diff/display.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/diff/display.rs)). The maintainer placed it in milestone 1 because it only reads, the same reason that moved file history and blame into milestone 1 ([ADR-0024](../adr/0024-build-milestone-1-as-a-read-only-viewer.md)).

## Options considered

The record names no alternatives.

## Decision

Milestone 1 lets the user set the tab width of diffs. Where it is set, and whether the File view of the file history follows it, is not decided.

## Consequences

The feature is built in one of the further feature iterations of milestone 1 ([ADR-0125](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)); which iteration, and the details of its design, are settled in the interview that precedes that iteration.

## As built

Not built. The tab width is fixed at four columns.

## Related

- [ADR-0125: Add further feature iterations to milestone 1 before its code review and documentation iterations](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)
- [DES-0006: The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements](0006-base-scope-early-gitkraken.md)

Source: the maintainer's decisions of 2026-12-13, taken in conversation with the orchestrator, and recorded on the [roadmap](../../project/roadmap.md). The maintainer's exact words were not written down; the decision is given here as the orchestrator relayed it.
