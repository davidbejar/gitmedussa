# DES-0005: The most valued capabilities are the multi-branch graph, right-click actions, diff, blame and history, and drag and drop

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Features |
| Applies from | The design round, before iteration 0 |

## Context

Early GitKraken had many features. The maintainer named the ones that matter most, so that the roadmap could order the work and a trade-off could be settled in their favour.

## Options considered

The record names no alternatives.

## Decision

Most valued capabilities: Multi-branch commit graph; right-click commit actions; diff, blame and file history; drag-and-drop branch actions.

## Consequences

The roadmap builds the graph first (iteration 1), then the diff (iteration 2), then file history and blame (iteration 5). Right-click commit actions and drag-and-drop branch actions change the repository, so they belong to a later milestone: milestone 1 is read-only.

## As built

Version 0.5.1 has the multi-branch graph, the diff views, file history and blame. It has a right-click menu only on file rows ([DES-0099: A file's history is opened from the diff header, a row icon or a three-item right-click menu](0099-history-ways-in.md)); there is no right-click menu on commits or branches and no drag and drop yet. See the [limits](../../guide/limits.md).

## Related

- [DES-0006: The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements](0006-base-scope-early-gitkraken.md)
- [DES-0017: The mockups of the menus, diff, history and blame, merge tool, rebase and finder are approved as designed](0017-screen-mockups-approved.md)

Source: the former design decisions file, section "Product", row "Most valued capabilities". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
