# DES-0143: A configurable tab width in diffs is placed in milestone 1

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-13 (design decided 2027-01-01) |
| Decided by | The maintainer (the design: interview for iteration 7, 2027-01-01) |
| Area | Diff |
| Applies from | The second further feature iteration (version 0.7.0, [ADR-0127](../adr/0127-number-the-second-further-feature-iteration-0-7-0.md)) |

## Context

Early GitKraken 2.7.0 (18 July 2017) added a configurable tab width in diffs ([research](../../research/early-gitkraken-features-and-design.md)). gitMedussa 0.5.1 draws a tab as up to four columns, a fixed constant (`TAB_WIDTH` in [`diff/display.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/diff/display.rs)). The maintainer placed it in milestone 1 because it only reads, the same reason that moved file history and blame into milestone 1 ([ADR-0024](../adr/0024-build-milestone-1-as-a-read-only-viewer.md)).

## Options considered

The record names no alternatives.

## Decision

Milestone 1 lets the user set the tab width of diffs.

Decided on 2027-01-01: "Diff option bar: 2, 4, 8; everywhere". The width is chosen in the diff's option bar, and also from the command palette; it is remembered once, with 4 as the default, and holds for diffs, the File view and blame.

## Consequences

The design was decided in the interview of 2027-01-01 and is stated above. It is planned for [iteration 7](../../project/iterations/iteration-7.md).

## As built

Not built. The tab width is fixed at four columns.

## Related

- [ADR-0125: Add further feature iterations to milestone 1 before its code review and documentation iterations](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)
- [DES-0006: The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements](0006-base-scope-early-gitkraken.md)

Source: the maintainer's decisions of 2026-12-13, taken in conversation with the orchestrator, and recorded on the [roadmap](../../project/roadmap.md). The maintainer's exact words were not written down; the decision is given here as the orchestrator relayed it.

The decisions of 2027-01-01 are from the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them. The quoted words are the chosen options' labels; the rest is the text of those options in the main agent's words. The other options offered in the question dialog are not recorded here.
