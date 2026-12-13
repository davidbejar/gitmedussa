# DES-0075: Stash rows carry a "STASH" badge in front of their message

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-10 |
| Decided by | The maintainer; how it is drawn is a working choice |
| Area | Graph |
| Applies from | Fix round after iteration 3 (version 0.3.1) |

## Context

Why: in the commit graph a stash row shows Git's default stash message, for example "WIP on main: latest", right below the uncommitted-changes row that carries the "WIP" badge, so stashes looked like uncommitted work.

## Options considered

The chosen option is recorded; the others are not.

## Decision

Stash badge: "Give stash rows a \"STASH\" badge now" (option text: a small badge like the "WIP" one, in front of the stash message, in the fix round after iteration 3).

Working choice, not the maintainer's: the badge is built by the same function as the "WIP" one (same shape, font, size and colours, the theme's chip colour), the message after it still truncates with an ellipsis, and the one-column graph has no message column and is unchanged. The approved mockup is not changed.

## Consequences

A stash and uncommitted work are told apart by the badge as well as by the marker. In fix round 0.5.1 the stash's marker changed too ([DES-0112](0112-stash-rows-lesser-snake-head.md)).

## As built

The badge is drawn in [`graph/view.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/view.rs). See [the commit graph](../../guide/graph.md).

## Related

- [DES-0053: Each stash is its own row in the graph, attached to the commit it was made on](0053-stash-rows-in-graph.md)
- [DES-0057: The work-in-progress row reads "Uncommitted changes" with counts per kind](0057-wip-row-text.md)
- [DES-0112: Stash rows carry the lesser snake head "D2", an outline of the uncommitted head](0112-stash-rows-lesser-snake-head.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Stash badge". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
