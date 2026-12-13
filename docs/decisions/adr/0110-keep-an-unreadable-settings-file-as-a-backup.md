# ADR-0110: Keep an unreadable settings file aside as a backup

| Field | Value |
|---|---|
| Status | Accepted (parts are working choices, marked in the Decision) |
| Date | 2026-12-11 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 5 (0.5.0) |

This record keeps a settings file that cannot be read at start aside as a backup and shows a notice, instead of silently replacing it with defaults.

## Context

The session file of iteration 4 ([ADR-0102](0102-save-the-session-in-one-small-text-file.md)) left open what happens when the file is damaged or not ours. Decided at the interview for iteration 5; the reasoning is not recorded beyond the text.

## Options considered

The chosen option was "keep the unreadable file aside as a backup and show a notice"; the others are not recorded.

## Decision

From the interview for iteration 5:

**Settings file.** A settings file that cannot be read at start is kept aside as a backup and a
notice is shown. It is not silently replaced by defaults.

From the iteration 4 record of saving, updated on 2026-12-11:

- A settings file that cannot be read at start is kept, not replaced (decision of the maintainer,
  2026-12-11, iteration 5: "keep the unreadable file aside as a backup and show a notice"). It
  closes the open point of iteration 4. A file that was read but is not ours is moved aside inside
  the settings folder and a notice names the backup; a file that could not even be opened is left
  where it is and nothing is saved in that run. The backup name, the cap of five and the text of
  the notice are working choices of the package; see
  [the settings file](../../development/settings-file.md).

## Consequences

- A file that could not be opened is left where it is, and nothing is saved in that run.

## As built

[`crates/gitmedussa-core/src/settings/backup.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/settings/backup.rs); see [The settings file](../../development/settings-file.md) and [Settings and saved state](../../architecture/settings-and-state.md).

## Related

- [ADR-0102](0102-save-the-session-in-one-small-text-file.md).

Moved from the old decisions file: Decisions of 2026-12-11, Settings file; Decisions of 2026-12-10, Saving between launches (last bullet). The [source map](source-map.md) lists where every part of that file went.
