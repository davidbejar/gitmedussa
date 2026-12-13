# DES-0107: The history screen opens in Diff view; the menu's "File blame" opens File view with blame on

| Field | Value |
|---|---|
| Status | Amended by [DES-0124](0124-blame-from-uncommitted-opens-uncommitted-row.md) |
| Date | 2026-12-11 |
| Decided by | The maintainer |
| Area | History and blame |
| Applies from | Iteration 5 (version 0.5.0) |

## Context

The history screen has two sides, Diff and File, and blame can be on or off on the File side. Each way in needs a starting state.

## Options considered

The record names no alternatives.

## Decision

Which view opens first: The history screen always opens in Diff view, from the button and from the row icon. The menu's "File history" opens Diff view; the menu's "File blame" opens File view with blame on. None of this is saved.

## Consequences

Which view opens depends only on the way in, since none of it is saved.

## As built

The opening state is set in [`main_window/file_menu_slot.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/main_window/file_menu_slot.rs). In fix round 0.5.1, "File blame" from an uncommitted file opens with the "Uncommitted changes" row selected ([DES-0124](0124-blame-from-uncommitted-opens-uncommitted-row.md)). See the [file menu note](../../design/notes/file-context-menu.md) and [file history and blame](../../guide/file-history-and-blame.md).

## Related

- [DES-0099: A file's history is opened from the diff header, a row icon or a three-item right-click menu](0099-history-ways-in.md)
- [DES-0124: "File blame" on an uncommitted file opens the history on the "Uncommitted changes" row, File side, blame on](0124-blame-from-uncommitted-opens-uncommitted-row.md)

Source: the former design decisions file, section "Iteration 5: file history and blame", row "Which view opens first". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
