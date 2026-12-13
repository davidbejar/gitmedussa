# DES-0100: A file's history starts at the commit the user came from and goes back in time, following renames

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-11 |
| Decided by | The maintainer |
| Area | History and blame |
| Applies from | Iteration 5 (version 0.5.0) |

## Context

The user opens a file's history from a commit. The list could start at that commit, or at the newest commit of the checked-out branch.

## Options considered

The options were numbered; the record keeps the maintainer's answer, which joins options 1 and 2, and the chosen follow-up option. The full text of the options is not recorded.

## Decision

Where a file's history starts: Asked where the history starts, the maintainer answered: "Can it can be like 1 and 2 at once, meaning, it shows 2 by default but gives the option to show what happened after (if after exists).?" and then chose "Later on the checked-out branch, added above". So the list starts at the commit the user came from and goes back in time, following renames.

## Consequences

The later commits are offered by a line at the top ([DES-0101](0101-show-later-commits.md)).

## As built

Following renames goes on through copies too, and a merge is a row when the file differs from its first parent ([file history screen note](../../design/notes/file-history-screen.md)). The rows are read by [`history/source.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/history/source.rs). Every row is kept in memory, about 158 bytes for a realistic row, 15.8 MB for 100,000 rows counting the rows' chunks only. See [file history and blame](../../guide/file-history-and-blame.md).

## Related

- [DES-0101: A "Show N later commits" line adds the file's later commits on the checked-out branch](0101-show-later-commits.md)
- [DES-0099: A file's history is opened from the diff header, a row icon or a three-item right-click menu](0099-history-ways-in.md)

Source: the former design decisions file, section "Iteration 5: file history and blame", row "Where a file's history starts". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
