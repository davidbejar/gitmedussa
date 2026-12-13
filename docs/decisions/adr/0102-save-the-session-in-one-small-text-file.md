# ADR-0102: Save the session in one small line-based file in the per-user folder

| Field | Value |
|---|---|
| Status | Accepted (parts are working choices, marked in the Decision) |
| Date | 2026-12-10 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 4 (0.4.0) |

This record saves the session (open tabs, recent repositories, view choices) in one small file of gitMedussa's own line-based format, in the per-user application folder, and loads only the active tab at launch.

## Context

Iteration 4 remembers repository tabs between launches. Milestone 1 writes nothing into a repository ([ADR-0041](0041-never-write-into-a-repository-in-milestone-1.md)). These are answers of the maintainer at the interview for iteration 4.

## Options considered

The record names no alternatives beyond "No new dependency".

## Decision

**Saving between launches.**

- Saved: the open tabs, the active tab, 10 recent repositories, and the view choices (diff mode,
  word diff, ignore whitespace, Path/Tree, column widths, panel folding).
- Where: one small file in the per-user application folder (macOS:
  `~/Library/Application Support/gitMedussa`; Windows: `%APPDATA%\gitMedussa`), in our own simple
  line-based text format, written and parsed by us. No new dependency. Never inside a repository.
- At launch only the tab that was active loads. Each other tab shows its name and loads its history
  the first time it is selected.
- A saved tab whose folder is gone, or is no longer a Git repository, keeps its tab and shows the
  existing message page when selected, with Close and Choose folder.
- Working choice (not asked, not a decision): view choices and column widths are saved once for the
  app, not per repository.

## Consequences

- A file that cannot be read at start is kept aside, not replaced ([ADR-0110](0110-keep-an-unreadable-settings-file-as-a-backup.md)).
- At launch only the active tab loads.

## As built

[`crates/gitmedussa-core/src/settings`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/settings); the format is in [The settings file](../../development/settings-file.md). See [Settings and saved state](../../architecture/settings-and-state.md).

The code differs from the decision's words: the message page offers Retry, Show the rows loaded (only when some rows were loaded) and Open another folder; there is no "Close" or "Choose folder" button ([`crates/gitmedussa/src/shell/notices.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/notices.rs), [`crates/gitmedussa/src/shell/messages.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/messages.rs)). A tab is closed with its own close control.

## Related

- [ADR-0101](0101-keep-background-tabs-loaded.md), [ADR-0110](0110-keep-an-unreadable-settings-file-as-a-backup.md), [ADR-0113](0113-give-each-saved-size-exactly-one-settings-key.md).

Moved from the old decisions file: Decisions of 2026-12-10 (interview for iteration 4), Saving between launches. The [source map](source-map.md) lists where every part of that file went.
