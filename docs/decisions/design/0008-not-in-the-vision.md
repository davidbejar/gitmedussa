# DES-0008: Git Flow, submodules, Git LFS, Git hooks and profiles are not in the vision

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Features |
| Applies from | The design round, before iteration 0 |

## Context

Early GitKraken had features that the maintainer does not want in gitMedussa. The research lists Git Flow (from 0.5.0), submodules (0.9.0), profiles (a paid feature of 1.5), Git hooks (2.3) and Git LFS (3.0) ([research](../../research/early-gitkraken-features-and-design.md)).

## Options considered

The record names no alternatives.

## Decision

Not in the vision: Git Flow, submodules, Git LFS, Git hooks, profiles.

## Consequences

No screen is designed for these features. A repository that uses them still opens: gitMedussa reads it with the Git installed on the machine.

## As built

A submodule or a file under an LFS filter appears as a changed file, with a note in place of its diff (see [DES-0061: A file that needs a filter program is listed, and its diff says the diff is not available](0061-files-that-need-a-filter.md) and [DES-0041: The details panel adds a Committer row, the UTC offset, line counts and notes for special changes](0041-details-panel-additions.md)). Nothing manages submodules, LFS, hooks or profiles.

## Related

- [DES-0006: The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements](0006-base-scope-early-gitkraken.md)
- [DES-0061: A file that needs a filter program is listed, and its diff says the diff is not available](0061-files-that-need-a-filter.md)

Source: the former design decisions file, section "Feature vision", row "Not in the vision". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
