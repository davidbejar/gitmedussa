# DES-0064: The status bar says when automatic refresh is off, and "Refreshing…" during a catch-up

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Wording |
| Applies from | Iteration 3; the "Refreshing…" note from the fix round after iteration 3 |

## Context

Some folders cannot be watched, and a watch can be lost. When a lost watch comes back, gitMedussa runs one catch-up refresh.

## Options considered

The record names no alternatives here. The details of the note order and the "Refreshing…" note were put to the maintainer on 2026-12-10 with recommended options, which he chose ("The order stands (Recommended)", "Both stand (Recommended)"; roadmap).

## Decision

Status bar notes: A folder that cannot be watched: a lasting note, "Automatic refresh is off for this repository. Use Refresh." While the catch-up refresh after a lost watch runs, the note is "Refreshing…" instead (2026-12-10). An automatic refresh that is stopped for not answering leaves a note too (see the architecture decisions).

## Consequences

The note names the fallback, the manual Refresh.

## As built

The note is [`shell/status_note.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/status_note.rs). Network volumes are refused by the watcher, a known limit. See [limits](../../guide/limits.md).

## Related

- [DES-0063: Refresh by hand from View > Refresh, Cmd+R, Ctrl+R or F5, or a toolbar button](0063-manual-refresh.md)
- [DES-0065: After 30 seconds of silence from a command the user started, gitMedussa asks "Keep waiting or stop?"](0065-git-not-answering.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Status bar notes". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
