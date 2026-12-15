# DES-0154: A jump to a hidden commit opens a dialog that gives the reason and asks "keep hidden" or "show all"

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-15 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Iteration 6 (version 0.6.0) |

This record says what happens when something asks the graph to show a commit that hidden branches have removed from view.

## Context

With hiding and soloing ([DES-0138](0138-hide-and-solo-branches-in-milestone-1.md)), a commit can be absent from the graph although a jump ("Show in graph" from the file history, the finder, the left panel) wants it.

## Options considered

The record names no alternatives.

## Decision

A jump to a hidden commit opens a modal dialog that gives the reason and asks "keep hidden" or "show all". The two answers are the maintainer's own wording; the rest of the dialog's text and layout were still to be confirmed when this was written. The dialog opens on every jump ("Show in graph" and the others) except a click on the hidden branch's own row. The search looks only in visible commits.

## Consequences

The user is never taken to a commit that is not on the screen without being told why.

## As built

Not built yet.

## Related

- [DES-0138: Hiding or soloing a branch in the graph, with "Show all", is placed in milestone 1](0138-hide-and-solo-branches-in-milestone-1.md)
- [ADR-0128: Hide and solo with an index of visible rows over the one table](../adr/0128-hide-and-solo-with-an-index-of-visible-rows.md)

Source: the maintainer's answers of 2026-12-15 in the interview for iteration 6 (question dialog), as the orchestrator wrote them down. The maintainer's exact words were not all kept; where the text below is the orchestrator's reading, it says so.
