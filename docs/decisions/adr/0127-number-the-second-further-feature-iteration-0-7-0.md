# ADR-0127: The second further feature iteration of milestone 1 is version 0.7.0

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-15 |
| Decided by | The maintainer |
| Area | Release |
| Applies from | The second further feature iteration of milestone 1 |

This record gives the second further feature iteration its version and says what it holds, after the interview of 2026-12-15 split the work in two.

## Context

On 2026-12-13 the maintainer placed more read-only features in milestone 1 ([ADR-0125](0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)) and numbered the first further iteration 0.6.0 ([ADR-0126](0126-number-the-first-further-feature-iteration-0-6-0.md)). ADR-0126 left the versions of later ones open: the pattern `0.<iteration>.0` suggested 0.7.0, which was a reading of the pattern, not a decision. In the interview of 2026-12-15 the work was split into two iterations.

## Options considered

The record names no alternatives. The maintainer confirmed the split into two iterations.

## Decision

There are two further feature iterations. The first is version 0.6.0 (the graph: diff between selected commits, hide and solo with Show all, J and K and the first and last keys, avatar hover, arrow keys between files, and the building that follows from the open design records settled that day, the blame changes included). The second is version 0.7.0 (view all files, the diff tab width, copy a selection, zoom, the window's size and position, "Open file" and "Show in Finder", and the "Uncommitted changes" row as the newest end of a multi-selection, for pairs and consecutive runs). Version 1.0.0 still comes after the reviews.

## Consequences

The version in `Cargo.toml` is 0.6.0 from the first package of iteration 6; it becomes 0.7.0 in the second iteration. A release follows only on the maintainer's word.

## As built

The workspace version is 0.6.0; see [the versions section of CLAUDE.md](https://github.com/davidbejar/gitmedussa/blob/main/CLAUDE.md) and the [roadmap](../../project/roadmap.md).

## Later: the scope of 0.7.0 (2027-01-01)

The interview for iteration 7 changed the scope listed above. The "Uncommitted changes" end of a multi-selection allows gaps, not only pairs and consecutive runs ([DES-0137](../design/0137-multi-commit-diff-in-milestone-1.md)), and the window's size is remembered but not its position ([DES-0146](../design/0146-window-size-and-position-remembered-in-milestone-1.md)). The whole scope is on the page of [Iteration 7](../../project/iterations/iteration-7.md).

## Related

- [ADR-0125: Add further feature iterations to milestone 1 before its code review and documentation iterations](0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)
- [ADR-0126: The first further feature iteration of milestone 1 is version 0.6.0; 1.0.0 comes after the reviews](0126-number-the-first-further-feature-iteration-0-6-0.md)
- [Iteration 6](../../project/iterations/iteration-6.md)

Source: the maintainer's answers of 2026-12-15 in the interview for iteration 6 (question dialog), as the orchestrator wrote them down. The maintainer's exact words were not all kept; where the text below is the orchestrator's reading, it says so.
