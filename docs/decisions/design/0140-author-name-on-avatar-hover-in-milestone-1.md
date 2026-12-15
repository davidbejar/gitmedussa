# DES-0140: The author's name shown on hovering an avatar is placed in milestone 1

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-13 (design decided 2026-12-15) |
| Decided by | The maintainer (the design: interview for iteration 6, 2026-12-15) |
| Area | Graph |
| Applies from | Iteration 6 (version 0.6.0) |

## Context

From 3.3.0 (in the 3.1.0 to 3.3.2 releases, October to December 2017), hovering an avatar in early GitKraken showed the author's name ([research](../../research/early-gitkraken-features-and-design.md)). gitMedussa draws avatars as initials in a coloured circle ([DES-0020](0020-avatars-initials-in-circle.md)). The maintainer placed it in milestone 1 because it only reads, the same reason that moved file history and blame into milestone 1 ([ADR-0024](../adr/0024-build-milestone-1-as-a-read-only-viewer.md)).

## Options considered

The mockups offered style A (avatars and label chips) and style B (plain text lines); the maintainer chose A. The record names no other alternatives.

## Decision

Hovering an avatar in the graph shows a tooltip with "Author: name". The co-authors are in the same tooltip, as in [DES-0153](0153-co-authors-in-tooltip-and-details.md). In the one-column graph, where the node is the avatar, one tooltip shows the authors and then the labels. The tooltip is style A of the [iteration 6 mockups](../../design/mockup-iteration-6/README.md): small initials avatars and the graph's own label chips inside today's tooltip box. The engine is in [ADR-0129](../adr/0129-one-tracked-tooltip-and-a-separate-coauthor-reader.md).

## Consequences

Built in iteration 6 (version 0.6.0); the design was decided in the interview of 2026-12-15 and is stated under Decision.

## As built

Not built yet.

## Related

- [ADR-0125: Add further feature iterations to milestone 1 before its code review and documentation iterations](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)
- [DES-0006: The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements](0006-base-scope-early-gitkraken.md)

Source: the maintainer's decisions of 2026-12-13, taken in conversation with the orchestrator, and recorded on the [roadmap](../../project/roadmap.md). The maintainer's exact words were not written down; the decision is given here as the orchestrator relayed it.
