# DES-0099: A file's history is opened from the diff header, a row icon or a three-item right-click menu

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-11 |
| Decided by | The maintainer |
| Area | History and blame |
| Applies from | Iteration 5 (version 0.5.0) |

## Context

Iteration 5 builds file history and blame: for one file, the commits that changed it and, for each line, the commit that last changed it. In early GitKraken, right-clicking a file in a commit's file list gave "File History", "File Blame", then "Show in Finder" and "Open file" ([research](../../research/early-gitkraken-features-and-design.md)). The approved mockup is [`History.dc.html`](https://github.com/davidbejar/gitmedussa/blob/main/docs/design/mockup/History.dc.html), built as drawn except where a decision says otherwise. Decided on 2026-12-11 in the question dialog.

## Options considered

The record names no alternatives. "Open file" and "Show in Finder" were left out.

## Decision

Ways in: All of these: a "History" button in the header of the open diff view; an icon on a changed-file row, shown on the row under the pointer; and a small right-click menu on files with exactly "File history", "File blame" and "Copy file path". "Open file" and "Show in Finder" are not built; the write items stay in their milestones. The finder stays as it is: it keeps opening diffs and does not list tracked files.

## Consequences

The right-click menu on a file is the only right-click menu in 0.5.1.

## As built

The menu opens on the files of a commit, of a stash and of the uncommitted lists, and its items are turned off where they cannot work; the full rules are in the [file menu note](../../design/notes/file-context-menu.md). The History button and the row icon use one rule for which commit and name to start from (`history_path`). The code is in [`shell/file_menu.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/file_menu.rs), [`shell/history_icon.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/history_icon.rs) and [`shell/commit_details/history_button.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/commit_details/history_button.rs). See [file history and blame](../../guide/file-history-and-blame.md).

<!-- picture: history-blame | the file history screen of 0.5.1 with the File view and blame on: the list of commits on the left, the gutter beside the text | alt: The file history screen with the list of a file's commits and the file's text with the blame gutter | caption: File history and blame in version 0.5.1, reached from a file's right-click menu. -->

## Not seen on a screen

The menu's look (colours, shadow, radius, sizes) is built from the mockup and was not looked at on a screen. The roadmap lists the menu, the hover icon and the History button as still unseen by anyone after iteration 5.

## Related

- [DES-0107: The history screen opens in Diff view; the menu's "File blame" opens File view with blame on](0107-history-first-view.md)
- [DES-0100: A file's history starts at the commit the user came from and goes back in time, following renames](0100-history-start-point.md)
- [DES-0124: "File blame" on an uncommitted file opens the history on the "Uncommitted changes" row, File side, blame on](0124-blame-from-uncommitted-opens-uncommitted-row.md)

Source: the former design decisions file, section "Iteration 5: file history and blame", row "Ways in". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
