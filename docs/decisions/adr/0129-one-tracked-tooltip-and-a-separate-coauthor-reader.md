# ADR-0129: One tracked tooltip drawn by the graph, and a separate small reader for co-authors

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-15 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 6 (version 0.6.0) |

This record decides how the hovers of the graph are drawn and how co-authors are read ([DES-0140](../design/0140-author-name-on-avatar-hover-in-milestone-1.md), [DES-0152](../design/0152-labels-hover-over-a-plus-chip.md), [DES-0153](../design/0153-co-authors-in-tooltip-and-details.md)).

## Context

The graph needs a tooltip over avatars and over the "+1" chip. Co-authors are named in the commit message; the maintainer decided that they are never loaded with the history.

## Options considered

The record names no alternatives.

## Decision

One tracked tooltip, drawn by the graph itself. The co-authors are read by a small, separate reader that starts on first use; the last 256 results are kept. Co-authors are read on hover for that one commit and never loaded with the history. Staffing: the reader is written by Opus at high effort and reviewed by a second Opus.

## Consequences

No extra work at load time and no extra reader until the first hover. The cache is bounded at 256 results.

## As built

Not built yet.

## Related

- [DES-0153: Co-authors are shown in the avatar's tooltip and in the details panel](../design/0153-co-authors-in-tooltip-and-details.md)
- [DES-0152: Hovering the "+1" chip of a label list shows all the labels, in both graphs](../design/0152-labels-hover-over-a-plus-chip.md)

Source: the maintainer's answers of 2026-12-15 in the interview for iteration 6 (question dialog), as the orchestrator wrote them down. The maintainer's exact words were not all kept; where the text below is the orchestrator's reading, it says so.
