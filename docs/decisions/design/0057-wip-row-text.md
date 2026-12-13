# DES-0057: The work-in-progress row reads "Uncommitted changes" with counts per kind

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Wording |
| Applies from | Iteration 3 |

## Context

The work-in-progress row sits at the top of the graph when there are uncommitted changes ([DES-0055](0055-wip-row-only-with-changes.md)). It has no author, date or hash of its own.

## Options considered

The record names no alternatives.

## Decision

Work-in-progress row text: "Uncommitted changes" followed by counts per kind (staged, unstaged, untracked), a zero count left out. The author, date and hash cells stay empty.

## Consequences

The counts tell the kinds of change apart.

## As built

The row also carries a "WIP" badge in front of its text ([`graph/view.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/view.rs)). See [the commit graph](../../guide/graph.md).

## Related

- [DES-0055: The work-in-progress row is drawn only when there are uncommitted changes, joined to HEAD](0055-wip-row-only-with-changes.md)
- [DES-0058: A merge, rebase, cherry-pick or revert in progress shows a notice before the row text, and conflicted files are not marked](0058-in-progress-notice.md)
- [DES-0075: Stash rows carry a "STASH" badge in front of their message](0075-stash-badge.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Work-in-progress row text". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
