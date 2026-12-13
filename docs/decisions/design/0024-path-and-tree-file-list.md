# DES-0024: The file list has both Path and Tree views, with a switch

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-04 |
| Decided by | The maintainer |
| Area | Panels |
| Applies from | Iteration 2 |

## Context

The right panel lists the files a commit changed. A flat list of full paths is quick to scan; a tree grouped by folder shows where the changes are. Early GitKraken added a tree view in version 1.5 ([research](../../research/early-gitkraken-features-and-design.md)).

## Options considered

The record names no alternatives.

## Decision

File list: Both Path and Tree views, with a switch between them.

## Consequences

The mockup draws the switch only in the staging panel, so its place and form in the commit panel were a working choice ([DES-0040: The commit file list gets a Path/Tree switch, and its tree is flat with one row per folder](0040-commit-path-tree-switch.md)). The uncommitted lists got the same switch in iteration 3 ([DES-0062: Conflicted files go in Unstaged, counts stay exact, and the three lists get the Path/Tree switch](0062-uncommitted-lists-details.md)).

## As built

The choice is saved between launches for each of the three right-panel contents ([DES-0092: What is saved, when it is written, and how a settings file is restored](0092-saving-restoring-working-choices.md)). See [commit details and the diff](../../guide/commit-details-and-diff.md).

## Related

- [DES-0040: The commit file list gets a Path/Tree switch, and its tree is flat with one row per folder](0040-commit-path-tree-switch.md)
- [DES-0028: Diff and file-list view choices are remembered until the program quits](0028-view-choices-remembered-until-quit.md)

Source: the former design decisions file, section "Iteration 2: commit details and the diff views", row "File list". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
