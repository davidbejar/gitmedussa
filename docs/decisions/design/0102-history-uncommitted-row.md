# DES-0102: The file history has one "Uncommitted changes" row at the top when the file on disk differs from HEAD

| Field | Value |
|---|---|
| Status | Amended by [DES-0126](0126-uncommitted-row-real-row.md) |
| Date | 2026-12-11 |
| Decided by | The maintainer |
| Area | History and blame |
| Applies from | Iteration 5 (version 0.5.0) |

## Context

A file's history lists commits. The file on disk may have changes not committed yet, and blame on disk needs to say which lines those are.

## Options considered

The record names no alternatives.

## Decision

"Uncommitted changes" row: Included: one row, "Uncommitted changes", at the top, only when the file on disk differs from the checked-out commit. Its Diff view is the file on disk against HEAD, staged and unstaged changes together. Its File view is the file on disk; with blame on, changed lines are marked "Not committed yet". It follows the automatic refresh.

## Consequences

The history answers "what have I changed" as well as "what changed before".

## As built

How the row is built, when it appears, how a staged rename is shown and its known limits are in the [history uncommitted row note](../../design/notes/history-uncommitted-row.md). In fix round 0.5.1 it became a real row with a "WIP" marker and a detail line ([DES-0126: The history's "Uncommitted changes" row looks like a real row, with a marker and a detail line](0126-uncommitted-row-real-row.md)), and "File blame" from an uncommitted file opens on it ([DES-0124: "File blame" on an uncommitted file opens the history on the "Uncommitted changes" row, File side, blame on](0124-blame-from-uncommitted-opens-uncommitted-row.md)). The code is in [`history/uncommitted.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/history/uncommitted.rs). See [file history and blame](../../guide/file-history-and-blame.md).

## Related

- [DES-0126: The history's "Uncommitted changes" row looks like a real row, with a marker and a detail line](0126-uncommitted-row-real-row.md)
- [DES-0124: "File blame" on an uncommitted file opens the history on the "Uncommitted changes" row, File side, blame on](0124-blame-from-uncommitted-opens-uncommitted-row.md)

Source: the former design decisions file, section "Iteration 5: file history and blame", row "\"Uncommitted changes\" row". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
