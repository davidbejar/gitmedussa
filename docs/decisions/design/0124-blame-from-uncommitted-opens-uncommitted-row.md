# DES-0124: "File blame" on an uncommitted file opens the history on the "Uncommitted changes" row, File side, blame on

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-12 |
| Decided by | The maintainer (decision 9a of the round) |
| Area | History and blame |
| Applies from | Fix round 0.5.1 |

## Context

In 0.5.0 "File blame" on an uncommitted file opened with the checked-out commit selected, not the "Uncommitted changes" row. The blame shown was the committed file's, and no line said "Not committed yet" until the top row was clicked. Decision 2 of iteration 5 had been followed literally; decision 3 suggested the file on disk (roadmap, iteration 5 open points).

## Options considered

The roadmap names the step that was taken: select the uncommitted row when the menu was opened from an uncommitted file. No other options are recorded.

## Decision

Open points taken: (a) "File blame" from an uncommitted file's row opens the history with the "Uncommitted changes" row selected, the File side, and blame on.

In the words of the package 8a note: "File blame" on a file of the uncommitted changes panel opens the file history with the "Uncommitted changes" row selected, on the File side, with blame on. The file on disk shows with its "Not committed yet" lines.

## Consequences

The blame shown is that of the file on disk, with its "Not committed yet" lines.

## As built

"File history" from an uncommitted file is not changed: HEAD's commit stays selected on the Diff side. The first selection is held back until the panel's status answers whether the file differs, so no read or blame of HEAD's commit starts first. The working choices are in the [note on "File blame" from a changed file](../../design/notes/blame-from-changed-file-and-search-box.md); the code is in [`main_window/history_uncommitted.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/main_window/history_uncommitted.rs). See [file history and blame](../../guide/file-history-and-blame.md).

## Not seen on a screen

Tested headless only.

## Related

- [DES-0107: The history screen opens in Diff view; the menu's "File blame" opens File view with blame on](0107-history-first-view.md)
- [DES-0102: The file history has one "Uncommitted changes" row at the top when the file on disk differs from HEAD](0102-history-uncommitted-row.md)
- [DES-0099: A file's history is opened from the diff header, a row icon or a three-item right-click menu](0099-history-ways-in.md)

Source: the former design decisions file, section "Fix round 0.5.1: decisions of 2026-12-12", row "Open points taken", point (a). Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
