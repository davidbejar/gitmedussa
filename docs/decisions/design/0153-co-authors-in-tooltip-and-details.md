# DES-0153: Co-authors are shown in the avatar's tooltip and in the details panel

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-15 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Iteration 6 (version 0.6.0) |

This record says where the co-authors of a commit (the `Co-Authored-By` lines of its message) are shown, and how they are read.

## Context

Hovering an avatar shows the author ([DES-0140](0140-author-name-on-avatar-hover-in-milestone-1.md)). A commit can name co-authors in its message (the mockups show names such as "Claude Opus 5.5"). The maintainer decided that they are read for one commit on hover and never loaded with the history; the reasons were not written down beyond the project's priority of speed and low memory on 100,000 commits.

## Options considered

The record names no alternatives for the display. For how the co-authors are read, see [ADR-0129](../adr/0129-one-tracked-tooltip-and-a-separate-coauthor-reader.md).

## Decision

The avatar's tooltip shows "Author: name" and "Co-authors: a, b": names only, each labelled. The co-authors are read on hover, for that one commit, and are never loaded with the history. The details panel gets a "Co-authors" line.

## Consequences

The co-authors are not part of the history that is loaded.

## As built

Not built yet.

## Related

- [DES-0140: The author's name shown on hovering an avatar is placed in milestone 1](0140-author-name-on-avatar-hover-in-milestone-1.md)
- [ADR-0129: One tracked tooltip drawn by the graph, and a separate small reader for co-authors](../adr/0129-one-tracked-tooltip-and-a-separate-coauthor-reader.md)

Source: the maintainer's answers of 2026-12-15 in the interview for iteration 6 (question dialog), as the orchestrator wrote them down. The maintainer's exact words were not all kept; where the text below is the orchestrator's reading, it says so.
