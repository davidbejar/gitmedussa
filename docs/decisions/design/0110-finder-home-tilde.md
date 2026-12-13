# DES-0110: The finder shortens the home folder to "~" in repository paths

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-11 |
| Decided by | The maintainer |
| Area | Search and finder |
| Applies from | Iteration 5 (version 0.5.0) |

## Context

The finder lists open and recent repositories with their paths. A full path starts with the home folder, which is long and the same for every entry.

## Options considered

The record names no alternatives.

## Decision

Finder paths: The finder shortens the home folder to `~` in repository paths, and the Windows equivalent.

## Consequences

The part of the path that tells repositories apart is visible.

## As built

On Windows the path is shown with `~` and backslashes; the status bar and other places keep the full path ([DES-0090: How the finder lists and opens repositories, refs, files and commands](0090-finder-sources-package-13.md), [`finder/home.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/finder/home.rs)). See [search and the finder](../../guide/search-and-finder.md).

## Related

- [DES-0090: How the finder lists and opens repositories, refs, files and commands](0090-finder-sources-package-13.md)

Source: the former design decisions file, section "Iteration 5: file history and blame", row "Finder paths". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
