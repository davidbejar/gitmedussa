# DES-0006: The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Features |
| Applies from | The design round, before iteration 0 |

## Context

The project began with research into the early, free versions of GitKraken, from the open beta of January 2016 to version 3.3.2 of December 2017 ([research](../../research/early-gitkraken-features-and-design.md)). The research found that nearly every signature feature shipped within about 90 days of the open beta, and that later releases in that era added refinements rather than new concepts. The feature vision is the whole intended surface; the roadmap splits it into iterations.

## Options considered

The research names three boundaries for the era: the fully free period (January to July 2016), the free core with a paid add-on (to December 2017), and an outer limit at version 4.0 (August 2018). The record does not say why the chosen boundary was preferred.

## Decision

Base scope: The 2016 core of early GitKraken plus its 2016 to 2017 refinements. Core: commit graph, right-click menus, drag-and-drop, staging by file, hunk and line, diff, file history and blame, stash, merge conflict tool, undo and redo. Refinements: fuzzy finder and command palette, tree view, branch folders, left-panel filter, multi-select, commit search.

## Consequences

The mockups were drawn for this surface ([DES-0017: The mockups of the menus, diff, history and blame, merge tool, rebase and finder are approved as designed](0017-screen-mockups-approved.md)). A few features of later years are added on purpose ([DES-0007: Repository tabs, split and inline diffs, word-level diff and interactive rebase are added from later eras](0007-later-era-extras.md)) and a few of the era are left out ([DES-0008: Git Flow, submodules, Git LFS, Git hooks and profiles are not in the vision](0008-not-in-the-vision.md)).

## As built

Milestone 1 builds the read-only part: the graph, the left panel with folders and filter, the diff, file history and blame, the finder and command palette, commit search and repository tabs. Staging, stash actions, the merge conflict tool, undo and redo, menus on commits and drag and drop change the repository and wait for later milestones. See the [roadmap](../../roadmap.md) and the [limits](../../guide/limits.md).

## Related

- [DES-0007: Repository tabs, split and inline diffs, word-level diff and interactive rebase are added from later eras](0007-later-era-extras.md)
- [DES-0008: Git Flow, submodules, Git LFS, Git hooks and profiles are not in the vision](0008-not-in-the-vision.md)
- [DES-0005: The most valued capabilities are the multi-branch graph, right-click actions, diff, blame and history, and drag and drop](0005-most-valued-capabilities.md)

Source: the former design decisions file, section "Feature vision", row "Base scope". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
