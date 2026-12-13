# DES-0084: The finder's files are those of the selection, and greyed-out commands rank lower

| Field | Value |
|---|---|
| Status | Working choice, not confirmed |
| Date | 2026-12-10 |
| Decided by | Working choices of the interview's record (not asked, not decisions) |
| Area | Search and finder |
| Applies from | Iteration 4 (version 0.4.0) |

## Context

The maintainer decided what the finder lists ([DES-0082: One finder box offers repositories, branches, tags, stashes, changed files and commands](0082-finder-contents.md), [DES-0083: The finder's commands are what the app can do, plus the mockup's write commands greyed out](0083-finder-commands.md)). Which files and in what order were not asked.

## Options considered

The record names no alternatives.

## Decision

Finder working choices (not asked, not decisions): The finder's files are the changed files of the selected commit, or of the work in progress; greyed-out commands rank below usable ones.

## Consequences

With nothing selected the finder lists no files.

## As built

Refined when built: see [DES-0090: How the finder lists and opens repositories, refs, files and commands](0090-finder-sources-package-13.md).

## Related

- [DES-0090: How the finder lists and opens repositories, refs, files and commands](0090-finder-sources-package-13.md)

Source: the former design decisions file, section "Iteration 4: search, finder, command palette, tabs", row "Finder working choices (not asked, not decisions)". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
