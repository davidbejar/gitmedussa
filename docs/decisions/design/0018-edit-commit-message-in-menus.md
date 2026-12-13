# DES-0018: "Edit commit message" stays in the commit and branch menus, as in the original

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Interaction |
| Applies from | The design round, before iteration 0; not built in milestone 1 |

## Context

The one period screenshot of an early GitKraken commit menu, a right-click on a branch label, shows "Edit commit message" among the commit actions, between "Reset master to this commit" and "Revert commit" ([research](../../research/early-gitkraken-features-and-design.md)). Editing a message rewrites history, so whether to keep it was a question.

## Options considered

The record names no alternatives.

## Decision

Commit menu: "Edit commit message" stays in the commit and branch menus, as in the original.

## Consequences

The menus mockup keeps the item. It is built with the other commit actions, in the milestone that adds writing to a repository.

## As built

Not built: version 0.5.1 has no right-click menu on commits or branches. See the [limits](../../guide/limits.md).

## Related

- [DES-0017: The mockups of the menus, diff, history and blame, merge tool, rebase and finder are approved as designed](0017-screen-mockups-approved.md)

Source: the former design decisions file, section "Look and feel", row "Commit menu". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
