# DES-0020: Avatars are an initial or two in a coloured circle

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-04 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Iteration 1 |

## Context

In early GitKraken each commit node was a circle holding the author's picture inside a ring in the lane colour ([research](../../research/early-gitkraken-features-and-design.md)). Fetching pictures means asking a web service about each author, which costs time and sends the authors' email addresses away.

## Options considered

The record names no alternatives. The record leaves fetching pictures for a later iteration.

## Decision

Avatars: An initial or two in a coloured circle, for now. Fetching pictures is decided in a later iteration, and would be off by default.

## Consequences

No picture is fetched and no address leaves the machine. Whether pictures come later is still to be decided; if they do, they are off unless the user turns them on.

## As built

A commit with no name but an email takes its initials from the email; with neither, the circle shows "?". See [the commit graph](../../guide/graph.md).

## Related

- [DES-0012: A graph row shows labels, graph, message and relative date; author, date and SHA columns can be switched on](0012-graph-row-early-style.md)
- [DES-0009: gitMedussa is pure Git, with no accounts or sign-in](0009-pure-git-no-accounts.md)

Source: the former design decisions file, section "Iteration 1: opening a repository", row "Avatars". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
