# DES-0007: Repository tabs, split and inline diffs, word-level diff and interactive rebase are added from later eras

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Features |
| Applies from | The design round, before iteration 0 |

## Context

The base scope is the GitKraken of 2016 and 2017 ([DES-0006: The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements](0006-base-scope-early-gitkraken.md)). The research places some well-known features later: the Hunk, Inline and Split diff views and word diff came with version 4.0 (August 2018), interactive rebase with version 5.0 (March 2019) and repository tabs with version 6.0 (June 2019). In the early era there were no repository tabs and exactly one diff presentation, a unified hunk view ([research](../../research/early-gitkraken-features-and-design.md)).

## Options considered

The record names no alternatives.

## Decision

Later-era extras included: Repository tabs; split and inline diff modes; word-level diff; interactive rebase.

## Consequences

The diff mockup draws four modes, and the main window mockup draws a tab strip. Interactive rebase has a mockup of its own.

## As built

Repository tabs came in iteration 4 ([DES-0086: A background tab stays loaded, and opening an open folder switches to its tab](0086-tabs-background-loaded.md)). The diff view has unified, split and inline layouts and word-level marks, since iteration 2. Interactive rebase changes the repository and is not built in milestone 1. See [tabs](../../guide/tabs.md) and [commit details and the diff](../../guide/commit-details-and-diff.md).

## Related

- [DES-0006: The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements](0006-base-scope-early-gitkraken.md)
- [DES-0017: The mockups of the menus, diff, history and blame, merge tool, rebase and finder are approved as designed](0017-screen-mockups-approved.md)

Source: the former design decisions file, section "Feature vision", row "Later-era extras included". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
